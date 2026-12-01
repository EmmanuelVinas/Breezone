//! How loud a song is along its length, for the lights that follow the music (the ambience table):
//! ten values a second, 0 (its quietest) to 255 (its loudest), worked out once from the file and
//! kept beside the other media. A speaker does not give the sound it plays; the song does.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Values a second.
pub const RATE: u32 = 10;
/// The longest song worked out (an hour): beyond, the profile stops.
const MAX_SECONDS: u32 = 3600;

/// Where the profile of a file is kept: named after its path, its size and its date, so that a file
/// changed gets a new one.
pub fn cache_path(dir: &Path, file: &Path) -> Option<PathBuf> {
    let meta = std::fs::metadata(file).ok()?;
    let mut h = Sha256::new();
    h.update(file.to_string_lossy().as_bytes());
    h.update(meta.len().to_le_bytes());
    if let Ok(t) = meta.modified().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).map_err(std::io::Error::other)) {
        h.update(t.as_secs().to_le_bytes());
    }
    Some(dir.join(format!("{}.bin", hex::encode(&h.finalize()[..12]))))
}

/// The loudness of each tenth of a second of a song (its mean square, mixed down to one channel).
pub fn analyze(file: &Path) -> anyhow::Result<Vec<u8>> {
    let src = std::fs::File::open(file)?;
    let mss = MediaSourceStream::new(Box::new(src), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = file.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe().format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())?;
    let mut format = probed.format;
    let track = format.default_track().ok_or_else(|| anyhow::anyhow!("no audio track"))?.clone();
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())?;
    let rate = track.codec_params.sample_rate.unwrap_or(44_100);
    let window = (rate / RATE).max(1) as usize;
    let (mut sum, mut count) = (0f64, 0usize);
    let mut energy: Vec<f64> = vec![];
    let mut buf: Option<SampleBuffer<f32>> = None;
    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != track.id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            // A damaged frame is skipped.
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(e) => return Err(e.into()),
        };
        let spec = *decoded.spec();
        let channels = spec.channels.count().max(1);
        let b = buf.get_or_insert_with(|| SampleBuffer::new(decoded.capacity() as u64, spec));
        if b.capacity() < decoded.capacity() * channels {
            *b = SampleBuffer::new(decoded.capacity() as u64, spec);
        }
        b.copy_interleaved_ref(decoded);
        for frame in b.samples().chunks(channels) {
            let v = frame.iter().map(|x| *x as f64).sum::<f64>() / channels as f64;
            sum += v * v;
            count += 1;
            if count == window {
                energy.push(sum / count as f64);
                (sum, count) = (0.0, 0);
                if energy.len() >= (MAX_SECONDS * RATE) as usize {
                    return Ok(normalize(&energy));
                }
            }
        }
    }
    if energy.is_empty() {
        anyhow::bail!("no sound decoded");
    }
    Ok(normalize(&energy))
}

/// Decibels spread over 0–255 between the song's quiet parts and its loud ones (the 10th and 98th
/// percentiles), so that a quiet song moves the lights as much as a loud one.
pub fn normalize(energy: &[f64]) -> Vec<u8> {
    let db: Vec<f64> = energy.iter().map(|e| 10.0 * (e.max(1e-10)).log10()).collect();
    let mut sorted = db.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
    let (lo, hi) = (at(0.10), at(0.98));
    let span = (hi - lo).max(1.0);
    db.iter().map(|d| (((d - lo) / span).clamp(0.0, 1.0) * 255.0).round() as u8).collect()
}

/// The profile of a file, from its cache, or worked out and kept (blocking: a few seconds).
pub fn profile(dir: &Path, file: &Path) -> anyhow::Result<Vec<u8>> {
    let cached = cache_path(dir, file).ok_or_else(|| anyhow::anyhow!("no such file"))?;
    if let Ok(bytes) = std::fs::read(&cached) {
        return Ok(bytes);
    }
    let bytes = analyze(file)?;
    std::fs::create_dir_all(dir)?;
    std::fs::write(&cached, &bytes)?;
    Ok(bytes)
}

/// The profile of a song this server serves to the speakers (its link, as a speaker plays it):
/// `None` while it is worked out, the first time (in the background, a few seconds); an error for a
/// link of anything else.
pub async fn of_song(app: &crate::AppState, url: &str) -> Result<Option<Vec<u8>>, String> {
    let file = crate::api::media::local_file(app, url).await.ok_or("not a song this server serves")?;
    let dir = app.cfg.data_dir.join("media-profiles");
    if let Some(bytes) = cache_path(&dir, &file).and_then(|c| std::fs::read(c).ok()) {
        return Ok(Some(bytes));
    }
    // Worked out once at a time per song.
    static WORKING: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    let start = WORKING
        .lock()
        .map(|mut w| {
            !w.contains(&file) && {
                w.push(file.clone());
                true
            }
        })
        .unwrap_or(false);
    if start {
        tokio::task::spawn_blocking(move || {
            if let Err(e) = profile(&dir, &file) {
                tracing::warn!("cannot work out how loud {} is: {e:#}", file.display());
            }
            if let Ok(mut w) = WORKING.lock() {
                w.retain(|f| f != &file);
            }
        });
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A WAV file of `seconds`, quiet then loud.
    fn wav(path: &Path, seconds: u32) {
        let rate = 8000u32;
        let n = rate * seconds;
        let mut data = vec![];
        for i in 0..n {
            let loud = if i < n / 2 { 0.05 } else { 0.8 };
            let v = (loud * (i as f64 * 440.0 * std::f64::consts::TAU / rate as f64).sin() * i16::MAX as f64) as i16;
            data.extend_from_slice(&v.to_le_bytes());
        }
        let mut f = vec![];
        f.extend_from_slice(b"RIFF");
        f.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        f.extend_from_slice(b"WAVEfmt ");
        f.extend_from_slice(&16u32.to_le_bytes());
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&rate.to_le_bytes());
        f.extend_from_slice(&(rate * 2).to_le_bytes());
        f.extend_from_slice(&2u16.to_le_bytes());
        f.extend_from_slice(&16u16.to_le_bytes());
        f.extend_from_slice(b"data");
        f.extend_from_slice(&(data.len() as u32).to_le_bytes());
        f.extend_from_slice(&data);
        std::fs::write(path, f).unwrap();
    }

    #[test]
    fn a_song_gives_ten_values_a_second_quiet_then_loud() {
        let dir = std::env::temp_dir().join(format!("breezone-profile-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let song = dir.join("song.wav");
        wav(&song, 4);
        let p = profile(&dir.join("profiles"), &song).unwrap();
        assert_eq!(p.len(), 40);
        assert!(p[5] < 60 && p[35] > 200, "{p:?}");
        // Kept: read back without decoding.
        assert_eq!(profile(&dir.join("profiles"), &song).unwrap(), p);
        assert!(profile(&dir.join("profiles"), &dir.join("none.mp3")).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_scale_follows_the_song() {
        let quiet = normalize(&[1e-6, 1e-6, 1e-4, 1e-4]);
        assert_eq!((quiet[0], quiet[3]), (0, 255));
        assert!(normalize(&[0.0; 5]).iter().all(|v| *v == 0), "silence");
    }
}
