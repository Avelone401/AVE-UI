#[cfg(windows)]
mod windows;

#[cfg(windows)]
use self::windows as imp;

use std::{
    fmt::{Debug, Display},
    hash::{Hash, Hasher},
    path::PathBuf,
    sync::{
        LazyLock,
        atomic::{AtomicIsize, Ordering},
    },
};

use seelen_core::{
    rect::Rect,
    system_state::{FocusedApp, MonitorId, UserAppWindow, WindowHandle, WindowIdentity, ZOrder},
};

use crate::{
    error::{Result, ResultLogExt},
    system_modules::{apps::UserAppsManager, monitors::MonitorManager},
    utils::lock_free::TracedMutex,
};

use super::{monitor::Monitor, process::Process};

/// Shared with the service (`SvcAction`), so it lives in core.
pub use seelen_core::system_state::WindowState;

#[cfg(windows)]
pub use self::windows::WindowsWindowExt;

static DRAGGING_WINDOW: AtomicIsize = AtomicIsize::new(0);
static LAST_DRAGGED_WINDOW: AtomicIsize = AtomicIsize::new(0);
static RECT_BEFORE_DRAG: LazyLock<TracedMutex<Option<Rect>>> =
    LazyLock::new(|| TracedMutex::new(None));

/// A native top-level or child window of any application.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Window(imp::NativeWindow);

impl Window {
    pub fn get_foregrounded() -> Self {
        Self(imp::NativeWindow::get_foregrounded())
    }

    /// All the top-level windows, in z-order (topmost first).
    pub fn enumerate() -> Result<Vec<Self>> {
        Ok(imp::NativeWindow::enumerate()?
            .into_iter()
            .map(Self)
            .collect())
    }

    /// Native handle, enough to identify the window at runtime. Never persist it nor keep it for
    /// async/security sensitive work, use [`Window::id`] for those (see [`WindowHandle`]).
    #[inline]
    pub fn handle(&self) -> WindowHandle {
        self.0.handle()
    }

    /// Identity that stays unique across Seelen restarts and reboots, unlike [`Window::handle`]
    /// whose value can be reused by the OS once the window is destroyed. Use it for persisted,
    /// async or security sensitive data; at runtime prefer the cheaper [`Window::handle`].
    ///
    /// Only meaningful for live windows: a destroyed window has no process to identify it with, so
    /// only its handle is returned.
    pub fn id(&self) -> WindowIdentity {
        let hwnd = self.handle();
        let pid = self.process_id();
        if pid == 0 {
            return WindowIdentity::from_handle(hwnd);
        }
        WindowIdentity {
            handle: hwnd,
            pid,
            process_created_at: self.process().created_at().unwrap_or(0),
        }
    }

    pub fn is_electron(&self) -> bool {
        self.0.is_electron()
    }

    pub fn title(&self) -> String {
        self.0.title()
    }

    pub fn class(&self) -> String {
        self.0.class()
    }

    pub fn process_id(&self) -> u32 {
        self.0.process_id()
    }

    pub fn process(&self) -> Process {
        Process::from_id(self.process_id())
    }

    /// Process of the app shown by the window, which isn't always the one that owns the window.
    pub fn app_process(&self) -> Result<Process> {
        self.0.app_process()
    }

    pub fn exe_path(&self) -> Result<PathBuf> {
        self.process().exe_path()
    }

    pub fn app_display_name(&self) -> Result<String> {
        self.0.app_display_name()
    }

    pub fn outer_rect(&self) -> Result<Rect> {
        self.0.outer_rect()
    }

    pub fn inner_rect(&self) -> Result<Rect> {
        self.0.inner_rect()
    }

    pub fn parent(&self) -> Option<Self> {
        self.0.parent().map(Self)
    }

    pub fn owner(&self) -> Option<Self> {
        self.0.owner().map(Self)
    }

    pub fn children(&self) -> Result<Vec<Self>> {
        Ok(self.0.children()?.into_iter().map(Self).collect())
    }

    pub fn monitor(&self) -> Monitor {
        self.0.monitor()
    }

    pub fn monitor_id(&self) -> MonitorId {
        self.monitor()
            .stable_id()
            .unwrap_or_else(|_| MonitorId("null".to_string()))
    }

    pub fn snapshot(&self) -> UserAppWindow {
        self.0.snapshot()
    }

    pub fn focused_app_snapshot(&self) -> FocusedApp {
        self.0.focused_app_snapshot()
    }

    /// false if the window was already destroyed.
    pub fn is_window(&self) -> bool {
        self.0.is_window()
    }

    pub fn is_visible(&self) -> bool {
        self.0.is_visible()
    }

