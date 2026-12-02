//! The live view of the cameras: the server reads the camera's RTSP stream and hands it out in HLS
//! (fragmented MP4 segments, no transcoding), which browsers, Android and iOS all play.
//!
//! A stream is open only while it is used: the first viewer opens it, every viewer of the camera
//! shares it, and it is closed a minute after the last request of the last one. A viewer gets a
//! token (`POST /api/devices/{id}/live`, with the rights of the device); the playlist and the
//! segments are then read at `/live/{token}/…`, a link that works only while the stream is open.

use axum::body::Bytes;
use retina::client::{Credentials, PlayOptions, Session, SessionOptions, SetupOptions, Transport};
use retina::codec::{CodecItem, ParametersRef};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A stream nobody asked anything of for this long is closed.
const IDLE_SECS: i64 = 60;
/// The segments kept: a few seconds behind the camera, a few megabytes.
const KEPT: usize = 5;
/// A segment is closed at the first key frame after this long (seconds)…
const SEGMENT_MIN: f64 = 0.9;
/// …or after this long whatever comes (a camera that seldom sends a key frame).
const SEGMENT_MAX: f64 = 8.0;
/// How long a first viewer waits for the first segment.
const READY_WAIT: Duration = Duration::from_secs(15);

/// Where a camera's stream is, and who may read it.
#[derive(Clone)]
pub struct Source {
    pub url: String,
    pub username: String,
    pub password: String,
}

/// Why a stream could not be read.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "code", content = "detail", rename_all = "snake_case")]
pub enum Failure {
    /// The camera does not answer, or the connection broke.
    Unreachable(String),
    /// The user name or the password is refused.
    Refused,
    /// The stream has no video.
    NoVideo,
    /// A video Breezone cannot hand out (MJPEG…), by its name.
    Codec(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Unreachable(m) => write!(f, "unreachable: {m}"),
            Failure::Refused => write!(f, "refused"),
            Failure::NoVideo => write!(f, "no video"),
            Failure::Codec(c) => write!(f, "codec {c}"),
        }
    }
}

/// What a viewer gets: its link, and what the stream is.
#[derive(Debug, Clone, Serialize)]
pub struct Opened {
    /// `/live/{token}/index.m3u8`.
    pub url: String,
    /// RFC 6381 (`avc1.4D401F`, `hvc1.1.6.L93.B0`): the player checks it can play it.
    pub codec: String,
    pub width: u32,
    pub height: u32,
}

struct Segment {
    seq: u64,
    duration: f64,
    data: Bytes,
}

#[derive(Default)]
struct Shared {
    init: Option<Bytes>,
    codec: String,
    size: (u32, u32),
    segments: VecDeque<Segment>,
    next_seq: u64,
    failure: Option<Failure>,
}

struct Stream {
    shared: Mutex<Shared>,
    changed: tokio::sync::Notify,
    last_seen: AtomicI64,
    task: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl Stream {
    fn touch(&self) {
        self.last_seen.store(crate::db::now(), Ordering::Relaxed);
    }
}

/// The streams open now, by device.
#[derive(Default)]
pub struct Live {
    streams: Mutex<HashMap<i64, Arc<Stream>>>,
    tokens: Mutex<HashMap<String, i64>>,
}

fn new_token() -> String {
    hex::encode(rand::random::<[u8; 24]>())
}

impl Live {
    pub fn new() -> Arc<Live> {
        Arc::new(Live::default())
    }

