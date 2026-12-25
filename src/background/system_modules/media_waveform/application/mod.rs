#[cfg(windows)]
mod windows;

use std::{
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use rustfft::FftPlanner;
use seelen_core::{
    state::PerformanceMode,
    system_state::{AudioSpectrum, AudioWaveform},
};

use crate::{
    error::{Result, ResultLogExt},
    event_manager,
    state::PERFORMANCE_MODE,
    system_modules::media_devices::{MediaDevicesEvent, MediaDevicesManager},
    utils::{lock_free::TracedMutex, spawn_named_thread},
};

use super::domain::{
    CaptureGate, FFT_BINS, History, Listeners, LoopbackCapture, SILENCE_DBFS, SpectrumAnalyzer,
    WaveformEvent, WaveformSystem, compute_frequency_bins,
};

#[cfg(windows)]
type Platform = windows::WindowsWaveform;

/// How often the sound is read. The eye doesn't need more for some small bars.
const FRAME: Duration = Duration::from_millis(40);
/// Audio history of the waveform: larger = better frequency resolution, more low-freq bin uniqueness.
const WAVEFORM_WINDOW: Duration = Duration::from_millis(400);
/// How often a paused capture checks if it can go on.
const PAUSE: Duration = Duration::from_secs(1);

/// Listens to what the computer plays, only while somebody wants it: an open capture has its cost
/// and doesn't let the computer sleep.
pub struct WaveformManager {
    platform: Platform,
    gate: TracedMutex<CaptureGate>,
    /// the default output changed, and the capture is bound to the old one
    reopen: AtomicBool,
    waveform: TracedMutex<AudioWaveform>,
    spectrum: TracedMutex<AudioSpectrum>,
}

event_manager!(WaveformManager, WaveformEvent);

impl WaveformManager {
    pub fn instance() -> &'static Self {
        static MANAGER: LazyLock<WaveformManager> = LazyLock::new(WaveformManager::create);
        &MANAGER
    }

    fn create() -> Self {
        Self {
            platform: Platform::create(),
            gate: TracedMutex::new(CaptureGate::default()),
            reopen: AtomicBool::new(false),
            waveform: TracedMutex::new(silent_waveform()),
            spectrum: TracedMutex::new(silent_spectrum()),
        }
    }

    pub fn waveform(&self) -> AudioWaveform {
        self.waveform.lock().clone()
    }

    pub fn spectrum(&self) -> AudioSpectrum {
        self.spectrum.lock().clone()
    }

    /// Follows the default output. `listeners` tells what is wanted at every moment.
    pub fn init(&'static self, listeners: fn() -> Listeners) {
        MediaDevicesManager::subscribe(move |event| {
            if let MediaDevicesEvent::DefaultOutputChanged = event {
                self.reopen.store(true, Ordering::Release);
                self.start(listeners);
            }
        });
    }

    /// Captures until there are no listeners, does nothing if it is already doing it.
    pub fn start(&'static self, listeners: fn() -> Listeners) {
        if !self.gate.lock().request() {
            return;
        }
        spawn_named_thread("Sound Capture", move || {
            while self.gate.lock().goes_on() {
                self.capture_while_wanted(listeners);
            }
        });
    }

    fn capture_while_wanted(&self, listeners: fn() -> Listeners) {
        while listeners().any() {
            if is_paused() {
                std::thread::sleep(PAUSE);
                continue;
            }

            self.reopen.store(false, Ordering::Release);
            let wanted = || {
                let listeners = listeners();
                let is_over =
                    !listeners.any() || self.reopen.load(Ordering::Acquire) || is_paused();
                (!is_over).then_some(listeners)
            };
            let result = self.platform.with_loopback(|capture| {
                listen(
                    capture,
                    wanted,
                    |event| self.publish(event),
                    std::thread::sleep,
                )
            });
            // nobody can know when it works again, except a new default output or a new listener
            if result.is_err() {
                result.log_error();
                break;
            }
        }

        // the bars must not stay up when it ends
        self.publish(WaveformEvent::Spectrum(silent_spectrum()));
    }

    fn publish(&self, event: WaveformEvent) {
        match &event {
            WaveformEvent::Waveform(waveform) => *self.waveform.lock() = waveform.clone(),
            WaveformEvent::Spectrum(spectrum) => {
                let mut last = self.spectrum.lock();
                if *last == *spectrum {
                    return;
                }
                *last = spectrum.clone();
            }
        }
        Self::send(event);
    }
}

fn silent_waveform() -> AudioWaveform {
    AudioWaveform {
        samples: vec![0.0; 1024],
        frequencies: vec![SILENCE_DBFS; FFT_BINS],
    }
}

