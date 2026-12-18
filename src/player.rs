use crate::opus::OpusStream;
use crate::spectrum;
use crate::ytm;
use std::collections::{HashMap, VecDeque};
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions};
use symphonia::core::errors::Error as DecodeError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::{Time, TimeBase};

const RANGE_BYTES: u64 = 1024 * 1024;
const WINDOW_BYTES: u64 = 8 * 1024 * 1024;
const KEPT_BEHIND: u64 = 1024 * 1024;
const BUFFERED_AHEAD: u64 = WINDOW_BYTES - KEPT_BEHIND - RANGE_BYTES;
const FULL_POLL: Duration = Duration::from_millis(10);
const PAUSED_POLL: Duration = Duration::from_millis(250);
const WINDOW_POLL: Duration = Duration::from_millis(200);
const MAX_STALLS: u32 = 5;
const QUEUED_CHUNKS: usize = 24;
const PRE_ROLL_MS: u64 = 80;
const SILENCE_SAMPLES: usize = 512;
const URL_LIFETIME: Duration = Duration::from_secs(3 * 60 * 60);
const URL_CACHE_ENTRIES: usize = 64;
const SELFTEST_FAR_SEEK_MS: u64 = 20 * 60 * 1000;
const DEVICE_POLL: Duration = Duration::from_secs(2);
const DEVICE_RETRIES: u32 = 3;
const LOAD_RETRIES: u32 = 3;
const STALL_AFTER: Duration = Duration::from_millis(700);
const RECOVERED_AFTER_MS: u64 = 5000;
const NO_OUTPUT: &str = "No audio output device was found";

static STREAM_TRACE: OnceLock<bool> = OnceLock::new();

fn stream_trace() -> bool {
    *STREAM_TRACE.get_or_init(|| std::env::var_os("NIMBO_STREAM_TRACE").is_some_and(|value| value != "0"))
}

fn content_range_bounds(header: &str) -> Option<(u64, u64)> {
    let range = header.trim().strip_prefix("bytes ")?.split('/').next()?;
    let (start, end) = range.split_once('-')?;
    Some((start.trim().parse().ok()?, end.trim().parse().ok()?))
}

fn range_response_ok(status: u16, content_length: Option<&str>, content_range: Option<&str>, from: u64, to: u64) -> bool {
    let requested = to + 1 - from;
    let length = match content_length {
        Some(value) => match value.trim().parse::<u64>() {
            Ok(parsed) => Some(parsed),
            Err(_) => return false,
        },
        None => None,
    };
    let bounds = match content_range {
        Some(value) => match content_range_bounds(value) {
            Some(bounds) => Some(bounds),
            None => return false,
        },
        None => None,
    };
    match status {
        200 if from == 0 => true,
        200 => match bounds {
            Some((start, end)) => start == from && end == to && length.is_none_or(|n| n == requested),
            None => length == Some(requested),
        },
        206 => bounds == Some((from, to)) && length.is_none_or(|n| n == requested),
        _ => false,
    }
}

fn retry_delay(retry: u32) -> Option<Duration> {
    (1..=LOAD_RETRIES).contains(&retry).then(|| Duration::from_secs(1 << (retry - 1)))
}

fn device_retry_delay(retry: u32) -> Duration {
    Duration::from_secs(2u64.pow(retry.clamp(1, DEVICE_RETRIES)))
}

fn device_loss(error: &rodio::cpal::StreamError) -> bool {
    use rodio::cpal::StreamError;
    match error {
        StreamError::DeviceNotAvailable => true,
        StreamError::BackendSpecific { err } => {
            let description = err.description.to_ascii_lowercase();
            [
                "no such device",
                "no such file or directory",
                "device or resource busy",
                "device not available",
                "device disconnected",
                "connection reset by peer",
                "connection refused",
                "broken pipe",
            ]
            .iter()
            .any(|needle| description.contains(needle))
        }
    }
}

#[derive(Default)]
struct DeviceRecovery {
    attempts: u32,
    retry_at: Option<Instant>,
    announced: bool,
}

impl DeviceRecovery {
    fn due(&self, now: Instant) -> bool {
        self.retry_at.is_some_and(|at| now >= at)
    }

    fn signal_loss(&mut self, now: Instant) {
        if self.retry_at.is_some() {
            return;
        }
        if self.attempts >= DEVICE_RETRIES {
            self.attempts = 0;
            self.announced = false;
        }
        self.retry_at = Some(now + device_retry_delay(self.attempts + 1));
    }

    fn failed(&mut self, now: Instant) -> bool {
        if self.retry_at.is_none() && self.attempts >= DEVICE_RETRIES {
            self.attempts = 0;
            self.announced = false;
        }
        let announce = !self.announced;
        self.announced = true;
        self.attempts = (self.attempts + 1).min(DEVICE_RETRIES + 1);
        self.retry_at = (self.attempts <= DEVICE_RETRIES).then(|| now + device_retry_delay(self.attempts));
        announce
    }

    fn recovered(&mut self) {
        *self = Self::default();
    }
}

type Wake = Arc<dyn Fn() + Send + Sync>;
type Chunks = Arc<Mutex<Receiver<Chunk>>>;
type Urls = Arc<Mutex<HashMap<String, (Instant, ytm::Stream)>>>;
type DecodeWorker = (
    Arc<Shared>,
    Arc<ytm::Client>,
    Urls,
    Wake,
    Arc<spectrum::Spectrum>,
    spectrum::Analyzer,
);

#[derive(Default)]
struct Shared {
    generation: AtomicU64,
    epoch: AtomicU64,
    position_ms: AtomicU64,
    duration_ms: AtomicU64,
    buffered: AtomicU32,
    loading: AtomicBool,
    buffering: AtomicBool,
    paused: AtomicBool,
    ended: AtomicBool,
    failed: AtomicBool,
    error: Mutex<Option<ytm::StreamError>>,
}

struct Chunk {
    samples: Vec<f32>,
    start_ms: u64,
    epoch: u64,
    rate: u32,
    channels: u16,
    end: bool,
}

enum Cmd {
    Load {
        video_id: String,
        generation: u64,
        epoch: u64,
        resume_ms: Option<u64>,
        retry: u32,
    },
    Opened(Track),
    Failed {
        generation: u64,
        message: ytm::StreamError,
    },
    Seek {
        ms: u64,
        epoch: u64,
    },
    Stop {
        generation: u64,
        epoch: u64,
    },
}

#[derive(Default)]
struct Window {
    start: u64,
    bytes: VecDeque<u8>,
    reader: u64,
}

