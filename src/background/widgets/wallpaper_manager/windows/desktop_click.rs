//! Listens to the double clicks on the desktop.
//!
//! The system doesn't share the clicks of the other windows, but it tells when one of them
//! captures the mouse, and the desktop does it on every press. Only then the mouse is watched,
//! until the second press or until it's too late for it. Watching it all the time would add
//! work to every movement of the mouse, also while playing.

use std::{
    cell::Cell,
    sync::{LazyLock, mpsc},
};

use slu_utils::windows::Com;
use windows::{
    Win32::{
        Foundation::{LPARAM, LRESULT, POINT, WPARAM},
        System::SystemInformation::GetTickCount,
        UI::{
            Accessibility::{AccessibleObjectFromWindow, IAccessible},
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, GetDoubleClickTime, VIRTUAL_KEY, VK_LBUTTON, VK_MBUTTON,
                VK_RBUTTON,
            },
            WindowsAndMessaging::{
                CHILDID_SELF, CallNextHookEx, GetSystemMetrics, HC_ACTION, HHOOK, MSG,
                MSLLHOOKSTRUCT, MsgWaitForMultipleObjects, OBJID_CLIENT, PM_REMOVE, PeekMessageW,
                QS_ALLINPUT, SM_CXDOUBLECLK, SM_CYDOUBLECLK, SM_SWAPBUTTON, SetWindowsHookExW,
                WH_MOUSE_LL, WM_LBUTTONDOWN, WM_RBUTTONDOWN, WindowFromPoint,
            },
        },
    },
    core::Interface,
};
use windows_core::Owned;

use crate::{
    error::Result,
    platform::window::Window,
    utils::spawn_named_thread,
    virtual_desktops::WorkspaceWallpapersManager,
    widgets::wallpaper_manager::{
        desktop_click::{DoubleClick, Press, is_handled_press},
        is_changed_from_desktop,
    },
    windows_api::input::Mouse,
};

/// The position of the first press is read a moment after it, when the mouse could be moving.
const MIN_DISTANCE: i32 = 8;

static CAPTURES: LazyLock<mpsc::Sender<u32>> = LazyLock::new(|| {
    let (sender, receiver) = mpsc::channel();
    spawn_named_thread("Desktop Double Click", move || listen(receiver));
    sender
});

/// To be called for every window of the system that captures the mouse. `at` is on the clock of
/// the system (see [`Press::at`]).
pub fn on_mouse_captured(window: &Window, at: u32) {
    if is_desktop_icons(window) && is_changed_from_desktop() {
        let _ = CAPTURES.send(at);
    }
}

fn listen(captures: mpsc::Receiver<u32>) {
    let mut last_press: Option<u32> = None;
    while let Ok(at) = captures.recv() {
        if last_press.is_some_and(|last| is_handled_press(last, at)) {
            continue;
        }
        last_press = Some(at);

        let Some(first) = press_in_progress(at) else {
            continue;
        };
        match wait_for_second_press(first) {
            Ok((press, is_double_click)) => {
                last_press = Some(press.at);
                if is_double_click {
                    WorkspaceWallpapersManager::next();
                }
            }
            Err(err) => log::error!("Failed to listen to the clicks on the desktop: {err}"),
        }
    }
}

/// The press that made the desktop capture the mouse, `None` if it wasn't of the main button.
fn press_in_progress(at: u32) -> Option<Press> {
    let is_down = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(key.0 as i32) } < 0;
    // the main button isn't checked, as a tap on a touchpad could be already over
    let secondary = match are_buttons_swapped() {
        true => VK_LBUTTON,
        false => VK_RBUTTON,
    };
    if is_down(secondary) || is_down(VK_MBUTTON) {
        return None;
    }
    let position = Mouse::get_cursor_pos().ok()?;
    Some(Press {
        at,
        x: position.x,
        y: position.y,
    })
}

