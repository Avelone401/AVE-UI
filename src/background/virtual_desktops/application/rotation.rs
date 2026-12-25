use std::time::{Duration, Instant};

/// How often a postponed change is tried again.
const POSTPONED_CHANGE_RETRY: Duration = Duration::from_secs(60);

/// Tells when the wallpapers have to change by themselves.
///
/// A change is heavy: each monitor decodes a new image, Windows gets a new wallpaper and all the
/// windows are told about the new accent color. A game loses frames with it, so the change waits
/// until the game is not in front anymore.
pub struct RotationClock {
    period_start: Instant,
    retry_at: Option<Instant>,
}

impl RotationClock {
    pub fn start(now: Instant) -> Self {
        Self {
            period_start: now,
            retry_at: None,
        }
    }

    pub fn deadline(&self, interval: Duration) -> Instant {
        let end = self.period_start + interval;
        self.retry_at.map_or(end, |retry_at| end.max(retry_at))
    }

    /// To be called when the deadline is reached, returns whether the wallpapers change now.
    pub fn finish_period(&mut self, now: Instant, is_game_in_front: bool) -> bool {
        if is_game_in_front {
            self.retry_at = Some(now + POSTPONED_CHANGE_RETRY);
            return false;
        }
        *self = Self::start(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::*;

    const FIVE_MINUTES: Duration = Duration::from_secs(300);

    /// The minutes at which the wallpapers change, with a game in front during `game`.
    fn changes_until(last_minute: u64, game: Range<u64>) -> Vec<u64> {
        let start = Instant::now();
        let mut clock = RotationClock::start(start);
        let mut changes = Vec::new();
        loop {
            let now = clock.deadline(FIVE_MINUTES);
            let minute = now.duration_since(start).as_secs() / 60;
            if minute > last_minute {
                return changes;
            }
            if clock.finish_period(now, game.contains(&minute)) {
                changes.push(minute);
            }
        }
    }

    #[test]
    fn changes_once_per_period() {
        assert_eq!(changes_until(16, 0..0), [5, 10, 15]);
    }

    #[test]
    fn waits_for_the_game_to_end() {
        assert_eq!(changes_until(40, 3..33), [33, 38]);
    }

    #[test]
    fn a_longer_interval_also_applies_to_a_postponed_change() {
        let start = Instant::now();
        let mut clock = RotationClock::start(start);
        clock.finish_period(start + FIVE_MINUTES, true);

        let one_hour = Duration::from_secs(3600);
        assert_eq!(clock.deadline(one_hour), start + one_hour);
    }
}
