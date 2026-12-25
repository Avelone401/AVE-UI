//! Entry on the menu that opens with a right click on the desktop.

use std::path::Path;

use winreg::RegKey;

use crate::error::Result;

/// Relative to the classes of the user, never the ones of the whole computer.
pub const CLASSES: &str = r"Software\Classes";
const ENTRY: &str = r"DesktopBackground\Shell\AVEUI.NextWallpaper";

/// Adds the entry to the menu, or updates it.
pub fn add(classes: &RegKey, label: &str, app: &Path, flag: &str) -> Result<()> {
    let app = app.display();
    let (entry, _) = classes.create_subkey(ENTRY)?;
    entry.set_value("MUIVerb", &label)?;
    entry.set_value("Icon", &format!("{app},0"))?;
    // next to the other entries about how the desktop looks
    entry.set_value("Position", &"Bottom")?;

    let (command, _) = entry.create_subkey("command")?;
    command.set_value("", &format!(r#""{app}" --{flag}"#))?;
    Ok(())
}

pub fn remove(classes: &RegKey) -> Result<()> {
    match classes.delete_subkey_all(ENTRY) {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err.into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use winreg::enums::HKEY_CURRENT_USER;

    use super::*;

    /// Registry key that is deleted at the end of the test.
    struct TestClasses {
        path: String,
        key: RegKey,
    }

    impl TestClasses {
        fn new(name: &str) -> Self {
            let path = format!(r"Software\AVE UI Tests\{name}-{}", std::process::id());
            let user = RegKey::predef(HKEY_CURRENT_USER);
            let (key, _) = user.create_subkey(&path).unwrap();
            Self { path, key }
        }
    }

    impl Drop for TestClasses {
        fn drop(&mut self) {
            let user = RegKey::predef(HKEY_CURRENT_USER);
            let _ = user.delete_subkey_all(&self.path);
            // fails while another test uses it
            let _ = user.delete_subkey(r"Software\AVE UI Tests");
        }
    }

    #[test]
    fn the_entry_runs_the_app_with_the_flag() {
        let classes = TestClasses::new("add");
        let app = Path::new(r"C:\Program Files\AVE UI\ave-ui.exe");
        add(&classes.key, "Sonraki", app, "next-wallpaper").unwrap();
        // changing the language only changes the text
        add(&classes.key, "Sonraki duvar kağıdı", app, "next-wallpaper").unwrap();

        let entry = classes.key.open_subkey(ENTRY).unwrap();
        let text: String = entry.get_value("MUIVerb").unwrap();
        let icon: String = entry.get_value("Icon").unwrap();
        let command: String = entry.open_subkey("command").unwrap().get_value("").unwrap();
        assert_eq!(text, "Sonraki duvar kağıdı");
        assert_eq!(icon, r"C:\Program Files\AVE UI\ave-ui.exe,0");
        assert_eq!(
            command,
            r#""C:\Program Files\AVE UI\ave-ui.exe" --next-wallpaper"#
        );
    }

    #[test]
    fn removing_the_entry_leaves_the_others() {
        let classes = TestClasses::new("remove");
        let (other, _) = classes
            .key
            .create_subkey(r"DesktopBackground\Shell\Personalize")
            .unwrap();
        other.set_value("", &"other").unwrap();
        let app = Path::new(r"C:\ave-ui.exe");
        add(&classes.key, "Next", app, "next-wallpaper").unwrap();
        assert!(classes.key.open_subkey(ENTRY).is_ok());

        remove(&classes.key).unwrap();
        assert!(classes.key.open_subkey(ENTRY).is_err());
        assert_eq!(other.get_value::<String, _>("").unwrap(), "other");

        // it could be already removed
        remove(&classes.key).unwrap();
    }
}
