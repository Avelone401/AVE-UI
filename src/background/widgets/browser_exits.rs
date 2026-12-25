use std::time::{Duration, Instant};

/// Time an unexpected end of a browser process is remembered.
const MEMORY: Duration = Duration::from_secs(5 * 60);
/// Ends within [`MEMORY`] the widgets recover from. A process that keeps ending (broken GPU driver,
/// damaged profile) would otherwise be started over and over.
const MAX_ENDS: usize = 4;

/// Browser processes that ended while widgets were using them.
#[derive(Debug, Default)]
pub struct BrowserExits {
    recent: Vec<(u32, Instant)>,
}

impl BrowserExits {
    /// Whether a widget that lost its browser process should be created again.
    ///
    /// Several widgets share a process and each one reports its end, it only counts once.
    pub fn should_recreate(&mut self, process_id: u32, now: Instant) -> bool {
        self.recent
            .retain(|(_, at)| now.saturating_duration_since(*at) < MEMORY);

        if self.recent.iter().any(|(known, _)| *known == process_id) {
            return true;
        }
        if self.recent.len() >= MAX_ENDS {
            return false;
        }
        self.recent.push((process_id, now));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_widget_of_the_ended_process_is_created_again() {
        let mut exits = BrowserExits::default();
        let now = Instant::now();
        for _widget in 0..12 {
            assert!(exits.should_recreate(100, now));
        }
        // the twelve reports were a single end
        for process_id in 101..100 + MAX_ENDS as u32 {
            assert!(exits.should_recreate(process_id, now));
        }
    }

    #[test]
    fn a_process_that_keeps_ending_is_not_started_forever() {
        let mut exits = BrowserExits::default();
        let now = Instant::now();
        for process_id in 0..MAX_ENDS as u32 {
            assert!(exits.should_recreate(process_id, now));
        }
        for _widget in 0..3 {
            assert!(!exits.should_recreate(900, now));
        }
        // the widgets of the last accepted process can still arrive late
        assert!(exits.should_recreate(MAX_ENDS as u32 - 1, now));
    }

    #[test]
    fn old_ends_are_forgotten() {
        let mut exits = BrowserExits::default();
        let before = Instant::now();
        for process_id in 0..MAX_ENDS as u32 {
            assert!(exits.should_recreate(process_id, before));
        }
        assert!(exits.should_recreate(900, before + MEMORY + Duration::from_secs(1)));
    }
}
