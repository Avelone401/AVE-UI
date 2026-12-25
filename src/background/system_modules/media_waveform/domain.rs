use std::{sync::Arc, time::Duration};

use rustfft::{Fft, FftPlanner, num_complex::Complex};
use seelen_core::system_state::{AudioSpectrum, AudioWaveform};

use crate::error::Result;

pub const FFT_BINS: usize = 128;
pub const SILENCE_DBFS: f32 = -120.0;

/// OS contract of the waveform module: a loopback capture of what the default output plays.
pub trait WaveformSystem: Sized + Send + Sync {
    type Capture: LoopbackCapture;

    /// Builds the native struct. Never fails: no OS calls here.
    fn create() -> Self;

    /// Opens a loopback capture on the current default output and runs `f` with it, on the
    /// calling thread. The capture is closed when `f` returns.
    fn with_loopback<F>(&self, f: F) -> Result<()>
    where
        F: FnOnce(&mut Self::Capture) -> Result<()>;
}

/// An open loopback capture.
pub trait LoopbackCapture {
    fn sample_rate(&self) -> u32;

    /// Reads every pending frame, mixed down to mono, into `push`.
    /// Returns the number of frames read (0 when nothing was pending).
    fn read<F: FnMut(f32)>(&mut self, push: F) -> Result<usize>;
}

#[derive(Debug, Clone)]
pub enum WaveformEvent {
    Waveform(AudioWaveform),
    Spectrum(AudioSpectrum),
}

/// What somebody wants to know about the sound right now.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Listeners {
    pub waveform: bool,
    pub spectrum: bool,
}

impl Listeners {
    pub fn any(self) -> bool {
        self.waveform || self.spectrum
    }
}

/// Keeps a single capture, without losing the request that arrives while the last one is ending.
#[derive(Debug, Default)]
pub struct CaptureGate {
    running: bool,
    requested: bool,
}

impl CaptureGate {
    /// Returns whether the caller has to start the capture thread.
    pub fn request(&mut self) -> bool {
        self.requested = true;
        !std::mem::replace(&mut self.running, true)
    }

    /// Asked by the capture thread before every capture, it has to end when this returns false.
    pub fn goes_on(&mut self) -> bool {
        self.running = std::mem::take(&mut self.requested);
        self.running
    }
}

/// The last heard samples.
pub struct History {
    samples: Vec<f32>,
    next: usize,
}

impl History {
    pub fn new(len: usize) -> Self {
        Self {
            samples: vec![0.0; len],
            next: 0,
        }
    }

    pub fn push(&mut self, sample: f32) {
        self.samples[self.next] = sample;
        self.next = (self.next + 1) % self.samples.len();
    }

    /// The last `len` samples, oldest first.
    pub fn last(&self, len: usize) -> Vec<f32> {
        let (newer, older) = self.samples.split_at(self.next);
        let forgotten = self.samples.len() - len;
        older.iter().chain(newer).skip(forgotten).copied().collect()
    }
}

/// The bars go from the lowest to the highest tone that common speakers and headphones play.
const LOWEST_HZ: f32 = 40.0;
const HIGHEST_HZ: f32 = 16_000.0;
/// Difference between a full bar and an empty one.
const RANGE_DB: f32 = 45.0;
/// High tones carry less energy in almost everything that people listen to.
const BOOST_DB_PER_OCTAVE: f32 = 3.0;
/// Quieter sounds than this don't fill the bars.
const QUIETEST_FULL_DB: f32 = -60.0;
/// Quieter sounds than this aren't drawn.
const INAUDIBLE_DB: f32 = -70.0;
/// How fast the bars get used to a lower volume.
const FORGET_DB_PER_SECOND: f32 = 3.0;
/// How long a full bar needs to get empty.
const FALL_TIME: Duration = Duration::from_millis(500);

/// Turns the sound into the bars of a small visualizer.
pub struct SpectrumAnalyzer {
    fft: Arc<dyn Fft<f32>>,
    /// how much every sample counts, so the borders of the window don't sound like clicks
    weights: Vec<f32>,
    /// the results of the FFT that belong to every band, and what is added to them (dB)
    bands: Vec<(std::ops::Range<usize>, f32)>,
    /// The loudest moment of the last seconds (dB). The bars are relative to it, so they look the
    /// same with any volume.
    loudest: f32,
    levels: Vec<f32>,
}

impl SpectrumAnalyzer {
    pub const BANDS: usize = 24;

