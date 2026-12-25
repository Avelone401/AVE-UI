use std::sync::{
    LazyLock,
    atomic::{AtomicBool, AtomicU8, Ordering},
};

use seelen_core::{state::PerformanceMode, system_state::PowerMode};

use crate::{
    error::{Result, ResultLogExt},
    platform::{
        hook::{HookManager, WindowEvent},
        window::Window,
    },
    state::domain::StateEvent,
    system_modules::{
        notifications::NotificationManager,
        power::{PowerEvent, PowerManager},
    },
    utils::{constants::SEELEN_COMMON, lock_free::TracedMutex},
};

use super::{FULL_STATE, StateManager, silenced_notifications::ModeBefore};

static MANUAL_GAME_MODE: AtomicBool = AtomicBool::new(false);
static NOTIFICATIONS_BEFORE: LazyLock<TracedMutex<ModeBefore>> = LazyLock::new(|| {
    let file = SEELEN_COMMON
        .app_data_dir()
        .join("game_mode_notifications.yml");
    TracedMutex::new(ModeBefore::new(file))
});

pub static PERFORMANCE_MODE: LazyLock<Optimizations> = LazyLock::new(|| {
    let optimizations = Optimizations::create();
    optimizations.init();
    optimizations
});

pub struct Optimizations {
    inner: AtomicU8,
}

impl Optimizations {
    fn create() -> Self {
        Self {
            inner: AtomicU8::new(0),
        }
    }

    pub fn load(&self) -> PerformanceMode {
        let stored = self.inner.load(Ordering::Acquire);
        PerformanceMode::from(stored)
    }

    fn init(&self) {
        let initial = calculate_current_perf_mode();
        let initial_u8: u8 = initial.into();

        log::info!("Initial performance mode: {initial:?}");
        self.inner.store(initial_u8, Ordering::SeqCst);

        PowerManager::subscribe(|event| {
            if matches!(
                event,
                PowerEvent::ModeChanged { .. }
                    | PowerEvent::StatusChanged { .. }
                    | PowerEvent::BatteriesChanged { .. }
            ) {
                Self::check_for_changes();
            }
        });

        StateManager::subscribe(|event| {
            if matches!(event, StateEvent::SettingsChanged { .. }) {
                Self::check_for_changes();
            }
        });

        HookManager::subscribe(|(event, _origin)| {
            if matches!(event, WindowEvent::Foregrounded | WindowEvent::RectChanged) {
                Self::check_for_changes();
            }
        });
    }

    fn check_for_changes() {
        let stored = PERFORMANCE_MODE.inner.load(Ordering::Acquire);
        let current = calculate_current_perf_mode();
        let current_u8: u8 = current.into();

        if current_u8 != stored {
            log::trace!("Performance mode changed to {current:?}");
            PERFORMANCE_MODE.inner.store(current_u8, Ordering::SeqCst);
            StateManager::send(StateEvent::PerformanceModeChanged { mode: current });
        }
    }
}

/// Whether the user manually toggled Game Mode on.
pub fn is_manual_game_mode() -> bool {
    MANUAL_GAME_MODE.load(Ordering::Acquire)
}

/// Whether a fullscreen app or Windows Game Mode / Mixed Reality is automatically active.
pub fn is_auto_game_in_front() -> bool {
    Window::get_foregrounded().is_fullscreen()
        || matches!(
            PowerManager::instance().mode(),
            PowerMode::GameMode | PowerMode::MixedReality
        )
}

/// Any app in full screen (or manual Game Mode) counts as a game, heavy background work can wait.
pub fn is_game_in_front() -> bool {
    is_manual_game_mode() || is_auto_game_in_front()
}

/// Turns manual Game Mode on or off, toggling quiet notifications and freeing unused memory.
pub fn set_manual_game_mode(enabled: bool) -> bool {
    let prev = MANUAL_GAME_MODE.swap(enabled, Ordering::AcqRel);
    if prev == enabled {
        return enabled;
    }

    log::info!("Manual game mode changed to {enabled}");
    StateManager::send(StateEvent::GameModeChanged { enabled });
    Optimizations::check_for_changes();

    std::thread::spawn(move || {
        sync_notifications().log_error();
        if enabled
            && let Err(err) =
                crate::cli::ServicePipe::request(slu_ipc::messages::SvcAction::FreeUnusedMemory)
        {
            log::debug!("Failed to request FreeUnusedMemory for Game Mode: {err}");
        }
    });

    enabled
}

/// Windows would keep the notifications silenced after AVE UI, so Game Mode has to end with it.
pub fn end_manual_game_mode() {
    MANUAL_GAME_MODE.store(false, Ordering::Release);
    restore_notifications();
}

/// They are still silenced at the next start when the computer was turned off in Game Mode.
pub fn restore_notifications() {
    if NOTIFICATIONS_BEFORE.lock().is_pending() {
        sync_notifications().log_error();
    }
}

/// It reads Game Mode with the lock held, so the last one of a quick on and off wins.
fn sync_notifications() -> Result<()> {
    let before = NOTIFICATIONS_BEFORE.lock();
    let notifications = NotificationManager::instance();
    if let Some(mode) = before.next(is_manual_game_mode(), notifications.mode()?) {
        notifications.set_mode(mode)?;
    }
    Ok(())
}

fn calculate_current_perf_mode() -> PerformanceMode {
    if is_game_in_front() {
        return PerformanceMode::Extreme;
    }

    let power = PowerManager::instance();
    let power_mode = power.mode();
    let guard = FULL_STATE.load();
    let config = &guard.settings.performance_mode;

    if matches!(
        power_mode,
        PowerMode::BatterySaver | PowerMode::BetterBattery
    ) {
        return config.on_energy_saver;
    }

    if !power.batteries().is_empty() && power.status().ac_line_status != 1 {
        return config.on_battery;
    }

    config.default
}