fn silent_spectrum() -> AudioSpectrum {
    AudioSpectrum {
        bands: vec![0; SpectrumAnalyzer::BANDS],
    }
}

/// Nobody sees the bars behind the lock screen, and a game needs the computer for itself.
fn is_paused() -> bool {
    !crate::platform::session::is_interactive()
        || PERFORMANCE_MODE.load() == PerformanceMode::Extreme
}

/// Reads the capture until `wanted` returns `None`.
fn listen(
    capture: &mut impl LoopbackCapture,
    mut wanted: impl FnMut() -> Option<Listeners>,
    mut publish: impl FnMut(WaveformEvent),
    wait: impl Fn(Duration),
) -> Result<()> {
    let sample_rate = capture.sample_rate();
    let samples_in = |time: Duration| (sample_rate as f32 * time.as_secs_f32()) as usize;

    let mut analyzer = SpectrumAnalyzer::new(sample_rate);
    let waveform_len = samples_in(WAVEFORM_WINDOW);
    let mut waveform_fft = None;
    let mut history = History::new(waveform_len.max(analyzer.window()));

    while let Some(listeners) = wanted() {
        wait(FRAME);
        // the OS gives nothing at all while no app plays, not even silence
        if capture.read(|sample| history.push(sample))? == 0 {
            (0..samples_in(FRAME)).for_each(|_| history.push(0.0));
        }

        if listeners.spectrum {
            let samples = history.last(analyzer.window());
            publish(WaveformEvent::Spectrum(analyzer.next(&samples, FRAME)));
        }

        if listeners.waveform {
            let samples = history.last(waveform_len);
            let fft = waveform_fft
                .get_or_insert_with(|| FftPlanner::new().plan_fft_forward(waveform_len));
            let frequencies = compute_frequency_bins(&samples, fft, sample_rate);
            publish(WaveformEvent::Waveform(AudioWaveform {
                samples,
                frequencies,
            }));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    const SPECTRUM: Listeners = Listeners {
        waveform: false,
        spectrum: true,
    };
    const BOTH: Listeners = Listeners {
        waveform: true,
        spectrum: true,
    };

    /// Plays a tone of 1000 Hz during the first reads, then nothing at all.
    struct Tone {
        reads: usize,
        plays_during: usize,
    }

    impl LoopbackCapture for Tone {
        fn sample_rate(&self) -> u32 {
            48_000
        }

        fn read<F: FnMut(f32)>(&mut self, mut push: F) -> Result<usize> {
            self.reads += 1;
            if self.reads > self.plays_during {
                return Ok(0);
            }
            let frames = 1920;
            for i in 0..frames {
                let time = ((self.reads - 1) * frames + i) as f32 / 48_000.0;
                push((std::f32::consts::TAU * 1_000.0 * time).sin() * 0.5);
            }
            Ok(frames)
        }
    }

    fn run(tone: &mut Tone, frames: usize, listeners: Listeners) -> Vec<WaveformEvent> {
        let mut events = Vec::new();
        let left = Cell::new(frames);
        listen(
            tone,
            || {
                left.set(left.get().checked_sub(1)?);
                Some(listeners)
            },
            |event| events.push(event),
            |_| {},
        )
        .unwrap();
        events
    }

    fn highest(event: &WaveformEvent) -> u8 {
        match event {
            WaveformEvent::Spectrum(spectrum) => *spectrum.bands.iter().max().unwrap(),
            WaveformEvent::Waveform(_) => panic!("not wanted"),
        }
    }

    #[test]
    fn reads_once_per_frame_until_nobody_wants_it() {
        let mut tone = Tone {
            reads: 0,
            plays_during: 100,
        };
        let events = run(&mut tone, 10, SPECTRUM);
        assert_eq!(tone.reads, 10);
        assert_eq!(events.len(), 10);
        assert!(highest(&events[9]) > 90);
    }

    #[test]
    fn the_bars_fall_when_the_computer_stops_playing() {
        // a loopback capture gives nothing at all while no app plays, not even silence
        let mut tone = Tone {
            reads: 0,
            plays_during: 20,
        };
        let events = run(&mut tone, 60, SPECTRUM);
        assert!(highest(&events[19]) > 90);
        assert_eq!(highest(&events[59]), 0);
    }

    #[test]
    fn the_heavy_data_is_only_made_for_who_asks_for_it() {
        let mut tone = Tone {
            reads: 0,
            plays_during: 100,
        };
        let events = run(&mut tone, 5, BOTH);
        let waveforms = events
            .iter()
            .filter(|event| matches!(event, WaveformEvent::Waveform(_)))
            .count();
        assert_eq!((waveforms, events.len()), (5, 10));
    }
}