/// Returns the last press, and if it completed a double click on an empty spot of the desktop.
fn wait_for_second_press(mut first: Press) -> Result<(Press, bool)> {
    let rules = double_click_rules();
    loop {
        // While the mouse is watched all its events wait for this thread, that can't do anything
        // else, and the desktop can take a moment to answer.
        let is_first_on_empty_spot = std::thread::spawn(move || is_on_empty_spot(&first));
        let elapsed = unsafe { GetTickCount() }.wrapping_sub(first.at);
        let remaining = rules.max_delay.saturating_sub(elapsed);
        let second = MousePresses::listen()?.next_within(remaining);
        let is_first_on_empty_spot = is_first_on_empty_spot
            .join()
            .map_err(|_| "The spot of the press couldn't be checked")??;

        let Some(second) = second else {
            return Ok((first, false));
        };
        if rules.is_made_of(&first, &second) {
            return Ok((second, is_first_on_empty_spot && is_on_empty_spot(&second)?));
        }
        first = second;
    }
}

fn double_click_rules() -> DoubleClick {
    unsafe {
        DoubleClick {
            max_delay: GetDoubleClickTime(),
            max_distance: (
                GetSystemMetrics(SM_CXDOUBLECLK).max(MIN_DISTANCE),
                GetSystemMetrics(SM_CYDOUBLECLK).max(MIN_DISTANCE),
            ),
        }
    }
}

fn are_buttons_swapped() -> bool {
    unsafe { GetSystemMetrics(SM_SWAPBUTTON) != 0 }
}

/// List with the icons of the desktop, it covers all the monitors.
fn is_desktop_icons(window: &Window) -> bool {
    window.class() == "SysListView32"
        && window.parent().is_some_and(|view| {
            view.class() == "SHELLDLL_DefView"
                && view.parent().is_some_and(|desktop| desktop.is_desktop())
        })
}

/// If there is no window nor icon under the press.
fn is_on_empty_spot(press: &Press) -> Result<bool> {
    let window = unsafe {
        WindowFromPoint(POINT {
            x: press.x,
            y: press.y,
        })
    };
    if !is_desktop_icons(&Window::from(window)) {
        return Ok(false);
    }
    Com::run_with_context(|| unsafe {
        let mut icons = std::ptr::null_mut();
        AccessibleObjectFromWindow(window, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut icons)?;
        let icons = IAccessible::from_raw(icons);
        let item = icons.accHitTest(press.x, press.y)?;
        Ok(i32::try_from(&item).is_ok_and(|item| item == CHILDID_SELF as i32))
    })
}

thread_local! {
    static LAST_PRESS: Cell<Option<Press>> = const { Cell::new(None) };
}

/// The presses of the main button on the whole system, only received by the thread that created it.
struct MousePresses {
    _hook: Owned<HHOOK>,
}

impl MousePresses {
    fn listen() -> Result<Self> {
        LAST_PRESS.set(None);
        let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(Self::on_mouse_event), None, 0)? };
        Ok(Self {
            _hook: unsafe { Owned::new(hook) },
        })
    }

    fn next_within(&self, milliseconds: u32) -> Option<Press> {
        let start = unsafe { GetTickCount() };
        loop {
            // the system calls the hook while the thread looks for messages
            let mut msg = MSG::default();
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {}
            if let Some(press) = LAST_PRESS.take() {
                return Some(press);
            }
            let elapsed = unsafe { GetTickCount() }.wrapping_sub(start);
            let remaining = milliseconds.checked_sub(elapsed).filter(|ms| *ms > 0)?;
            unsafe { MsgWaitForMultipleObjects(None, false, remaining, QS_ALLINPUT) };
        }
    }

    unsafe extern "system" fn on_mouse_event(
        code: i32,
        message: WPARAM,
        details: LPARAM,
    ) -> LRESULT {
        let main_button = match are_buttons_swapped() {
            true => WM_RBUTTONDOWN,
            false => WM_LBUTTONDOWN,
        };
        if code == HC_ACTION as i32 && message.0 as u32 == main_button {
            let details = unsafe { &*(details.0 as *const MSLLHOOKSTRUCT) };
            LAST_PRESS.set(Some(Press {
                at: details.time,
                x: details.pt.x,
                y: details.pt.y,
            }));
        }
        unsafe { CallNextHookEx(None, code, message, details) }
    }
}
