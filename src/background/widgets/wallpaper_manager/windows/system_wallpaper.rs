//! What the system shows as wallpaper while it manages them.

use std::path::PathBuf;

use slu_utils::windows::{Com, WindowsString};
use windows::{
    Win32::{
        System::Registry::{HKEY, REG_NOTIFY_CHANGE_LAST_SET, RegNotifyChangeKeyValue},
        UI::Shell::{DesktopWallpaper, IDesktopWallpaper},
    },
    core::PWSTR,
};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_NOTIFY},
};

use crate::{
    error::{Result, ResultLogExt},
    utils::spawn_named_thread,
};

const DESKTOP_KEY: &str = r"Control Panel\Desktop";

/// If the system already takes its accent color from the wallpaper on its own.
pub fn is_accent_automatic() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(DESKTOP_KEY)
        .and_then(|key| key.get_value::<u32, _>("AutoColorization"))
        .is_ok_and(|enabled| enabled != 0)
}

/// Calls back after every change of the wallpaper, also the ones of the slideshow of the system.
pub fn on_wallpaper_change(callback: impl Fn() + Send + 'static) {
    // the thread sleeps until the system changes one of its settings of the desktop
    spawn_named_thread("Wallpaper Listener", move || {
        watch_desktop_settings(callback).log_error();
    });
}

fn watch_desktop_settings(callback: impl Fn()) -> Result<()> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(DESKTOP_KEY, KEY_NOTIFY)?;
    let handle = HKEY(key.raw_handle() as _);
    loop {
        unsafe {
            RegNotifyChangeKeyValue(handle, false, REG_NOTIFY_CHANGE_LAST_SET, None, false).ok()?
        };
        callback();
    }
}

/// The picture on the primary monitor, `None` if there is only a color.
pub fn primary_wallpaper() -> Result<Option<PathBuf>> {
    Com::run_with_context(|| {
        let api: IDesktopWallpaper = Com::create_instance(&DesktopWallpaper)?;
        for index in 0..unsafe { api.GetMonitorDevicePathCount()? } {
            let monitor = take_string(unsafe { api.GetMonitorDevicePathAt(index)? });
            let monitor = WindowsString::from_str(&monitor);
            // it fails for the monitors that are known but not attached
            let Ok(area) = (unsafe { api.GetMonitorRECT(monitor.as_pcwstr()) }) else {
                continue;
            };
            // the coordinates of the screen start on the primary monitor
            if area.left == 0 && area.top == 0 && area.right > 0 {
                let path = take_string(unsafe { api.GetWallpaper(monitor.as_pcwstr())? });
                return Ok((!path.is_empty()).then(|| path.into()));
            }
        }
        Ok(None)
    })
}

/// Reads and frees a string made by the system.
fn take_string(value: PWSTR) -> String {
    if value.is_null() {
        return String::new();
    }
    let text = unsafe { value.to_string() }.unwrap_or_default();
    Com::task_mem_free(value.0 as _);
    text
}
