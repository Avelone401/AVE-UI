//! Game Mode silences the notifications, and Windows keeps them silenced after AVE UI ends.

use std::path::PathBuf;

use seelen_core::system_state::NotificationsMode;

use crate::utils::atomic_write_file;

const SILENCED: NotificationsMode = NotificationsMode::AlarmsOnly;

/// The mode from before Game Mode. It's a file, so the next start can give it back when the computer
/// was turned off without leaving Game Mode.
pub struct ModeBefore {
    file: PathBuf,
}

impl ModeBefore {
    pub fn new(file: PathBuf) -> Self {
        Self { file }
    }

    /// Whether they are still silenced for a Game Mode.
    pub fn is_pending(&self) -> bool {
        self.file.exists()
    }

    /// The mode that the notifications need now, `None` when they stay as they are.
    pub fn next(&self, in_game_mode: bool, now: NotificationsMode) -> Option<NotificationsMode> {
        if in_game_mode {
            if now == SILENCED {
                return None;
            }
            // Windows can report a silenced mode as another one, the first is the one from before
            if !self.is_pending() {
                // they aren't silenced if nothing could give them back
                let content = serde_yaml::to_string(&now).ok()?;
                atomic_write_file(&self.file, content.as_bytes()).ok()?;
            }
            return Some(SILENCED);
        }

        let content = std::fs::read_to_string(&self.file).ok()?;
        let _ = std::fs::remove_file(&self.file);
        let before = serde_yaml::from_str(&content).ok()?;
        // turned on by hand in the meantime
        (now != NotificationsMode::All).then_some(before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary() -> PathBuf {
        std::env::temp_dir().join(format!("ave-silenced-{}.yml", uuid::Uuid::new_v4()))
    }

    #[test]
    fn game_mode_gives_the_notifications_back() {
        let before = ModeBefore::new(temporary());
        assert_eq!(before.next(true, NotificationsMode::All), Some(SILENCED));
        assert_eq!(before.next(false, SILENCED), Some(NotificationsMode::All));
        assert_eq!(before.next(false, NotificationsMode::All), None);
    }

    #[test]
    fn they_come_back_when_the_computer_was_turned_off_in_game_mode() {
        let file = temporary();
        assert_eq!(
            ModeBefore::new(file.clone()).next(true, NotificationsMode::PriorityOnly),
            Some(SILENCED)
        );

        let next_start = ModeBefore::new(file);
        assert_eq!(
            next_start.next(false, SILENCED),
            Some(NotificationsMode::PriorityOnly)
        );
        assert_eq!(
            next_start.next(false, NotificationsMode::PriorityOnly),
            None
        );
    }

    #[test]
    fn what_the_user_chose_stays() {
        // they were already silenced
        let before = ModeBefore::new(temporary());
        assert_eq!(before.next(true, SILENCED), None);
        assert_eq!(before.next(false, SILENCED), None);

        // turned on again by hand in the meantime
        let before = ModeBefore::new(temporary());
        assert_eq!(
            before.next(true, NotificationsMode::PriorityOnly),
            Some(SILENCED)
        );
        assert_eq!(before.next(false, NotificationsMode::All), None);
    }

    #[test]
    fn it_works_when_windows_reports_another_silent_mode() {
        let before = ModeBefore::new(temporary());
        assert_eq!(before.next(true, NotificationsMode::All), Some(SILENCED));
        // a quick off and on asks twice
        assert_eq!(
            before.next(true, NotificationsMode::PriorityOnly),
            Some(SILENCED)
        );
        assert_eq!(
            before.next(false, NotificationsMode::PriorityOnly),
            Some(NotificationsMode::All)
        );
    }
}