    pub fn new(sample_rate: u32) -> Self {
        // 85 ms: enough to tell the low tones apart, and short enough to follow the beat
        let window = ((sample_rate as f32 * 0.085) as usize).next_power_of_two();
        let hz_per_result = sample_rate as f32 / window as f32;

        let edge = |band: usize| {
            let position = band as f32 / Self::BANDS as f32;
            LOWEST_HZ * (HIGHEST_HZ / LOWEST_HZ).powf(position)
        };
        // the results above the half are a mirror of the ones below
        let result_of = |hz: f32| ((hz / hz_per_result).ceil() as usize).min(window / 2);
        let bands = (0..Self::BANDS).map(|band| {
            let boost = (edge(band) / LOWEST_HZ).log2() * BOOST_DB_PER_OCTAVE;
            (result_of(edge(band))..result_of(edge(band + 1)), boost)
        });

        let turn = std::f32::consts::TAU / window as f32;
        Self {
            fft: FftPlanner::new().plan_fft_forward(window),
            weights: (0..window)
                .map(|i| 0.5 - 0.5 * (turn * i as f32).cos())
                .collect(),
            bands: bands.collect(),
            loudest: QUIETEST_FULL_DB,
            levels: vec![0.0; Self::BANDS],
        }
    }

    /// Number of samples that `next` needs.
    pub fn window(&self) -> usize {
        self.fft.len()
    }

    /// The bars for the last heard samples. `elapsed` is the time since the previous ones.
    pub fn next(&mut self, samples: &[f32], elapsed: Duration) -> AudioSpectrum {
        let mut results: Vec<Complex<f32>> = samples
            .iter()
            .zip(&self.weights)
            .map(|(sample, weight)| Complex::new(sample * weight, 0.0))
            .collect();
        self.fft.process(&mut results);

        // a tone at full volume is 0 dB
        let full = (samples.len() as f32 / 4.0).powi(2);
        let heard: Vec<f32> = self
            .bands
            .iter()
            .map(|(band, boost)| {
                let energy = results[band.clone()].iter().map(|r| r.norm_sqr());
                10.0 * (energy.fold(1e-12, f32::max) / full).log10() + boost
            })
            .collect();

        let elapsed = elapsed.as_secs_f32();
        let loudest = heard.iter().copied().fold(f32::MIN, f32::max);
        self.loudest = (self.loudest - FORGET_DB_PER_SECOND * elapsed)
            .max(loudest)
            .max(QUIETEST_FULL_DB);

        let fall = elapsed / FALL_TIME.as_secs_f32();
        for (level, heard) in self.levels.iter_mut().zip(heard) {
            let now = if loudest < INAUDIBLE_DB {
                0.0
            } else {
                1.0 + (heard - self.loudest) / RANGE_DB
            };
            *level = now.max(*level - fall).clamp(0.0, 1.0);
        }

        AudioSpectrum {
            bands: self
                .levels
                .iter()
                .map(|level| (level * 100.0).round() as u8)
                .collect(),
        }
    }
}

