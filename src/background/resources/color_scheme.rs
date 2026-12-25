//! The color scheme (light or dark) that the active themes ask for.

use std::sync::atomic::{AtomicU8, Ordering};

use seelen_core::{
    resource::{ThemeColorScheme, ThemeId},
    state::Settings,
};

use crate::app::get_app_handle;

use super::RESOURCES;

/// Makes all the windows use the color scheme of the active theme, or the one of Windows if no
/// theme asks for one. The windows created later follow it too.
pub fn apply(settings: &Settings) {
    /// Changing it repaints every window, so it's only done when it's really another one.
    static APPLIED: AtomicU8 = AtomicU8::new(0);

    let scheme = of_active_themes(&settings.active_themes, |id| {
        RESOURCES
            .themes
            .read_sync(id, |_, theme| theme.color_scheme)
            .flatten()
    });

    let (code, theme) = match scheme {
        None => (0, None),
        Some(ThemeColorScheme::Light) => (1, Some(tauri::Theme::Light)),
        Some(ThemeColorScheme::Dark) => (2, Some(tauri::Theme::Dark)),
    };
    if APPLIED.swap(code, Ordering::AcqRel) != code {
        get_app_handle().set_theme(theme);
    }
}

/// The last theme wins, same as with the styles.
fn of_active_themes(
    active: &[ThemeId],
    scheme_of: impl Fn(&ThemeId) -> Option<ThemeColorScheme>,
) -> Option<ThemeColorScheme> {
    active.iter().rev().find_map(scheme_of)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scheme_of(id: &ThemeId) -> Option<ThemeColorScheme> {
        match id.to_string().as_str() {
            "@test/light" => Some(ThemeColorScheme::Light),
            "@test/dark" => Some(ThemeColorScheme::Dark),
            _ => None,
        }
    }

    fn resolve(active: &[&str]) -> Option<ThemeColorScheme> {
        let active: Vec<ThemeId> = active.iter().map(|id| (*id).into()).collect();
        of_active_themes(&active, scheme_of)
    }

    #[test]
    fn windows_decides_when_no_theme_asks_for_a_color_scheme() {
        assert_eq!(resolve(&[]), None);
        assert_eq!(resolve(&["@default/theme", "@test/toolbar"]), None);
    }

    #[test]
    fn the_last_theme_with_a_color_scheme_wins() {
        assert_eq!(
            resolve(&["@default/theme", "@test/dark", "@test/toolbar"]),
            Some(ThemeColorScheme::Dark)
        );
        assert_eq!(
            resolve(&["@test/dark", "@test/light"]),
            Some(ThemeColorScheme::Light)
        );
    }
}
