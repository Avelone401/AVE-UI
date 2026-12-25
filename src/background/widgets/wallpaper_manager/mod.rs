mod accent;
pub mod cli;
mod desktop_click;
pub mod handlers;
mod system_accent;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
use self::windows as imp;

use seelen_core::resource::WidgetId;

use crate::{
    error::{Result, ResultLogExt},
    platform::window::Window,
    state::{AppSettings, FULL_STATE},
};

pub use imp::on_mouse_captured;
pub use system_accent::sync_accent;

/// Places the wallpaper widget window below the desktop icons, covering the whole virtual screen.
/// Falls back to a regular window at the bottom when the OS desktop layer can't be used.
fn attach_to_desktop(window: &Window) -> Result<()> {
    imp::attach_to_desktop(window)
}

/// If a double click on the desktop goes to the next wallpaper.
fn is_changed_from_desktop() -> bool {
    FULL_STATE
        .load()
        .settings
        .by_widget
        .wall
        .change_from_desktop
}

/// Adds the entry to the menu of the desktop, or removes it, as the settings say. The system
/// already adds its own one while it manages the wallpapers.
pub fn sync_desktop_menu(state: &AppSettings) {
    let is_needed = state.is_widget_enabled(&WidgetId::known_wall())
        && state.settings.by_widget.wall.change_from_desktop;
    let label = is_needed.then(|| t!("wallpaper.next"));
    imp::set_desktop_menu_entry(label.as_deref()).log_error();
}

/// The entry does nothing while the app is closed.
pub fn remove_desktop_menu_entry() {
    imp::set_desktop_menu_entry(None).log_error();
}
