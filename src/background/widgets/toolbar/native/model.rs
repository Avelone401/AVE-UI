//! From what AVE UI knows to what the bar shows. Nothing here asks Windows for anything.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use ave_looks::Look;
use ave_native::model::{App, Discord, IconSource, Notice, Popup, Sound, Tray};
use seelen_core::{
    resource::ThemeId,
    state::{Settings, ToolbarItem2, ToolbarState},
    system_state::{
        Battery, DiscordStatus, DiscordVoice, FocusedApp, MediaDevice, Memory, MonitorId,
        SysTrayIcon, SystemLanguage, UserAppWindow,
    },
};
use serde_json::{Value, json};

/// The items of the web bar, and which one is each of them on the drawn bar.
const ITEMS: [(&str, &str); 22] = [
    ("@seelen/tb-user-menu", "user"),
    ("@default/user-menu-compact", "user"),
    ("@default/focused-app", "app"),
    ("@default/focused-app-title", "app"),
    ("@seelen/tb-calendar-popup", "clock"),
    ("@default/calendar-popup-compact", "clock"),
    ("@seelen/tb-system-tray", "tray"),
    ("@seelen/tb-keyboard-selector", "keyboard"),
    ("@default/keyboard-selector-compact", "keyboard"),
    ("@seelen/tb-bluetooth-popup", "bluetooth"),
    ("@seelen/tb-network-popup", "network"),
    ("@seelen/tb-media-popup", "sound"),
    ("@default/media-spectrum", "wave"),
    ("@default/discord-voice", "discord"),
    ("@default/discord-voice-compact", "discord-compact"),
    ("@default/memory-usage", "memory"),
    ("@default/memory-usage-compact", "memory"),
    ("@default/power", "battery"),
    ("@default/power-compact", "battery"),
    ("@seelen/tb-notifications", "notifications"),
    ("@seelen/tb-quick-settings", "quick"),
    ("@seelen/tb-power-menu", "power"),
];

/// The items that the drawn bar has.
pub fn drawn_items() -> Vec<&'static str> {
    let mut all = ITEMS.map(|(_, id)| id).to_vec();
    all.dedup();
    all
}

/// The items of the web bar that are drawn as this one.
pub fn web_items(id: &str) -> Vec<&'static str> {
    let mine = ITEMS.iter().filter(|(_, drawn)| *drawn == id);
    mine.map(|(web, _)| *web).collect()
}

/// Icons of Windows for the sound, the network and the battery. The bar has its own.
const IGNORED_TRAY_ICONS: [&str; 3] = [
    "7820ae73-23e3-4229-82c1-e41cb67d5b9c",
    "7820ae74-23e3-4229-82c1-e41cb67d5b9c",
    "7820ae75-23e3-4229-82c1-e41cb67d5b9c",
];

/// Between the parts of the name of a picture, no file can have it on its name.
const SEPARATOR: char = '|';

/// The settings that the bar reads, with the items that the user has on it.
pub fn settings(all: &Settings, items: &ToolbarState) -> Value {
    let mine: HashSet<String> = [&items.left, &items.center, &items.right]
        .into_iter()
        .flatten()
        .filter_map(|item| match item {
            ToolbarItem2::Plugin(id) => Some(id.to_string()),
            ToolbarItem2::Inline(_) => None,
        })
        .collect();

    let mut shown = serde_json::Map::new();
    for (plugin, id) in ITEMS {
        if mine.contains(plugin) || !shown.contains_key(id) {
            shown.insert(id.into(), mine.contains(plugin).into());
        }
    }

    let bar = &all.by_widget.fancy_toolbar;
    json!({
        "dateFormat": all.date_format,
        "secondsOnHover": all.seconds_on_hover,
        "byWidget": {
            "@seelen/fancy-toolbar": {
                "itemSize": bar.item_size,
                // the drawn bar has no margin, but the dock counts on the height of the web bar
                "padding": bar.padding + bar.margin,
                "position": bar.position,
            },
        },
        "ave": { "bar": shown },
    })
}

/// The last theme that the bar can wear. Without one, only the web bar has the right colors.
pub fn look(themes: &[ThemeId]) -> Option<&'static Look> {
    let ids = themes.iter().rev().map(ToString::to_string);
    ids.filter(|id| id.starts_with("@ave/"))
        .find_map(|id| ave_looks::find(&id))
}

