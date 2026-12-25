use std::collections::HashMap;
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::{Duration, Instant};

use parking_lot::RwLock;
use seelen_core::resource::{WallpaperCollection, WallpaperId, WidgetId};
use seelen_core::state::WorkspaceId;
use seelen_core::system_state::MonitorId;
use tokio::sync::{Notify, mpsc};
use uuid::Uuid;

use crate::error::{Result, ResultLogExt};
use crate::get_tokio_handle;
use crate::state::{FULL_STATE, StateEvent, StateManager, is_game_in_front};
use crate::system_modules::monitors::MonitorManager;

use crate::virtual_desktops::domain::VirtualDesktopEvent;

use super::playlist::PlaylistOrder;
use super::rotation::RotationClock;

/// How many wallpapers of each collection have been passed, negative when going back.
static COLLECTION_STEPS: LazyLock<Arc<RwLock<HashMap<Uuid, i64>>>> =
    LazyLock::new(|| Arc::new(RwLock::new(HashMap::new())));

/// The random order is another one each time that the app starts.
static SHUFFLE_SEED: LazyLock<u64> = LazyLock::new(rand::random);

static MANUAL_CHANGE_SENDER: OnceLock<mpsc::UnboundedSender<ChangeDirection>> = OnceLock::new();

/// Notifies the rotation loop that settings changed, so a new interval is applied
/// to the current rotation period instead of waiting for it to end.
static SETTINGS_CHANGED: LazyLock<Notify> = LazyLock::new(Notify::new);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChangeDirection {
    Next,
    Previous,
}

pub struct WorkspaceWallpapersManager;
impl WorkspaceWallpapersManager {
    pub fn init(manager: &super::VdManager) {
        log::trace!("Initializing Workspaces Wallpaper Manager");

        // Set initial wallpapers for all workspaces
        Self::update_workspace_wallpapers_internal(manager);

        // Start rotation loop
        let (tx, rx) = mpsc::unbounded_channel();
        MANUAL_CHANGE_SENDER.set(tx).ok();
        get_tokio_handle().spawn(async move {
            Self::rotation_loop(rx).await.log_error();
        });

        // Listen for settings changes
        StateManager::subscribe(|event| {
            if matches!(event, StateEvent::SettingsChanged { .. }) {
                Self::on_settings_changed();
            }
        });

        // Keep the native wallpaper in sync with the primary monitor's active workspace
        super::VdManager::subscribe(|event| match event {
            VirtualDesktopEvent::DesktopChanged { .. }
            | VirtualDesktopEvent::SwitchingFinished
            | VirtualDesktopEvent::StateChanged
            | VirtualDesktopEvent::DesktopCreated(_)
            | VirtualDesktopEvent::DesktopDestroyed(_) => super::native_wallpaper::sync(),
            _ => {}
        });
        MonitorManager::subscribe(|_| super::native_wallpaper::sync());
        // the manager is still being created, so the first sync is deferred
        get_tokio_handle().spawn(async { super::native_wallpaper::sync() });
    }

    /// Handle settings changes
    fn on_settings_changed() {
        let vd_manager = super::VdManager::instance();
        Self::update_workspace_wallpapers_internal(vd_manager);
        super::VdManager::send(VirtualDesktopEvent::StateChanged);
        SETTINGS_CHANGED.notify_one();
    }

    /// Get the wallpaper collection ID for a given workspace on a monitor
    /// Priority: workspace collection → monitor collection → global collection → None
    fn get_collection_id(monitor_id: &MonitorId, workspace_id: &WorkspaceId) -> Option<Uuid> {
        let state = FULL_STATE.load();

        // Try to get workspace collection
        if let Some(monitor_config) = state.settings.monitors_v3.get(monitor_id) {
            if let Some(workspace_config) = monitor_config.by_workspace.get(workspace_id)
                && let Some(collection_id) = workspace_config.wallpaper_collection
            {
                return Some(collection_id);
            }

            // Try to get monitor collection
            if let Some(collection_id) = monitor_config.wallpaper_collection {
                return Some(collection_id);
            }
        }

        // Try to get global default collection
        state.settings.by_widget.wall.default_collection
    }

    /// Get the collection by UUID
    fn get_collection(collection_id: &Uuid) -> Option<WallpaperCollection> {
        let state = FULL_STATE.load();
        state
            .settings
            .wallpaper_collections
            .iter()
            .find(|c| &c.id == collection_id)
            .cloned()
    }

