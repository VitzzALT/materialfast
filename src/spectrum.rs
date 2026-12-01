use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use symphonia::core::dsp::complex::Complex;
use symphonia::core::dsp::fft::Fft;

pub const BANDS: usize = 32;
pub const WINDOW: usize = 2048;
pub const HOP: usize = 1024;
pub const MIN_HZ: f32 = 40.0;
pub const MAX_HZ: f32 = 12_000.0;

const DC_LEAK: f32 = 0.995;
const DB_FLOOR: f32 = -65.0;
const DB_CEIL: f32 = -10.0;
const ATTACK: f32 = 0.5;
const RELEASE: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub bands: [u8; BANDS],
    pub sequence: u64,
}

pub struct Spectrum {
    bands: [AtomicU8; BANDS],
    sequence: AtomicU64,
    reset: AtomicU64,
    enabled: AtomicBool,
}

impl Default for Spectrum {
    fn default() -> Self {
        Self::new()
    }
}

impl Spectrum {
    pub fn new() -> Self {
        Self {
            bands: [const { AtomicU8::new(0) }; BANDS],
            sequence: AtomicU64::new(0),
            reset: AtomicU64::new(0),
            enabled: AtomicBool::new(false),
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Release);
    }

    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Acquire)
    }

    pub fn reset(&self) {
        self.reset.fetch_add(1, Ordering::AcqRel);
    }

    pub fn reset_epoch(&self) -> u64 {
        self.reset.load(Ordering::Acquire)
    }

    pub fn snapshot(&self) -> Option<Snapshot> {
        let before = self.sequence.load(Ordering::Acquire);
        if before & 1 == 1 {
            return None;
        }
        let mut bands = [0u8; BANDS];
        for (slot, band) in bands.iter_mut().zip(&self.bands) {
            *slot = band.load(Ordering::Relaxed);
        }
        let after = self.sequence.load(Ordering::Acquire);
        (after == before && after & 1 == 0).then_some(Snapshot { bands, sequence: after })
    }

    pub fn publish(&self, values: &[u8; BANDS]) {
        self.sequence.fetch_add(1, Ordering::AcqRel);
        for (band, value) in self.bands.iter().zip(values) {
            band.store(*value, Ordering::Relaxed);
        }
        self.sequence.fetch_add(1, Ordering::Release);
    }

    pub fn clear(&self) {
        self.publish(&[0; BANDS]);
    }
}

fn band_ranges(rate: u32) -> [Band; BANDS] {
    let nyquist = rate as f32 * 0.5;
    let ceiling = MAX_HZ.min((nyquist - 100.0).max(MIN_HZ * 2.0));
    let scale = WINDOW as f32 / rate as f32;
    let last_bin = WINDOW / 2;
    let mut edges = [0usize; BANDS + 1];
    let mut previous = 1usize;

    for (index, edge) in edges.iter_mut().enumerate() {
        let hz = MIN_HZ * (ceiling / MIN_HZ).powf(index as f32 / BANDS as f32);
        let wanted = (hz * scale).round() as usize;
        *edge = if index == BANDS {
            last_bin
        } else {
            wanted.clamp(previous, last_bin - (BANDS - index))
        };
        previous = *edge + 1;
    }

    std::array::from_fn(|index| Band {
        start: edges[index],
        end: edges[index + 1],
    })
}

pub struct Analyzer {
    shared: Arc<Spectrum>,
    fft: Fft,
    hann: [f32; WINDOW],
    bins: [Complex; WINDOW],
    ring: [f32; WINDOW],
    head: usize,
    filled: usize,
    smoothed: [f32; BANDS],
    ranges: [Band; BANDS],
    rate: u32,
    epoch: u64,
    reset: u64,
    previous_input: f32,
    previous_output: f32,
}

