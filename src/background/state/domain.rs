use seelen_core::state::{PerformanceMode, Settings};

#[derive(Debug, Clone)]
#[allow(clippy::enum_variant_names)]
pub enum StateEvent {
    SettingsChanged { settings: Box<Settings> },
    PerformanceModeChanged { mode: PerformanceMode },
    GameModeChanged { enabled: bool },
}
