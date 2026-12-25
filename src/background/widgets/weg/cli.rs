pub use slu_ipc::commands::WegCli;
use slu_ipc::commands::WegCommand;
use std::{path::Path, sync::LazyLock};

use itertools::Itertools;
use regex::Regex;
use seelen_core::{
    state::{WegItem, WegItemData},
    system_state::{Relaunch, RelaunchArguments, UserAppWindow},
};

use crate::{
    error::Result,
    platform::{
        shell,
        window::{Window, WindowState},
    },
    state::WEG_ITEMS_MANAGER,
    system_modules::apps::UserAppsManager,
    widgets::weg::SeelenWeg,
};

/// Mirrors `getWindowsForItem` from the frontend (`itemWindows.ts`).
///
/// note: on update of this function check src\ui\svelte\weg\state\itemWindows.ts both should work the same
fn get_windows_for_item<'a>(
    item: &WegItemData,
    interactables: &'a [UserAppWindow],
) -> Vec<&'a UserAppWindow> {
    interactables
        .iter()
        .filter(|w| belongs_to_item(item, w.umid.as_deref(), w.process.path.as_deref()))
        .collect()
}

/// A window with an app id only belongs to the item with that id, the others to the one of their program.
fn belongs_to_item(item: &WegItemData, umid: Option<&str>, program: Option<&Path>) -> bool {
    if umid.is_some() {
        return item.umid.as_deref() == umid;
    }
    let Some(program) = program else {
        return false;
    };

    let relaunch = item.relaunch.as_ref();
    let programs = [
        Some(item.path.to_string_lossy().into_owned()),
        relaunch.map(|relaunch| relaunch.command.clone()),
        relaunch.and_then(started_by_updater),
    ];
    let program = program_of(&program.to_string_lossy());
    !program.is_empty()
        && programs
            .iter()
            .flatten()
            .any(|path| program_of(path) == program)
}

/// The program without the folder of its version. The apps that update themselves live in another
/// folder after each update, while what was pinned is an older one or the launcher next to them.
fn program_of(path: &str) -> String {
    /// `app-1.0.9275`, `4.41.98` or `current`, the products with a year or a number on their name are others.
    static VERSION_FOLDER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(current|(app-)?\d+(\.\d+)+)$").unwrap());
    /// The same but with a name of its own, as the `phoenix-2.0.102170` of Discord.
    static NAMED_VERSION_FOLDER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^([a-z]+)-\d+(\.\d+)+$").unwrap());

    let path = path.to_lowercase();
    let mut parts: Vec<&str> = path.split('\\').collect();
    if let [.., app, folder, program] = parts[..] {
        let at = parts.len() - 2;
        let name = NAMED_VERSION_FOLDER
            .captures(folder)
            .and_then(|found| found.get(1))
            .map(|name| name.as_str());
        let is_program_of_folder = program.strip_suffix(".exe") == Some(app);
        if VERSION_FOLDER.is_match(folder) || (name.is_some() && is_program_of_folder) {
            parts.remove(at);
        } else if let Some(name) = name {
            // different programs can be next to each other: `alpha-1.0` and `beta-1.0`
            parts[at] = name;
        }
    }
    parts.join("\\")
}

/// Some apps are pinned by their updater: `Update.exe --processStart app.exe`.
fn started_by_updater(relaunch: &Relaunch) -> Option<String> {
    static PROCESS_START: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)--processStart"?\s+(?:"([^"]+)"|(\S+))"#).unwrap());

    let args = match relaunch.args.as_ref()? {
        RelaunchArguments::String(args) => args.clone(),
        RelaunchArguments::Array(args) => args.iter().map(|arg| format!("\"{arg}\"")).join(" "),
    };
    let found = PROCESS_START.captures(&args)?;
    let program = found.get(1).or_else(|| found.get(2))?.as_str();
    let folder = relaunch.command.rfind('\\').map_or(0, |last| last + 1);
    Some(format!("{}{program}", &relaunch.command[..folder]))
}

pub fn process(cmd: WegCli) -> Result<()> {
    match cmd.subcommand {
        WegCommand::ForegroundOrRunApp { index } => foreground_or_run_app(index),
        WegCommand::ToggleVisibility => {
            SeelenWeg::update_settings(|dock| dock.hidden = !dock.hidden)
        }
    }
}

