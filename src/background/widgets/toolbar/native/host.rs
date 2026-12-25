//! Host bridge that runs the opt-in Rust (Direct2D) thin toolbar inside AVE UI.
//!
//! Disabled by default (`fancyToolbar.native = false`). Falls back cleanly to the web toolbar if:
//! - the setting is off,
//! - the dock is merged with the toolbar (`replaceToolbar = true`),
//! - the active theme is not an `@ave/*` look,
//! - the last start crashed while the native bar was active (`Trial` guard), or
//! - creating the native host thread fails.

use std::{
    sync::{
        Arc, LazyLock, Once, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

use ave_looks::Look;
use ave_native::{
    host::{Backend, Handle, Host, Part, Screen},
    model::{Action, IconSource, Menu, Model, Screenful, Wave},
};
use seelen_core::{
    Point,
    resource::{Alignment, Plugin, WidgetId, WidgetTriggerPayload},
    state::{FancyToolbarSide, SeelenWegSide, ToolbarState},
    system_state::{MonitorId, PhysicalMonitor},
};
use slu_ipc::messages::SvcAction;
use slu_utils::windows::{AppBarData, AppBarEdge as NativeEdge};
use tauri::Listener;
use windows::{
    Win32::{
        Foundation::{HWND, RECT, SIZE},
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmap, IWICImagingFactory,
            WICBitmapCacheOnLoad, WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom,
            WICBitmapUsePremultipliedAlpha, WICDecodeMetadataCacheOnLoad,
        },
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        },
        UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY},
    },
    core::HSTRING,
};

use crate::{
    app::{emit_to_webviews, get_app_handle},
    cli::ServicePipe,
    error::ResultLogExt,
    platform::shell,
    resources::RESOURCES,
    state::{AppSettings, FULL_STATE, StateEvent, StateManager, TOOLBAR_ITEMS_MANAGER},
    system_modules::{
        apps::UserAppsManager, bluetooth::BluetoothManager, discord::DiscordManager,
        languages::LanguageManager, media_devices::MediaDevicesManager,
        media_waveform::WaveformManager, monitors::MonitorManager, network::NetworkManager,
        notifications::NotificationManager, power::PowerManager, system_info::SystemInfo,
        system_tray::SystemTrayManager, user::UserManager,
    },
    tauri_handlers::Handlers,
    utils::{constants::SEELEN_COMMON, lock_free::TracedMutex, spawn_named_thread},
    widgets::{show_settings, show_settings_at, weg::SeelenWeg},
};

use super::{
    icons,
    menu::{self, Click},
    model::{self, Icon},
    trial::Trial,
};

/// How long a crash after the start still makes the next one use the web bar.
const TRIAL_TIME: Duration = Duration::from_secs(20);

type BarTarget = (MonitorId, Screen, f64);

struct NativeBarRuntime {
    handle: Handle,
    look_id: String,
    monitors: Vec<(MonitorId, RECT, FancyToolbarSide, i32)>,
    bars: Vec<RegisteredBar>,
}

struct RegisteredBar {
    hwnd: isize,
    rect: RECT,
    edge: NativeEdge,
}

static RUNTIME: LazyLock<TracedMutex<Option<NativeBarRuntime>>> =
    LazyLock::new(|| TracedMutex::new(None));
static TRIAL_ALLOWED: OnceLock<bool> = OnceLock::new();
static ACTIVE_TRIAL: LazyLock<TracedMutex<Option<Trial>>> =
    LazyLock::new(|| TracedMutex::new(None));
static SUSPENDED: AtomicBool = AtomicBool::new(false);
static SUBSCRIBED: Once = Once::new();
static MENU_TARGET: &str = "native-toolbar";

