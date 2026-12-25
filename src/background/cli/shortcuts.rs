use std::sync::atomic::{AtomicBool, Ordering};

use seelen_core::{
    handlers::SeelenEvent,
    state::{
        Settings,
        shortcuts::{
            ResolvedShortcut, resolve_shortcuts, system_shortcut_declarations, volume_key_shortcuts,
        },
    },
};
use slu_ipc::messages::SvcAction;

use crate::{
    app::emit_to_webviews, cli::ServicePipe, error::Result, resources::RESOURCES, state::FULL_STATE,
};

pub static SHORTCUTS_PAUSED: AtomicBool = AtomicBool::new(false);

pub fn toggle_pause() -> Result<()> {
    let was_paused = SHORTCUTS_PAUSED.fetch_xor(true, Ordering::SeqCst);
    let now_paused = !was_paused;
    if now_paused {
        send_while_paused(&FULL_STATE.load().settings)?;
    } else {
        send_all()?;
    }
    emit_to_webviews(SeelenEvent::ShortcutsPaused, now_paused);
    Ok(())
}

fn send_all() -> Result<()> {
    let state = FULL_STATE.load();
    let widgets = RESOURCES.widgets();
    let widget_refs: Vec<_> = widgets.iter().map(|w| w.as_ref()).collect();
    let (resolved, _) = resolve_shortcuts(&state.settings, &widget_refs);
    ServicePipe::request(SvcAction::SetShortcuts(resolved))
}

pub fn send_while_paused(settings: &Settings) -> Result<()> {
    ServicePipe::request(SvcAction::SetShortcuts(shortcuts_while_paused(settings)))
}

/// The shortcut that resumes the others, and the volume keys.
fn shortcuts_while_paused(settings: &Settings) -> Vec<ResolvedShortcut> {
    let decls = system_shortcut_declarations();
    decls
        .iter()
        .find(|d| d.id == "shortcuts-pause-toggle")
        .and_then(|d| {
            let keys = settings
                .shortcuts
                .shortcuts
                .get("shortcuts-pause-toggle")
                .cloned()
                .unwrap_or_else(|| d.default_keys.clone());
            if keys.is_empty() {
                None
            } else {
                Some(ResolvedShortcut {
                    command: d.command.clone(),
                    keys,
                })
            }
        })
        .into_iter()
        .chain(volume_key_shortcuts(settings))
        .collect()
}

#[cfg(test)]
mod tests {
    use seelen_core::state::SoundChannel;

    use super::*;

    #[test]
    fn the_volume_keys_work_while_the_shortcuts_are_paused() {
        let mut settings = Settings::default();
        let only_resume = shortcuts_while_paused(&settings);
        assert_eq!(only_resume.len(), 1);

        settings.primary_sound_channel = Some(SoundChannel {
            id: "exe:spotify.exe".to_owned(),
            name: "Spotify".to_owned(),
        });
        let shortcuts = shortcuts_while_paused(&settings);
        assert_eq!(shortcuts.len(), 4);
        assert_eq!(shortcuts[0].keys, only_resume[0].keys);
    }
}
