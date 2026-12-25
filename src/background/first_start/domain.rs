//! What AVE UI takes from the Seelen UI of the same user. The folder of Seelen UI is only read.

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{error::Result, utils::atomic_write_file};

/// Its existence means that the user already answered.
const ANSWER_FILE: &str = "first_start.json";
const SETTINGS_FILE: &str = "settings.json";
/// Parts of the settings that are saved on their own files, see `Settings::save`.
const SETTINGS_PARTS: [&str; 2] = ["settings_shortcuts.json", "settings_by_app.yml"];
const WALLPAPERS_FOLDER: &str = "wallpapers";
/// `data` has what the user pinned on the dock, the toolbar and the apps menu.
const COPIED_FOLDERS: [&str; 6] = [
    "data",
    "themes",
    "plugins",
    "widgets",
    "iconpacks",
    "soundpacks",
];
/// Settings of the features that AVE UI doesn't have, and the language: it follows the one of the
/// system until the user picks another.
const IGNORED_SETTINGS: [&str; 4] = ["language", "backupSyncEnabled", "drpc", "updater"];
/// What Seelen UI saves when the user didn't pick a date format. AVE UI has its own default for it.
const SEELEN_DATE_FORMAT: &str = "ddd D MMM, hh:mm A";
/// Same for when the hidden dock comes out because of an app: with this one it stays over the
/// window in use until the user opens that app.
const SEELEN_REVEAL_ON_ATTENTION: &str = "UntilActivated";

/// Same for the look: without another theme over the base one, AVE UI starts with its own.
const SEELEN_THEMES: [&str; 1] = ["@default/theme"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Import,
    StartClean,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub wallpapers: usize,
    pub failures: Vec<ImportFailure>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ImportFailure {
    /// relative to the folder of Seelen UI
    pub path: PathBuf,
    pub error: String,
}

/// How the files of a folder are taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Copy,
    /// The images can take several GB and nobody writes on them once added, so both apps can share
    /// the same data on the disk. Removing it from one app keeps it on the other.
    LinkMedia,
}

pub fn was_answered(ours: &Path) -> bool {
    ours.join(ANSWER_FILE).exists()
}

/// There is nothing to ask if AVE UI was already configured or if there is nothing to take.
pub fn should_ask(ours: &Path, seelen: &Path) -> bool {
    !was_answered(ours) && !ours.join(SETTINGS_FILE).exists() && has_user_data(seelen)
}

pub fn save_answer(ours: &Path, answer: Answer) -> Result<()> {
    let answer = match answer {
        Answer::Import => "import",
        Answer::StartClean => "startClean",
    };
    let content = serde_json::to_vec_pretty(&serde_json::json!({ "answer": answer }))?;
    atomic_write_file(&ours.join(ANSWER_FILE), &content)
}

/// Takes the settings, the pinned items, the resources and the wallpapers. What can't be read is
/// reported and doesn't stop the rest. If it is interrupted it can be started again.
pub fn import(seelen: &Path, ours: &Path) -> ImportReport {
    let mut report = ImportReport::default();
    for folder in COPIED_FOLDERS {
        copy_folder(seelen, ours, Path::new(folder), Mode::Copy, &mut report);
    }

    let wallpapers = Path::new(WALLPAPERS_FOLDER);
    copy_folder(seelen, ours, wallpapers, Mode::LinkMedia, &mut report);
    report.wallpapers = fs::read_dir(ours.join(wallpapers))
        .map(|entries| entries.flatten().filter(|e| e.path().is_dir()).count())
        .unwrap_or_default();

    for part in SETTINGS_PARTS.map(Path::new) {
        if seelen.join(part).exists()
            && let Err(err) = import_settings_part(&seelen.join(part), &ours.join(part))
        {
            report.fail(part, err);
        }
    }

    // the last one, see `should_ask`
    let settings = Path::new(SETTINGS_FILE);
    if seelen.join(settings).exists()
        && let Err(err) = import_settings(&seelen.join(settings), &ours.join(settings))
    {
        report.fail(settings, err);
    }
    report
}

impl ImportReport {
    fn fail(&mut self, path: &Path, error: impl std::fmt::Display) {
        self.failures.push(ImportFailure {
            path: path.to_path_buf(),
            error: error.to_string(),
        });
    }
}

