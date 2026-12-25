use std::{
    sync::{
        LazyLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use seelen_core::resource::{WidgetId, WidgetLoader, WidgetStatus};

use crate::{
    error::{Result, ResultLogExt},
    resources::RESOURCES,
    state::{
        FULL_STATE, PERFORMANCE_MODE, StateEvent, StateManager, is_auto_game_in_front,
        is_manual_game_mode,
    },
    system_modules::monitors::MonitorManager,
    utils::lock_free::SyncHashMap,
    widgets::{
        WidgetWebviewLabel,
        loader::{WebviewCreation, WidgetDeployment},
        toolbar, webview,
    },
};

const GAME_SUSPEND_GRACE: Duration = Duration::from_secs(3);

pub static WIDGET_MANAGER: LazyLock<WidgetManager> = LazyLock::new(WidgetManager::create);
pub static GAME_MODE_ACTIVE: AtomicBool = AtomicBool::new(false);
static GAME_SUSPEND_GEN: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GameAction {
    None,
    RelieveOnly,
    ScheduleSuspend,
    Resume,
}

fn decide_game_action(
    auto_in_game: bool,
    manual_game_mode: bool,
    suspend_enabled: bool,
    is_suspended: bool,
) -> GameAction {
    if auto_in_game && suspend_enabled {
        if is_suspended {
            GameAction::None
        } else {
            GameAction::ScheduleSuspend
        }
    } else if is_suspended {
        GameAction::Resume
    } else if auto_in_game || manual_game_mode {
        GameAction::RelieveOnly
    } else {
        GameAction::None
    }
}

pub struct WidgetManager {
    /// group of widgets instances by widget resource id
    pub deployments: SyncHashMap<WidgetId, WidgetDeployment>,
}

impl WidgetManager {
    fn create() -> Self {
        let sub_id = MonitorManager::subscribe(|_event| {
            WIDGET_MANAGER.reconcile().log_error();
        });
        MonitorManager::set_event_handler_priority(&sub_id, 1);

        StateManager::subscribe(|event| {
            if matches!(
                event,
                StateEvent::PerformanceModeChanged { .. }
                    | StateEvent::SettingsChanged { .. }
                    | StateEvent::GameModeChanged { .. }
            ) {
                WIDGET_MANAGER.on_game_state_changed();
            }
        });
        // Ensure fullscreen + Game Mode change monitoring is active.
        let _ = &*PERFORMANCE_MODE;

        Self {
            deployments: SyncHashMap::new(),
        }
    }

    fn on_game_state_changed(&self) {
        let auto_in_game = is_auto_game_in_front();
        let manual_game_mode = is_manual_game_mode();
        let suspend_enabled = FULL_STATE.load().settings.suspend_on_game_mode;
        let is_suspended = GAME_MODE_ACTIVE.load(Ordering::Acquire);

        match decide_game_action(
            auto_in_game,
            manual_game_mode,
            suspend_enabled,
            is_suspended,
        ) {
            GameAction::None => {}
            GameAction::RelieveOnly => {
                GAME_SUSPEND_GEN.fetch_add(1, Ordering::AcqRel);
                self.relieve_memory_for_game();
            }
            GameAction::ScheduleSuspend => {
                self.relieve_memory_for_game();
                let generation = GAME_SUSPEND_GEN.fetch_add(1, Ordering::AcqRel) + 1;
                std::thread::spawn(move || {
                    std::thread::sleep(GAME_SUSPEND_GRACE);
                    if GAME_SUSPEND_GEN.load(Ordering::Acquire) == generation
                        && is_auto_game_in_front()
                        && FULL_STATE.load().settings.suspend_on_game_mode
                    {
                        WIDGET_MANAGER.suspend_all();
                    }
                });
            }
            GameAction::Resume => {
                GAME_SUSPEND_GEN.fetch_add(1, Ordering::AcqRel);
                self.resume_all().log_error();
            }
        }
    }

    /// Lightweight relief used whenever a game/fullscreen app or manual Game Mode is active:
    /// closes hidden mounted lazy popups, sends memory pressure to hidden webviews, and trims Rust RAM.
    fn relieve_memory_for_game(&self) {
        let mut mounted = Vec::new();
        self.deployments.for_each(|(widget_id, deploy)| {
            let lazy = deploy.definition.lazy;
            for (label, pod_id, window) in deploy.mounted_webviews() {
                mounted.push((widget_id.clone(), label, pod_id, lazy, window));
            }
        });

        for (widget_id, label, pod_id, lazy, window) in mounted {
            if window.is_visible().unwrap_or(true) {
                continue;
            }
            if lazy {
                let removed = self
                    .deployments
                    .get(&widget_id, |deploy| {
                        deploy.prune_pod_if_matches(&label, pod_id)
                    })
                    .flatten();
                drop(removed);
            } else {
                webview::simulate_memory_pressure(&window);
            }
        }
        crate::windows_api::trim_working_set();
    }

    pub fn is_ready(&self, label: &WidgetWebviewLabel) -> bool {
        self.deployments
            .get(&label.widget_id, |deploy| {
                deploy.pods.any(|(key, pod)| key == label && pod.is_ready())
            })
            .unwrap_or(false)
    }

    pub fn set_status(&self, label: &WidgetWebviewLabel, status: WidgetStatus) {
        self.deployments.get(&label.widget_id, |deploy| {
            deploy.pods.get(label, |instance| {
                instance.set_status(status);
            });
        });
    }

    pub fn suspend_all(&self) {
        GAME_MODE_ACTIVE.store(true, Ordering::Release);
        toolbar::native::set_suspended(true);
        self.deployments.for_each(|(_, deploy)| {
            deploy.pods.clear();
        });
        crate::windows_api::trim_working_set();
    }

    pub fn resume_all(&self) -> Result<()> {
        GAME_MODE_ACTIVE.store(false, Ordering::Release);
        toolbar::native::set_suspended(false);
        self.reconcile()
    }

    pub fn reconcile(&self) -> Result<()> {
        // remove deleted resources
        self.deployments
            .retain(|(key, _)| RESOURCES.widgets.contains_sync(key));

        let mut filtered = Vec::new();
        RESOURCES.widgets.iter_sync(|k, w| {
            if w.loader != WidgetLoader::Legacy {
                filtered.push((k.clone(), w.clone()));
            }
            true
        });

        let state = FULL_STATE.load();
        let native_toolbar_active = toolbar::native::sync(&state);
        for (id, widget) in filtered {
            if !state.is_widget_enabled(&id)
                || (id == WidgetId::known_toolbar() && native_toolbar_active)
            {
                self.deployments.remove(&id);
                continue;
            }

            if !self.deployments.contains_key(&id) {
                self.deployments
                    .upsert(id.clone(), WidgetDeployment::new(widget));
            }
        }

        // lazy creation of webviews to reduce startup time
        std::thread::spawn(|| {
            fn reconcile(deployment: &WidgetDeployment) -> Vec<WebviewCreation> {
                deployment.reconcile();
                if deployment.definition.lazy || GAME_MODE_ACTIVE.load(Ordering::Acquire) {
                    return Vec::new();
                }
                deployment.start_all_webviews()
            }

            // More visual widgets load first
            for priority in [
                WidgetId::known_wall(),
                WidgetId::known_toolbar(),
                WidgetId::known_weg(),
            ] {
                let creations = WIDGET_MANAGER
                    .deployments
                    .get(&priority, |deployment| reconcile(deployment))
                    .unwrap_or_default();
                for creation in creations {
                    creation.execute();
                }
            }

            // All other widgets
            let mut creations = Vec::new();
            WIDGET_MANAGER.deployments.for_each(|(_, deployment)| {
                creations.extend(reconcile(deployment));
            });
            for creation in creations {
                creation.execute();
            }
        });

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use seelen_core::resource::Widget;

    use super::*;

    /// Only the registered pods can be opened, and a closed popup has no window.
    #[test]
    fn a_closed_popup_can_still_be_opened_after_a_game() {
        let popup = Widget {
            id: "@seelen/apps-menu".into(),
            lazy: true,
            ..Default::default()
        };
        let label = WidgetWebviewLabel::new(&popup.id, None, None);
        let deployment = WidgetDeployment::new(Arc::new(popup));
        deployment.reconcile();
        let manager = WidgetManager {
            deployments: SyncHashMap::new(),
        };
        manager
            .deployments
            .upsert(label.widget_id.clone(), deployment);

        manager.relieve_memory_for_game();

        let is_registered = manager
            .deployments
            .get(&label.widget_id, |deploy| deploy.pods.contains_key(&label));
        assert_eq!(is_registered, Some(true));
    }

    #[test]
    fn game_action_covers_all_states() {
        // Desktop, no game mode
        assert_eq!(
            decide_game_action(false, false, false, false),
            GameAction::None
        );
        assert_eq!(
            decide_game_action(false, false, true, false),
            GameAction::None
        );
        assert_eq!(
            decide_game_action(false, false, false, true),
            GameAction::Resume
        );
        assert_eq!(
            decide_game_action(false, false, true, true),
            GameAction::Resume
        );

        // Manual Game Mode on desktop must NEVER suspend widgets (would lock user out)
        assert_eq!(
            decide_game_action(false, true, false, false),
            GameAction::RelieveOnly
        );
        assert_eq!(
            decide_game_action(false, true, true, false),
            GameAction::RelieveOnly
        );
        assert_eq!(
            decide_game_action(false, true, false, true),
            GameAction::Resume
        );
        assert_eq!(
            decide_game_action(false, true, true, true),
            GameAction::Resume
        );

        // Auto fullscreen/Windows Game Mode
        assert_eq!(
            decide_game_action(true, false, false, false),
            GameAction::RelieveOnly
        );
        assert_eq!(
            decide_game_action(true, false, false, true),
            GameAction::Resume
        );
        assert_eq!(
            decide_game_action(true, false, true, false),
            GameAction::ScheduleSuspend
        );
        assert_eq!(
            decide_game_action(true, false, true, true),
            GameAction::None
        );
        assert_eq!(
            decide_game_action(true, true, true, false),
            GameAction::ScheduleSuspend
        );
        assert_eq!(decide_game_action(true, true, true, true), GameAction::None);
    }
}
