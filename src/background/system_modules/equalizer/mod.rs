mod application;
mod domain;

use seelen_core::system_state::Equalizer;
use tauri::WebviewWindow;

use crate::{
    error::Result,
    widgets::permissions::{WidgetPerm, request_widget_permission},
};

use self::application::EqualizerManager;

impl crate::tauri_handlers::Handlers {
    pub fn get_equalizer() -> Equalizer {
        EqualizerManager::instance().state()
    }

    pub fn set_equalizer(webview: WebviewWindow, enabled: bool, gains: Vec<f32>) -> Result<()> {
        request_widget_permission(&webview, WidgetPerm::ModifyConfiguration)?;
        EqualizerManager::instance().set(enabled, &gains)
    }

    pub fn open_equalizer_devices(webview: WebviewWindow) -> Result<()> {
        request_widget_permission(&webview, WidgetPerm::Run)?;
        EqualizerManager::instance().open_device_selector()
    }
}