/// Returns `true` when the native Rust bar is actively handling `@seelen/fancy-toolbar`.
pub fn sync(state: &AppSettings) -> bool {
    let Some((look, targets)) = select_targets(state) else {
        stop();
        return false;
    };

    if !trial_allowed() {
        log::warn!("Native toolbar skipped for this start after a previous crash.");
        stop();
        return false;
    }

    ensure_subscriptions();

    let side = state.settings.by_widget.fancy_toolbar.position;
    let total_size = state.settings.by_widget.fancy_toolbar.total_size() as i32;
    let desired_monitors: Vec<(MonitorId, RECT, FancyToolbarSide, i32)> = targets
        .iter()
        .map(|(id, screen, scale)| {
            (
                id.clone(),
                screen.area,
                side,
                (total_size as f64 * *scale) as i32,
            )
        })
        .collect();

    let (existing_handle, needs_look_change, needs_rebuild) = {
        let guard = RUNTIME.lock();
        match guard.as_ref() {
            Some(rt) => (
                Some(rt.handle.clone()),
                rt.look_id != look.id,
                rt.monitors != desired_monitors,
            ),
            None => (None, false, false),
        }
    };

    if let Some(handle) = existing_handle {
        if needs_look_change {
            let look_id = look.id;
            handle.run(move |host| host.set_look(look_id));
            if let Some(rt) = RUNTIME.lock().as_mut() {
                rt.look_id = look_id.to_owned();
            }
        }
        if needs_rebuild {
            let parts: Vec<(Part, Screen)> =
                targets.iter().map(|(_, s, _)| (Part::Bar, *s)).collect();
            let (tx, rx) = mpsc::channel();
            let suspended = SUSPENDED.load(Ordering::Acquire);
            handle.run(move |host| {
                if let Err(err) = host.rebuild(&parts) {
                    log::error!("Failed to rebuild native toolbar: {err:?}");
                    let _ = tx.send(Vec::new());
                    return;
                }
                let windows: Vec<(isize, RECT)> = host
                    .windows()
                    .into_iter()
                    .filter(|(part, _, _)| *part == Part::Bar)
                    .map(|(_, screen, hwnd)| {
                        if suspended {
                            host.hide(hwnd, true);
                        }
                        (hwnd.0 as isize, screen.area)
                    })
                    .collect();
                let _ = tx.send(windows);
            });
            if let Ok(windows) = rx.recv_timeout(Duration::from_secs(3)) {
                let old_bars = RUNTIME
                    .lock()
                    .as_mut()
                    .map(|rt| {
                        rt.monitors = desired_monitors;
                        std::mem::take(&mut rt.bars)
                    })
                    .unwrap_or_default();
                unregister_bars(old_bars);
                let new_bars = register_bars(&windows, side, &targets);
                if let Some(rt) = RUNTIME.lock().as_mut() {
                    rt.bars = new_bars;
                }
            }
        } else {
            handle.wake();
        }
        return true;
    }

    start(look, targets, desired_monitors, side)
}

/// Hides or restores native bar windows when Game Mode suspends/resumes widgets.
pub fn set_suspended(suspended: bool) {
    SUSPENDED.store(suspended, Ordering::Release);
    let handle = RUNTIME.lock().as_ref().map(|rt| rt.handle.clone());
    if let Some(handle) = handle {
        handle.run(move |host| {
            for (part, _, hwnd) in host.windows() {
                if part == Part::Bar {
                    host.hide(hwnd, suspended);
                }
            }
        });
    }
}

fn stop() {
    let runtime = RUNTIME.lock().take();
    if let Some(rt) = runtime {
        unregister_bars(rt.bars);
        rt.handle.run(Host::quit);
    }
}

fn trial_allowed() -> bool {
    *TRIAL_ALLOWED.get_or_init(|| {
        let trial_file = SEELEN_COMMON.app_data_dir().join("native-toolbar.trial");
        match Trial::begin(trial_file) {
            Some(trial) => {
                *ACTIVE_TRIAL.lock() = Some(trial);
                true
            }
            None => false,
        }
    })
}

fn end_trial_later() {
    if let Some(trial) = ACTIVE_TRIAL.lock().take() {
        trial.end_after(TRIAL_TIME);
    }
}

