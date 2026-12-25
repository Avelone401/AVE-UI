use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use seelen_core::state::shortcuts::ResolvedShortcut;
use win_hotkeys::{
    Hotkey, HotkeyManager, TriggerTiming, VKey, error::WHKError, events::KeyboardInputEvent,
};

use crate::{
    error::Result,
    log_error,
    modules::hotkeys::domain::{HotkeysSystem, RecordingEvent},
};

const MODIFIERS: [VKey; 4] = [VKey::Control, VKey::Shift, VKey::Menu, VKey::LWin];

pub struct WindowsHotkeys {
    /// The library can't capture the keyboard again after stopping, so once started it is kept.
    /// Without hotkeys it lets every key pass.
    capturing: AtomicBool,
}

impl HotkeysSystem for WindowsHotkeys {
    fn create() -> Self {
        Self {
            capturing: AtomicBool::new(false),
        }
    }

    fn register<F>(&self, shortcuts: Vec<ResolvedShortcut>, on_trigger: F) -> Result<()>
    where
        F: Fn(&[String]) + Clone + Send + Sync + 'static,
    {
        if !self.capturing.load(Ordering::Acquire) {
            match HotkeyManager::start_keyboard_capturing() {
                Ok(_) | Err(WHKError::AlreadyStarted) => {
                    self.capturing.store(true, Ordering::Release);
                }
                Err(err) => return Err(err.into()),
            }
        }

        let manager = HotkeyManager::current();
        manager.unregister_all()?;
        for hotkey in build_hotkeys(shortcuts, on_trigger) {
            log_error!(manager.register_hotkey(hotkey));
        }
        Ok(())
    }

    fn stop(&self) {
        log_error!(HotkeyManager::current().unregister_all());
    }

    fn start_recording<F>(&self, on_event: F) -> Result<()>
    where
        F: Fn(RecordingEvent) + Send + Sync + 'static,
    {
        let on_event = Arc::new(on_event);
        let hkm = HotkeyManager::current();

        let on_finished = on_event.clone();
        hkm.steal_keyboard(move || {
            on_finished(RecordingEvent::Finished);
            HotkeyManager::current().remove_global_keyboard_listener();
        });

        hkm.set_global_keyboard_listener(move |event| match event {
            // escape cancels the recording, it is not part of the shortcut
            KeyboardInputEvent::KeyDown { key, state } if key != VKey::Escape => {
                let keys = state.pressing.iter().map(|vkey| vkey.to_string()).collect();
                on_event(RecordingEvent::Pressed { keys });
            }
            _ => {}
        });
        Ok(())
    }

    fn stop_recording(&self) {
        HotkeyManager::current().free_keyboard();
    }
}

type Action = Arc<dyn Fn() + Send + Sync>;

/// Hotkeys of the shortcuts, without the ones whose keys are unknown.
fn build_hotkeys<F>(shortcuts: Vec<ResolvedShortcut>, on_trigger: F) -> Vec<Hotkey>
where
    F: Fn(&[String]) + Clone + Send + Sync + 'static,
{
    let mut hotkeys = Vec::new();
    let mut volume_keys = Vec::new();

    for ResolvedShortcut { command, keys } in shortcuts {
        let parsed: std::result::Result<Vec<VKey>, WHKError> =
            keys.iter().map(|key| VKey::from_keyname(key)).collect();
        let vkeys = match parsed {
            Ok(vkeys) => vkeys,
            Err(err) => {
                log::warn!("Failed to parse shortcut {keys:?} error: {err}");
                continue;
            }
        };

        let on_trigger = on_trigger.clone();
        let action: Action = Arc::new(move || on_trigger(&command));
        match vkeys[..] {
            [] => {}
            [key] if is_volume_key(key) => volume_keys.push((key, action)),
            [_] => hotkeys.push(
                Hotkey::from_keys(&vkeys)
                    .action(move || action())
                    .trigger_timing(TriggerTiming::OnKeyUp)
                    .strict_sequence()
                    .build(),
            ),
            _ => hotkeys.push(Hotkey::from_keys(&vkeys).action(move || action()).build()),
        }
    }

    for (key, action) in volume_keys {
        // a knob is also turned while other keys are held, e.g. running with shift in a game
        for modifiers in modifier_combinations() {
            let is_taken = hotkeys.iter().any(|other: &Hotkey| {
                other.trigger_key == key && kinds(&other.modifiers) == kinds(&modifiers)
            });
            if !is_taken {
                hotkeys.extend(volume_hotkeys(key, modifiers, action.clone()));
            }
        }
    }
    hotkeys
}