impl Analyzer {
    pub fn new(shared: Arc<Spectrum>, rate: u32) -> Self {
        let reset = shared.reset_epoch();
        let hann = std::array::from_fn(|index| {
            let phase = std::f64::consts::TAU * index as f64 / (WINDOW - 1) as f64;
            (0.5 - 0.5 * phase.cos()) as f32
        });
        let fft = Fft::new(WINDOW);
        let mut bins: [Complex; WINDOW] = std::array::from_fn(|_| Complex::default());
        fft.fft_inplace(&mut bins);
        Self {
            shared,
            fft,
            hann,
            bins,
            ring: [0.0; WINDOW],
            head: 0,
            filled: 0,
            smoothed: [0.0; BANDS],
            ranges: band_ranges(rate),
            rate,
            epoch: 0,
            reset,
            previous_input: 0.0,
            previous_output: 0.0,
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    #[allow(dead_code)]
    pub fn ranges(&self) -> [Band; BANDS] {
        self.ranges
    }

    #[allow(dead_code)]
    pub fn hann(&self, index: usize) -> f32 {
        self.hann[index]
    }

    pub fn set_rate(&mut self, rate: u32) {
        if rate == self.rate {
            return;
        }
        self.rate = rate;
        self.ranges = band_ranges(rate);
        self.restart(self.epoch, self.reset);
    }

    pub fn feed(&mut self, samples: &[f32], rate: u32, channels: u16, epoch: u64) {
        let reset = self.shared.reset_epoch();
        if epoch != self.epoch || reset != self.reset {
            self.restart(epoch, reset);
        }
        if !self.shared.enabled() {
            return;
        }
        if rate != self.rate {
            self.set_rate(rate);
        }

        let channels = channels.max(1) as usize;
        for frame in samples.chunks_exact(channels) {
            let mut sample = 0.0;
            for value in frame {
                sample += *value;
            }
            sample /= channels as f32;
            let highpassed = sample - self.previous_input + DC_LEAK * self.previous_output;
            self.previous_input = sample;
            self.previous_output = highpassed;
            self.push(highpassed);
        }
    }

    fn restart(&mut self, epoch: u64, reset: u64) {
        self.epoch = epoch;
        self.reset = reset;
        self.ring.fill(0.0);
        self.smoothed.fill(0.0);
        self.head = 0;
        self.filled = 0;
        self.previous_input = 0.0;
        self.previous_output = 0.0;
        self.shared.clear();
    }

    fn push(&mut self, sample: f32) {
        self.ring[self.head] = sample;
        self.head = (self.head + 1) % WINDOW;
        if self.filled < WINDOW {
            self.filled += 1;
        }
        if self.filled == WINDOW {
            self.analyze();
            self.filled -= HOP;
        }
    }

    fn analyze(&mut self) {
        for (index, bin) in self.bins.iter_mut().enumerate() {
            let source = self.ring[(self.head + index) % WINDOW];
            *bin = Complex::new(source * self.hann[index], 0.0);
        }
        self.fft.fft_inplace(&mut self.bins);

        let mut out = [0u8; BANDS];
        for (band, range) in self.ranges.iter().enumerate() {
            let mut power = 0.0;
            for value in &self.bins[range.start..range.end] {
                power += value.re * value.re + value.im * value.im;
            }
            let rms = (power / (range.end - range.start) as f32).sqrt();
            let magnitude = rms * (2.0 / WINDOW as f32);
            let db = 20.0 * (magnitude + 1e-6).log10();
            let target = ((db - DB_FLOOR) / (DB_CEIL - DB_FLOOR)).clamp(0.0, 1.0) * 255.0;
            let last = self.smoothed[band];
            let speed = if target > last { ATTACK } else { RELEASE };
            let next = last + (target - last) * speed;
            self.smoothed[band] = if next < 1.0 { 0.0 } else { next };
            out[band] = self.smoothed[band].round() as u8;
        }
        self.shared.publish(&out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, frames: usize, hz: f64, amplitude: f32, channels: u16) -> Vec<f32> {
        let channels = channels.max(1) as usize;
        let mut samples = Vec::with_capacity(frames * channels);
        for frame in 0..frames {
            let value = (std::f64::consts::TAU * hz * frame as f64 / rate as f64).sin() as f32 * amplitude;
            for _ in 0..channels {
                samples.push(value);
            }
        }
        samples
    }

    #[test]
    fn snapshots_publish_and_clear_atomically() {
        let shared = Spectrum::default();
        assert!(!shared.enabled());
        shared.set_enabled(true);
        assert!(shared.enabled());
        assert_eq!(shared.reset_epoch(), 0);

        let initial = shared.snapshot().expect("stable frame");
        assert!(initial.bands.iter().all(|value| *value == 0));
        assert_eq!(initial.sequence, 0);

        let values = std::array::from_fn(|index| index as u8);
        shared.publish(&values);
        let published = shared.snapshot().expect("stable frame");
        assert_eq!(published.bands, values);
        assert_eq!(published.sequence, 2);

        shared.clear();
        assert!(shared.snapshot().expect("stable frame").bands.iter().all(|value| *value == 0));
    }

    #[test]
    fn snapshots_never_mix_two_published_frames() {
        let shared = Arc::new(Spectrum::new());
        let writer = shared.clone();
        let reader = shared.clone();
        let finished = Arc::new(AtomicBool::new(false));
        let writer_finished = finished.clone();

        std::thread::scope(|scope| {
            scope.spawn(move || {
                for tick in 0..4000u16 {
                    let level = (tick % 251) as u8;
                    writer.publish(&[level; BANDS]);
                    writer.publish(&[255 - level; BANDS]);
                }
                writer_finished.store(true, Ordering::Release);
            });

            let mut seen = 0usize;
            for _ in 0..200_000 {
                if let Some(snapshot) = reader.snapshot() {
                    let first = snapshot.bands[0];
                    assert!(snapshot.bands.iter().all(|value| *value == first));
                    seen += 1;
                }
                if finished.load(Ordering::Acquire) && seen > 0 {
                    break;
                }
            }
            assert!(seen > 0);
        });
    }

    #[test]
    fn a_440_hz_sine_lands_in_its_logarithmic_band() {
        let shared = Arc::new(Spectrum::new());
        shared.set_enabled(true);
        let mut analyzer = Analyzer::new(shared.clone(), 48_000);
        let samples = tone(48_000, WINDOW + 10 * HOP, 440.0, 0.8, 2);

        analyzer.feed(&samples, 48_000, 2, 1);
        let snapshot = shared.snapshot().expect("stable frame");
        let peak = snapshot.bands.iter().enumerate().max_by_key(|(_, value)| **value).expect("bands");
        let bin = (440.0 * WINDOW as f32 / 48_000.0).round() as usize;
        let expected = analyzer
            .ranges()
            .iter()
            .position(|range| range.start <= bin && bin < range.end)
            .expect("mapped band");

        assert_eq!(peak.0, expected);
        assert!(*peak.1 > 0);
    }

    #[test]
    fn silence_returns_every_band_to_zero() {
        let shared = Arc::new(Spectrum::new());
        shared.set_enabled(true);
        let mut analyzer = Analyzer::new(shared.clone(), 48_000);

        analyzer.feed(&tone(48_000, WINDOW + 8 * HOP, 440.0, 0.8, 2), 48_000, 2, 1);
        assert!(shared.snapshot().expect("stable frame").bands.iter().any(|value| *value > 0));

        let silence = vec![0.0; (WINDOW + 48 * HOP) * 2];
        analyzer.feed(&silence, 48_000, 2, 1);
        let silence_snapshot = shared.snapshot().expect("stable frame");
        assert!(
            silence_snapshot.bands.iter().all(|value| *value == 0),
            "{:?}",
            silence_snapshot.bands
        );
    }

    #[test]
    fn dc_offsets_do_not_appear_as_bass() {
        let shared = Arc::new(Spectrum::new());
        shared.set_enabled(true);
        let mut analyzer = Analyzer::new(shared.clone(), 48_000);
        let offset = vec![0.5; WINDOW + 32 * HOP];

        analyzer.feed(&offset, 48_000, 1, 1);
        let dc_snapshot = shared.snapshot().expect("stable frame");
        assert!(dc_snapshot.bands.iter().all(|value| *value == 0), "{:?}", dc_snapshot.bands);
    }

    #[test]
    fn bands_are_contiguous_logarithmic_and_bounded() {
        let mut analyzer = Analyzer::new(Arc::new(Spectrum::new()), 48_000);
        for rate in [44_100, 48_000] {
            analyzer.set_rate(rate);
            assert_eq!(analyzer.rate(), rate);
            let ranges = analyzer.ranges();
            assert_eq!(ranges.len(), BANDS);
            assert!(ranges[0].start >= 1);
            assert_eq!(ranges[BANDS - 1].end, WINDOW / 2);
            for pair in ranges.windows(2) {
                assert!(pair[0].start < pair[0].end);
                assert_eq!(pair[0].end, pair[1].start);
            }
            assert!(ranges[BANDS - 1].end - ranges[BANDS - 1].start > ranges[0].end - ranges[0].start);
        }
    }

    #[test]
    fn hann_window_is_symmetric_and_tapers_to_zero() {
        let analyzer = Analyzer::new(Arc::new(Spectrum::new()), 48_000);
        assert!(analyzer.hann(0) < 1e-6);
        assert!(analyzer.hann(WINDOW - 1) < 1e-6);
        assert!((analyzer.hann(WINDOW / 2) - 1.0).abs() < 1e-6);
        for index in 1..64 {
            assert!((analyzer.hann(index) - analyzer.hann(WINDOW - 1 - index)).abs() < 1e-6);
        }
    }

    #[test]
    fn epoch_changes_and_explicit_resets_discard_old_audio() {
        let shared = Arc::new(Spectrum::new());
        shared.set_enabled(true);
        let mut analyzer = Analyzer::new(shared.clone(), 48_000);
        let samples = tone(48_000, WINDOW + 8 * HOP, 440.0, 0.8, 2);

        analyzer.feed(&samples, 48_000, 2, 7);
        assert!(shared.snapshot().expect("stable frame").bands.iter().any(|value| *value > 0));

        analyzer.feed(&[], 48_000, 2, 8);
        assert!(shared.snapshot().expect("stable frame").bands.iter().all(|value| *value == 0));

        analyzer.feed(&samples, 48_000, 2, 8);
        assert!(shared.snapshot().expect("stable frame").bands.iter().any(|value| *value > 0));

        shared.reset();
        analyzer.feed(&[], 48_000, 2, 8);
        assert!(shared.snapshot().expect("stable frame").bands.iter().all(|value| *value == 0));
        assert_eq!(shared.reset_epoch(), 1);
    }
}