fn start(
    look: &'static Look,
    targets: Vec<BarTarget>,
    desired_monitors: Vec<(MonitorId, RECT, FancyToolbarSide, i32)>,
    side: FancyToolbarSide,
) -> bool {
    let (tx, rx) = mpsc::channel();
    let look_copy = *look;
    let initial_screens: Vec<Screen> = targets.iter().map(|(_, s, _)| *s).collect();
    let assets = SEELEN_COMMON.app_data_dir().join("native-assets");

    spawn_named_thread("NativeToolbar", move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut host = match Host::new(look_copy, assets, false, Box::new(AveUiBackend::new())) {
            Ok(host) => host,
            Err(err) => {
                let _ = tx.send(Err(format!("Host::new failed: {err:?}")));
                return;
            }
        };

        for screen in initial_screens {
            if let Err(err) = host.add_part(Part::Bar, screen) {
                let _ = tx.send(Err(format!("add_part failed: {err:?}")));
                return;
            }
        }

        let windows: Vec<(isize, RECT)> = host
            .windows()
            .into_iter()
            .filter(|(part, _, _)| *part == Part::Bar)
            .map(|(_, screen, hwnd)| {
                if SUSPENDED.load(Ordering::Acquire) {
                    host.hide(hwnd, true);
                }
                (hwnd.0 as isize, screen.area)
            })
            .collect();

        let _ = tx.send(Ok((host.handle(), windows)));
        if let Err(err) = host.run_loop(None) {
            log::error!("Native toolbar loop ended with error: {err:?}");
        }
    });

    match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(Ok((handle, windows))) => {
            end_trial_later();
            let bars = register_bars(&windows, side, &targets);
            *RUNTIME.lock() = Some(NativeBarRuntime {
                handle,
                look_id: look.id.to_owned(),
                monitors: desired_monitors,
                bars,
            });
            log::info!(
                "Native Rust toolbar started with look '{}' on {} monitor(s).",
                look.id,
                targets.len()
            );
            true
        }
        Ok(Err(err)) => {
            log::error!("Native Rust toolbar failed to start, falling back to web bar: {err}");
            false
        }
        Err(_) => {
            log::error!("Native Rust toolbar timed out during startup, falling back to web bar.");
            false
        }
    }
}

fn bar_rect(area: RECT, side: FancyToolbarSide, height: i32) -> RECT {
    match side {
        FancyToolbarSide::Top => RECT {
            left: area.left,
            top: area.top,
            right: area.right,
            bottom: area.top + height,
        },
        FancyToolbarSide::Bottom => RECT {
            left: area.left,
            top: area.bottom - height,
            right: area.right,
            bottom: area.bottom,
        },
    }
}

fn register_bars(
    windows: &[(isize, RECT)],
    side: FancyToolbarSide,
    targets: &[BarTarget],
) -> Vec<RegisteredBar> {
    let total_size = FULL_STATE
        .load()
        .settings
        .by_widget
        .fancy_toolbar
        .total_size() as i32;
    let edge = match side {
        FancyToolbarSide::Top => NativeEdge::Top,
        FancyToolbarSide::Bottom => NativeEdge::Bottom,
    };

    windows
        .iter()
        .map(|(hwnd, area)| {
            let scale = targets
                .iter()
                .find(|(_, s, _)| s.area == *area)
                .map(|(_, _, scale)| *scale)
                .unwrap_or(1.0);
            let height = (total_size as f64 * scale) as i32;
            let rect = bar_rect(*area, side, height);
            let app_bar = AppBarData::from_handle(HWND(*hwnd as _))
                .with_rect(rect)
                .with_edge(edge);
            let _ = app_bar.register();
            app_bar.set_pos();
            RegisteredBar {
                hwnd: *hwnd,
                rect,
                edge,
            }
        })
        .collect()
}

fn unregister_bars(bars: Vec<RegisteredBar>) {
    for bar in bars {
        let app_bar = AppBarData::from_handle(HWND(bar.hwnd as _))
            .with_rect(bar.rect)
            .with_edge(bar.edge);
        app_bar.remove();
    }
}

fn select_targets(state: &AppSettings) -> Option<(&'static Look, Vec<BarTarget>)> {
    let monitors = MonitorManager::instance().get_cached_data();
    select_targets_from(state, &monitors)
}

fn select_targets_from(
    state: &AppSettings,
    monitors: &[PhysicalMonitor],
) -> Option<(&'static Look, Vec<BarTarget>)> {
    if !state.settings.by_widget.fancy_toolbar.native {
        return None;
    }
    if !state.is_widget_enabled(&WidgetId::known_toolbar()) {
        return None;
    }
    let look = model::look(&state.settings.active_themes)?;
    let targets: Vec<BarTarget> = monitors
        .iter()
        .filter(|m| state.is_widget_enable_on_monitor(&WidgetId::known_toolbar(), &m.id))
        .map(|m| {
            let screen = Screen {
                area: RECT {
                    left: m.rect.left,
                    top: m.rect.top,
                    right: m.rect.right,
                    bottom: m.rect.bottom,
                },
                primary: m.is_primary,
                zoom: m.scale_factor as f32,
            };
            (m.id.clone(), screen, m.scale_factor)
        })
        .collect();
    if targets.is_empty() {
        return None;
    }
    Some((look, targets))
}

