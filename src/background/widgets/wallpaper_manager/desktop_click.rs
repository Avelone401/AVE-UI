//! Rules of the double click on an empty spot of the desktop, that changes to the next wallpaper.

/// A press of the main button of the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Press {
    /// Milliseconds on the clock of the system, that starts again from zero every 49 days.
    pub at: u32,
    pub x: i32,
    pub y: i32,
}

/// The desktop can capture the mouse more than once on the same press, always at its beginning.
const SAME_PRESS_MS: i32 = 50;

/// The captures wait while the previous press is handled, so an older one can arrive after it.
const LATE_CAPTURE_MS: i32 = 10_000;

/// If the capture of the mouse made `at` is of a press that was already handled, being `last` the
/// newest one. Both are on the clock of the system (see [`Press::at`]).
pub fn is_handled_press(last: u32, at: u32) -> bool {
    (-LATE_CAPTURE_MS..SAME_PRESS_MS).contains(&(at.wrapping_sub(last) as i32))
}

#[derive(Debug, Clone, Copy)]
pub struct DoubleClick {
    /// Longest time between both presses, in milliseconds.
    pub max_delay: u32,
    /// Farthest that the second press can be from the first one, on each axis.
    pub max_distance: (i32, i32),
}

impl DoubleClick {
    pub fn is_made_of(&self, first: &Press, second: &Press) -> bool {
        second.at.wrapping_sub(first.at) <= self.max_delay
            && (second.x - first.x).abs() <= self.max_distance.0
            && (second.y - first.y).abs() <= self.max_distance.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: DoubleClick = DoubleClick {
        max_delay: 500,
        max_distance: (8, 8),
    };

    fn press(at: u32, x: i32, y: i32) -> Press {
        Press { at, x, y }
    }

    #[test]
    fn two_quick_presses_on_the_same_place_are_a_double_click() {
        let first = press(1_000, -1020, 500);
        assert!(RULES.is_made_of(&first, &press(1_180, -1020, 500)));
        // nobody holds the mouse perfectly still
        assert!(RULES.is_made_of(&first, &press(1_500, -1012, 492)));
    }

    #[test]
    fn slow_or_distant_presses_are_two_separate_clicks() {
        let first = press(1_000, 100, 500);
        assert!(!RULES.is_made_of(&first, &press(1_501, 100, 500)));
        assert!(!RULES.is_made_of(&first, &press(1_180, 109, 500)));
        assert!(!RULES.is_made_of(&first, &press(1_180, 100, 491)));
    }

    #[test]
    fn each_press_is_handled_once() {
        assert!(is_handled_press(1_000, 1_010), "captured again");
        assert!(is_handled_press(1_400, 1_010), "older than the last one");
        assert!(!is_handled_press(1_000, 1_100));
        assert!(is_handled_press(u32::MAX - 10, 20), "the clock restarted");
    }

    #[test]
    fn a_press_after_a_month_without_them_is_a_new_one() {
        const DAY: u32 = 24 * 60 * 60 * 1_000;
        assert!(!is_handled_press(1_000, 1_000 + 30 * DAY));
    }

    #[test]
    fn it_keeps_working_when_the_clock_of_the_system_starts_again() {
        assert!(RULES.is_made_of(&press(u32::MAX - 50, 10, 10), &press(100, 10, 10)));
    }
}