impl Window {
    fn end(&self) -> u64 {
        self.start + self.bytes.len() as u64
    }
}

struct Fetch {
    window: Mutex<Window>,
    changed: Condvar,
    len: u64,
    failed: AtomicBool,
    cancelled: AtomicBool,
    generation: u64,
    shared: Arc<Shared>,
}

impl Fetch {
    fn start(yt: &ytm::Client, url: String, len: u64, generation: u64, shared: Arc<Shared>) -> Arc<Fetch> {
        let (agent, user_agent) = (yt.agent.clone(), yt.player_agent());
        let window = Window {
            bytes: VecDeque::with_capacity(len.min(WINDOW_BYTES) as usize),
            ..Window::default()
        };
        let fetch = Arc::new(Fetch {
            window: Mutex::new(window),
            changed: Condvar::new(),
            len,
            failed: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            generation,
            shared,
        });
        let worker = fetch.clone();
        std::thread::spawn(move || {
            let complete = worker.download(&agent, &url, &user_agent);
            worker.failed.store(!complete, Relaxed);
            worker.changed.notify_all();
        });
        fetch
    }

    fn current(&self) -> bool {
        self.shared.generation.load(Relaxed) == self.generation && !self.cancelled.load(Relaxed)
    }

    fn next_range(&self) -> Option<u64> {
        let windowed = self.len > WINDOW_BYTES;
        let mut window = self.window.lock().unwrap();
        while self.current() {
            if windowed {
                if window.reader < window.start || window.reader > window.end() + RANGE_BYTES {
                    window.bytes.clear();
                    window.start = window.reader;
                }
                let played = window
                    .reader
                    .saturating_sub(window.start + KEPT_BEHIND)
                    .min(window.bytes.len() as u64);
                window.bytes.drain(..played as usize);
                window.start += played;
            }
            let end = window.end();
            if end < self.len && (!windowed || end < window.reader + BUFFERED_AHEAD) {
                return Some(end);
            }
            if !windowed {
                return None;
            }
            window = self.changed.wait_timeout(window, WINDOW_POLL).unwrap().0;
        }
        None
    }

    fn download(&self, agent: &ureq::Agent, url: &str, user_agent: &str) -> bool {
        if stream_trace() {
            eprintln!("[nimbo-stream] start len={}", self.len);
        }
        let mut stalls = 0;
        let mut block = [0u8; 16 * 1024];
        while let Some(from) = self.next_range() {
            let mut at = from;
            let to = (from + RANGE_BYTES).min(self.len) - 1;
            let request = agent
                .get(&format!("{url}&rn={}&alr=yes", from / RANGE_BYTES))
                .set("User-Agent", user_agent)
                .set("Range", &format!("bytes={from}-{to}"));
            match request.call() {
                Ok(response) => {
                    let accepted = range_response_ok(
                        response.status(),
                        response.header("Content-Length"),
                        response.header("Content-Range"),
                        from,
                        to,
                    );
                    if stream_trace() {
                        let header = |name: &str| response.header(name).unwrap_or("-");
                        eprintln!(
                            "[nimbo-stream] range {from}-{to} status={} content-length={} content-range={} accepted={accepted}",
                            response.status(),
                            header("Content-Length"),
                            header("Content-Range")
                        );
                    }
                    if accepted {
                        let mut body = response.into_reader();
                        while let Ok(read) = body.read(&mut block) {
                            if read == 0 || !self.current() {
                                break;
                            }
                            let count = (read as u64).min(to + 1 - at) as usize;
                            if count == 0 {
                                break;
                            }
                            self.window.lock().unwrap().bytes.extend(&block[..count]);
                            at += count as u64;
                            self.changed.notify_all();
                            if self.current() {
                                self.shared.buffered.store((at * 1000 / self.len) as u32, Relaxed);
                            }
                        }
                    }
                    if stream_trace() {
                        eprintln!("[nimbo-stream] range {from}-{to} received={} at={at}", at - from);
                    }
                }
                Err(error) => {
                    if stream_trace() {
                        let detail = match &error {
                            ureq::Error::Status(code, _) => format!("status={code}"),
                            _ => "transport error".to_owned(),
                        };
                        eprintln!("[nimbo-stream] range {from}-{to} request failed: {detail}");
                    }
                }
            }
            if at > from {
                stalls = 0;
                continue;
            }
            stalls += 1;
            if stream_trace() {
                eprintln!("[nimbo-stream] range {from}-{to} stall {stalls}/{MAX_STALLS}");
            }
            if stalls >= MAX_STALLS {
                return false;
            }
            std::thread::sleep(Duration::from_millis(400 * stalls as u64));
        }
        true
    }
}

struct Reader {
    fetch: Arc<Fetch>,
    at: u64,
    seekable: Arc<AtomicBool>,
    eof_logged: bool,
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.fetch.cancelled.store(true, Relaxed);
        self.fetch.changed.notify_all();
    }
}

impl Read for Reader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let mut window = self.fetch.window.lock().unwrap();
        loop {
            window.reader = self.at;
            if self.at >= window.start && self.at < window.end() {
                let offset = (self.at - window.start) as usize;
                let mut count = 0;
                for (slot, byte) in out.iter_mut().zip(window.bytes.range(offset..)) {
                    *slot = *byte;
                    count += 1;
                }
                self.at += count as u64;
                window.reader = self.at;
                drop(window);
                self.fetch.changed.notify_all();
                return Ok(count);
            }
            if !self.fetch.current() {
                return Err(io::Error::other("cancelled"));
            }
            if self.at >= self.fetch.len {
                if stream_trace() && !self.eof_logged {
                    self.eof_logged = true;
                    eprintln!("[nimbo-stream] reader eof at={} len={}", self.at, self.fetch.len);
                }
                return Ok(0);
            }
            if self.fetch.failed.load(Relaxed) {
                if stream_trace() && !self.eof_logged {
                    self.eof_logged = true;
                    eprintln!("[nimbo-stream] reader failed at={} len={}", self.at, self.fetch.len);
                }
                return Err(io::Error::other("The connection was lost while streaming"));
            }
            self.fetch.changed.notify_all();
            window = self.fetch.changed.wait_timeout(window, WINDOW_POLL).unwrap().0;
        }
    }
}

impl Seek for Reader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(offset) => offset as i64,
            SeekFrom::Current(delta) => self.at as i64 + delta,
            SeekFrom::End(delta) => self.fetch.len as i64 + delta,
        };
        self.at = target.clamp(0, self.fetch.len as i64) as u64;
        Ok(self.at)
    }
}

