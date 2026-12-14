//! How loud a song is along its length, for the lights that follow the music (the ambience table):
//! ten values a second, 0 (its quietest) to 255 (its loudest), its kicks (when the lows hit, to the
//! hundredth of a second) and how loud it is as a whole (a file too quiet is raised as it plays),
//! worked out once from the file and kept beside the other media. A speaker does not give the sound
//! it plays; the song does.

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
/// Values a second of the lows, to find the kicks.
const BASS_RATE: u32 = 100;
/// The lows: below this frequency (Hz), where the kick drum and the bass are.
const BASS_HZ: f64 = 150.0;
/// The tempos looked for (beats a minute), and the most likely one: the kicks of most songs that
/// dance are around it.
const TEMPO_RANGE: (f64, f64) = (80.0, 180.0);
const TEMPO_LIKELY: f64 = 120.0;
/// How firmly the beats keep to the tempo (the tightness of the beat tracking of D. Ellis).
const TIGHTNESS: f64 = 100.0;
/// A beat without a kick (a break, an intro): its rise is less than this share of the usual one…
const NO_KICK: f64 = 0.35;
/// …or than this many dB: a steady sound (its noise only) has no kicks.
const MIN_KICK_DB: f64 = 2.0;

/// How loud the songs are meant to sound (dB of the mean square, as [`loudness`] measures it): about
/// -14 LUFS, as the music services play them. Most songs are louder; a video, a recording of a talk,
/// an old record may be far quieter.
const LOUD_ENOUGH_DB: f64 = -17.0;
/// The most a song too quiet is raised (dB): beyond, its noise would be heard.
const MAX_BOOST_DB: f64 = 12.0;

/// What is worked out of a song: how loud it is along its length, its kicks (ms from its start), and
/// how loud it is as a whole (see [`loudness`]).
pub struct Analysis {
    pub profile: Vec<u8>,
    pub kicks: Vec<u32>,
    pub loudness: f64,
}

/// A low-pass filter of the second order (Butterworth), sample by sample.
struct LowPass {
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

impl LowPass {
    fn new(cutoff: f64, rate: f64) -> LowPass {
        let w = std::f64::consts::TAU * cutoff / rate;
        let alpha = w.sin() / std::f64::consts::SQRT_2;
        let a0 = 1.0 + alpha;
        let c = w.cos();
        LowPass { b: [(1.0 - c) / 2.0 / a0, (1.0 - c) / a0, (1.0 - c) / 2.0 / a0], a: [-2.0 * c / a0, (1.0 - alpha) / a0], x: [0.0; 2], y: [0.0; 2] }
    }