fn wake_if_running() {
    let handle = RUNTIME.lock().as_ref().map(|rt| rt.handle.clone());
    if let Some(handle) = handle {
        handle.wake();
    }
}

fn ensure_subscriptions() {
    SUBSCRIBED.call_once(|| {
        StateManager::subscribe(|event| {
            if matches!(
                event,
                StateEvent::SettingsChanged { .. }
                    | StateEvent::PerformanceModeChanged { .. }
                    | StateEvent::GameModeChanged { .. }
            ) {
                wake_if_running();
            }
        });
        MonitorManager::subscribe(|_| wake_if_running());
        PowerManager::subscribe(|_| wake_if_running());
        UserAppsManager::subscribe(|_| wake_if_running());
        MediaDevicesManager::subscribe(|_| wake_if_running());
        NotificationManager::subscribe(|_| wake_if_running());
        SystemTrayManager::subscribe(|_| wake_if_running());
        LanguageManager::subscribe(|_| wake_if_running());
        DiscordManager::subscribe(|_| wake_if_running());
        NetworkManager::subscribe(|_| wake_if_running());
        BluetoothManager::subscribe(|_| wake_if_running());
        SystemInfo::subscribe(|_| wake_if_running());
        WaveformManager::subscribe(|event| {
            if let crate::system_modules::media_waveform::WaveformEvent::Spectrum(spectrum) = event
            {
                let handle = RUNTIME.lock().as_ref().map(|rt| rt.handle.clone());
                if let Some(handle) = handle {
                    let wave: Option<Wave> = if spectrum.bands.is_empty() {
                        None
                    } else {
                        let mut bands = [0u8; 24];
                        for (i, slot) in bands.iter_mut().enumerate() {
                            let idx = i * spectrum.bands.len() / 24;
                            *slot = spectrum.bands.get(idx).copied().unwrap_or(0);
                        }
                        Some(bands)
                    };
                    handle.wave(wave);
                }
            }
        });

        get_app_handle().listen_any(menu::EVENT, |event| {
            if let Some(click) = menu::read_click(event.payload()) {
                handle_menu_click(click);
            }
        });
    });
}

fn handle_menu_click(click: Click) {
    match click {
        Click::Item(id, checked) => {
            let updated = menu::set_shown(&TOOLBAR_ITEMS_MANAGER.get(), &id, checked);
            if let Ok(saved) = TOOLBAR_ITEMS_MANAGER.write(updated) {
                emit_to_webviews("toolbar::items-changed", &saved);
                wake_if_running();
            }
        }
        Click::RestoreItems => {
            let mut items: ToolbarState = crate::state::initial_toolbar_items();
            items.sanitize();
            if let Ok(saved) = TOOLBAR_ITEMS_MANAGER.write(items) {
                emit_to_webviews("toolbar::items-changed", &saved);
                wake_if_running();
            }
        }
        Click::HideDock(hidden) => {
            SeelenWeg::update_settings(|dock| dock.hidden = hidden).log_error();
        }
        Click::MergeDock => {
            SeelenWeg::update_settings(|dock| {
                if matches!(dock.position, SeelenWegSide::Top | SeelenWegSide::Bottom) {
                    dock.replace_toolbar = true;
                }
            })
            .log_error();
        }
        Click::FreeMemory => {
            std::thread::spawn(|| {
                ServicePipe::request(SvcAction::FreeUnusedMemory).log_error();
            });
        }
        Click::Launch(id) => {
            let program = FULL_STATE
                .load()
                .settings
                .helper_programs
                .iter()
                .find(|p| p.id == id)
                .cloned();
            if let Some(program) = program {
                shell::open(&program.path.to_string_lossy()).log_error();
            }
        }
        Click::ManageHelpers => {
            show_settings_at("/helpers").log_error();
        }
        Click::TaskManager => {
            shell::open("Taskmgr.exe").log_error();
        }
        Click::Settings => {
            show_settings().log_error();
        }
    }
}

struct AveUiBackend {
    images: Option<IWICImagingFactory>,
}

impl AveUiBackend {
    fn new() -> Self {
        let images =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok() };
        Self { images }
    }
}