impl MediaSource for Reader {
    fn is_seekable(&self) -> bool {
        self.seekable.load(Relaxed)
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.fetch.len)
    }
}

struct Track {
    video_id: String,
    generation: u64,
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    id: u32,
    time_base: Option<TimeBase>,
    buffer: Option<SampleBuffer<f32>>,
    trim_ms: Option<u64>,
    finished: bool,
}

impl Track {
    fn open(yt: &ytm::Client, urls: &Urls, video_id: &str, generation: u64, shared: &Arc<Shared>) -> Result<Track, ytm::StreamError> {
        let mut stream = resolve(yt, urls, video_id)?;
        let fallback = stream.fallback.take();
        Self::open_stream(yt, stream, video_id, generation, shared)
            .map_err(ytm::StreamError::from)
            .or_else(|message| match fallback {
                Some(aac) if !message.unavailable => {
                    Self::open_stream(yt, *aac, video_id, generation, shared).map_err(ytm::StreamError::from)
                }
                Some(_) | None => Err(message),
            })
    }

    fn open_stream(yt: &ytm::Client, stream: ytm::Stream, video_id: &str, generation: u64, shared: &Arc<Shared>) -> Result<Track, String> {
        let ytm::Stream {
            url,
            len,
            duration_ms,
            opus,
            ..
        } = stream;
        if shared.generation.load(Relaxed) == generation {
            shared.duration_ms.store(duration_ms, Relaxed);
        }
        let seekable = Arc::new(AtomicBool::new(false));
        let fetch = Fetch::start(yt, url, len, generation, shared.clone());
        let reader = Reader {
            fetch,
            at: 0,
            seekable: seekable.clone(),
            eof_logged: false,
        };
        let source = MediaSourceStream::new(Box::new(reader), Default::default());
        let mut hint = Hint::new();
        hint.with_extension(if opus { "webm" } else { "m4a" });
        let format = symphonia::default::get_probe()
            .format(&hint, source, &FormatOptions::default(), &MetadataOptions::default())
            .map_err(|e| e.to_string())?
            .format;
        seekable.store(true, Relaxed);
        let track = format.default_track().ok_or("This stream has no audio track")?;
        let (id, time_base) = (track.id, track.codec_params.time_base);
        let options = DecoderOptions::default();
        let decoder: Box<dyn Decoder> = if opus {
            Box::new(OpusStream::try_new(&track.codec_params, &options).map_err(|e| e.to_string())?)
        } else {
            symphonia::default::get_codecs()
                .make(&track.codec_params, &options)
                .map_err(|e| e.to_string())?
        };
        Ok(Track {
            video_id: video_id.to_owned(),
            generation,
            format,
            decoder,
            id,
            time_base,
            buffer: None,
            trim_ms: None,
            finished: false,
        })
    }

    fn next_chunk(&mut self, epoch: u64) -> Result<Option<Chunk>, String> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(DecodeError::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
                Err(e) => return Err(e.to_string()),
            };
            if packet.track_id() != self.id {
                continue;
            }
            let decoded = match self.decoder.decode(&packet) {
                Ok(decoded) => decoded,
                Err(DecodeError::DecodeError(_)) => continue,
                Err(e) => return Err(e.to_string()),
            };
            let spec = *decoded.spec();
            let channels = spec.channels.count();
            let buffer = match &mut self.buffer {
                Some(buffer) if buffer.capacity() >= decoded.frames() * channels => buffer,
                slot => slot.insert(SampleBuffer::new(decoded.frames() as u64, spec)),
            };
            buffer.copy_interleaved_ref(decoded);
            let time = self.time_base.map(|base| base.calc_time(packet.ts()));
            let mut start_ms = time.map_or(0, |t| t.seconds * 1000 + (t.frac * 1000.0) as u64);
            let samples = buffer.samples();
            let mut from = 0;
            if let Some(target) = self.trim_ms {
                let end_ms = start_ms + (samples.len() / channels) as u64 * 1000 / spec.rate as u64;
                if end_ms <= target {
                    continue;
                }
                self.trim_ms = None;
                if start_ms < target {
                    from = ((target - start_ms) * spec.rate as u64 / 1000) as usize * channels;
                    start_ms = target;
                }
            }
            return Ok(Some(Chunk {
                samples: samples[from.min(samples.len())..].to_vec(),
                start_ms,
                epoch,
                rate: spec.rate,
                channels: spec.channels.count() as u16,
                end: false,
            }));
        }
    }

    fn seek(&mut self, ms: u64) {
        let from = ms.saturating_sub(PRE_ROLL_MS);
        let time = Time::new(from / 1000, (from % 1000) as f64 / 1000.0);
        if self
            .format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.id),
                },
            )
            .is_ok()
        {
            self.decoder.reset();
            self.trim_ms = self.time_base.map(|_| ms);
            self.finished = false;
        }
    }
}

fn resolve(yt: &ytm::Client, urls: &Urls, video_id: &str) -> Result<ytm::Stream, ytm::StreamError> {
    if let Some((at, stream)) = urls.lock().unwrap().get(video_id)
        && at.elapsed() < URL_LIFETIME
    {
        return Ok(stream.clone());
    }
    let stream = yt
        .stream_if_current(video_id, || true)?
        .ok_or_else(|| ytm::StreamError::from("Stream resolution was cancelled".to_owned()))?;
    let mut urls = urls.lock().unwrap();
    if urls.len() >= URL_CACHE_ENTRIES {
        urls.clear();
    }
    urls.insert(video_id.to_owned(), (Instant::now(), stream.clone()));
    Ok(stream)
}

struct PcmSource {
    chunks: Chunks,
    samples: Vec<f32>,
    at: usize,
    rate: u32,
    channels: u16,
    starved: Option<Instant>,
    shared: Arc<Shared>,
    wake: Wake,
}

impl PcmSource {
    fn new(chunks: Chunks, shared: Arc<Shared>, wake: Wake) -> Self {
        Self {
            chunks,
            samples: vec![0.0; SILENCE_SAMPLES],
            at: 0,
            rate: 44_100,
            channels: 2,
            starved: None,
            shared,
            wake,
        }
    }