    fn next(&mut self, v: f64) -> f64 {
        let y = self.b[0] * v + self.b[1] * self.x[0] + self.b[2] * self.x[1] - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x = [v, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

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

/// The loudness of each tenth of a second of a song (its mean square, mixed down to one channel),
/// and its kicks, from the loudness of its lows each hundredth of a second.
pub fn analyze(file: &Path) -> anyhow::Result<Analysis> {
    let src = std::fs::File::open(file)?;
    let mss = MediaSourceStream::new(Box::new(src), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = file.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe().format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())?;
    let mut format = probed.format;
    // The sound of the file: its first track with a sample rate (a video's picture has none).
    let track = format.tracks().iter().find(|t| t.codec_params.sample_rate.is_some()).ok_or_else(|| anyhow::anyhow!("no audio track"))?.clone();
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())?;
    let rate = track.codec_params.sample_rate.unwrap_or(44_100);
    let window = (rate / RATE).max(1) as usize;
    let bass_window = (rate / BASS_RATE).max(1) as usize;
    let mut low = LowPass::new(BASS_HZ, rate as f64);
    let (mut sum, mut count) = (0f64, 0usize);
    let (mut bass_sum, mut bass_count) = (0f64, 0usize);
    let mut energy: Vec<f64> = vec![];
    let mut bass: Vec<f64> = vec![];
    let mut buf: Option<SampleBuffer<f32>> = None;
    'song: while let Ok(packet) = format.next_packet() {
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
            let l = low.next(v);
            bass_sum += l * l;
            bass_count += 1;
            if bass_count == bass_window {
                bass.push(bass_sum / bass_count as f64);
                (bass_sum, bass_count) = (0.0, 0);
            }
            if count == window {
                energy.push(sum / count as f64);
                (sum, count) = (0.0, 0);
                if energy.len() >= (MAX_SECONDS * RATE) as usize {
                    break 'song;
                }
            }
        }
    }
    if energy.is_empty() {
        anyhow::bail!("no sound decoded");
    }
    Ok(Analysis { profile: normalize(&energy), kicks: kicks(&bass), loudness: loudness(&energy) })
}

/// How loud a song is as a whole (dB of the mean square, from its tenths of a second), its silences
/// and its quiet parts left aside as the loudness of EBU R 128 does: blocks of 400 ms, those below
/// -70 dB, then those 10 dB below the mean of the others, out.
pub fn loudness(energy: &[f64]) -> f64 {
    let db = |e: f64| 10.0 * e.max(1e-10).log10();
    let blocks: Vec<f64> = energy.windows(4.min(energy.len()).max(1)).map(|w| w.iter().sum::<f64>() / w.len() as f64).filter(|e| db(*e) > -70.0).collect();
    let mean = |v: &[f64]| if v.is_empty() { 1e-10 } else { v.iter().sum::<f64>() / v.len() as f64 };
    let gate = db(mean(&blocks)) - 10.0;
    let loud: Vec<f64> = blocks.iter().cloned().filter(|e| db(*e) > gate).collect();
    db(mean(&loud))
}

/// How much a song is raised as it plays (dB, 0 for most): up to [`LOUD_ENOUGH_DB`], never more than
/// [`MAX_BOOST_DB`]. A song never sounds quieter than recorded: the volumes of a scenario stay right.
pub fn boost(loudness: f64) -> f64 {
    (LOUD_ENOUGH_DB - loudness).clamp(0.0, MAX_BOOST_DB)
}

/// The kicks of a song, from the loudness of its lows ([`BASS_RATE`] values a second): its beats,
/// on its tempo (found by autocorrelation of how fast the lows rise) and where the lows rise most
/// (dynamic programming, as D. Ellis tracks beats), but those where no kick hits (a break, an
/// intro). In ms from the start.
pub fn kicks(bass: &[f64]) -> Vec<u32> {
    let n = bass.len();
    if n < 3 {
        return vec![];
    }
    let db: Vec<f64> = bass.iter().map(|e| 10.0 * (e.max(1e-10)).log10()).collect();
    let raw: Vec<f64> = (0..n).map(|i| if i < 2 { 0.0 } else { (db[i] - db[i - 2]).max(0.0) }).collect();
    let mut rise = raw.clone();
    let mean = rise.iter().sum::<f64>() / n as f64;
    let spread = (rise.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64).sqrt();
    if spread < 1e-6 {
        return vec![];
    }
    rise.iter_mut().for_each(|x| *x /= spread);
    // The tempo: the lag (in values) at which the rises repeat best, the likely tempos preferred.
    let rate = BASS_RATE as f64;
    let (shortest, longest) = ((60.0 * rate / TEMPO_RANGE.1) as usize, (60.0 * rate / TEMPO_RANGE.0) as usize);
    if n <= longest * 2 {
        return vec![];
    }
    let period = (shortest..=longest)
        .map(|lag| {
            let ac: f64 = (0..n - lag).map(|i| rise[i] * rise[i + lag]).sum::<f64>() / (n - lag) as f64;
            let octaves = (60.0 * rate / lag as f64 / TEMPO_LIKELY).log2();
            (lag, ac * (-0.5 * octaves * octaves).exp())
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(lag, _)| lag as f64)
        .unwrap_or(rate / 2.0);
    // The beats: each the best of a rise and of the beat before it, about a period earlier.
    let mut score = vec![0.0f64; n];
    let mut before: Vec<Option<usize>> = vec![None; n];
    for t in 0..n {
        let (from, to) = (t.saturating_sub((2.0 * period) as usize), t.saturating_sub((period / 2.0) as usize));
        let best = (from..to)
            .filter(|_| to > 0)
            .map(|tau| {
                let off = ((t - tau) as f64 / period).ln();
                (tau, score[tau] - TIGHTNESS * off * off)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        score[t] = rise[t];
        if let Some((tau, s)) = best.filter(|(_, s)| *s > 0.0) {
            score[t] += s;
            before[t] = Some(tau);
        }
    }
    let last = (n.saturating_sub((2.0 * period) as usize)..n).max_by(|a, b| score[*a].total_cmp(&score[*b])).unwrap_or(n - 1);
    let mut beats = vec![last];
    while let Some(b) = before[*beats.last().unwrap_or(&0)] {
        beats.push(b);
    }
    beats.reverse();
    // How much the lows rise at each beat (just around it, in dB), against the usual.
    let at = |b: usize| raw[b.saturating_sub(3)..(b + 4).min(n)].iter().cloned().fold(0.0, f64::max);
    let mut strengths: Vec<f64> = beats.iter().map(|b| at(*b)).collect();
    strengths.sort_by(|a, b| a.total_cmp(b));
    let usual = strengths[strengths.len() / 2];
    let hop_ms = 1000 / BASS_RATE;
    // The rise starts a hundredth before.
    let least = (NO_KICK * usual).max(MIN_KICK_DB);
    beats.into_iter().filter(|b| at(*b) >= least).map(|b| b.saturating_sub(1) as u32 * hop_ms).collect()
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

/// Where the kicks of a file are kept, beside its profile.
fn kicks_path(profile: &Path) -> PathBuf {
    profile.with_extension("kicks")
}

/// Where how loud a file is as a whole is kept, beside its profile.
fn loudness_path(profile: &Path) -> PathBuf {
    profile.with_extension("loudness")
}

/// Works a file out and keeps all: its profile, its kicks, and how loud it is.
fn work_out(dir: &Path, file: &Path) -> anyhow::Result<Analysis> {
    let cached = cache_path(dir, file).ok_or_else(|| anyhow::anyhow!("no such file"))?;
    let a = analyze(file)?;
    std::fs::create_dir_all(dir)?;
    let kicks: Vec<u8> = a.kicks.iter().flat_map(|k| k.to_le_bytes()).collect();
    std::fs::write(kicks_path(&cached), kicks)?;
    std::fs::write(loudness_path(&cached), a.loudness.to_le_bytes())?;
    std::fs::write(&cached, &a.profile)?;
    Ok(a)
}

/// How loud a file is, as kept: none until worked out (a profile kept before it was, too).
fn read_loudness(dir: &Path, file: &Path) -> Option<f64> {
    let bytes = std::fs::read(loudness_path(&cache_path(dir, file)?)).ok()?;
    Some(f64::from_le_bytes(bytes.try_into().ok()?))
}

/// The kicks kept for a file: none until worked out (a profile kept before kicks were, too).
fn read_kicks(dir: &Path, file: &Path) -> Option<Vec<u32>> {
    let bytes = std::fs::read(kicks_path(&cache_path(dir, file)?)).ok()?;
    Some(bytes.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect())
}

/// The profile of a file, from its cache, or worked out and kept (blocking: a few seconds).
pub fn profile(dir: &Path, file: &Path) -> anyhow::Result<Vec<u8>> {
    let cached = cache_path(dir, file).ok_or_else(|| anyhow::anyhow!("no such file"))?;
    if let Ok(bytes) = std::fs::read(&cached) {
        return Ok(bytes);
    }
    Ok(work_out(dir, file)?.profile)
}

/// The kicks of a file, from its cache, or worked out and kept (blocking: a few seconds).
pub fn kicks_of(dir: &Path, file: &Path) -> anyhow::Result<Vec<u32>> {
    match read_kicks(dir, file) {
        Some(k) => Ok(k),
        None => Ok(work_out(dir, file)?.kicks),
    }
}

/// The profile of a song this server serves to the speakers (its link, as a speaker plays it):
/// `None` while it is worked out, the first time (in the background, a few seconds); an error for a
/// link of anything else.
pub async fn of_song(app: &crate::AppState, url: &str) -> Result<Option<Vec<u8>>, String> {
    ready(app, url, |dir, file| std::fs::read(cache_path(dir, file)?).ok()).await
}

/// The kicks of a song this server serves to the speakers (ms from its start), as [`of_song`].
pub async fn kicks_of_song(app: &crate::AppState, url: &str) -> Result<Option<Vec<u32>>, String> {
    ready(app, url, read_kicks).await
}

/// How much a song this server serves is raised as it plays (dB, see [`boost`]), as [`of_song`].
pub async fn boost_of_song(app: &crate::AppState, url: &str) -> Result<Option<f64>, String> {
    Ok(ready(app, url, read_loudness).await?.map(boost))
}

/// What `read` finds kept of a song, or `None` while it is worked out in the background.
async fn ready<T>(app: &crate::AppState, url: &str, read: fn(&Path, &Path) -> Option<T>) -> Result<Option<T>, String> {
    let file = crate::api::media::local_file(app, url).await.ok_or("not a song this server serves")?;
    let dir = app.cfg.data_dir.join("media-profiles");
    if let Some(found) = read(&dir, &file) {
        return Ok(Some(found));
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
            if let Err(e) = work_out(&dir, &file) {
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
        write_wav(path, 8000 * seconds, |i, n| if i < n / 2 { 0.05 } else { 0.8 } * (i as f64 * 440.0 * std::f64::consts::TAU / 8000.0).sin());
    }

    /// A WAV file of `n` samples at 8000 Hz, each sample given by `sample(i, n)`, -1 to 1.
    fn write_wav(path: &Path, n: u32, sample: impl Fn(u32, u32) -> f64) {
        let rate = 8000u32;
        let mut data = vec![];
        for i in 0..n {
            let v = (sample(i, n).clamp(-1.0, 1.0) * i16::MAX as f64) as i16;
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
    fn the_kicks_are_where_the_lows_hit() {
        let dir = std::env::temp_dir().join(format!("breezone-kicks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let song = dir.join("kicks.wav");
        // A hi-hat that never stops, and from the second second a kick every half second: a low
        // tone that falls away fast.
        let tau = std::f64::consts::TAU;
        write_wav(&song, 8000 * 6, |i, _| {
            let t = i as f64 / 8000.0;
            let hat = 0.15 * (t * 3000.0 * tau).sin();
            let since = (t - 1.0).rem_euclid(0.5);
            let kick = if t >= 1.0 { 0.7 * (-since * 25.0).exp() * (t * 60.0 * tau).sin() } else { 0.0 };
            hat + kick
        });
        let kicks = kicks_of(&dir.join("profiles"), &song).unwrap();
        let want: Vec<u32> = (0..10).map(|k| 1000 + 500 * k).collect();
        assert_eq!(kicks.len(), want.len(), "{kicks:?}");
        for (got, want) in kicks.iter().zip(&want) {
            assert!(got.abs_diff(*want) <= 30, "{kicks:?}");
        }
        // Kept with the profile: read back without decoding.
        assert_eq!(read_kicks(&dir.join("profiles"), &song), Some(kicks));
        assert_eq!(profile(&dir.join("profiles"), &song).unwrap().len(), 60);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_steady_sound_has_no_kicks() {
        assert!(kicks(&vec![0.5; 300]).is_empty());
        assert!(kicks(&[]).is_empty());
    }

    #[test]
    fn a_song_too_quiet_is_raised_and_its_silences_do_not_count() {
        // A tone at a tenth of full scale (-23 dB of mean square), with long silences between.
        let tone = 0.1f64.powi(2) / 2.0;
        let energy: Vec<f64> = (0..600).map(|i| if (i / 50) % 2 == 0 { tone } else { 0.0 }).collect();
        assert!((loudness(&energy) - 10.0 * tone.log10()).abs() < 0.5, "{}", loudness(&energy));
        assert_eq!(boost(-28.0), 11.0, "raised up to loud enough");
        assert_eq!(boost(-60.0), MAX_BOOST_DB, "no more than this");
        assert_eq!(boost(-8.0), 0.0, "a loud song is never lowered");
        assert_eq!(boost(loudness(&[0.0; 10])), MAX_BOOST_DB, "silence");
    }

    #[test]
    fn the_scale_follows_the_song() {
        let quiet = normalize(&[1e-6, 1e-6, 1e-4, 1e-4]);
        assert_eq!((quiet[0], quiet[3]), (0, 255));
        assert!(normalize(&[0.0; 5]).iter().all(|v| *v == 0), "silence");
    }
}