    /// Opens (or joins) the stream of `device`, and waits for its first segment.
    pub async fn open(&self, device: i64, source: Source) -> Result<Opened, Failure> {
        let stream = {
            let mut streams = self.streams.lock().unwrap_or_else(|e| e.into_inner());
            streams
                .entry(device)
                .or_insert_with(|| {
                    let stream =
                        Arc::new(Stream { shared: Mutex::default(), changed: tokio::sync::Notify::new(), last_seen: AtomicI64::new(crate::db::now()), task: Mutex::new(None) });
                    let task = tokio::spawn(run(stream.clone(), source));
                    *stream.task.lock().unwrap_or_else(|e| e.into_inner()) = Some(task);
                    stream
                })
                .clone()
        };
        stream.touch();
        let ready = tokio::time::timeout(READY_WAIT, async {
            loop {
                let waiting = stream.changed.notified();
                {
                    let s = stream.shared.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(f) = &s.failure {
                        return Err(f.clone());
                    }
                    if s.init.is_some() && !s.segments.is_empty() {
                        return Ok((s.codec.clone(), s.size));
                    }
                }
                waiting.await;
            }
        })
        .await;
        let (codec, (width, height)) = match ready {
            Ok(Ok(r)) => r,
            Ok(Err(f)) => {
                self.close(device);
                return Err(f);
            }
            Err(_) => {
                self.close(device);
                return Err(Failure::Unreachable("no video after 15 s".into()));
            }
        };
        let token = new_token();
        self.tokens.lock().unwrap_or_else(|e| e.into_inner()).insert(token.clone(), device);
        Ok(Opened { url: format!("/live/{token}/index.m3u8"), codec, width, height })
    }

    fn stream(&self, token: &str) -> Option<Arc<Stream>> {
        let device = *self.tokens.lock().unwrap_or_else(|e| e.into_inner()).get(token)?;
        let stream = self.streams.lock().unwrap_or_else(|e| e.into_inner()).get(&device).cloned()?;
        stream.touch();
        Some(stream)
    }

    /// The HLS playlist of the stream: its last segments.
    pub fn playlist(&self, token: &str) -> Option<String> {
        let stream = self.stream(token)?;
        let s = stream.shared.lock().unwrap_or_else(|e| e.into_inner());
        s.init.as_ref()?;
        Some(playlist(&s.segments))
    }

    pub fn init(&self, token: &str) -> Option<Bytes> {
        self.stream(token)?.shared.lock().unwrap_or_else(|e| e.into_inner()).init.clone()
    }

    pub fn segment(&self, token: &str, seq: u64) -> Option<Bytes> {
        let stream = self.stream(token)?;
        let s = stream.shared.lock().unwrap_or_else(|e| e.into_inner());
        s.segments.iter().find(|x| x.seq == seq).map(|x| x.data.clone())
    }

    /// Closes the stream of `device` and forgets its tokens.
    fn close(&self, device: i64) {
        if let Some(stream) = self.streams.lock().unwrap_or_else(|e| e.into_inner()).remove(&device) {
            if let Some(task) = stream.task.lock().unwrap_or_else(|e| e.into_inner()).take() {
                task.abort();
            }
        }
        self.tokens.lock().unwrap_or_else(|e| e.into_inner()).retain(|_, d| *d != device);
    }

    /// The streams open now (for the tests and the diagnostics).
    pub fn open_streams(&self) -> usize {
        self.streams.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// Closes the streams nobody reads any more, and those that failed.
    pub fn reap(&self, now: i64) {
        let done: Vec<i64> = self
            .streams
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|(_, s)| now - s.last_seen.load(Ordering::Relaxed) >= IDLE_SECS || s.shared.lock().unwrap_or_else(|e| e.into_inner()).failure.is_some())
            .map(|(d, _)| *d)
            .collect();
        for device in done {
            tracing::debug!("live view of device {device} closed");
            self.close(device);
        }
    }

