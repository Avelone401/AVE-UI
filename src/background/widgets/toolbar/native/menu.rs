//! The menu of the right click. It has what the one of the web bar has, for the items that are
//! drawn, and all its clicks come back on the same event.

use std::sync::{Arc, LazyLock};

use ave_native::model::plain;
use seelen_core::{
    resource::{
        Alignment, Plugin, ResourceText, WidgetId,
        context_menu::{ContextMenu, ContextMenuItem},
    },
    state::{FancyToolbarSide, SeelenWegSide, Settings, ToolbarItem2, ToolbarState},
    system_state::MonitorId,
};
use serde_json::Value;
use uuid::Uuid;

use super::model::{drawn_items, web_items};

pub const EVENT: &str = "native-toolbar::menu";

pub static MENU_ID: LazyLock<Uuid> = LazyLock::new(Uuid::new_v4);
pub static ITEMS_MENU_ID: LazyLock<Uuid> = LazyLock::new(Uuid::new_v4);
static HELPERS_MENU_ID: LazyLock<Uuid> = LazyLock::new(Uuid::new_v4);

const ITEM: &str = "item:";
const HELPER: &str = "helper:";

/// Two ways to show the same, one takes the place of the other.
const VARIANTS: [&str; 2] = ["discord", "discord-compact"];

#[derive(Debug, Clone, PartialEq)]
pub enum Click {
    /// Shows or hides an item of the drawn bar.
    Item(String, bool),
    RestoreItems,
    HideDock(bool),
    MergeDock,
    FreeMemory,
    Launch(Uuid),
    ManageHelpers,
    TaskManager,
    Settings,
}

pub fn build(
    settings: &Settings,
    items: &ToolbarState,
    plugins: &[Arc<Plugin>],
    monitor: &MonitorId,
) -> ContextMenu {
    let mut all = vec![
        submenu(
            *ITEMS_MENU_ID,
            "CgExtensionAdd",
            t!("toolbar_menu.items"),
            items_menu(settings, items, plugins),
        ),
        ContextMenuItem::Separator,
    ];
    if settings.is_widget_enabled_on_monitor(&WidgetId::known_weg(), monitor) {
        all.extend(dock_items(settings));
        all.push(ContextMenuItem::Separator);
    }
    all.extend([
        submenu(
            *HELPERS_MENU_ID,
            "LuWrench",
            t!("toolbar_menu.helpers"),
            helpers_menu(settings),
        ),
        item(
            "task_manager",
            "PiChartLineFill",
            t!("toolbar_menu.task_manager"),
        ),
        item("settings", "RiSettings4Fill", t!("toolbar_menu.settings")),
    ]);

    ContextMenu {
        identifier: *MENU_ID,
        meta: None,
        items: all,
        align_x: Some(Alignment::Center),
        align_y: Some(match settings.by_widget.fancy_toolbar.position {
            FancyToolbarSide::Bottom => Alignment::End,
            FancyToolbarSide::Top => Alignment::Start,
        }),
    }
}

fn item(key: impl Into<String>, icon: &str, label: impl Into<String>) -> ContextMenuItem {
    ContextMenuItem::Item {
        key: key.into(),
        value: None,
        icon: Some(icon.into()),
        label: label.into(),
        tooltip: None,
        callback_event: EVENT.into(),
        checked: None,
        disabled: None,
        danger: None,
        secondary_action: None,
    }
}

fn submenu(
    identifier: Uuid,
    icon: &str,
    label: impl Into<String>,
    items: Vec<ContextMenuItem>,
) -> ContextMenuItem {
    ContextMenuItem::Submenu {
        identifier,
        icon: Some(icon.into()),
        label: ResourceText::En(label.into()),
        items,
    }
}