    /// Get the current wallpaper for a workspace
    pub fn get_current_wallpaper(
        monitor_id: &MonitorId,
        workspace_id: &WorkspaceId,
    ) -> Option<WallpaperId> {
        let collection_id = Self::get_collection_id(monitor_id, workspace_id)?;
        let collection = Self::get_collection(&collection_id)?;
        let steps = COLLECTION_STEPS
            .read()
            .get(&collection_id)
            .copied()
            .unwrap_or(0);

        let index = Self::playlist_order().index_after(steps, collection.wallpapers.len())?;
        collection.wallpapers.get(index).cloned()
    }

    fn playlist_order() -> PlaylistOrder {
        if FULL_STATE.load().settings.by_widget.wall.randomize {
            PlaylistOrder::Shuffled {
                seed: *SHUFFLE_SEED,
            }
        } else {
            PlaylistOrder::AsListed
        }
    }

    /// Update wallpapers for all workspaces
    fn update_all_wallpapers(direction: ChangeDirection) {
        let state = FULL_STATE.load();

        // Collect all unique collection IDs being used
        let mut active_collections = std::collections::HashSet::new();

        for monitor in state.settings.monitors_v3.values() {
            // Add monitor-level collection if it exists
            if let Some(collection_id) = monitor.wallpaper_collection {
                active_collections.insert(collection_id);
            }

            // Add workspace-level collections
            for workspace_config in monitor.by_workspace.values() {
                if let Some(collection_id) = workspace_config.wallpaper_collection {
                    active_collections.insert(collection_id);
                }
            }
        }

        // Add global default collection if it exists
        if let Some(collection_id) = state.settings.by_widget.wall.default_collection {
            active_collections.insert(collection_id);
        }

        {
            let mut steps = COLLECTION_STEPS.write();
            for collection_id in active_collections {
                *steps.entry(collection_id).or_default() += match direction {
                    ChangeDirection::Next => 1,
                    ChangeDirection::Previous => -1,
                };
            }
        }

        {
            let vd_manager = super::VdManager::instance();
            Self::update_workspace_wallpapers_internal(vd_manager);
            super::VdManager::send(VirtualDesktopEvent::StateChanged);
        }
    }

    /// Update wallpaper IDs in all workspaces (internal method with manager reference)
    pub(super) fn update_workspace_wallpapers_internal(vd_manager: &super::VdManager) {
        vd_manager.monitors.for_each(|(monitor_id, monitor)| {
            monitor
                .set_wallpapers(|workspace| Self::get_current_wallpaper(monitor_id, &workspace.id));
        });
    }

    /// Get the interval duration from settings (in seconds)
    fn get_interval_duration() -> Duration {
        let state = FULL_STATE.load();
        let interval_seconds = (state.settings.by_widget.wall.interval as u64).max(60); // At least 1 minute
        Duration::from_secs(interval_seconds)
    }

    /// Main rotation loop
    async fn rotation_loop(mut rx: mpsc::UnboundedReceiver<ChangeDirection>) -> Result<()> {
        let mut clock = RotationClock::start(Instant::now());
        loop {
            // Recomputed on each iteration, so an interval change applies to the current period
            let deadline = clock.deadline(Self::get_interval_duration());

            // Wait for either the interval to elapse, a manual change to be triggered or settings to change
            tokio::select! {
                _ = tokio::time::sleep_until(deadline.into()) => {
                    if clock.finish_period(Instant::now(), is_game_in_front()) {
                        log::trace!("Automatic wallpaper rotation triggered");
                        Self::update_all_wallpapers(ChangeDirection::Next);
                    } else {
                        log::trace!("Automatic wallpaper rotation postponed, a game is in front");
                    }
                }
                direction = rx.recv() => {
                    if let Some(direction) = direction {
                        log::trace!("Manual wallpaper change triggered: {:?}", direction);
                        Self::update_all_wallpapers(direction);
                        clock = RotationClock::start(Instant::now());
                    }
                }
                _ = SETTINGS_CHANGED.notified() => {}
            }
        }
    }

    /// Manually advance to next wallpaper
    pub fn next() {
        if Self::is_managed_by_system() {
            super::native_wallpaper::next();
            return;
        }
        Self::change_manually(ChangeDirection::Next);
    }

    /// Manually go to previous wallpaper
    pub fn previous() {
        if Self::is_managed_by_system() {
            log::debug!("The slideshow of the system can't go back");
            return;
        }
        Self::change_manually(ChangeDirection::Previous);
    }

    fn is_managed_by_system() -> bool {
        !FULL_STATE.load().is_widget_enabled(&WidgetId::known_wall())
    }

    fn change_manually(direction: ChangeDirection) {
        if let Some(sender) = MANUAL_CHANGE_SENDER.get()
            && let Err(e) = sender.send(direction)
        {
            log::warn!("Failed to send {direction:?} wallpaper command: {e}");
        }
    }
}