impl Backend for AveUiBackend {
    fn refresh(&mut self, model: &mut Model) {
        let state = FULL_STATE.load();
        let items = TOOLBAR_ITEMS_MANAGER.get();
        model.settings = model::settings(&state.settings, &items);
        if let Some(look) = model::look(&state.settings.active_themes) {
            model.look = look.id.to_owned();
        }

        let user = UserManager::instance().user();
        model.user = user.name;
        model.email = user.email.unwrap_or_default();

        let focused = UserAppsManager::instance().focused_app();
        model.focused = (!focused.name.is_empty() || !focused.title.is_empty())
            .then(|| model::focused(&focused));

        let languages = LanguageManager::instance().languages();
        model.language = model::language(&languages);

        let power = PowerManager::instance();
        model.battery = model::battery(&power.batteries(), power.status().ac_line_status == 1);

        model.memory = model::memory(&SystemInfo::instance().memory());
        model.sounds = model::sounds(&MediaDevicesManager::instance().outputs());
        model.tray = model::tray(&SystemTrayManager::instance().icons());

        let discord_icon = IconSource::File(String::new());
        model.discord = model::discord(&DiscordManager::instance().voice(), discord_icon);
        model.notices = model::notices(NotificationManager::instance().notifications().len());

        model.connected = NetworkManager::instance().has_internet().unwrap_or(false);
        let _ = BluetoothManager::instance().devices();

        // Sync visibility against fullscreen apps on each monitor
        if !SUSPENDED.load(Ordering::Acquire) {
            let windows = Handlers::get_user_app_windows();
            let runtime_info = RUNTIME.lock().as_ref().map(|rt| {
                (
                    rt.handle.clone(),
                    rt.monitors
                        .iter()
                        .map(|(id, area, _, _)| (id.clone(), *area))
                        .collect::<Vec<_>>(),
                )
            });
            if let Some((handle, monitors)) = runtime_info {
                handle.run(move |host| {
                    for (part, screen, hwnd) in host.windows() {
                        if part != Part::Bar {
                            continue;
                        }
                        if let Some((monitor_id, _)) =
                            monitors.iter().find(|(_, area)| *area == screen.area)
                        {
                            let covered = model::is_covered(monitor_id, &windows, false);
                            host.hide(hwnd, covered);
                        }
                    }
                });
            }
        }
    }

    fn run(&mut self, _action: &Action, _model: &mut Model) {}

    fn open(&mut self, action: &Action, at: (i32, i32), _model: &Model) -> bool {
        match action {
            Action::Toggle(popup, _) => {
                let state = FULL_STATE.load();
                let mut payload = WidgetTriggerPayload::new(model::popup_widget(*popup).into());
                payload.desired_position = Some(Point { x: at.0, y: at.1 });
                payload.align_x = Some(Alignment::Center);
                payload.align_y = Some(match state.settings.by_widget.fancy_toolbar.position {
                    FancyToolbarSide::Top => Alignment::Start,
                    FancyToolbarSide::Bottom => Alignment::End,
                });
                std::thread::spawn(move || {
                    Handlers::trigger_widget(payload).log_error();
                });
                true
            }
            Action::Menu(Menu::Bar, _) => {
                let state = FULL_STATE.load();
                let items = TOOLBAR_ITEMS_MANAGER.get();
                let mut plugins: Vec<Arc<Plugin>> = Vec::new();
                RESOURCES.plugins.iter_sync(|_, p| {
                    plugins.push(p.clone());
                    true
                });
                let monitor = monitor_at(at.0, at.1);
                let built = menu::build(&state.settings, &items, &plugins, &monitor);

                let mut payload = WidgetTriggerPayload::new("@seelen/context-menu".into());
                payload.instance_id = Some(built.identifier);
                payload.align_x = built.align_x;
                payload.align_y = built.align_y;
                payload.desired_position = Some(Point { x: at.0, y: at.1 });
                if let Ok(menu_val) = serde_json::to_value(built) {
                    payload.add_custom_arg("menu", menu_val);
                    payload.add_custom_arg("owner", serde_json::json!(MENU_TARGET));
                    payload.add_custom_arg("forwardTo", serde_json::json!(MENU_TARGET));
                    std::thread::spawn(move || {
                        Handlers::trigger_widget(payload).log_error();
                    });
                }
                true
            }
            Action::Show(Screenful::Settings) => {
                std::thread::spawn(|| {
                    show_settings().log_error();
                });
                true
            }
            _ => false,
        }
    }

