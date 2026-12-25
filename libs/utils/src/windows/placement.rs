use std::mem;

use windows::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::{
        GetWindowPlacement, SW_SHOWMINIMIZED, SW_SHOWMINNOACTIVE, SetWindowPlacement,
        WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED,
    },
};

/// Rect that a minimized window will take once it is restored and then unmaximized, `None` if it
/// won't be maximized when restored.
///
/// Windows maximizes the restored window on the monitor of this rect, even if the window was
/// maximized on another one.
pub fn get_rect_behind_maximized(hwnd: isize) -> windows::core::Result<Option<RECT>> {
    let placement = get_placement(HWND(hwnd as _))?;
    Ok(placement
        .flags
        .contains(WPF_RESTORETOMAXIMIZED)
        .then_some(placement.rcNormalPosition))
}

/// Changes the rect of [`get_rect_behind_maximized`], the window stays minimized. Does nothing if
/// the window was restored in the meantime.
pub fn set_rect_behind_maximized(hwnd: isize, rect: RECT) -> windows::core::Result<()> {
    let hwnd = HWND(hwnd as _);
    let mut placement = get_placement(hwnd)?;
    if placement.showCmd != SW_SHOWMINIMIZED.0 as u32 {
        return Ok(());
    }
    placement.rcNormalPosition = rect;
    // the state of a minimized window is `SW_SHOWMINIMIZED`, but setting it activates the window
    placement.showCmd = SW_SHOWMINNOACTIVE.0 as u32;
    unsafe { SetWindowPlacement(hwnd, &placement) }
}

fn get_placement(hwnd: HWND) -> windows::core::Result<WINDOWPLACEMENT> {
    let mut placement = WINDOWPLACEMENT {
        length: mem::size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe { GetWindowPlacement(hwnd, &mut placement)? };
    Ok(placement)
}
