mod application;
mod domain;

use std::sync::Once;

use seelen_core::{
    handlers::SeelenEvent,
    system_state::{DiscordStatus, DiscordVoice},
};

use crate::{app::emit_to_webviews, error::Result, widgets::show_settings_at};

pub use self::application::DiscordManager;
use self::domain::{DiscordEvent, Order};

/// Manager instance, bridging its events to the webviews on first access. Nothing connects with
/// Discord until something needs it.
fn get_manager() -> &'static DiscordManager {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        DiscordManager::subscribe(|event| match event {
            DiscordEvent::VoiceChanged(voice) => {
                emit_to_webviews(SeelenEvent::DiscordVoiceChanged, voice);
            }
        });
    });
    DiscordManager::instance()
}

impl crate::tauri_handlers::Handlers {
    pub fn get_discord_voice() -> DiscordVoice {
        get_manager().voice()
    }

    pub fn discord_connect() -> Result<()> {
        let manager = get_manager();
        if manager.voice().status == DiscordStatus::NoApplication {
            show_settings_at("/helpers")?;
        }
        manager.order(Order::Connect);
        Ok(())
    }

    pub fn discord_toggle_mute() {
        get_manager().order(Order::ToggleMute);
    }

    pub fn discord_toggle_deafen() {
        get_manager().order(Order::ToggleDeafen);
    }
}