    fn icon(&self, source: &IconSource, size: i32) -> Option<IWICBitmap> {
        let images = self.images.as_ref()?;
        match model::read_icon_source(source) {
            Icon::Picture { path, .. } => load_image_bitmap(images, &path),
            Icon::App { umid, path } => {
                let state = FULL_STATE.load();
                let mut packs = Vec::new();
                RESOURCES.icon_packs.iter_sync(|_, p| {
                    packs.push(p.clone());
                    true
                });
                if let Some(sys) = RESOURCES.system_icon_pack.lock().clone() {
                    packs.push(sys);
                }
                let active = icons::active(&packs, &state.settings.active_icon_packs);
                if let Some(found) = icons::find(&active, umid.as_deref(), path.as_deref(), true)
                    && let Some(bmp) = load_image_bitmap(images, &found)
                {
                    return Some(bmp);
                }
                let exe = path?;
                load_shell_icon(images, &exe, size)
            }
        }
    }
}

fn monitor_at(x: i32, y: i32) -> MonitorId {
    let monitors = MonitorManager::instance().get_cached_data();
    monitors
        .iter()
        .find(|m| x >= m.rect.left && x < m.rect.right && y >= m.rect.top && y < m.rect.bottom)
        .or_else(|| monitors.iter().find(|m| m.is_primary))
        .or_else(|| monitors.first())
        .map(|m| m.id.clone())
        .unwrap_or_default()
}

fn load_image_bitmap(images: &IWICImagingFactory, path: &std::path::Path) -> Option<IWICBitmap> {
    unsafe {
        let decoder = images
            .CreateDecoderFromFilename(
                &HSTRING::from(path.as_os_str()),
                None,
                windows::Win32::Foundation::GENERIC_READ,
                WICDecodeMetadataCacheOnLoad,
            )
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let converter = images.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;
        images
            .CreateBitmapFromSource(&converter, WICBitmapCacheOnLoad)
            .ok()
    }
}

fn load_shell_icon(
    images: &IWICImagingFactory,
    path: &std::path::Path,
    size: i32,
) -> Option<IWICBitmap> {
    unsafe {
        let item: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None).ok()?;
        let image = item
            .GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY)
            .ok()?;
        let bitmap = images.CreateBitmapFromHBITMAP(
            image,
            Default::default(),
            WICBitmapUsePremultipliedAlpha,
        );
        let _ = windows::Win32::Graphics::Gdi::DeleteObject(image.into());
        bitmap.ok()
    }
}

#[cfg(test)]
mod tests {
    use seelen_core::Rect;

    use super::*;

    fn sample_monitor() -> PhysicalMonitor {
        PhysicalMonitor {
            id: MonitorId("primary".into()),
            name: "Main".into(),
            rect: Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            scale_factor: 1.0,
            is_primary: true,
            hdr: None,
            brightness: None,
        }
    }

    #[test]
    fn native_bar_is_opt_in_and_respects_merge_and_theme() {
        let monitors = [sample_monitor()];
        let mut settings = seelen_core::state::Settings {
            active_themes: vec!["@default/theme".into(), "@ave/koyu".into()],
            ..Default::default()
        };

        // Default is false (opt-in)
        assert!(!settings.by_widget.fancy_toolbar.native);
        assert!(
            select_targets_from(
                &AppSettings {
                    settings: settings.clone()
                },
                &monitors
            )
            .is_none()
        );

        // Opt-in enabled with AVE theme and separate bars
        settings.by_widget.fancy_toolbar.native = true;
        settings.by_widget.weg.replace_toolbar = false;
        assert!(
            select_targets_from(
                &AppSettings {
                    settings: settings.clone()
                },
                &monitors
            )
            .is_some()
        );

        // Merged bar disables native toolbar
        settings.by_widget.weg.replace_toolbar = true;
        assert!(
            select_targets_from(
                &AppSettings {
                    settings: settings.clone()
                },
                &monitors
            )
            .is_none()
        );

        // Non-AVE theme falls back to web toolbar
        settings.by_widget.weg.replace_toolbar = false;
        settings.active_themes = vec!["@default/theme".into()];
        assert!(select_targets_from(&AppSettings { settings }, &monitors).is_none());
    }
}