fn items_menu(
    settings: &Settings,
    items: &ToolbarState,
    plugins: &[Arc<Plugin>],
) -> Vec<ContextMenuItem> {
    // the first one gives the name, the others are part of the same drawing
    let mut offered: Vec<(&str, &str, &str)> = drawn_items()
        .into_iter()
        .filter_map(|id| {
            let web = web_items(id);
            let plugin = plugins
                .iter()
                .find(|plugin| Some(&plugin.id.as_str()) == web.first())?;
            let name = plugin.metadata.display_name.get(&settings.language);
            Some((id, plugin.icon.as_str(), name))
        })
        .collect();
    offered.sort_by_key(|(_, _, name)| plain(name));

    let mut all = vec![
        item("restore", "TbRestore", t!("toolbar_menu.restore")),
        ContextMenuItem::Separator,
    ];
    all.extend(offered.into_iter().map(|(id, icon, name)| {
        let mut item = item(format!("{ITEM}{id}"), icon, name);
        if let ContextMenuItem::Item { checked, .. } = &mut item {
            *checked = Some(is_shown(items, id));
        }
        item
    }));
    all
}

fn dock_items(settings: &Settings) -> Vec<ContextMenuItem> {
    let dock = &settings.by_widget.weg;
    let mut all = vec![if dock.hidden {
        item("dock_show", "LuEye", t!("toolbar_menu.dock_show"))
    } else {
        item("dock_hide", "LuEyeOff", t!("toolbar_menu.dock_hide"))
    }];
    if matches!(dock.position, SeelenWegSide::Top | SeelenWegSide::Bottom) {
        all.push(item(
            "dock_merge",
            "LuPanelBottom",
            t!("toolbar_menu.dock_merge"),
        ));
    }
    all
}

fn helpers_menu(settings: &Settings) -> Vec<ContextMenuItem> {
    let mut all = vec![
        item("free_memory", "FaMemory", t!("toolbar_menu.free_memory")),
        ContextMenuItem::Separator,
    ];
    if !settings.helper_programs.is_empty() {
        let programs = settings.helper_programs.iter();
        all.extend(programs.map(|p| item(format!("{HELPER}{}", p.id), "LuPlay", &p.name)));
        all.push(ContextMenuItem::Separator);
    }
    all.push(item(
        "manage_helpers",
        "RiSettings4Fill",
        t!("toolbar_menu.manage_helpers"),
    ));
    all
}

/// From the payload of the event, `None` if the menu didn't write it.
pub fn read_click(payload: &str) -> Option<Click> {
    let payload: Value = serde_json::from_str(payload).ok()?;
    let key = payload["key"].as_str()?;
    if let Some(id) = key.strip_prefix(ITEM) {
        return Some(Click::Item(id.into(), payload["checked"].as_bool()?));
    }
    if let Some(id) = key.strip_prefix(HELPER) {
        return Some(Click::Launch(id.parse().ok()?));
    }
    Some(match key {
        "restore" => Click::RestoreItems,
        "dock_hide" => Click::HideDock(true),
        "dock_show" => Click::HideDock(false),
        "dock_merge" => Click::MergeDock,
        "free_memory" => Click::FreeMemory,
        "manage_helpers" => Click::ManageHelpers,
        "task_manager" => Click::TaskManager,
        "settings" => Click::Settings,
        _ => return None,
    })
}

pub fn is_shown(items: &ToolbarState, id: &str) -> bool {
    let web = web_items(id);
    all(items).any(|item| is_one_of(item, &web))
}

fn all(items: &ToolbarState) -> impl Iterator<Item = &ToolbarItem2> {
    let first = items.left.iter().chain(&items.center);
    first.chain(&items.right)
}

fn find<'a>(items: &'a mut ToolbarState, ids: &[&str]) -> Option<&'a mut ToolbarItem2> {
    let first = items.left.iter_mut().chain(&mut items.center);
    let mut all = first.chain(&mut items.right);
    all.find(|item| is_one_of(item, ids))
}

fn is_one_of(item: &ToolbarItem2, ids: &[&str]) -> bool {
    matches!(item, ToolbarItem2::Plugin(id) if ids.contains(&id.as_str()))
}

/// Adds the item to the end, or in the place of its other version.
pub fn set_shown(items: &ToolbarState, id: &str, shown: bool) -> ToolbarState {
    let mut items = items.clone();
    let web = web_items(id);
    if !shown {
        for group in [&mut items.left, &mut items.center, &mut items.right] {
            group.retain(|item| !is_one_of(item, &web));
        }
        return items;
    }

    let replaced = match VARIANTS.iter().find(|other| **other != id) {
        Some(other) if VARIANTS.contains(&id) => web_items(other),
        _ => Vec::new(),
    };
    for web in web {
        if all(&items).any(|item| is_one_of(item, &[web])) {
            continue;
        }
        let new = ToolbarItem2::Plugin(web.into());
        match find(&mut items, &replaced) {
            Some(place) => *place = new,
            None => items.right.push(new),
        }
    }
    items
}