fn has_user_data(seelen: &Path) -> bool {
    let has_files = |folder: &str| {
        fs::read_dir(seelen.join(folder)).is_ok_and(|mut entries| entries.next().is_some())
    };
    seelen.join(SETTINGS_FILE).exists()
        || has_files(WALLPAPERS_FOLDER)
        || COPIED_FOLDERS.into_iter().any(has_files)
}

fn import_settings(from: &Path, to: &Path) -> Result<()> {
    let text = fs::read_to_string(from)?;
    let mut settings: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    settings.retain(|key, value| {
        !IGNORED_SETTINGS.contains(&key.as_str())
            && !(key == "dateFormat" && value == SEELEN_DATE_FORMAT)
            && !(key == "activeThemes" && *value == serde_json::json!(SEELEN_THEMES))
    });
    if let Some(dock) = settings
        .get_mut("byWidget")
        .and_then(|widgets| widgets.get_mut("@seelen/weg"))
        .and_then(|dock| dock.as_object_mut())
    {
        dock.retain(|key, value| key != "revealOnAttention" || value != SEELEN_REVEAL_ON_ATTENTION);
    }
    atomic_write_file(to, &serde_json::to_vec_pretty(&settings)?)
}

fn import_settings_part(from: &Path, to: &Path) -> Result<()> {
    let text = fs::read_to_string(from)?;
    // a damaged part would stop AVE UI from reading all the settings (every json is a valid yaml)
    serde_yaml::from_str::<serde_yaml::Value>(&text)?;
    atomic_write_file(to, text.as_bytes())
}

/// `relative` is the path of the folder inside of both `from` and `to`.
fn copy_folder(from: &Path, to: &Path, relative: &Path, mode: Mode, report: &mut ImportReport) {
    let source = from.join(relative);
    if !source.exists() {
        return;
    }
    let entries = match fs::create_dir_all(to.join(relative)).and_then(|_| fs::read_dir(&source)) {
        Ok(entries) => entries,
        Err(err) => return report.fail(relative, err),
    };

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(err) => {
                report.fail(relative, err);
                continue;
            }
        };
        let path = relative.join(entry.file_name());
        // a link to a folder is not followed, it could lead anywhere
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            copy_folder(from, to, &path, mode, report);
        } else if let Err(err) = copy_file(&from.join(&path), &to.join(&path), mode) {
            report.fail(&path, err);
        }
    }
}

fn copy_file(from: &Path, to: &Path, mode: Mode) -> std::io::Result<()> {
    if mode == Mode::LinkMedia && !is_metadata(from) {
        // from a previous attempt
        if to.exists() {
            fs::remove_file(to)?;
        }
        if fs::hard_link(from, to).is_ok() {
            return Ok(());
        }
        // e.g. the folders are on different disks
    }
    fs::copy(from, to).map(|_| ())
}