    pub fn is_minimized(&self) -> bool {
        self.0.is_minimized()
    }

    pub fn is_maximized(&self) -> bool {
        self.0.is_maximized()
    }

    /// Hidden by the compositor while still being visible for the window system
    /// (e.g. windows of other virtual desktops or suspended apps).
    pub fn is_cloaked(&self) -> bool {
        self.0.is_cloaked()
    }

    pub fn is_focused(&self) -> bool {
        self.0.is_focused()
    }

    /// Ignores the desktop and Seelen UI widgets.
    pub fn is_fullscreen(&self) -> bool {
        self.0.is_fullscreen()
    }

    /// Windows that are part of the desktop shell (the wallpaper and desktop icons surface).
    pub fn is_desktop(&self) -> bool {
        self.0.is_desktop()
    }

    /// read inner called doc for more info
    pub fn is_interactable_and_not_hidden(&self) -> bool {
        imp::is_interactable_window(self)
    }

    pub fn set_state(&self, state: WindowState) -> Result<()> {
        self.0.set_state(state)
    }

    /// Like [`Window::set_state`] but without waiting for the window to process it.
    pub fn set_state_async(&self, state: WindowState) -> Result<()> {
        self.0.set_state_async(state)
    }

    /// Moves and resizes the window without changing its z-order nor activating it.
    pub fn set_rect(&self, rect: &Rect) -> Result<()> {
        self.0.set_rect(rect)
    }

    /// Changes the z-order of the window without moving nor activating it.
    pub fn set_z_order(&self, order: ZOrder) -> Result<()> {
        self.0.set_z_order(order)
    }

    /// Places the window just below `other` in the z-order, without activating it.
    pub fn place_below(&self, other: &Window) -> Result<()> {
        self.0.place_below(&other.0)
    }

    /// Asks the window to close, as if the user clicked its close button.
    pub fn close(&self) -> Result<()> {
        self.0.close()
    }

    /// The user can resize the window by dragging its borders.
    pub fn is_resizable(&self) -> bool {
        self.0.is_resizable()
    }

    /// The window stays above every window that is not always on top.
    pub fn is_always_on_top(&self) -> bool {
        self.0.is_always_on_top()
    }

    /// UAC prompt waiting on the taskbar, unminimizing it opens the prompt.
    pub fn is_uac_prompt(&self) -> bool {
        self.0.is_uac_prompt()
    }

    /// Shows the window over the others without activating it. Unlike [`Self::focus`] it leaves the
    /// input of the focused app alone, so something that is being dragged from it isn't dropped.
    pub fn raise(&self) -> Result<()> {
        if self.is_minimized() {
            self.keep_monitor_on_restore().log_error();
            self.0.set_state_async(WindowState::ShownNoActivate)?;
        }
        self.0.raise()
    }

    /// Restores a minimized window on the monitor where the user left it.
    pub fn unminimize(&self) -> Result<()> {
        if self.is_minimized() {
            // on failure the window is still restored, on the monitor picked by the OS
            self.keep_monitor_on_restore().log_error();
            self.0.unminimize()?;
        }
        Ok(())
    }

    /// The OS restores a maximized window on the monitor of its unmaximized rect, which is not the
    /// one where it was maximized if the app (or a shortcut) moved the window while maximized.
    fn keep_monitor_on_restore(&self) -> Result<()> {
        let Some(rect) = self.0.rect_behind_maximized()? else {
            return Ok(());
        };
        let Some(monitor_id) = UserAppsManager::instance().monitor_of(self.handle()) else {
            return Ok(());
        };
        let monitors = MonitorManager::instance().get_cached_data();
        // the monitor could have been disconnected while the window was minimized
        let Some(monitor) = monitors.iter().find(|m| m.id == monitor_id) else {
            return Ok(());
        };
        if let Some(rect) = moved_to_monitor(&rect, &monitor.rect, monitors.iter().map(|m| &m.rect))
        {
            self.0.set_rect_behind_maximized(&rect)?;
        }
        Ok(())
    }

    pub fn focus(&self) -> Result<()> {
        if self.is_minimized() {
            return Ok(());
        }
        self.0.focus()
    }

    pub fn is_dragging(&self) -> bool {
        DRAGGING_WINDOW.load(Ordering::SeqCst) == self.handle()
    }

    pub fn is_last_dragged(&self) -> bool {
        LAST_DRAGGED_WINDOW.load(Ordering::SeqCst) == self.handle()
    }

    pub fn set_dragging(&self, dragging: bool) {
        if dragging {
            DRAGGING_WINDOW.store(self.handle(), Ordering::SeqCst);
            LAST_DRAGGED_WINDOW.store(self.handle(), Ordering::SeqCst);
            *RECT_BEFORE_DRAG.lock() = self.inner_rect().ok();
        } else {
            DRAGGING_WINDOW.store(0, Ordering::SeqCst);
            // the rect is not cleaned up, so it can still be used on drag end
        }
    }