#[cfg(test)]
pub fn count(items: &ToolbarState) -> usize {
    all(items).count()
}

#[cfg(test)]
mod tests {
    use seelen_core::state::{HelperProgram, ToolbarItem, by_monitor::MonitorConfiguration};
    use serde_json::json;

    use super::*;

    fn plugin(id: &str, name: &str) -> Arc<Plugin> {
        let mut plugin = Plugin {
            id: id.into(),
            ..Default::default()
        };
        plugin.metadata.display_name = ResourceText::En(name.into());
        Arc::new(plugin)
    }

    fn items(left: &[&str], right: &[&str]) -> ToolbarState {
        let list = |ids: &[&str]| {
            ids.iter()
                .map(|id| ToolbarItem2::Plugin((*id).into()))
                .collect()
        };
        ToolbarState {
            left: list(left),
            right: list(right),
            ..Default::default()
        }
    }

    fn ids(items: &[ToolbarItem2]) -> Vec<String> {
        items
            .iter()
            .map(|item| match item {
                ToolbarItem2::Plugin(id) => id.to_string(),
                ToolbarItem2::Inline(_) => "text".into(),
            })
            .collect()
    }

    /// The keys in order, with the submenus between brackets.
    fn keys(items: &[ContextMenuItem]) -> Vec<String> {
        let mut all = Vec::new();
        for item in items {
            match item {
                ContextMenuItem::Separator => all.push("-".into()),
                ContextMenuItem::Header { .. } => all.push("title".into()),
                ContextMenuItem::Item { key, checked, .. } => all.push(match checked {
                    Some(true) => format!("{key} on"),
                    Some(false) => format!("{key} off"),
                    None => key.clone(),
                }),
                ContextMenuItem::Submenu { items, .. } => {
                    all.push("[".into());
                    all.extend(keys(items));
                    all.push("]".into());
                }
            }
        }
        all
    }

    fn menu(settings: &Settings, plugins: &[Arc<Plugin>], items: &ToolbarState) -> Vec<String> {
        keys(&build(settings, items, plugins, &"screen".into()).items)
    }

    #[test]
    fn has_what_the_web_menu_has() {
        let menu = menu(
            &Settings::default(),
            &[plugin("@seelen/tb-calendar-popup", "Calendar")],
            &items(&["@seelen/tb-calendar-popup"], &[]),
        );
        assert_eq!(
            menu.join(" "),
            "[ restore - item:clock on ] - dock_hide dock_merge - \
             [ free_memory - manage_helpers ] task_manager settings"
        );
    }

    #[test]
    fn offers_the_items_that_are_drawn() {
        let plugins = [
            plugin("@seelen/tb-user-menu", "Şablon"),
            plugin("@default/focused-app", "Uygulama"),
            plugin("@default/focused-app-title", "Başlık"),
            plugin("@default/cpu-usage", "İşlemci"),
            plugin("@default/discord-voice", "discord"),
            plugin("@seelen/tb-calendar-popup", "Çalar"),
        ];
        let mine = items(&["@default/focused-app-title"], &["@default/cpu-usage"]);
        let menu = menu(&Settings::default(), &plugins, &mine);
        assert_eq!(
            menu[..menu.iter().position(|key| key == "]").unwrap()].join(" "),
            "[ restore - item:clock off item:discord off item:user off item:app on"
        );
    }

    #[test]
    fn the_dock_is_there_only_if_the_screen_has_it() {
        let mut settings = Settings::default();
        settings.by_widget.weg.hidden = true;
        settings.by_widget.weg.position = SeelenWegSide::Left;
        let plain = menu(&settings, &[], &items(&[], &[]));
        assert!(plain.contains(&"dock_show".into()));
        assert!(!plain.contains(&"dock_hide".into()) && !plain.contains(&"dock_merge".into()));

        let mut screen = MonitorConfiguration::default();
        let without = serde_json::from_value(json!({ "enabled": false })).unwrap();
        screen.by_widget.insert(WidgetId::known_weg(), without);
        settings.monitors_v3.insert("screen".into(), screen);
        let plain = menu(&settings, &[], &items(&[], &[]));
        assert!(!plain.iter().any(|key| key.starts_with("dock_")));
    }