/// Applies a Hann window, runs forward FFT, and returns FFT_BINS magnitudes in dBFS.
///
/// Pipeline:
///   1. Hann window: w[i] = 0.5 × (1 − cos(2π·i / (N−1)))
///   2. rustfft forward FFT on windowed complex buffer
///   3. Use only bins 0..N/2 (positive-frequency half; Hermitian symmetry)
///   4. Group into FFT_BINS buckets with logarithmic frequency spacing (20 Hz → Nyquist)
///   5. Normalize by N, convert to dBFS: 20·log10(mag), clamped at SILENCE_DBFS
pub fn compute_frequency_bins(
    samples: &[f32],
    fft: &Arc<dyn Fft<f32>>,
    sample_rate: u32,
) -> Vec<f32> {
    let n = samples.len();

    let mut buf: Vec<Complex<f32>> = samples
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let w = 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (n - 1) as f32).cos());
            Complex::new(s * w, 0.0)
        })
        .collect();

    fft.process(&mut buf);

    let half = n / 2;
    let nyquist = sample_rate as f32 / 2.0;
    let hz_per_fft_bin = nyquist / half as f32;

    // Logarithmic frequency axis: 20 Hz → Nyquist, matching human hearing perception.
    let min_hz: f32 = 20.0;
    let max_hz: f32 = nyquist.min(20_000.0);
    let log_ratio = (max_hz / min_hz).ln();

    (0..FFT_BINS)
        .map(|b| {
            let t0 = b as f32 / FFT_BINS as f32;
            let t1 = (b + 1) as f32 / FFT_BINS as f32;
            let f_start = min_hz * (t0 * log_ratio).exp();
            let f_end = min_hz * (t1 * log_ratio).exp();

            let bin_start = ((f_start / hz_per_fft_bin) as usize).min(half - 1);
            let bin_end = ((f_end / hz_per_fft_bin) as usize).clamp(bin_start + 1, half);
            let count = (bin_end - bin_start) as f32;

            let avg_mag = buf[bin_start..bin_end]
                .iter()
                .map(|c| c.norm() / n as f32)
                .sum::<f32>()
                / count;

            if avg_mag > 1e-10 {
                (20.0 * avg_mag.log10()).max(SILENCE_DBFS)
            } else {
                SILENCE_DBFS
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(40);

    #[test]
    fn a_second_request_does_not_start_a_second_capture() {
        let mut gate = CaptureGate::default();
        assert!(gate.request());
        assert!(!gate.request());
        assert!(gate.goes_on());
        assert!(!gate.goes_on());
        // it ended, so the next one starts again
        assert!(gate.request());
    }

    #[test]
    fn a_request_while_the_capture_is_ending_is_not_lost() {
        let mut gate = CaptureGate::default();
        assert!(gate.request());
        assert!(gate.goes_on());
        assert!(!gate.request());
        assert!(gate.goes_on());
        assert!(!gate.goes_on());
    }

    #[test]
    fn history_keeps_the_last_samples_in_order() {
        let mut history = History::new(4);
        history.push(1.0);
        history.push(2.0);
        assert_eq!(history.last(3), [0.0, 1.0, 2.0]);

        for sample in 3..=9 {
            history.push(sample as f32);
        }
        assert_eq!(history.last(4), [6.0, 7.0, 8.0, 9.0]);
        assert_eq!(history.last(1), [9.0]);
    }

    /// Plays the tones `(hz, volume)` for a while.
    fn play(analyzer: &mut SpectrumAnalyzer, rate: u32, tones: &[(f32, f32)]) -> Vec<u8> {
        let samples: Vec<f32> = (0..analyzer.window())
            .map(|i| {
                let time = i as f32 / rate as f32;
                tones
                    .iter()
                    .map(|(hz, volume)| (std::f32::consts::TAU * hz * time).sin() * volume)
                    .sum()
            })
            .collect();
        (0..100).for_each(|_| {
            analyzer.next(&samples, FRAME);
        });
        analyzer.next(&samples, FRAME).bands
    }

    fn highest(bands: &[u8]) -> usize {
        (0..bands.len()).max_by_key(|i| bands[*i]).unwrap()
    }

    #[test]
    fn every_tone_has_its_place_from_low_to_high() {
        for rate in [44_100, 48_000, 96_000, 192_000] {
            let places = [60.0, 200.0, 1_000.0, 4_000.0, 12_000.0].map(|hz| {
                let bands = play(&mut SpectrumAnalyzer::new(rate), rate, &[(hz, 0.5)]);
                assert_eq!(bands.len(), SpectrumAnalyzer::BANDS);
                let place = highest(&bands);
                assert!(bands[place] >= 90, "{rate} {hz}: {bands:?}");
                let far = (0..bands.len()).filter(|i| i.abs_diff(place) > 4);
                assert!(
                    far.map(|i| bands[i]).max() < Some(25),
                    "{rate} {hz}: {bands:?}"
                );
                place
            });
            assert!(places.is_sorted_by(|a, b| a + 2 < *b), "{rate}: {places:?}");
            assert!(places[0] < 3 && places[4] > 20, "{rate}: {places:?}");
        }
    }

    #[test]
    fn the_bars_look_the_same_with_any_volume() {
        let tones = [(80.0, 0.5), (900.0, 0.1), (7_000.0, 0.02)];
        let loud = play(&mut SpectrumAnalyzer::new(48_000), 48_000, &tones);
        let quiet = tones.map(|(hz, volume)| (hz, volume * 0.05));
        let quiet = play(&mut SpectrumAnalyzer::new(48_000), 48_000, &quiet);
        for (a, b) in loud.iter().zip(&quiet) {
            assert!(a.abs_diff(*b) <= 2, "{loud:?} {quiet:?}");
        }
    }

    #[test]
    fn a_noise_that_nobody_hears_is_not_drawn() {
        let mut analyzer = SpectrumAnalyzer::new(48_000);
        assert_eq!(
            analyzer.next(&vec![0.0; analyzer.window()], FRAME).bands,
            [0; 24]
        );
        let bands = play(&mut analyzer, 48_000, &[(1_000.0, 0.000_05)]);
        assert_eq!(bands, [0; 24]);
    }

    #[test]
    fn the_bars_rise_at_once_and_fall_little_by_little() {
        let mut analyzer = SpectrumAnalyzer::new(48_000);
        let silence = vec![0.0; analyzer.window()];
        analyzer.next(&silence, FRAME);
        let bands = play(&mut analyzer, 48_000, &[(1_000.0, 0.5)]);
        let place = highest(&bands);

        let mut last = bands[place];
        let mut frames = 0;
        while last > 0 {
            let level = analyzer.next(&silence, FRAME).bands[place];
            assert!(level < last && last - level < 15, "{last} -> {level}");
            last = level;
            frames += 1;
        }
        // about half a second
        assert!((8..=25).contains(&frames), "{frames}");
    }
}