fn is_volume_key(key: VKey) -> bool {
    matches!(key, VKey::VolumeUp | VKey::VolumeDown | VKey::VolumeMute)
}

/// Unlike the other lonely keys these act when pressed, as only then they can be hidden from
/// Windows, which would change the volume of the computer too.
fn volume_hotkeys(key: VKey, modifiers: Vec<VKey>, action: Action) -> Vec<Hotkey> {
    if key != VKey::VolumeMute {
        return vec![Hotkey::new(key, modifiers, move || action()).build()];
    }
    // a held key is pressed again and again: mute only once, when it is released
    vec![
        Hotkey::new(key, &modifiers, || {}).build(),
        Hotkey::new(key, modifiers, move || action())
            .trigger_timing(TriggerTiming::OnKeyUp)
            .build(),
    ]
}

/// Every combination of modifiers, including none.
fn modifier_combinations() -> impl Iterator<Item = Vec<VKey>> {
    (0..1 << MODIFIERS.len()).map(|mask: usize| {
        let is_included = |idx: &usize| mask & (1 << idx) != 0;
        (0..MODIFIERS.len())
            .filter(is_included)
            .map(|idx| MODIFIERS[idx])
            .collect()
    })
}

/// Which kinds of modifiers are in `keys`, no matter their side or order.
fn kinds(keys: &[VKey]) -> [bool; 4] {
    [
        keys.iter().any(|key| key.is_control_key()),
        keys.iter().any(|key| key.is_shift_key()),
        keys.iter().any(|key| key.is_menu_key()),
        keys.iter().any(|key| key.is_windows_key()),
    ]
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use win_hotkeys::{TriggerBehavior, state::KeyboardState};

    use super::*;

    fn shortcut(keys: &[&str], command: &str) -> ResolvedShortcut {
        ResolvedShortcut {
            command: vec![command.to_owned()],
            keys: keys.iter().map(|key| key.to_string()).collect(),
        }
    }

    /// Commands executed by using `key` while `held` are down, and if it is hidden from Windows.
    fn press(shortcuts: &[ResolvedShortcut], held: &[VKey], key: VKey) -> (Vec<String>, bool) {
        let executed = Arc::new(Mutex::new(Vec::new()));
        let log = executed.clone();
        let hotkeys = build_hotkeys(shortcuts.to_vec(), move |command| {
            log.lock().unwrap().push(command.join(" "));
        });

        let mut state = KeyboardState::new();
        held.iter().for_each(|key| state.keydown(*key));

        state.keydown(key);
        let down = triggered(&hotkeys, key, &state, TriggerTiming::OnKeyDown);
        state.keyup(key);
        let up = triggered(&hotkeys, key, &state, TriggerTiming::OnKeyUp);

        assert!(down.len() <= 1 && up.len() <= 1, "ambiguous hotkeys");
        let is_hidden = down
            .iter()
            .any(|hotkey| hotkey.behaviour == TriggerBehavior::StopPropagation);
        down.iter().chain(&up).for_each(|hotkey| hotkey.execute());
        let executed = executed.lock().unwrap().clone();
        (executed, is_hidden)
    }

    fn triggered<'a>(
        hotkeys: &'a [Hotkey],
        key: VKey,
        state: &KeyboardState,
        timing: TriggerTiming,
    ) -> Vec<&'a Hotkey> {
        hotkeys
            .iter()
            .filter(|hotkey| {
                hotkey.trigger_timing == timing && hotkey.is_trigger_state(&key, state)
            })
            .collect()
    }

    fn volume_keys() -> Vec<ResolvedShortcut> {
        vec![
            shortcut(&["VolumeUp"], "up"),
            shortcut(&["VolumeDown"], "down"),
            shortcut(&["VolumeMute"], "mute"),
        ]
    }

    #[test]
    fn windows_does_not_see_the_volume_keys() {
        for (key, command) in [
            (VKey::VolumeUp, "up"),
            (VKey::VolumeDown, "down"),
            (VKey::VolumeMute, "mute"),
        ] {
            assert_eq!(
                press(&volume_keys(), &[], key),
                (vec![command.into()], true)
            );
        }
    }

    #[test]
    fn the_knob_works_while_other_keys_are_held() {
        for held in [
            vec![VKey::W],
            vec![VKey::LShift, VKey::W],
            vec![VKey::LControl, VKey::RMenu],
            vec![VKey::RWin, VKey::Q, VKey::RShift],
        ] {
            for (key, command) in [(VKey::VolumeUp, "up"), (VKey::VolumeMute, "mute")] {
                assert_eq!(
                    press(&volume_keys(), &held, key),
                    (vec![command.into()], true),
                    "holding {held:?}"
                );
            }
        }
    }

    #[test]
    fn holding_the_mute_key_mutes_once() {
        let executed = Arc::new(Mutex::new(0));
        let count = executed.clone();
        let hotkeys = build_hotkeys(volume_keys(), move |_| *count.lock().unwrap() += 1);

        let key = VKey::VolumeMute;
        let mut state = KeyboardState::new();
        for _ in 0..20 {
            state.keydown(key);
            let hotkeys = triggered(&hotkeys, key, &state, TriggerTiming::OnKeyDown);
            assert_eq!(hotkeys.len(), 1);
            hotkeys.iter().for_each(|hotkey| hotkey.execute());
        }
        assert_eq!(*executed.lock().unwrap(), 0);

        state.keyup(key);
        triggered(&hotkeys, key, &state, TriggerTiming::OnKeyUp)
            .iter()
            .for_each(|hotkey| hotkey.execute());
        assert_eq!(*executed.lock().unwrap(), 1);
    }

    #[test]
    fn a_shortcut_with_a_volume_key_keeps_its_combination() {
        let mut shortcuts = volume_keys();
        shortcuts.push(shortcut(&["Shift", "Ctrl", "VolumeUp"], "next-workspace"));
        shortcuts.push(shortcut(&["Alt", "VolumeMute"], "other"));

        let held = [VKey::LControl, VKey::LShift];
        assert_eq!(
            press(&shortcuts, &held, VKey::VolumeUp),
            (vec!["next-workspace".into()], true)
        );
        assert_eq!(
            press(&shortcuts, &[VKey::LMenu], VKey::VolumeMute),
            (vec!["other".into()], true)
        );
        assert_eq!(
            press(&shortcuts, &[VKey::LControl], VKey::VolumeUp),
            (vec!["up".into()], true)
        );
    }

    #[test]
    fn the_other_shortcuts_do_not_change() {
        let shortcuts = [
            shortcut(&["Win"], "start-menu"),
            shortcut(&["Ctrl", "Win", "D"], "new-workspace"),
            shortcut(&["NotAKey"], "unknown"),
            shortcut(&[], "empty"),
        ];
        // a lonely key acts when released, so it still works as the modifier of others
        assert_eq!(
            press(&shortcuts, &[], VKey::LWin),
            (vec!["start-menu".into()], false)
        );
        assert_eq!(
            press(&shortcuts, &[VKey::LControl, VKey::LWin], VKey::D),
            (vec!["new-workspace".into()], true)
        );
        assert_eq!(press(&shortcuts, &[], VKey::D), (vec![], false));
    }
}