    #[test]
    fn has_the_programs_of_the_user() {
        let id = Uuid::new_v4();
        let settings = Settings {
            helper_programs: vec![HelperProgram {
                id,
                name: "WizTree".into(),
                path: r"C:\WizTree.exe".into(),
                args: String::new(),
                elevated: false,
            }],
            ..Default::default()
        };
        let menu = menu(&settings, &[], &items(&[], &[])).join(" ");
        assert!(
            menu.contains(&format!("[ free_memory - helper:{id} - manage_helpers ]")),
            "{menu}"
        );
        let click = json!({ "key": format!("helper:{id}"), "value": null, "checked": null });
        assert_eq!(read_click(&click.to_string()), Some(Click::Launch(id)));
    }

    #[test]
    fn opens_on_the_side_of_the_screen() {
        let mut settings = Settings::default();
        let side =
            |settings: &Settings| build(settings, &items(&[], &[]), &[], &"screen".into()).align_y;
        settings.by_widget.fancy_toolbar.position = FancyToolbarSide::Bottom;
        assert_eq!(side(&settings), Some(Alignment::End));
        settings.by_widget.fancy_toolbar.position = FancyToolbarSide::Top;
        assert_eq!(side(&settings), Some(Alignment::Start));
    }

    #[test]
    fn understands_all_its_clicks() {
        let click = |key: &str, checked: Option<bool>| {
            read_click(&json!({ "key": key, "value": null, "checked": checked }).to_string())
        };
        let known = [
            ("item:clock", Some(true), Click::Item("clock".into(), true)),
            ("item:app", Some(false), Click::Item("app".into(), false)),
            ("restore", None, Click::RestoreItems),
            ("dock_hide", None, Click::HideDock(true)),
            ("dock_show", None, Click::HideDock(false)),
            ("dock_merge", None, Click::MergeDock),
            ("free_memory", None, Click::FreeMemory),
            ("manage_helpers", None, Click::ManageHelpers),
            ("task_manager", None, Click::TaskManager),
            ("settings", None, Click::Settings),
        ];
        for (key, checked, expected) in known {
            assert_eq!(click(key, checked), Some(expected), "{key}");
        }
        assert_eq!(click("item:clock", None), None);
        assert_eq!(click("helper:nothing", None), None);
        assert_eq!(click("other", None), None);
        assert_eq!(read_click("nothing"), None);
    }

    #[test]
    fn an_item_brings_and_takes_all_that_it_draws() {
        let mine = items(&["@default/focused-app-title"], &["@default/power"]);
        assert!(is_shown(&mine, "app") && is_shown(&mine, "battery"));
        assert!(!is_shown(&mine, "clock"));

        let without = set_shown(&mine, "app", false);
        assert_eq!(ids(&without.left), [""; 0]);
        assert_eq!(ids(&without.right), ["@default/power"]);

        let again = set_shown(&without, "app", true);
        assert_eq!(
            ids(&again.right),
            [
                "@default/power",
                "@default/focused-app",
                "@default/focused-app-title"
            ]
        );
        // it's there already
        assert_eq!(count(&set_shown(&again, "app", true)), count(&again));
    }

    #[test]
    fn a_version_takes_the_place_of_the_other_one() {
        let text = ToolbarItem2::Inline(Box::<ToolbarItem>::default());
        let mut mine = items(&["@default/discord-voice"], &["@default/power"]);
        mine.left.push(text);

        let changed = set_shown(&mine, "discord-compact", true);
        assert_eq!(
            ids(&changed.left),
            ["@default/discord-voice-compact", "text"]
        );
        assert_eq!(count(&changed), count(&mine));

        let back = set_shown(&changed, "discord", true);
        assert_eq!(ids(&back.left), ["@default/discord-voice", "text"]);

        let without = set_shown(&back, "discord", false);
        assert_eq!(ids(&without.left), ["text"]);
        assert_eq!(
            ids(&set_shown(&without, "discord", true).right),
            ["@default/power", "@default/discord-voice"]
        );
    }
}