/// The start of the language, and of its layout when there's more than one to choose from.
pub fn language(languages: &[SystemLanguage]) -> String {
    let active = languages
        .iter()
        .find(|l| l.keyboard_layouts.iter().any(|k| k.active))
        .or(languages.first());
    let Some(language) = active else {
        return "!?".into();
    };

    let name: String = language
        .native_name
        .chars()
        .take(3)
        .filter(|c| !['(', ')', ' '].contains(c))
        .collect();
    let name = name.to_uppercase();

    let layouts = &language.keyboard_layouts;
    match layouts.iter().find(|k| k.active).or(layouts.first()) {
        Some(layout) if layouts.len() > 1 => {
            format!("{name} - {}", layout_initials(&layout.display_name))
        }
        _ => name,
    }
}

fn layout_initials(name: &str) -> String {
    let words: Vec<&str> = name.split([' ', '-', '(', ')']).collect();
    let initials: String = match words[..] {
        [word] => word.chars().take(3).collect(),
        _ => words
            .iter()
            .filter_map(|word| word.chars().next())
            .collect(),
    };
    initials.to_uppercase()
}

/// Percentage and whether it's charging, `None` without batteries.
pub fn battery(batteries: &[Battery], is_plugged: bool) -> Option<(u8, bool)> {
    if batteries.is_empty() {
        return None;
    }
    let all: f32 = batteries.iter().map(|b| b.percentage).sum();
    let percentage = (all / batteries.len() as f32).round().clamp(0.0, 100.0);
    let is_charging = is_plugged || batteries.iter().any(|b| b.state == "charging");
    Some((percentage as u8, is_charging))
}

/// Used and total. Rounded like the bar writes it, so it isn't drawn again for the same text.
pub fn memory(memory: &Memory) -> (f32, f32) {
    let gigabytes = |bytes: u64| (bytes as f32 / (1024.0 * 1024.0 * 1024.0)).round();
    let used = memory.total.saturating_sub(memory.free);
    (gigabytes(used), gigabytes(memory.total))
}

/// Only the one in use, the popup is the one that shows the others.
pub fn sounds(outputs: &[MediaDevice]) -> Vec<Sound> {
    let in_use = outputs.iter().filter(|device| device.is_default_multimedia);
    in_use
        .map(|device| Sound {
            id: device.id.clone(),
            name: device.name.clone(),
            volume: (device.volume * 100.0).round() / 100.0,
            muted: device.muted,
            main: true,
            ..Default::default()
        })
        .collect()
}

/// The icons that the user wants to see on the bar, the other ones are on the popup.
pub fn tray(icons: &[SysTrayIcon]) -> Vec<Tray> {
    let is_of_windows = |icon: &SysTrayIcon| {
        let guid = icon.guid.as_ref().map(ToString::to_string);
        guid.is_some_and(|guid| IGNORED_TRAY_ICONS.contains(&&*guid))
    };
    icons
        .iter()
        .filter(|icon| icon.is_visible && icon.is_promoted && !is_of_windows(icon))
        .filter_map(|icon| {
            let picture = Icon::Picture {
                path: icon.icon_path.clone()?,
                is_glyph: icon.is_glyph,
            };
            Some(Tray {
                id: icon.session_id.clone(),
                name: icon.tooltip.clone(),
                icon: icon_source(&picture, icon.icon_image_hash.as_deref().unwrap_or("")),
                pinned: true,
            })
        })
        .collect()
}

/// `None` while Discord is closed, like the web item.
pub fn discord(voice: &DiscordVoice, icon: IconSource) -> Option<Discord> {
    let (connected, asking) = match voice.status {
        DiscordStatus::Closed => return None,
        DiscordStatus::Connected => (true, false),
        DiscordStatus::AskingPermission => (false, true),
        DiscordStatus::NoApplication | DiscordStatus::NoPermission => (false, false),
    };
    Some(Discord {
        connected,
        asking,
        error: voice.error.clone(),
        icon,
        channel: voice.channel.clone(),
        muted: voice.muted,
        deafened: voice.deafened,
        speaking: voice.speaking,
    })
}