fn foreground_or_run_app(index: usize) -> Result<()> {
    let weg_items = WEG_ITEMS_MANAGER.get();

    let all_items: Vec<&WegItem> = weg_items
        .left
        .iter()
        .chain(weg_items.center.iter())
        .chain(weg_items.right.iter())
        .filter(|item| matches!(item, WegItem::AppOrFile(_)))
        .collect();

    if all_items.len() <= index {
        return Ok(());
    }

    let WegItem::AppOrFile(inner_data) = all_items[index] else {
        return Ok(());
    };

    let interactables = UserAppsManager::instance().interactable_windows.to_vec();
    let windows = get_windows_for_item(inner_data, &interactables);

    if windows.is_empty() {
        let command = inner_data
            .relaunch
            .as_ref()
            .map(|r| r.command.clone())
            .unwrap_or_else(|| inner_data.path.to_string_lossy().to_string());
        let args = inner_data
            .relaunch
            .as_ref()
            .and_then(|r| r.args.as_ref())
            .map(|a| a.to_string());
        let working_dir = inner_data
            .relaunch
            .as_ref()
            .and_then(|r| r.working_dir.clone());
        shell::execute(&command, args.as_deref(), working_dir.as_deref(), false)?;
    } else {
        let focused = windows
            .iter()
            .find(|w| Window::from(w.id.handle).is_focused());
        if let Some(w) = focused {
            Window::from(w.id.handle).set_state_async(WindowState::Minimized)?;
        } else if let Some(w) = windows.first() {
            let window = Window::from(w.id.handle);
            if window.is_window() {
                window.unminimize()?;
                window.focus()?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    const LOCAL: &str = r"C:\Users\me\AppData\Local";

    fn item(path: &str, relaunch: Option<(&str, &str)>) -> WegItemData {
        WegItemData {
            umid: None,
            path: PathBuf::from(path),
            relaunch: relaunch.map(|(command, args)| Relaunch {
                command: command.to_owned(),
                args: Some(RelaunchArguments::String(args.to_owned())),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn belongs(item: &WegItemData, program: &str, umid: Option<&str>) -> bool {
        belongs_to_item(item, umid, Some(Path::new(program)))
    }

    #[test]
    fn a_window_with_an_app_id_only_belongs_to_the_item_with_that_id() {
        let mut brave = item(r"C:\Brave\brave.exe", None);
        assert!(!belongs(&brave, r"C:\Brave\brave.exe", Some("Brave")));
        brave.umid = Some("Brave".to_owned());
        assert!(belongs(&brave, r"C:\Brave\brave.exe", Some("Brave")));
        assert!(!belongs(&brave, r"C:\Brave\brave.exe", Some("Brave.App")));
    }

    #[test]
    fn an_app_that_updates_itself_into_another_folder_still_belongs_to_its_pinned_icon() {
        let launcher = format!(r"{LOCAL}\Discord\Discord.exe");
        let running = format!(r"{LOCAL}\Discord\phoenix-2.0.102170\Discord.exe");

        assert!(belongs(
            &item(r"C:\Pinned\Discord.lnk", Some((&launcher, ""))),
            &running,
            None
        ));
        assert!(belongs(
            &item(&format!(r"{LOCAL}\Discord\app-1.0.9275\Discord.exe"), None),
            &running,
            None
        ));
    }

    #[test]
    fn the_updater_of_an_app_stands_for_the_program_that_it_starts() {
        let updater = format!(r"{LOCAL}\slack\Update.exe");
        let running = format!(r"{LOCAL}\slack\app-4.41.98\slack.exe");

        assert!(belongs(
            &item(
                r"C:\Slack.lnk",
                Some((&updater, "--processStart slack.exe"))
            ),
            &running,
            None
        ));
        assert!(belongs(
            &item(
                r"C:\Slack.lnk",
                Some((&updater, r#"--processStart "slack.exe" -x"#))
            ),
            &running,
            None
        ));
        assert!(!belongs(
            &item(r"C:\Slack.lnk", Some((&updater, ""))),
            &running,
            None
        ));
    }

    #[test]
    fn different_programs_with_the_same_launcher_keep_their_own_icon() {
        let alpha = item(r"C:\Tools\alpha-1.0\launcher.exe", None);
        assert!(belongs(&alpha, r"C:\Tools\alpha-1.2\launcher.exe", None));
        assert!(!belongs(&alpha, r"C:\Tools\beta-2.0\launcher.exe", None));
    }

    #[test]
    fn products_installed_side_by_side_keep_their_own_icon() {
        assert!(!belongs(
            &item(r"C:\Autodesk\AutoCAD 2025\acad.exe", None),
            r"C:\Autodesk\AutoCAD 2026\acad.exe",
            None,
        ));
        assert!(!belongs(
            &item(r"C:\Python311\pythonw.exe", None),
            r"C:\Python312\pythonw.exe",
            None,
        ));
    }
}