    fn refill(&mut self) {
        self.at = 0;
        while let Ok(chunk) = self.chunks.lock().unwrap().try_recv() {
            if chunk.epoch != self.shared.epoch.load(Relaxed) {
                continue;
            }
            if chunk.end {
                self.starved = None;
                self.shared.buffering.store(false, Relaxed);
                self.shared.ended.store(true, Relaxed);
                (self.wake)();
                break;
            }
            if chunk.samples.is_empty() {
                continue;
            }
            self.starved = None;
            self.shared.buffering.store(false, Relaxed);
            self.shared.position_ms.store(chunk.start_ms, Relaxed);
            self.rate = chunk.rate;
            self.channels = chunk.channels;
            self.samples = chunk.samples;
            return;
        }
        self.samples.clear();
        self.samples.resize(SILENCE_SAMPLES, 0.0);
        let since = *self.starved.get_or_insert_with(Instant::now);
        if since.elapsed() >= STALL_AFTER && !self.shared.paused.load(Relaxed) && !self.shared.buffering.swap(true, Relaxed) {
            (self.wake)();
        }
    }
}

impl Iterator for PcmSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.at >= self.samples.len() {
            self.refill();
        }
        let sample = self.samples[self.at];
        self.at += 1;
        Some(sample)
    }
}

impl rodio::Source for PcmSource {
    fn current_span_len(&self) -> Option<usize> {
        Some(self.samples.len())
    }

