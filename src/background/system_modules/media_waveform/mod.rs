mod application;
mod domain;

use std::sync::Once;

use seelen_core::{
    handlers::SeelenEvent,
    system_state::{AudioSpectrum, AudioWaveform},
};

use crate::{app::emit_to_webviews, error::Result, server::events::EVENTS_HUB};

use self::domain::Listeners;
pub use self::{application::WaveformManager, domain::WaveformEvent};

/// What the pages want to know right now.
fn listeners() -> Listeners {
    Listeners {
        waveform: EVENTS_HUB.has_listeners(SeelenEvent::MediaWaveform),
        spectrum: EVENTS_HUB.has_listeners(SeelenEvent::MediaSpectrum),
    }
}

/// Manager instance, bridging its events to the webviews on first access.
fn get_manager() -> &'static WaveformManager {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        WaveformManager::subscribe(|event| match event {
            WaveformEvent::Waveform(waveform) => {
                emit_to_webviews(SeelenEvent::MediaWaveform, &waveform);
            }
            WaveformEvent::Spectrum(spectrum) => {
                emit_to_webviews(SeelenEvent::MediaSpectrum, &spectrum);
            }
        });
        WaveformManager::instance().init(listeners);
    });
    WaveformManager::instance()
}

impl crate::tauri_handlers::Handlers {
    pub fn get_media_waveform() -> Result<AudioWaveform> {
        let manager = get_manager();
        manager.start(listeners);
        Ok(manager.waveform())
    }

    pub fn get_media_spectrum() -> AudioSpectrum {
        let manager = get_manager();
        manager.start(listeners);
        manager.spectrum()
    }
}