    /// if dragging returns the rect of the window before dragging
    /// otherwise returns the current rect
    pub fn get_rect_before_dragging(&self) -> Result<Rect> {
        if self.is_dragging() || self.is_last_dragged() {
            let guard = RECT_BEFORE_DRAG.lock();
            if let Some(rect) = guard.as_ref() {
                return Ok(rect.clone());
            }
        }
        self.inner_rect()
    }
}

/// Restores a window from a value previously returned by [`Window::handle`].
impl From<WindowHandle> for Window {
    fn from(handle: WindowHandle) -> Self {
        Self(imp::NativeWindow::from(handle))
    }
}

/// Resolves an identity (e.g. received from a widget or loaded from disk), failing if the window
/// was destroyed or its handle now belongs to another window. Handle-only identities (sent or
/// stored by older versions) can't be validated and are trusted.
///
/// There is no infallible conversion on purpose: for a trusted identity of a live window (e.g. one
/// tracked by Seelen) use its handle instead, `Window::from(identity.hwnd)`.
impl TryFrom<&WindowIdentity> for Window {
    type Error = crate::error::AppError;

    fn try_from(identity: &WindowIdentity) -> Result<Self> {
        let window = Self::from(identity.handle);
        if !window.is_window() {
            return Err("the window no longer exists".into());
        }
        if !identity.is_handle_only() && window.id() != *identity {
            return Err("the window handle now belongs to another window".into());
        }
        Ok(window)
    }
}

impl Hash for Window {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.handle().hash(state);
    }
}

impl Debug for Window {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(&self.0, f)
    }
}

impl Display for Window {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&self.0, f)
    }
}

/// The rect moved to the same place of the `target` monitor, shrunk if it doesn't fit there.
/// `None` if most of the rect is already on `target`.
fn moved_to_monitor<'a>(
    rect: &Rect,
    target: &Rect,
    monitors: impl Iterator<Item = &'a Rect>,
) -> Option<Rect> {
    let area_on = |monitor: &Rect| {
        rect.intersection(monitor)
            .map_or(0, |r| i64::from(r.width()) * i64::from(r.height()))
    };
    let current = monitors
        .filter(|monitor| area_on(monitor) > 0)
        .max_by_key(|monitor| area_on(monitor));
    if current == Some(target) {
        return None;
    }

    // a rect out of every monitor goes to the corner of the target
    let origin = current.map_or(rect.position(), Rect::position);
    let width = rect.width().min(target.width());
    let height = rect.height().min(target.height());
    let left = target.left + rect.left - origin.x;
    let top = target.top + rect.top - origin.y;
    let left = left.min(target.right - width).max(target.left);
    let top = top.min(target.bottom - height).max(target.top);
    Some(Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRIMARY: Rect = rect(0, 0, 1920, 1080);
    /// On the left, slightly lower than the primary one.
    const LEFT: Rect = rect(-1920, 3, 0, 1083);
    const SMALL: Rect = rect(1920, 0, 2720, 600);

    const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    fn moved(rect: Rect, target: &Rect) -> Option<Rect> {
        moved_to_monitor(&rect, target, [&PRIMARY, &LEFT, &SMALL].into_iter())
    }

    #[test]
    fn keeps_a_rect_that_already_is_on_the_monitor() {
        assert_eq!(moved(rect(300, 200, 1000, 600), &PRIMARY), None);
        assert_eq!(moved(rect(-1620, 203, -920, 603), &LEFT), None);
        // most of it is on the left one
        assert_eq!(moved(rect(-600, 200, 100, 600), &LEFT), None);
    }

    #[test]
    fn moves_the_rect_to_the_same_place_of_the_other_monitor() {
        assert_eq!(
            moved(rect(300, 200, 1000, 600), &LEFT),
            Some(rect(-1620, 203, -920, 603))
        );
        assert_eq!(
            moved(rect(-1620, 203, -920, 603), &PRIMARY),
            Some(rect(300, 200, 1000, 600))
        );
    }

    #[test]
    fn fits_the_rect_in_a_smaller_monitor() {
        assert_eq!(
            moved(rect(1000, 500, 1900, 1000), &SMALL),
            Some(rect(1920, 100, 2720, 600))
        );
    }

    #[test]
    fn brings_back_a_rect_that_is_out_of_every_monitor() {
        assert_eq!(
            moved(rect(5000, 5000, 5700, 5400), &LEFT),
            Some(rect(-1920, 3, -1220, 403))
        );
    }
}