    fn channels(&self) -> rodio::ChannelCount {
        self.channels
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        self.rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

fn is_current(shared: &Shared, generation: u64) -> bool {
    shared.generation.load(Relaxed) == generation
}

fn analyse_chunk(analyzer: &mut spectrum::Analyzer, chunk: &Chunk, paused: bool) {
    if paused {
        analyzer.feed(&[], analyzer.rate(), chunk.channels.max(1), chunk.epoch);
    } else {
        analyzer.feed(&chunk.samples, chunk.rate, chunk.channels, chunk.epoch);
    }
}

fn reset_spectrum(analyzer: &mut spectrum::Analyzer, spectrum: &spectrum::Spectrum, epoch: u64) {
    spectrum.reset();
    analyzer.feed(&[], analyzer.rate(), 1, epoch);
}

fn decode_loop(commands: Receiver<Cmd>, replies: Sender<Cmd>, pcm: SyncSender<Chunk>, worker: DecodeWorker) {
    let (shared, yt, urls, wake, spectrum, mut analyzer) = worker;
    let mut track: Option<Track> = None;
    let mut pending: Option<Chunk> = None;
    let mut resume: Option<u64> = None;
    let mut epoch = 0;
    let mut recoveries = 0;
    let mut recovered_from: Option<u64> = None;
    let mut was_paused = true;
    loop {
        if let Some(chunk) = pending.take() {
            match pcm.try_send(chunk) {
                Ok(()) => {}
                Err(TrySendError::Full(chunk)) => pending = Some(chunk),
                Err(TrySendError::Disconnected(_)) => return,
            }
        }
        let decoding = track.as_ref().is_some_and(|t| !t.finished);
        let command = if pending.is_some() {
            let wait = if shared.paused.load(Relaxed) { PAUSED_POLL } else { FULL_POLL };
            match commands.recv_timeout(wait) {
                Ok(command) => Some(command),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        } else if decoding {
            match commands.try_recv() {
                Ok(command) => Some(command),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return,
            }
        } else {
            match commands.recv() {
                Ok(command) => Some(command),
                Err(_) => return,
            }
        };
        match command {
            Some(Cmd::Load {
                video_id,
                generation,
                epoch: started,
                resume_ms,
                retry,
            }) if is_current(&shared, generation) => {
                if resume_ms.is_none() {
                    (recoveries, recovered_from) = (0, None);
                }
                (track, pending, resume, epoch) = (None, None, resume_ms, started);
                reset_spectrum(&mut analyzer, &spectrum, epoch);
                let (replies, shared, yt, urls) = (replies.clone(), shared.clone(), yt.clone(), urls.clone());
                std::thread::spawn(move || {
                    let mut attempt = retry;
                    let opened = loop {
                        if shared.generation.load(Relaxed) != generation {
                            return;
                        }
                        if let Some(delay) = retry_delay(attempt) {
                            std::thread::sleep(delay);
                            if shared.generation.load(Relaxed) != generation {
                                return;
                            }
                        }
                        let opened = Track::open(&yt, &urls, &video_id, generation, &shared).or_else(|message| {
                            if message.unavailable {
                                return Err(message);
                            }
                            urls.lock().unwrap().remove(&video_id);
                            if shared.generation.load(Relaxed) == generation && yt.refresh_clients() {
                                Track::open(&yt, &urls, &video_id, generation, &shared)
                            } else {
                                Err(message)
                            }
                        });
                        attempt += 1;
                        if opened.is_ok() || opened.as_ref().is_err_and(|error| error.unavailable) || retry_delay(attempt).is_none() {
                            break opened;
                        }
                    };
                    if shared.generation.load(Relaxed) != generation {
                        return;
                    }
                    let reply = match opened {
                        Ok(track) => Cmd::Opened(track),
                        Err(message) => {
                            urls.lock().unwrap().remove(&video_id);
                            Cmd::Failed { generation, message }
                        }
                    };
                    let _ = replies.send(reply);
                });
            }
            Some(Cmd::Opened(mut opened)) if is_current(&shared, opened.generation) => {
                if let Some(ms) = resume.take() {
                    opened.seek(ms);
                }
                track = Some(opened);
                shared.loading.store(false, Relaxed);
                wake();
            }
            Some(Cmd::Failed { generation, message }) if is_current(&shared, generation) => {
                shared.failed.store(true, Relaxed);
                *shared.error.lock().unwrap() = Some(message);
                shared.loading.store(false, Relaxed);
                wake();
            }
            Some(Cmd::Seek { ms, epoch: flushed }) => {
                (pending, epoch) = (None, flushed);
                reset_spectrum(&mut analyzer, &spectrum, epoch);
                match &mut track {
                    Some(track) => track.seek(ms),
                    None => resume = Some(ms),
                }
            }
            Some(Cmd::Stop {
                generation,
                epoch: stopped,
            }) if is_current(&shared, generation) => {
                (track, pending, resume, epoch) = (None, None, None, stopped);
                reset_spectrum(&mut analyzer, &spectrum, epoch);
                (recoveries, recovered_from) = (0, None);
            }
            _ => {}
        }
        let paused = shared.paused.load(Relaxed);
        if paused != was_paused {
            if !paused {
                reset_spectrum(&mut analyzer, &spectrum, epoch);
            }
            was_paused = paused;
        }
        if pending.is_some() {
            continue;
        }
        let Some(playing) = track.as_mut().filter(|t| !t.finished) else {
            continue;
        };
        match playing.next_chunk(epoch) {
            Ok(Some(chunk)) => {
                analyse_chunk(&mut analyzer, &chunk, paused);
                if recovered_from.is_some_and(|from| chunk.start_ms >= from + RECOVERED_AFTER_MS) {
                    (recoveries, recovered_from) = (0, None);
                }
                pending = Some(chunk);
            }
            Ok(None) => {
                playing.finished = true;
                pending = Some(Chunk {
                    samples: Vec::new(),
                    start_ms: 0,
                    epoch,
                    rate: 0,
                    channels: 0,
                    end: true,
                });
            }
            Err(message) => {
                if is_current(&shared, playing.generation) {
                    urls.lock().unwrap().remove(&playing.video_id);
                    if recoveries < LOAD_RETRIES {
                        recoveries += 1;
                        let resume_ms = shared.position_ms.load(Relaxed);
                        recovered_from = Some(resume_ms);
                        shared.loading.store(true, Relaxed);
                        let _ = replies.send(Cmd::Load {
                            video_id: playing.video_id.clone(),
                            generation: playing.generation,
                            epoch,
                            resume_ms: Some(resume_ms),
                            retry: 1,
                        });
                    } else {
                        shared.failed.store(true, Relaxed);
                        *shared.error.lock().unwrap() = Some(ytm::StreamError::from(message));
                    }
                    wake();
                }
                track = None;
            }
        }
    }
}

fn default_device() -> Option<String> {
    use rodio::cpal::traits::{DeviceTrait, HostTrait};
    rodio::cpal::default_host().default_output_device()?.name().ok()
}

pub struct Speaker {
    stream: Option<rodio::OutputStream>,
    device: Option<String>,
    device_lost: Arc<AtomicBool>,
    device_polled: Instant,
    recovery: DeviceRecovery,
}

impl Speaker {
    pub fn new(player: &mut Player) -> Self {
        let mut speaker = Self {
            stream: None,
            device: None,
            device_lost: Arc::default(),
            device_polled: Instant::now(),
            recovery: DeviceRecovery::default(),
        };
        speaker.open(player);
        if speaker.stream.is_none() && speaker.recovery.failed(Instant::now()) {
            player.fail(NO_OUTPUT);
        }
        speaker
    }

    fn open(&mut self, player: &mut Player) {
        self.device_lost.store(false, Relaxed);
        let lost = self.device_lost.clone();
        let notice_loss = move |error| {
            lost.fetch_or(device_loss(&error), Relaxed);
        };
        let stream = rodio::OutputStreamBuilder::from_default_device()
            .and_then(|device| device.with_error_callback(notice_loss).open_stream_or_fallback())
            .or_else(|_| rodio::OutputStreamBuilder::open_default_stream());
        self.stream = stream.ok().map(|mut stream| {
            stream.log_on_drop(false);
            player.connect(stream.mixer());
            stream
        });
        self.device = default_device();
    }

    pub fn follow_default_device(&mut self, player: &mut Player) {
        let now = Instant::now();
        if now.saturating_duration_since(self.device_polled) < DEVICE_POLL {
            return;
        }
        self.device_polled = now;
        let lost = self.device_lost.swap(false, Relaxed);
        if lost {
            self.recovery.signal_loss(now);
        }
        let changed = default_device() != self.device;
        if !changed && !self.recovery.due(now) {
            return;
        }
        let paused = player.paused();
        player.disconnect();
        let _ = self.stream.take();
        self.open(player);
        player.set_paused(paused);
        if self.stream.is_some() {
            self.recovery.recovered();
        } else if self.recovery.failed(now) {
            player.fail(NO_OUTPUT);
        }
    }
}

#[derive(Clone)]
pub struct Status(Arc<Shared>, Arc<spectrum::Spectrum>);

impl Status {
    pub fn spectrum(&self) -> &spectrum::Spectrum {
        &self.1
    }

    pub fn paused(&self) -> bool {
        self.0.paused.load(Relaxed)
    }

    pub fn position_ms(&self) -> u64 {
        self.0.position_ms.load(Relaxed)
    }

    pub fn duration_ms(&self) -> u64 {
        self.0.duration_ms.load(Relaxed)
    }

    pub fn buffered(&self) -> f32 {
        self.0.buffered.load(Relaxed) as f32 / 1000.0
    }

    pub fn loading(&self) -> bool {
        self.0.loading.load(Relaxed) || (self.0.buffering.load(Relaxed) && !self.0.paused.load(Relaxed))
    }

    pub fn failed(&self) -> bool {
        self.0.failed.load(Relaxed)
    }
}

pub struct Player {
    commands: Sender<Cmd>,
    shared: Arc<Shared>,
    sink: Option<rodio::Sink>,
    chunks: Chunks,
    wake: Wake,
    volume: f32,
    yt: Arc<ytm::Client>,
    urls: Urls,
    spectrum: Arc<spectrum::Spectrum>,
}

impl Player {
    pub fn new(yt: Arc<ytm::Client>, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let wake: Wake = Arc::new(wake);
        let shared = Arc::new(Shared::default());
        shared.paused.store(true, Relaxed);
        let urls = Urls::default();
        let (commands, inbox) = mpsc::channel();
        let (pcm, chunks) = mpsc::sync_channel(QUEUED_CHUNKS);
        let spectrum = Arc::new(spectrum::Spectrum::new());
        let analyzer = spectrum::Analyzer::new(spectrum.clone(), 48_000);
        let replies = commands.clone();
        let worker = (shared.clone(), yt.clone(), urls.clone(), wake.clone(), spectrum.clone(), analyzer);
        std::thread::spawn(move || decode_loop(inbox, replies, pcm, worker));
        Self {
            commands,
            shared,
            sink: None,
            chunks: Arc::new(Mutex::new(chunks)),
            wake,
            volume: 1.0,
            yt,
            urls,
            spectrum,
        }
    }

    pub fn status(&self) -> Status {
        Status(self.shared.clone(), self.spectrum.clone())
    }

    fn connect(&mut self, mixer: &rodio::mixer::Mixer) {
        let sink = rodio::Sink::connect_new(mixer);
        sink.pause();
        self.shared.paused.store(true, Relaxed);
        sink.set_volume(self.volume * self.volume);
        sink.append(PcmSource::new(self.chunks.clone(), self.shared.clone(), self.wake.clone()));
        self.sink = Some(sink);
    }

    fn disconnect(&mut self) {
        self.sink = None;
        self.shared.paused.store(true, Relaxed);
    }

    fn fail(&self, message: &str) {
        *self.shared.error.lock().unwrap() = Some(ytm::StreamError::from(message.to_owned()));
        self.shared.failed.store(true, Relaxed);
        self.shared.loading.store(false, Relaxed);
        (self.wake)();
    }

    #[cfg(test)]
    pub fn fail_unavailable(&self, message: &str) {
        *self.shared.error.lock().unwrap() = Some(ytm::StreamError {
            message: message.to_owned(),
            unavailable: true,
        });
        self.shared.failed.store(true, Relaxed);
        self.shared.loading.store(false, Relaxed);
        (self.wake)();
    }

    pub fn load(&self, video_id: &str) {
        let generation = self.shared.generation.fetch_add(1, Relaxed) + 1;
        let epoch = self.shared.epoch.fetch_add(1, Relaxed) + 1;
        self.spectrum.reset();
        self.spectrum.clear();
        self.shared.position_ms.store(0, Relaxed);
        self.shared.duration_ms.store(0, Relaxed);
        self.shared.buffered.store(0, Relaxed);
        self.shared.ended.store(false, Relaxed);
        self.shared.loading.store(true, Relaxed);
        self.shared.failed.store(false, Relaxed);
        self.shared.buffering.store(false, Relaxed);
        self.shared.error.lock().unwrap().take();
        let _ = self.commands.send(Cmd::Load {
            video_id: video_id.to_owned(),
            generation,
            epoch,
            resume_ms: None,
            retry: 0,
        });
        self.set_paused(false);
    }

    pub fn stop(&mut self) {
        let generation = self.shared.generation.fetch_add(1, Relaxed) + 1;
        let epoch = self.shared.epoch.fetch_add(1, Relaxed) + 1;
        self.spectrum.reset();
        self.spectrum.clear();
        self.shared.position_ms.store(0, Relaxed);
        self.shared.duration_ms.store(0, Relaxed);
        self.shared.buffered.store(0, Relaxed);
        self.shared.loading.store(false, Relaxed);
        self.shared.buffering.store(false, Relaxed);
        self.shared.ended.store(false, Relaxed);
        self.shared.failed.store(false, Relaxed);
        self.shared.error.lock().unwrap().take();
        let _ = self.commands.send(Cmd::Stop { generation, epoch });
        if let Some(sink) = &self.sink {
            sink.clear();
            sink.append(PcmSource::new(self.chunks.clone(), self.shared.clone(), self.wake.clone()));
        }
        self.set_paused(true);
        (self.wake)();
    }

    pub fn preload(&self, video_id: &str) {
        let (yt, urls, video_id) = (self.yt.clone(), self.urls.clone(), video_id.to_owned());
        std::thread::spawn(move || resolve(&yt, &urls, &video_id));
    }

    pub fn seek(&self, ms: u64) {
        let epoch = self.shared.epoch.fetch_add(1, Relaxed) + 1;
        self.spectrum.reset();
        self.spectrum.clear();
        self.shared.position_ms.store(ms, Relaxed);
        self.shared.ended.store(false, Relaxed);
        let _ = self.commands.send(Cmd::Seek { ms, epoch });
    }

    pub fn set_paused(&self, paused: bool) {
        self.shared.paused.store(paused || self.sink.is_none(), Relaxed);
        if let Some(sink) = &self.sink {
            if paused { sink.pause() } else { sink.play() }
        }
    }

    pub fn paused(&self) -> bool {
        self.shared.paused.load(Relaxed)
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume;
        if let Some(sink) = &self.sink {
            sink.set_volume(volume * volume);
        }
    }

    pub fn failed(&self) -> bool {
        self.shared.failed.load(Relaxed)
    }

    pub fn loading(&self) -> bool {
        self.shared.loading.load(Relaxed)
    }

    pub fn volume(&self) -> f32 {
        self.volume
    }

    pub fn position_ms(&self) -> u64 {
        self.shared.position_ms.load(Relaxed)
    }

    #[cfg(test)]
    pub fn end_at(&self, position_ms: u64) {
        self.shared.position_ms.store(position_ms, Relaxed);
        self.shared.ended.store(true, Relaxed);
        (self.wake)();
    }

    pub fn take_ended(&self) -> bool {
        self.shared.ended.swap(false, Relaxed)
    }

    pub fn take_error(&self) -> Option<ytm::StreamError> {
        self.shared.error.lock().unwrap().take()
    }
}

pub fn selftest(query: &str) -> Result<String, String> {
    let started = Instant::now();
    let yt = ytm::Client::new(String::new());
    let song = yt.search(query)?.songs().into_iter().next().ok_or("search returned no songs")?;
    let searched = started.elapsed();
    let radio = yt.radio(&song.video_id)?;
    let shared = Arc::new(Shared::default());
    let opening = Instant::now();
    let mut track = Track::open(&yt, &Urls::default(), &song.video_id, 0, &shared).map_err(|e| e.message)?;
    let opened = opening.elapsed();
    let mut frames = 0u64;
    let mut peak = 0f32;
    let mut rate = 0;
    while frames < 3 * 44_100 {
        let chunk = track.next_chunk(0)?.ok_or("stream ended early")?;
        frames += (chunk.samples.len() / chunk.channels.max(1) as usize) as u64;
        peak = chunk.samples.iter().fold(peak, |peak, sample| peak.max(sample.abs()));
        rate = chunk.rate;
    }
    if peak <= 0.001 {
        return Err("decoded audio is silent".to_owned());
    }
    let duration = shared.duration_ms.load(Relaxed);
    let far = if duration > SELFTEST_FAR_SEEK_MS + 60_000 {
        SELFTEST_FAR_SEEK_MS
    } else {
        60_000
    };
    let seeking = Instant::now();
    for target in [60_000, 5_000, far, 5_000] {
        track.seek(target);
        let landed = track.next_chunk(0)?.ok_or("seek ran past the end")?.start_ms;
        if landed.abs_diff(target) > 1000 {
            return Err(format!("seek to {target} ms landed at {landed} ms"));
        }
    }
    Ok(format!(
        "ok: \"{}\" by {} | search {searched:.0?} | open {opened:.0?} | {rate} Hz, peak {peak:.2} | seeks to 60s, 5s, {}s, 5s in {:.0?} | radio {} tracks | duration {duration} ms",
        song.title,
        song.subtitle,
        far / 1000,
        seeking.elapsed(),
        radio.len(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone_chunk(epoch: u64, hz: f64, frames: usize) -> Chunk {
        let mut samples = Vec::with_capacity(frames * 2);
        for frame in 0..frames {
            let value = (std::f64::consts::TAU * hz * frame as f64 / 48_000.0).sin() as f32 * 0.8;
            samples.push(value);
            samples.push(value);
        }
        Chunk {
            samples,
            start_ms: 0,
            epoch,
            rate: 48_000,
            channels: 2,
            end: false,
        }
    }

    fn silent_chunk(epoch: u64) -> Chunk {
        Chunk {
            samples: vec![0.0; 8],
            start_ms: 0,
            epoch,
            rate: 48_000,
            channels: 2,
            end: false,
        }
    }

    #[test]
    fn retries_back_off_and_stop() {
        assert_eq!(retry_delay(0), None);
        assert_eq!(retry_delay(1), Some(Duration::from_secs(1)));
        assert_eq!(retry_delay(LOAD_RETRIES), Some(Duration::from_secs(4)));
        assert_eq!(retry_delay(LOAD_RETRIES + 1), None);
    }

    #[test]
    fn range_responses_are_accepted_only_when_they_match_the_request() {
        assert!(range_response_ok(200, Some("1048576"), None, 0, 1048575));
        assert!(range_response_ok(
            206,
            Some("1048576"),
            Some("bytes 1048576-2097151/3464262"),
            1048576,
            2097151
        ));
        assert!(range_response_ok(206, None, Some("bytes 1048576-2097151/*"), 1048576, 2097151));
        assert!(!range_response_ok(403, Some("1048576"), None, 1048576, 2097151));
        assert!(!range_response_ok(
            206,
            Some("1048576"),
            Some("bytes 0-1048575/3464262"),
            1048576,
            2097151
        ));
        assert!(!range_response_ok(
            206,
            Some("999"),
            Some("bytes 1048576-2097151/3464262"),
            1048576,
            2097151
        ));
        assert!(!range_response_ok(206, None, None, 1048576, 2097151));
        assert!(!range_response_ok(200, Some("3464262"), None, 1048576, 2097151));
        assert!(!range_response_ok(200, Some("not-a-number"), None, 0, 1048575));
    }

    #[test]
    fn stopping_invalidates_the_old_playback_and_clears_its_status() {
        let yt = Arc::new(ytm::Client::new(String::new()));
        let mut player = Player::new(yt, || {});
        player.load("old");
        let stale = player.shared.generation.load(Relaxed);
        let epoch = player.shared.epoch.load(Relaxed);
        *player.shared.error.lock().unwrap() = Some(ytm::StreamError::from("late failure".to_owned()));
        player.shared.ended.store(true, Relaxed);
        player.stop();
        assert!(!is_current(&player.shared, stale));
        assert_eq!(player.shared.generation.load(Relaxed), stale + 1);
        assert_eq!(player.shared.epoch.load(Relaxed), epoch + 1);
        assert_eq!(player.position_ms(), 0);
        assert_eq!(player.status().duration_ms(), 0);
        assert_eq!(player.shared.buffered.load(Relaxed), 0);
        assert!(player.paused());
        assert!(!player.loading());
        assert!(!player.failed());
        assert!(!player.shared.ended.load(Relaxed));
        assert!(!player.shared.buffering.load(Relaxed));
        assert!(player.take_error().is_none());
    }

    #[test]
    fn stopping_again_keeps_the_player_stopped() {
        let yt = Arc::new(ytm::Client::new(String::new()));
        let mut player = Player::new(yt, || {});
        player.stop();
        let generation = player.shared.generation.load(Relaxed);
        player.stop();
        assert_eq!(player.shared.generation.load(Relaxed), generation + 1);
        assert_eq!(player.position_ms(), 0);
        assert!(player.paused());
        assert!(!player.failed());
    }

    #[test]
    fn a_stale_generation_is_never_current_again() {
        let shared = Shared::default();
        shared.generation.store(7, Relaxed);
        assert!(is_current(&shared, 7));
        shared.generation.fetch_add(1, Relaxed);
        assert!(!is_current(&shared, 7));
    }

    fn backend_error(description: &str) -> rodio::cpal::StreamError {
        rodio::cpal::StreamError::BackendSpecific {
            err: rodio::cpal::BackendSpecificError {
                description: description.to_owned(),
            },
        }
    }

    #[test]
    fn only_device_failures_are_classified_as_audio_device_loss() {
        assert!(device_loss(&rodio::cpal::StreamError::DeviceNotAvailable));
        assert!(device_loss(&backend_error("ALSA lib pcm.c: No such file or directory")));
        assert!(device_loss(&backend_error("Device or resource busy")));
        assert!(device_loss(&backend_error("Connection reset by peer")));
        assert!(!device_loss(&backend_error("buffer underrun")));
        assert!(!device_loss(&backend_error("invalid argument")));
    }

    #[test]
    fn device_retries_back_off_and_announce_the_failure_once() {
        let mut recovery = DeviceRecovery::default();
        let start = Instant::now();

        assert!(recovery.failed(start));
        assert_eq!(recovery.retry_at, Some(start + device_retry_delay(1)));
        assert!(!recovery.failed(start + device_retry_delay(1)));
        assert_eq!(recovery.retry_at, Some(start + device_retry_delay(1) + device_retry_delay(2)));
        assert!(!recovery.failed(start + device_retry_delay(1) + device_retry_delay(2)));
        assert!(!recovery.failed(start + device_retry_delay(1) + device_retry_delay(2) + device_retry_delay(3)));
        assert_eq!(recovery.retry_at, None);
        assert!(!recovery.due(start + Duration::from_secs(60)));
    }

    #[test]
    fn a_new_device_loss_after_recovery_is_announced_once() {
        let mut recovery = DeviceRecovery::default();
        let start = Instant::now();
        assert!(recovery.failed(start));
        recovery.recovered();
        assert!(!recovery.announced);
        assert_eq!(recovery.retry_at, None);
        assert!(recovery.failed(start + Duration::from_secs(30)));
    }

    #[test]
    fn device_recovery_keeps_the_current_playback_state() {
        let yt = Arc::new(ytm::Client::new(String::new()));
        let player = Player::new(yt, || {});
        player.shared.paused.store(false, Relaxed);
        player.shared.position_ms.store(12_345, Relaxed);
        let generation = player.shared.generation.load(Relaxed);
        let epoch = player.shared.epoch.load(Relaxed);
        let mut recovery = DeviceRecovery::default();

        let now = Instant::now();
        assert!(recovery.failed(now));
        assert!(!recovery.failed(now + DEVICE_POLL));
        assert!(!player.paused());
        assert_eq!(player.position_ms(), 12_345);
        assert_eq!(player.shared.generation.load(Relaxed), generation);
        assert_eq!(player.shared.epoch.load(Relaxed), epoch);
    }

    #[test]
    fn a_reopened_output_keeps_playing_the_queued_audio() {
        let shared = Arc::new(Shared::default());
        let (pcm, chunks) = mpsc::sync_channel(QUEUED_CHUNKS);
        let chunks: Chunks = Arc::new(Mutex::new(chunks));
        let open = || PcmSource::new(chunks.clone(), shared.clone(), Arc::new(|| {}));
        let queue = |start_ms| {
            let chunk = Chunk {
                samples: vec![0.5; 4],
                start_ms,
                epoch: 0,
                rate: 48_000,
                channels: 2,
                end: false,
            };
            pcm.try_send(chunk).is_ok()
        };
        assert!(queue(1000) && queue(2000));
        let mut first = open();
        assert_eq!(first.by_ref().take(SILENCE_SAMPLES + 4).filter(|sample| *sample == 0.5).count(), 4);
        drop(first);
        let mut second = open();
        assert_eq!(second.by_ref().take(SILENCE_SAMPLES + 4).filter(|sample| *sample == 0.5).count(), 4);
        assert_eq!(shared.position_ms.load(Relaxed), 2000);
        assert!(queue(3000));
    }

    #[test]
    fn the_spectrum_is_exposed_through_status_and_starts_disabled() {
        let yt = Arc::new(ytm::Client::new(String::new()));
        let player = Player::new(yt, || {});
        let status = player.status();
        assert!(!status.spectrum().enabled());
        status.spectrum().set_enabled(true);
        assert!(player.status().spectrum().enabled());
    }

    #[test]
    fn decoded_chunks_feed_the_analyser_only_while_enabled() {
        let shared = Arc::new(spectrum::Spectrum::new());
        let mut analyzer = spectrum::Analyzer::new(shared.clone(), 48_000);
        let frames = spectrum::WINDOW + 8 * spectrum::HOP;
        let tone = tone_chunk(1, 440.0, frames);

        analyse_chunk(&mut analyzer, &tone, false);
        assert!(shared.snapshot().expect("stable frame").bands.iter().all(|value| *value == 0));

        shared.set_enabled(true);
        analyse_chunk(&mut analyzer, &tone, false);
        assert!(shared.snapshot().expect("stable frame").bands.iter().any(|value| *value > 0));

        let held = shared.snapshot().expect("stable frame");
        shared.set_enabled(false);
        analyse_chunk(&mut analyzer, &tone_chunk(1, 880.0, frames), false);
        assert_eq!(shared.snapshot().expect("stable frame").bands, held.bands);
    }

    #[test]
    fn a_new_epoch_or_stop_discards_the_previous_spectrum() {
        let shared = Arc::new(spectrum::Spectrum::new());
        shared.set_enabled(true);
        let mut analyzer = spectrum::Analyzer::new(shared.clone(), 48_000);
        let frames = spectrum::WINDOW + 8 * spectrum::HOP;

        analyse_chunk(&mut analyzer, &tone_chunk(1, 440.0, frames), false);
        assert!(shared.snapshot().expect("stable frame").bands.iter().any(|value| *value > 0));

        reset_spectrum(&mut analyzer, &shared, 2);
        assert!(shared.snapshot().expect("stable frame").bands.iter().all(|value| *value == 0));
        analyse_chunk(&mut analyzer, &silent_chunk(2), false);
        assert!(shared.snapshot().expect("stable frame").bands.iter().all(|value| *value == 0));

        analyse_chunk(&mut analyzer, &tone_chunk(2, 440.0, frames), false);
        assert!(shared.snapshot().expect("stable frame").bands.iter().any(|value| *value > 0));
        reset_spectrum(&mut analyzer, &shared, 2);
        assert!(shared.snapshot().expect("stable frame").bands.iter().all(|value| *value == 0));
    }

    #[test]
    fn pausing_holds_the_last_spectrum_frame() {
        let shared = Arc::new(spectrum::Spectrum::new());
        shared.set_enabled(true);
        let mut analyzer = spectrum::Analyzer::new(shared.clone(), 48_000);
        let frames = spectrum::WINDOW + 8 * spectrum::HOP;

        analyse_chunk(&mut analyzer, &tone_chunk(1, 440.0, frames), false);
        let held = shared.snapshot().expect("stable frame");
        analyse_chunk(&mut analyzer, &silent_chunk(1), true);
        assert_eq!(shared.snapshot().expect("stable frame").bands, held.bands);

        reset_spectrum(&mut analyzer, &shared, 1);
        assert!(shared.snapshot().expect("stable frame").bands.iter().all(|value| *value == 0));
    }

    #[test]
    fn load_seek_and_stop_invalidate_the_spectrum() {
        let yt = Arc::new(ytm::Client::new(String::new()));
        let mut player = Player::new(yt, || {});
        let stale = [9u8; spectrum::BANDS];

        let before = player.spectrum.reset_epoch();
        player.spectrum.publish(&stale);
        player.load("song");
        assert!(player.spectrum.reset_epoch() > before);
        assert!(player.spectrum.snapshot().expect("cleared").bands.iter().all(|value| *value == 0));

        let before = player.spectrum.reset_epoch();
        player.spectrum.publish(&stale);
        player.seek(1000);
        assert!(player.spectrum.reset_epoch() > before);
        assert!(player.spectrum.snapshot().expect("cleared").bands.iter().all(|value| *value == 0));

        let before = player.spectrum.reset_epoch();
        player.spectrum.publish(&stale);
        player.stop();
        assert!(player.spectrum.reset_epoch() > before);
        assert!(player.spectrum.snapshot().expect("cleared").bands.iter().all(|value| *value == 0));
    }

    #[test]
    fn draining_the_audio_source_does_not_change_the_spectrum() {
        let shared = Arc::new(spectrum::Spectrum::new());
        shared.set_enabled(true);
        let mut analyzer = spectrum::Analyzer::new(shared.clone(), 48_000);
        analyse_chunk(&mut analyzer, &tone_chunk(1, 440.0, spectrum::WINDOW + 8 * spectrum::HOP), false);
        let held = shared.snapshot().expect("stable frame");

        let state = Arc::new(Shared::default());
        let (pcm, chunks) = mpsc::sync_channel(QUEUED_CHUNKS);
        let chunks: Chunks = Arc::new(Mutex::new(chunks));
        pcm.try_send(silent_chunk(1)).expect("queued chunk");
        let mut source = PcmSource::new(chunks, state, Arc::new(|| {}));
        assert_eq!(source.by_ref().take(SILENCE_SAMPLES).count(), SILENCE_SAMPLES);
        assert_eq!(shared.snapshot().expect("stable frame").bands, held.bands);
    }
}