/// The app and the title of its window.
pub fn focused(app: &FocusedApp) -> (App, String) {
    let icon = Icon::App {
        umid: app.umid.clone(),
        path: app.exe.clone(),
    };
    let shown = App {
        name: app.name.clone(),
        icon: icon_source(&icon, ""),
        windows: Vec::new(),
        pinned: false,
    };
    (shown, app.title.clone())
}

/// The bar only counts them, the popup is the one that reads them.
pub fn notices(count: usize) -> Vec<Notice> {
    let notice = Notice {
        id: String::new(),
        app: String::new(),
        icon: IconSource::File(String::new()),
        ago: String::new(),
        title: String::new(),
        body: String::new(),
        buttons: Vec::new(),
        reply: None,
    };
    vec![notice; count]
}

/// Same rule as the web bar: under a window that takes the whole screen, but not while the start
/// menu is open over it.
pub fn is_covered(
    monitor: &MonitorId,
    windows: &[UserAppWindow],
    is_start_menu_open: bool,
) -> bool {
    let on_top = windows
        .iter()
        .filter(|window| window.monitor == *monitor && !window.is_iconic)
        .max_by_key(|window| window.last_foreground_at);
    !is_start_menu_open && on_top.is_some_and(|window| window.is_fullscreen)
}

/// The widget that opens over the bar.
pub fn popup_widget(popup: Popup) -> &'static str {
    match popup {
        Popup::Start => "@seelen/apps-menu",
        Popup::Media => "@seelen/media-popup",
        Popup::Calendar => "@seelen/calendar-popup",
        Popup::Power => "@seelen/power-menu",
        Popup::Tray => "@seelen/system-tray",
        Popup::Network => "@seelen/network-popup",
        Popup::Bluetooth => "@seelen/bluetooth-popup",
        Popup::Notifications => "@seelen/notifications",
        Popup::Quick => "@seelen/quick-settings",
        Popup::User => "@seelen/user-menu",
        Popup::Keyboard => "@seelen/keyboard-selector",
    }
}

/// How to find an icon, `ave_native` only gives it back to know what to draw.
#[derive(Debug, Clone, PartialEq)]
pub enum Icon {
    App {
        umid: Option<String>,
        path: Option<PathBuf>,
    },
    /// A picture made by AVE UI. The ones with a single color take the one of the text.
    Picture { path: PathBuf, is_glyph: bool },
}

/// The bar keeps the icons by their source, so it has to have all that changes the picture.
pub fn icon_source(icon: &Icon, version: &str) -> IconSource {
    match icon {
        Icon::App { umid, path } => {
            let umid = umid.as_deref().unwrap_or("");
            let path = path.as_deref().unwrap_or(Path::new("")).display();
            IconSource::App(format!("{umid}{SEPARATOR}{path}{SEPARATOR}{version}"))
        }
        Icon::Picture { path, is_glyph } => IconSource::File(format!(
            "{is_glyph}{SEPARATOR}{}{SEPARATOR}{version}",
            path.display()
        )),
    }
}