    pub async fn run_reaper(self: Arc<Self>) {
        loop {
            tokio::time::sleep(Duration::from_secs(10)).await;
            self.reap(crate::db::now());
        }
    }
}

fn playlist(segments: &VecDeque<Segment>) -> String {
    let target = segments.iter().map(|s| s.duration).fold(1.0_f64, f64::max).ceil() as u64;
    let first = segments.front().map_or(0, |s| s.seq);
    let mut out = format!("#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-INDEPENDENT-SEGMENTS\n#EXT-X-TARGETDURATION:{target}\n#EXT-X-MEDIA-SEQUENCE:{first}\n#EXT-X-MAP:URI=\"init.mp4\"\n");
    for s in segments {
        out += &format!("#EXTINF:{:.3},\n{}.m4s\n", s.duration, s.seq);
    }
    out
}

fn failure_of(e: &retina::Error) -> Failure {
    let text = e.to_string();
    if text.contains("401") || text.contains("403") || text.to_ascii_lowercase().contains("unauthorized") {
        Failure::Refused
    } else {
        Failure::Unreachable(text.chars().take(200).collect())
    }
}

/// Reads the camera until the stream is closed (the task is aborted) or fails.
async fn run(stream: Arc<Stream>, source: Source) {
    let result = read(&stream, source).await;
    let failure = result.err().unwrap_or_else(|| Failure::Unreachable("the camera ended the stream".into()));
    tracing::info!("live view: {failure}");
    stream.shared.lock().unwrap_or_else(|e| e.into_inner()).failure = Some(failure);
    stream.changed.notify_waiters();
}

async fn read(stream: &Stream, source: Source) -> Result<(), Failure> {
    use futures_util::StreamExt;
    let mut url = reqwest::Url::parse(source.url.trim()).map_err(|e| Failure::Unreachable(format!("URL: {e}")))?;
    // The credentials typed in the URL (rtsp://user:password@…) count as well as the fields.
    let mut username = source.username.clone();
    let mut password = source.password.clone();
    if !url.username().is_empty() {
        if username.is_empty() {
            username = percent_decode(url.username());
            password = url.password().map(percent_decode).unwrap_or_default();
        }
        let _ = url.set_username("");
        let _ = url.set_password(None);
    }
    let creds = (!username.is_empty()).then_some(Credentials { username, password });
    let options = SessionOptions::default().creds(creds).user_agent(format!("Breezone/{}", env!("CARGO_PKG_VERSION")));
    let unreachable = |what: &str| Failure::Unreachable(format!("{what}: no answer"));
    let mut session = tokio::time::timeout(Duration::from_secs(10), Session::describe(url, options)).await.map_err(|_| unreachable("DESCRIBE"))?.map_err(|e| failure_of(&e))?;
    let video: Vec<(usize, String)> =
        session.streams().iter().enumerate().filter(|(_, s)| s.media() == "video").map(|(i, s)| (i, s.encoding_name().to_ascii_lowercase())).collect();
    let Some((index, _)) = video.iter().find(|(_, name)| name == "h264" || name == "h265") else {
        return Err(video.first().map_or(Failure::NoVideo, |(_, name)| Failure::Codec(name.to_uppercase())));
    };
    let index = *index;
    tokio::time::timeout(Duration::from_secs(10), session.setup(index, SetupOptions::default().transport(Transport::default())))
        .await
        .map_err(|_| unreachable("SETUP"))?
        .map_err(|e| failure_of(&e))?;
    let playing = tokio::time::timeout(Duration::from_secs(10), session.play(PlayOptions::default())).await.map_err(|_| unreachable("PLAY"))?.map_err(|e| failure_of(&e))?;
    let mut frames = playing.demuxed().map_err(|e| failure_of(&e))?;
    let mut muxer: Option<Muxer> = None;
    loop {
        let item = tokio::time::timeout(Duration::from_secs(20), frames.next()).await.map_err(|_| unreachable("video"))?;
        let Some(item) = item else { return Ok(()) };
        let CodecItem::VideoFrame(frame) = item.map_err(|e| failure_of(&e))? else { continue };
        if frame.stream_id() != index {
            continue;
        }
        if muxer.is_none() || frame.has_new_parameters() {
            let Some(ParametersRef::Video(params)) = frames.streams()[index].parameters() else { continue };
            let entry = params.mp4_sample_entry().build().map_err(|e| Failure::Codec(e.to_string()))?;
            let (width, height) = params.pixel_dimensions();
            let clock = frame.timestamp().clock_rate().get();
            let mut s = stream.shared.lock().unwrap_or_else(|e| e.into_inner());
            s.init = Some(Bytes::from(init_segment(&entry, width, height, clock)));
            s.codec = params.rfc6381_codec().to_string();
            s.size = (width, height);
            // New parameters: the segments made with the old ones no longer decode.
            s.segments.clear();
            muxer = Some(Muxer::new(clock));
        }
        let Some(m) = muxer.as_mut() else { continue };
        if let Some((duration, data)) = m.push(frame.timestamp().elapsed(), frame.is_random_access_point(), frame.into_data()) {
            let mut s = stream.shared.lock().unwrap_or_else(|e| e.into_inner());
            let seq = s.next_seq;
            s.next_seq += 1;
            s.segments.push_back(Segment { seq, duration, data: Bytes::from(data) });
            while s.segments.len() > KEPT {
                s.segments.pop_front();
            }
            drop(s);
            stream.changed.notify_waiters();
        }
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ---------------------------------------------------------------------------------------
// Fragmented MP4 (ISO/IEC 14496-12): an init segment, then a moof + mdat per HLS segment.
// ---------------------------------------------------------------------------------------

fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 8);
    out.extend_from_slice(&((body.len() + 8) as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out
}

fn full(kind: &[u8; 4], version: u8, flags: u32, body: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(body.len() + 4);
    b.extend_from_slice(&((u32::from(version) << 24) | (flags & 0x00ff_ffff)).to_be_bytes());
    b.extend_from_slice(body);
    bx(kind, &b)
}

fn cat(parts: &[Vec<u8>]) -> Vec<u8> {
    parts.concat()
}

const MATRIX: [u32; 9] = [0x0001_0000, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000];

fn matrix() -> Vec<u8> {
    MATRIX.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// The init segment: `ftyp` and a `moov` with one video track whose sample entry is `entry`.
pub fn init_segment(entry: &[u8], width: u32, height: u32, timescale: u32) -> Vec<u8> {
    let ftyp = bx(b"ftyp", &cat(&[b"iso5".to_vec(), 512u32.to_be_bytes().to_vec(), b"iso5iso6mp41".to_vec()]));
    let mvhd = full(
        b"mvhd",
        0,
        0,
        &cat(&[
            vec![0; 8],                            // creation, modification
            1000u32.to_be_bytes().to_vec(),        // timescale
            0u32.to_be_bytes().to_vec(),           // duration
            0x0001_0000u32.to_be_bytes().to_vec(), // rate
            0x0100u16.to_be_bytes().to_vec(),      // volume
            vec![0; 10],
            matrix(),
            vec![0; 24],
            2u32.to_be_bytes().to_vec(), // next track
        ]),
    );
    let tkhd = full(
        b"tkhd",
        0,
        3,
        &cat(&[
            vec![0; 8],
            1u32.to_be_bytes().to_vec(), // track id
            vec![0; 4],
            0u32.to_be_bytes().to_vec(), // duration
            vec![0; 8],
            vec![0; 4], // layer, alternate group
            vec![0; 4], // volume, reserved
            matrix(),
            (width << 16).to_be_bytes().to_vec(),
            (height << 16).to_be_bytes().to_vec(),
        ]),
    );
    let mdhd = full(b"mdhd", 0, 0, &cat(&[vec![0; 8], timescale.to_be_bytes().to_vec(), 0u32.to_be_bytes().to_vec(), 0x55c4u16.to_be_bytes().to_vec(), vec![0; 2]]));
    let hdlr = full(b"hdlr", 0, 0, &cat(&[vec![0; 4], b"vide".to_vec(), vec![0; 12], b"Breezone\0".to_vec()]));
    let vmhd = full(b"vmhd", 0, 1, &[0; 8]);
    let dinf = bx(b"dinf", &full(b"dref", 0, 0, &cat(&[1u32.to_be_bytes().to_vec(), full(b"url ", 0, 1, &[])])));
    let stsd = full(b"stsd", 0, 0, &cat(&[1u32.to_be_bytes().to_vec(), entry.to_vec()]));
    let empty = |k: &[u8; 4]| full(k, 0, 0, &0u32.to_be_bytes());
    let stsz = full(b"stsz", 0, 0, &[0; 8]);
    let stbl = bx(b"stbl", &cat(&[stsd, empty(b"stts"), empty(b"stsc"), stsz, empty(b"stco")]));
    let minf = bx(b"minf", &cat(&[vmhd, dinf, stbl]));
    let mdia = bx(b"mdia", &cat(&[mdhd, hdlr, minf]));
    let trak = bx(b"trak", &cat(&[tkhd, mdia]));
    let trex = full(b"trex", 0, 0, &cat(&[1u32.to_be_bytes().to_vec(), 1u32.to_be_bytes().to_vec(), vec![0; 12]]));
    let mvex = bx(b"mvex", &trex);
    let moov = bx(b"moov", &cat(&[mvhd, trak, mvex]));
    cat(&[ftyp, moov])
}

/// The frames of a segment being made, cut at a key frame.
struct Muxer {
    clock: u32,
    sequence: u32,
    /// (timestamp, key frame, data in AVC/HVC form: lengths before each NAL unit)
    frames: Vec<(i64, bool, Vec<u8>)>,
}

impl Muxer {
    fn new(clock: u32) -> Self {
        Muxer { clock, sequence: 0, frames: vec![] }
    }

    /// Adds a frame; gives the segment it closes, if it closes one (its duration in seconds).
    fn push(&mut self, ts: i64, key: bool, data: Vec<u8>) -> Option<(f64, Vec<u8>)> {
        // A segment starts with a key frame: what comes before the first one is not decodable.
        if self.frames.is_empty() && !key {
            return None;
        }
        let mut done = None;
        if let Some(first) = self.frames.first().map(|f| f.0) {
            let span = (ts - first) as f64 / f64::from(self.clock);
            if (key && span >= SEGMENT_MIN) || span >= SEGMENT_MAX {
                done = Some((span, self.fragment(ts)));
                self.frames.clear();
                if !key {
                    // Cut without a key frame: the next segment waits for one.
                    return done;
                }
            }
        }
        self.frames.push((ts, key, data));
        done
    }

    /// `moof` + `mdat` of the frames kept; `next` is the timestamp of the frame after the last.
    fn fragment(&mut self, next: i64) -> Vec<u8> {
        self.sequence += 1;
        let fallback = i64::from(self.clock) / 25;
        let n = self.frames.len();
        let mut samples = Vec::with_capacity(n * 12);
        for (i, (ts, key, data)) in self.frames.iter().enumerate() {
            let following = self.frames.get(i + 1).map_or(next, |f| f.0);
            let duration = if following > *ts { following - ts } else { fallback };
            samples.extend_from_slice(&(duration as u32).to_be_bytes());
            samples.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let flags: u32 = if *key { 0x0200_0000 } else { 0x0101_0000 };
            samples.extend_from_slice(&flags.to_be_bytes());
        }
        let base = self.frames.first().map_or(0, |f| f.0.max(0)) as u64;
        let moof = |offset: u32| {
            let mfhd = full(b"mfhd", 0, 0, &self.sequence.to_be_bytes());
            let tfhd = full(b"tfhd", 0, 0x02_0000, &1u32.to_be_bytes());
            let tfdt = full(b"tfdt", 1, 0, &base.to_be_bytes());
            let trun = full(b"trun", 0, 0x0701, &cat(&[(n as u32).to_be_bytes().to_vec(), offset.to_be_bytes().to_vec(), samples.clone()]));
            bx(b"moof", &cat(&[mfhd, bx(b"traf", &cat(&[tfhd, tfdt, trun]))]))
        };
        let size = moof(0).len() as u32;
        let payload: Vec<u8> = self.frames.iter().flat_map(|f| f.2.iter().copied()).collect();
        cat(&[moof(size + 8), bx(b"mdat", &payload)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The boxes at the top of `data`: (type, size).
    fn boxes(data: &[u8]) -> Vec<(String, usize)> {
        let mut out = vec![];
        let mut i = 0;
        while i + 8 <= data.len() {
            let size = u32::from_be_bytes(data[i..i + 4].try_into().unwrap()) as usize;
            out.push((String::from_utf8_lossy(&data[i + 4..i + 8]).into_owned(), size));
            assert!(size >= 8, "box size");
            i += size;
        }
        assert_eq!(i, data.len(), "boxes fill the data");
        out
    }

    #[test]
    fn segments_start_at_a_key_frame() {
        let mut m = Muxer::new(90_000);
        assert!(m.push(0, false, vec![1]).is_none(), "nothing before the first key frame");
        assert!(m.push(3600, true, vec![0, 0, 0, 1, 0x65]).is_none());
        for i in 2..25 {
            assert!(m.push(3600 * i, false, vec![0, 0, 0, 1, 0x41]).is_none());
        }
        // One second later, a key frame: the second before is a segment.
        let (duration, seg) = m.push(3600 * 26, true, vec![0, 0, 0, 1, 0x65]).expect("a segment");
        assert!((duration - 1.0).abs() < 1e-9, "{duration}");
        let top = boxes(&seg);
        assert_eq!(top.iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), ["moof", "mdat"]);
        assert_eq!(top[1].1, 8 + 24 * 5, "the frames in the mdat");
        // The data offset of the trun points at the start of the frames.
        let moof = &seg[..top[0].1];
        let trun = moof.windows(4).position(|w| w == b"trun").unwrap();
        let offset = u32::from_be_bytes(moof[trun + 12..trun + 16].try_into().unwrap()) as usize;
        assert_eq!(&seg[offset..offset + 5], &[0, 0, 0, 1, 0x65]);
        assert_eq!(u32::from_be_bytes(moof[trun + 8..trun + 12].try_into().unwrap()), 24, "24 frames");
    }

    #[test]
    fn a_camera_without_key_frames_is_cut_anyway() {
        let mut m = Muxer::new(90_000);
        m.push(0, true, vec![1]);
        let cut = (1..400).find_map(|i| m.push(i * 3600, false, vec![2]));
        assert!(cut.is_some_and(|(d, _)| d >= SEGMENT_MAX));
        assert!(m.push(500 * 3600, false, vec![2]).is_none(), "the next one waits for a key frame");
    }

    #[test]
    fn init_segment_and_playlist() {
        let entry = bx(b"avc1", &[0; 78]);
        let init = init_segment(&entry, 1920, 1080, 90_000);
        assert_eq!(boxes(&init).iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), ["ftyp", "moov"]);
        assert!(init.windows(4).any(|w| w == b"avc1") && init.windows(4).any(|w| w == b"trex"));
        let segments: VecDeque<Segment> = (7..10).map(|seq| Segment { seq, duration: 2.04, data: Bytes::new() }).collect();
        let p = playlist(&segments);
        assert!(p.contains("#EXT-X-TARGETDURATION:3\n#EXT-X-MEDIA-SEQUENCE:7\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:2.040,\n7.m4s\n"), "{p}");
    }

    #[test]
    fn credentials_typed_in_the_url() {
        assert_eq!(percent_decode("p%40ss"), "p@ss");
        assert_eq!(percent_decode("plain%"), "plain%");
    }

    /// A camera that speaks RTSP over TCP: one H.264 video track (Hikvision's SDP), then 2 s of
    /// frames, a key frame every second.
    async fn fake_camera(password: &'static str) -> u16 {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = Vec::new();
            loop {
                let mut chunk = [0u8; 4096];
                let n = sock.read(&mut chunk).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                buf.extend_from_slice(&chunk[..n]);
                while let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let request = String::from_utf8_lossy(&buf[..end]).to_string();
                    buf.drain(..end + 4);
                    let method = request.split(' ').next().unwrap_or_default().to_string();
                    let cseq = request.lines().find_map(|l| l.strip_prefix("CSeq: ")).unwrap_or("0").trim().to_string();
                    let authorized = password.is_empty() || request.contains("Authorization: Digest");
                    let reply = |status: &str, headers: &str, body: &str| format!("RTSP/1.0 {status}\r\nCSeq: {cseq}\r\n{headers}Content-Length: {}\r\n\r\n{body}", body.len());
                    let answer = match method.as_str() {
                        _ if !authorized => reply("401 Unauthorized", "WWW-Authenticate: Digest realm=\"cam\", nonce=\"abc\"\r\n", ""),
                        "OPTIONS" => reply("200 OK", "Public: OPTIONS, DESCRIBE, SETUP, PLAY, TEARDOWN\r\n", ""),
                        "DESCRIBE" => {
                            let sdp = "v=0\r\no=- 1 1 IN IP4 127.0.0.1\r\ns=Media Presentation\r\nt=0 0\r\nm=video 0 RTP/AVP 96\r\nc=IN IP4 0.0.0.0\r\na=control:trackID=1\r\na=rtpmap:96 H264/90000\r\na=fmtp:96 profile-level-id=420029; packetization-mode=1; sprop-parameter-sets=Z00AKZpkA8ARPyzUBAQFAAADA+gAAOpgBA==,aO48gA==\r\n";
                            reply("200 OK", &format!("Content-Type: application/sdp\r\nContent-Base: rtsp://127.0.0.1:{port}/stream/\r\n"), sdp)
                        }
                        "SETUP" => reply("200 OK", "Session: 12345678;timeout=60\r\nTransport: RTP/AVP/TCP;unicast;interleaved=0-1;ssrc=4D2\r\n", ""),
                        "PLAY" => reply("200 OK", &format!("Session: 12345678\r\nRTP-Info: url=rtsp://127.0.0.1:{port}/stream/trackID=1;seq=1;rtptime=0\r\n"), ""),
                        _ => reply("200 OK", "Session: 12345678\r\n", ""),
                    };
                    sock.write_all(answer.as_bytes()).await.unwrap();
                    if method == "PLAY" {
                        let mut seq: u16 = 1;
                        let mut out = Vec::new();
                        for frame in 0..60u32 {
                            let ts = frame * 3600;
                            let key = frame % 25 == 0;
                            let mut nals: Vec<Vec<u8>> = vec![];
                            if key {
                                nals.push(base64::Engine::decode(&base64::engine::general_purpose::STANDARD, "Z00AKZpkA8ARPyzUBAQFAAADA+gAAOpgBA==").unwrap());
                                nals.push(base64::Engine::decode(&base64::engine::general_purpose::STANDARD, "aO48gA==").unwrap());
                                nals.push(vec![0x65, 0x88, 0x80, 0x10, 0x00, 0x00, 0x03, 0x00, 0x01]);
                            } else {
                                nals.push(vec![0x41, 0x9a, 0x02, 0x04, 0x00, 0x00, 0x03, 0x00, 0x01]);
                            }
                            let count = nals.len();
                            for (i, nal) in nals.into_iter().enumerate() {
                                let mut rtp = vec![0x80, if i + 1 == count { 0x80 | 96 } else { 96 }];
                                rtp.extend_from_slice(&seq.to_be_bytes());
                                rtp.extend_from_slice(&ts.to_be_bytes());
                                rtp.extend_from_slice(&0x4d2u32.to_be_bytes());
                                rtp.extend_from_slice(&nal);
                                out.push(b'$');
                                out.push(0);
                                out.extend_from_slice(&(rtp.len() as u16).to_be_bytes());
                                out.extend_from_slice(&rtp);
                                seq = seq.wrapping_add(1);
                            }
                        }
                        sock.write_all(&out).await.unwrap();
                    }
                }
            }
        });
        port
    }

    #[tokio::test]
    async fn a_camera_stream_is_handed_out_in_hls_then_closed() {
        let port = fake_camera("").await;
        let live = Live::new();
        let source = Source { url: format!("rtsp://127.0.0.1:{port}/stream"), username: String::new(), password: String::new() };
        let opened = live.open(9, source).await.expect("the stream opens");
        assert_eq!((opened.codec.as_str(), opened.width, opened.height), ("avc1.4D0029", 1920, 1080));
        let token = opened.url.strip_prefix("/live/").and_then(|u| u.strip_suffix("/index.m3u8")).unwrap().to_string();
        let playlist = live.playlist(&token).unwrap();
        assert!(playlist.contains("#EXT-X-MAP:URI=\"init.mp4\"") && playlist.contains("0.m4s"), "{playlist}");
        assert_eq!(&live.init(&token).unwrap()[4..8], b"ftyp");
        assert_eq!(&live.segment(&token, 0).unwrap()[4..8], b"moof");
        assert!(live.segment(&token, 99).is_none());
        live.reap(crate::db::now());
        assert_eq!(live.open_streams(), 1, "read just now: kept");
        live.reap(crate::db::now() + IDLE_SECS);
        assert_eq!(live.open_streams(), 0, "nobody for a minute: closed");
        assert!(live.playlist(&token).is_none(), "its token is forgotten");
    }

    #[tokio::test]
    async fn a_wrong_password_is_told() {
        let port = fake_camera("secret").await;
        let live = Live::new();
        let source = Source { url: format!("rtsp://127.0.0.1:{port}/stream"), username: String::new(), password: String::new() };
        assert_eq!(live.open(9, source).await.unwrap_err(), Failure::Refused);
    }

    #[tokio::test]
    async fn an_unreachable_camera_is_told_and_closed() {
        // A port nobody listens on.
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let live = Live::new();
        let source = Source { url: format!("rtsp://127.0.0.1:{port}/stream"), username: String::new(), password: String::new() };
        let e = live.open(4, source).await.unwrap_err();
        assert!(matches!(e, Failure::Unreachable(_)), "{e:?}");
        assert_eq!(live.open_streams(), 0, "a failed stream is not kept");
        assert!(live.playlist("nope").is_none());
    }
}