/// The app writes on these files.
fn is_metadata(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| matches!(ext.to_lowercase().as_str(), "yml" | "yaml" | "json" | "slu"))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use seelen_core::{
        resource::{SluResource, Wallpaper},
        state::Settings,
    };

    use super::*;

    /// Folders of both apps, removed when dropped.
    struct Folders {
        root: PathBuf,
        seelen: PathBuf,
        ours: PathBuf,
    }

    impl Folders {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("ave-ui-test-{}", uuid::Uuid::new_v4()));
            let folders = Self {
                seelen: root.join("com.seelen.seelen-ui"),
                ours: root.join("ave-ui"),
                root,
            };
            fs::create_dir_all(&folders.seelen).unwrap();
            folders
        }

        /// Adds a file to the folder of Seelen UI.
        fn with(self, path: &str, content: &str) -> Self {
            write(&self.seelen.join(path), content);
            self
        }

        fn ours(&self, path: &str) -> String {
            fs::read_to_string(self.ours.join(path)).unwrap()
        }
    }

    impl Drop for Folders {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn write(path: &Path, content: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn content_of(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        for entry in walkdir::WalkDir::new(folder) {
            let entry = entry.unwrap();
            if entry.file_type().is_file() {
                files.insert(entry.path().to_owned(), fs::read(entry.path()).unwrap());
            }
        }
        files
    }

    #[test]
    fn asks_only_once_and_only_if_there_is_something_to_take() {
        let nothing = Folders::new();
        assert!(!should_ask(&nothing.ours, &nothing.seelen));
        assert!(!should_ask(&nothing.ours, &nothing.root.join("missing")));

        let folders = Folders::new().with("settings.json", "{}");
        assert!(should_ask(&folders.ours, &folders.seelen));
        // closing the question saves nothing, so it is asked again
        assert!(should_ask(&folders.ours, &folders.seelen));

        for answer in [Answer::Import, Answer::StartClean] {
            let folders = Folders::new().with("wallpapers/a/metadata.yml", "id: a");
            assert!(should_ask(&folders.ours, &folders.seelen));
            save_answer(&folders.ours, answer).unwrap();
            assert!(!should_ask(&folders.ours, &folders.seelen));
        }
    }

    #[test]
    fn a_configured_app_is_not_replaced() {
        let folders = Folders::new().with("settings.json", "{}");
        write(&folders.ours.join("settings.json"), "{}");
        assert!(!should_ask(&folders.ours, &folders.seelen));
    }

    #[test]
    fn takes_the_settings_without_the_ones_of_the_removed_features() {
        let folders = Folders::new().with(
            "settings.json",
            r#"{"language":"en","backupSyncEnabled":true,"drpc":true,"updater":{},
                "dateFormat":"HH:mm","activeThemes":["@default/theme","@me/theme"],"futureOption":{"a":1}}"#,
        );
        assert_eq!(import(&folders.seelen, &folders.ours).failures, vec![]);

        let settings: serde_json::Value =
            serde_json::from_str(&folders.ours("settings.json")).unwrap();
        assert_eq!(
            settings,
            serde_json::json!({
                "dateFormat": "HH:mm",
                "activeThemes": ["@default/theme", "@me/theme"],
                "futureOption": { "a": 1 },
            })
        );
    }

    #[test]
    fn takes_the_shortcuts_and_the_rules_of_the_apps() {
        let folders = Folders::new()
            .with("settings.json", "{}")
            .with(
                "settings_shortcuts.json",
                r#"{"enabled":false,"shortcuts":{"open":["win","k"]}}"#,
            )
            .with("settings_by_app.yml", "[]");
        assert_eq!(import(&folders.seelen, &folders.ours).failures, vec![]);

        let settings = Settings::load(folders.ours.join("settings.json")).unwrap();
        assert!(!settings.shortcuts.enabled);
        assert_eq!(settings.shortcuts.shortcuts["open"], ["win", "k"]);
        assert_eq!(folders.ours("settings_by_app.yml"), "[]");
    }

    #[test]
    fn the_date_format_is_only_taken_if_the_user_picked_one() {
        let folders = Folders::new().with(
            "settings.json",
            r#"{"dateFormat":"ddd D MMM, hh:mm A","pollingInterval":5}"#,
        );
        assert_eq!(import(&folders.seelen, &folders.ours).failures, vec![]);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&folders.ours("settings.json")).unwrap(),
            serde_json::json!({ "pollingInterval": 5 })
        );
    }

    #[test]
    fn starts_with_the_ave_look_unless_the_user_picked_a_theme() {
        let themes_after = |themes: &str| {
            let folders =
                Folders::new().with("settings.json", &format!(r#"{{"activeThemes":{themes}}}"#));
            assert_eq!(import(&folders.seelen, &folders.ours).failures, vec![]);
            let settings = Settings::load(folders.ours.join("settings.json")).unwrap();
            let ids = settings.active_themes.iter().map(|id| id.to_string());
            ids.collect::<Vec<_>>()
        };
        assert_eq!(
            themes_after(r#"["@default/theme"]"#),
            ["@default/theme", "@ave/koyu"]
        );
        assert_eq!(
            themes_after(r#"["@default/theme","@someone/theme"]"#),
            ["@default/theme", "@someone/theme"]
        );
    }

    #[test]
    fn the_dock_only_comes_out_for_attention_if_the_user_picked_it() {
        let import_reveal = |value: &str| {
            let folders = Folders::new().with(
                "settings.json",
                &format!(
                    r#"{{"byWidget":{{"@seelen/weg":{{"size":44,"revealOnAttention":"{value}"}},"@me/w":{{"a":1}}}}}}"#
                ),
            );
            assert_eq!(import(&folders.seelen, &folders.ours).failures, vec![]);
            serde_json::from_str::<serde_json::Value>(&folders.ours("settings.json")).unwrap()
        };

        // what Seelen UI saves when the user didn't touch it
        assert_eq!(
            import_reveal("UntilActivated"),
            serde_json::json!({ "byWidget": { "@seelen/weg": { "size": 44 }, "@me/w": { "a": 1 } } })
        );
        assert_eq!(
            import_reveal("WhileFlashing")["byWidget"]["@seelen/weg"]["revealOnAttention"],
            "WhileFlashing"
        );
    }

    #[test]
    fn takes_the_pinned_items_and_resources_but_not_the_private_files() {
        let folders = Folders::new()
            .with("data/seelen-weg/state.yml", "center: []")
            .with("themes/mine/metadata.yml", "id: '@me/theme'")
            .with("clipboard_history.bin", "secret")
            .with("settings.yedek.json", "{}");
        assert_eq!(import(&folders.seelen, &folders.ours).failures, vec![]);

        assert_eq!(folders.ours("data/seelen-weg/state.yml"), "center: []");
        assert_eq!(folders.ours("themes/mine/metadata.yml"), "id: '@me/theme'");
        assert!(!folders.ours.join("clipboard_history.bin").exists());
        assert!(!folders.ours.join("settings.yedek.json").exists());
    }

    #[tokio::test]
    async fn wallpapers_keep_their_ids_and_seelen_keeps_its_files() {
        let folders = Folders::new();
        let image = folders.root.join("lake.jpg");
        write(&image, "image");
        let stored = folders.seelen.join("wallpapers/1a2");
        let original = Wallpaper::create_from_file(&image, &stored, true)
            .await
            .unwrap();
        let before = content_of(&folders.seelen);

        let report = import(&folders.seelen, &folders.ours);
        assert_eq!(report.failures, vec![]);
        assert_eq!(report.wallpapers, 1);

        let taken = folders.ours.join("wallpapers/1a2");
        let mut imported = Wallpaper::load(&taken).await.unwrap();
        assert_eq!(imported.id, original.id);
        assert!(taken.join(imported.filename.as_ref().unwrap()).is_file());

        // changing or removing the wallpaper in AVE UI doesn't touch the one of Seelen UI
        imported.thumbnail_filename = None;
        imported.save().await.unwrap();
        assert_eq!(content_of(&folders.seelen), before);
        fs::remove_dir_all(&folders.ours).unwrap();
        assert_eq!(content_of(&folders.seelen), before);
    }

    #[test]
    fn a_damaged_file_does_not_stop_the_rest() {
        let folders = Folders::new()
            .with("settings.json", "{ this is not json")
            .with("data/seelen-weg/state.yml", "center: []")
            .with("wallpapers/a/metadata.yml", "id: a");
        let report = import(&folders.seelen, &folders.ours);

        assert_eq!(report.failures.len(), 1);
        assert_eq!(report.failures[0].path, Path::new("settings.json"));
        assert!(!folders.ours.join("settings.json").exists());
        assert_eq!(folders.ours("data/seelen-weg/state.yml"), "center: []");
        assert_eq!(report.wallpapers, 1);
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_file_does_not_stop_the_rest() {
        use std::os::windows::fs::OpenOptionsExt;

        let folders = Folders::new()
            .with("wallpapers/a/image.jpg", "a")
            .with("wallpapers/b/image.jpg", "b");
        let _lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(folders.seelen.join("wallpapers/a/image.jpg"))
            .unwrap();
        let report = import(&folders.seelen, &folders.ours);

        assert_eq!(folders.ours("wallpapers/b/image.jpg"), "b");
        // the lock may not forbid the link, but if it does it has to be reported
        let taken = folders.ours.join("wallpapers/a/image.jpg").exists();
        assert_eq!(report.failures.len(), usize::from(!taken));
    }

    #[test]
    fn an_interrupted_import_starts_over() {
        let folders = Folders::new()
            .with("settings.json", "{}")
            .with("data/seelen-weg/state.yml", "center: [all]")
            .with("wallpapers/a/image.jpg", "complete");
        write(&folders.ours.join("data/seelen-weg/state.yml"), "cen");
        write(&folders.ours.join("wallpapers/a/image.jpg"), "comp");
        assert!(should_ask(&folders.ours, &folders.seelen));

        assert_eq!(import(&folders.seelen, &folders.ours).failures, vec![]);
        assert_eq!(folders.ours("data/seelen-weg/state.yml"), "center: [all]");
        assert_eq!(folders.ours("wallpapers/a/image.jpg"), "complete");
    }
}