pub fn read_icon_source(source: &IconSource) -> Icon {
    let (IconSource::App(text) | IconSource::File(text)) = source;
    let mut parts = text.splitn(3, SEPARATOR);
    let (first, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    match source {
        IconSource::App(_) => Icon::App {
            umid: (!first.is_empty()).then(|| first.to_owned()),
            path: (!path.is_empty()).then(|| path.into()),
        },
        IconSource::File(_) => Icon::Picture {
            path: path.into(),
            is_glyph: first == "true",
        },
    }
}

#[cfg(test)]
mod tests {
    use ave_native::{
        model::{Model, Shape},
        popups,
    };
    use seelen_core::{
        state::FancyToolbarSide,
        system_state::{
            KeyboardLayout, MediaDeviceType, ProcessInformation, WindowAttention, WindowIdentity,
        },
    };

    use super::*;

    fn items(left: &[&str], center: &[&str], right: &[&str]) -> ToolbarState {
        let plugins = |ids: &[&str]| {
            ids.iter()
                .map(|id| ToolbarItem2::Plugin((*id).into()))
                .collect()
        };
        ToolbarState {
            is_reorder_disabled: false,
            left: plugins(left),
            center: plugins(center),
            right: plugins(right),
        }
    }

    fn shown(items: &ToolbarState) -> Vec<&'static str> {
        let model = Model {
            settings: settings(&Settings::default(), items),
            ..Default::default()
        };
        let all = popups::BAR_ITEMS.iter().map(|(id, _)| *id);
        all.filter(|id| popups::shows(&model, id)).collect()
    }

    #[test]
    fn shows_only_the_items_that_the_user_has() {
        assert!(shown(&ToolbarState::default()).is_empty());
        let mine = items(
            &["@seelen/tb-user-menu", "@default/focused-app-title"],
            &["@seelen/tb-calendar-popup"],
            &[
                "@default/discord-voice-compact",
                "@default/power",
                "@someone/other",
            ],
        );
        assert_eq!(
            shown(&mine),
            ["user", "app", "clock", "discord-compact", "battery"]
        );

        let compact = items(
            &["@default/user-menu-compact"],
            &["@default/calendar-popup-compact"],
            &[
                "@default/keyboard-selector-compact",
                "@default/memory-usage-compact",
                "@default/power-compact",
            ],
        );
        assert_eq!(
            shown(&compact),
            ["user", "clock", "keyboard", "memory", "battery"]
        );
    }

    #[test]
    fn every_item_of_the_drawn_bar_has_its_web_one() {
        let known = popups::BAR_ITEMS.map(|(id, _)| id);
        assert!(
            ITEMS
                .iter()
                .all(|(_, id)| known.contains(id) && !id.is_empty())
        );
        assert!(
            known
                .iter()
                .all(|id| ITEMS.iter().any(|(_, mine)| mine == id))
        );
    }

    #[test]
    fn has_the_size_and_the_clock_of_the_web_bar() {
        let mut all = Settings {
            date_format: "HH:mm".into(),
            seconds_on_hover: false,
            ..Default::default()
        };
        let bar = &mut all.by_widget.fancy_toolbar;
        (bar.item_size, bar.padding, bar.margin) = (18, 6, 3);
        bar.position = FancyToolbarSide::Bottom;
        let height = bar.total_size() as f32;

        let model = Model {
            settings: settings(&all, &ToolbarState::default()),
            ..Default::default()
        };
        let shape = Shape::read(&model.settings);
        assert_eq!((shape.bar(), shape.bar_item), (height, 18.0));
        assert!(shape.bar_bottom);
        assert_eq!(model.settings["dateFormat"], "HH:mm");
        assert_eq!(model.clock_with_seconds(), None);
    }

    #[test]
    fn wears_the_last_theme_that_it_knows() {
        let worn = |ids: &[&str]| {
            let ids: Vec<ThemeId> = ids.iter().map(|id| (*id).into()).collect();
            look(&ids).map(|look| look.id)
        };
        assert_eq!(worn(&["@default/theme", "@ave/koyu"]), Some("koyu"));
        assert_eq!(worn(&["@ave/koyu", "@ave/tetos"]), Some("tetos"));
        assert_eq!(worn(&["@ave/koyu", "@someone/theme"]), Some("koyu"));
        assert_eq!(worn(&["@default/theme"]), None);
    }

    fn keyboard(name: &str, active: bool) -> KeyboardLayout {
        KeyboardLayout {
            id: name.into(),
            handle: name.into(),
            display_name: name.into(),
            active,
        }
    }

    fn spoken(native_name: &str, keyboard_layouts: Vec<KeyboardLayout>) -> SystemLanguage {
        SystemLanguage {
            id: native_name.into(),
            code: String::new(),
            name: native_name.into(),
            native_name: native_name.into(),
            keyboard_layouts,
        }
    }

    #[test]
    fn writes_the_language_like_the_web_bar() {
        let turkish = || spoken("Türkçe (Türkiye)", vec![keyboard("Türkçe Q", false)]);
        let english = spoken(
            "English (United States)",
            vec![
                keyboard("US", false),
                keyboard("United Kingdom (Extended)", true),
            ],
        );
        assert_eq!(language(&[turkish()]), "TÜR");
        assert_eq!(language(&[turkish(), english]), "ENG - UKE");
        assert_eq!(language(&[]), "!?");
    }

    fn cell(percentage: f32, state: &str) -> Battery {
        Battery {
            vendor: None,
            model: None,
            serial_number: None,
            technology: String::new(),
            state: state.into(),
            capacity: 100.0,
            temperature: None,
            percentage,
            cycle_count: None,
            smart_charging: false,
            energy: 0.0,
            energy_full: 0.0,
            energy_full_design: 0.0,
            energy_rate: 0.0,
            voltage: 0.0,
            time_to_full: None,
            time_to_empty: None,
        }
    }

    #[test]
    fn reads_all_the_batteries_as_one() {
        let two = [cell(80.4, "discharging"), cell(60.0, "discharging")];
        assert_eq!(battery(&two, false), Some((70, false)));
        assert_eq!(battery(&[cell(55.0, "charging")], false), Some((55, true)));
        assert_eq!(battery(&[cell(55.0, "full")], true), Some((55, true)));
        assert_eq!(battery(&[], true), None);
    }

    #[test]
    fn the_memory_only_changes_with_its_text() {
        let gb = 1024 * 1024 * 1024;
        let used = |free: u64| {
            memory(&Memory {
                total: 16 * gb - gb / 4,
                free,
                ..Default::default()
            })
        };
        assert_eq!(used(8 * gb), (8.0, 16.0));
        assert_eq!(used(8 * gb + 1_000_000), (8.0, 16.0));
        assert_eq!(used(6 * gb), (10.0, 16.0));
    }

    fn speakers(id: &str, is_default: bool) -> MediaDevice {
        MediaDevice {
            id: id.into(),
            name: format!("Speakers {id}"),
            r#type: MediaDeviceType::Output,
            is_default_multimedia: is_default,
            is_default_communications: false,
            sessions: Vec::new(),
            volume: 0.5,
            muted: true,
        }
    }

    #[test]
    fn has_the_sound_of_the_speakers_in_use() {
        let model = Model {
            sounds: sounds(&[speakers("a", false), speakers("b", true)]),
            ..Default::default()
        };
        let sound = model.sound(false).unwrap();
        assert_eq!(
            (&*sound.id, &*sound.name, sound.volume, sound.muted),
            ("b", "Speakers b", 0.5, true)
        );
    }

    fn tray_icon(id: &str) -> SysTrayIcon {
        SysTrayIcon {
            session_id: id.into(),
            key: None,
            executable_path: r"C:\app.exe".into(),
            uid: None,
            window_handle: None,
            guid: None,
            tooltip: format!("{id} tooltip"),
            icon_handle: None,
            icon_path: Some(r"C:\icons\a.png".into()),
            icon_image_hash: Some("1".into()),
            is_glyph: false,
            callback_message: None,
            version: None,
            is_visible: true,
            is_promoted: true,
            is_blinking: false,
        }
    }

    #[test]
    fn shows_the_tray_icons_that_the_user_put_on_the_bar() {
        let mut hidden = tray_icon("hidden");
        hidden.is_visible = false;
        let mut on_the_popup = tray_icon("on the popup");
        on_the_popup.is_promoted = false;
        let mut battery = tray_icon("battery");
        battery.guid = Some(IGNORED_TRAY_ICONS[2].parse().unwrap());
        let mut without_picture = tray_icon("without picture");
        without_picture.icon_path = None;

        let icons = [
            hidden,
            tray_icon("mine"),
            on_the_popup,
            battery,
            without_picture,
        ];
        let shown = tray(&icons);
        let ids: Vec<_> = shown.iter().map(|t| (&*t.id, &*t.name, t.pinned)).collect();
        assert_eq!(ids, [("mine", "mine tooltip", true)]);
    }

    #[test]
    fn a_tray_icon_that_changes_its_picture_is_drawn_again() {
        let before = tray_icon("mine");
        let mut after = before.clone();
        after.icon_image_hash = Some("2".into());
        let icon = |icon: SysTrayIcon| tray(&[icon])[0].icon.clone();
        assert_ne!(icon(before), icon(after.clone()));

        after.is_glyph = true;
        assert_eq!(
            read_icon_source(&icon(after)),
            Icon::Picture {
                path: r"C:\icons\a.png".into(),
                is_glyph: true
            }
        );
    }

    fn voice(status: DiscordStatus) -> DiscordVoice {
        DiscordVoice {
            status,
            channel: Some("Sohbet".into()),
            speaking: true,
            ..Default::default()
        }
    }

    #[test]
    fn follows_discord_like_the_web_item() {
        let icon = || IconSource::File("discord".into());
        let read = |status| discord(&voice(status), icon());
        assert_eq!(read(DiscordStatus::Closed), None);

        let on = read(DiscordStatus::Connected).unwrap();
        assert_eq!(
            (on.connected, on.asking, on.channel.as_deref(), on.speaking),
            (true, false, Some("Sohbet"), true)
        );
        let asking = read(DiscordStatus::AskingPermission).unwrap();
        assert_eq!((asking.connected, asking.asking), (false, true));
        for status in [DiscordStatus::NoApplication, DiscordStatus::NoPermission] {
            let off = read(status).unwrap();
            assert_eq!((off.connected, off.asking), (false, false));
        }
    }

    fn focused_app(umid: Option<&str>) -> FocusedApp {
        let id = WindowIdentity::from_handle(7);
        #[allow(deprecated)]
        FocusedApp {
            id,
            owner_id: id,
            hwnd: id,
            owner_hwnd: id,
            monitor: MonitorId("left".into()),
            title: "Yazı.txt".into(),
            class: String::new(),
            name: "Not Defteri".into(),
            exe: Some(r"C:\Windows\notepad.exe".into()),
            umid: umid.map(Into::into),
            is_maximized: false,
            is_fullscreened: false,
            rect: None,
        }
    }

    #[test]
    fn names_the_app_in_use_and_knows_how_to_find_its_icon() {
        for umid in [None, Some("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App")] {
            let (app, title) = focused(&focused_app(umid));
            assert_eq!((&*app.name, &*title), ("Not Defteri", "Yazı.txt"));
            assert_eq!(
                read_icon_source(&app.icon),
                Icon::App {
                    umid: umid.map(Into::into),
                    path: Some(r"C:\Windows\notepad.exe".into())
                }
            );
        }
    }

    #[test]
    fn counts_the_notifications() {
        assert_eq!((notices(0).len(), notices(3).len()), (0, 3));
    }

    fn window(monitor: &str, is_fullscreen: bool, last_foreground_at: i64) -> UserAppWindow {
        let id = WindowIdentity::from_handle(100);
        UserAppWindow {
            id,
            #[allow(deprecated)]
            hwnd: id,
            monitor: MonitorId(monitor.to_string()),
            title: String::new(),
            app_name: String::new(),
            is_zoomed: false,
            is_iconic: false,
            is_fullscreen,
            umid: None,
            process: ProcessInformation { id: 1, path: None },
            prevent_pinning: false,
            relaunch: None,
            rect: None,
            last_foreground_at,
            attention: WindowAttention::None,
            badge_icon_path: None,
            badge_updated_at: 0,
            badge_value: None,
        }
    }

    #[test]
    fn leaves_the_screen_to_a_game() {
        let left = MonitorId("left".into());
        let game = window("left", true, 20);
        assert!(!is_covered(&left, &[], false));
        assert!(is_covered(
            &left,
            &[window("left", false, 10), game.clone()],
            false
        ));
        // the start menu opens over the game
        assert!(!is_covered(&left, std::slice::from_ref(&game), true));
        // other window is in front of the game
        assert!(!is_covered(
            &left,
            &[game.clone(), window("left", false, 30)],
            false
        ));
        // the game is on the other screen
        assert!(!is_covered(
            &MonitorId("right".into()),
            std::slice::from_ref(&game),
            false
        ));
        // it was minimized
        let minimized = UserAppWindow {
            is_iconic: true,
            ..game
        };
        assert!(!is_covered(&left, &[minimized], false));
    }

    #[test]
    fn every_popup_is_a_widget() {
        let all = [
            Popup::Start,
            Popup::Media,
            Popup::Calendar,
            Popup::Power,
            Popup::Tray,
            Popup::Network,
            Popup::Bluetooth,
            Popup::Notifications,
            Popup::Quick,
            Popup::User,
            Popup::Keyboard,
        ];
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("static/widgets");
        let ids: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .flatten()
            .filter_map(|dir| std::fs::read_to_string(dir.path().join("metadata.yml")).ok())
            .filter_map(|text| {
                text.lines()
                    .find_map(|l| l.strip_prefix("id:").map(str::to_owned))
            })
            .map(|id| id.trim().trim_matches(['"', '\'']).to_owned())
            .collect();
        for popup in all {
            let widget = popup_widget(popup);
            assert!(ids.iter().any(|id| id == widget), "{popup:?}: {widget:?}");
        }
    }
}
