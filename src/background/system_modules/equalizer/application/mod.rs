#[cfg(windows)]
mod windows;

use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::LazyLock,
};

use seelen_core::system_state::Equalizer;

use crate::{
    error::{Result, ResultLogExt},
    utils::{atomic_write_file, constants::SEELEN_COMMON, lock_free::TracedMutex},
};

use super::domain::{
    BACKUP_FILE, BANDS, EqualizerSettings, EqualizerSystem, MAIN_FILE, MAX_GAIN, OWN_FILE,
    load_own_file, own_file, sanitize_gains,
};

#[cfg(windows)]
type Platform = windows::EqualizerApo;

pub struct EqualizerManager {
    platform: Platform,
    settings: TracedMutex<EqualizerSettings>,
}

impl EqualizerManager {
    pub fn instance() -> &'static Self {
        static MANAGER: LazyLock<EqualizerManager> = LazyLock::new(|| {
            let manager = EqualizerManager::create();
            manager.init().log_error();
            manager
        });
        &MANAGER
    }

    fn create() -> Self {
        Self {
            platform: Platform::create(),
            settings: TracedMutex::new(EqualizerSettings::default()),
        }
    }

    fn init(&self) -> Result<()> {
        let config_dir = self.platform.config_dir();
        *self.settings.lock() = load_settings(&Self::settings_path(), config_dir.as_deref())?;
        Ok(())
    }

    fn settings_path() -> PathBuf {
        SEELEN_COMMON.app_data_dir().join("equalizer.yml")
    }

    pub fn state(&self) -> Equalizer {
        let settings = self.settings.lock().clone();
        Equalizer {
            installed: self.platform.config_dir().is_some(),
            devices: self.platform.attached_devices(),
            bands: BANDS.to_vec(),
            max_gain: MAX_GAIN,
            enabled: settings.enabled,
            gains: sanitize_gains(&settings.gains),
        }
    }

    pub fn set(&self, enabled: bool, gains: &[f32]) -> Result<()> {
        let config_dir = self
            .platform
            .config_dir()
            .ok_or("Equalizer APO is not installed")?;
        let settings = EqualizerSettings {
            enabled,
            gains: sanitize_gains(gains),
        };

        // held while writing: a dragged slider sends many changes
        let mut current = self.settings.lock();
        write_config(&config_dir, &settings)?;
        let content = serde_yaml::to_string(&settings)?;
        atomic_write_file(&Self::settings_path(), content.as_bytes())?;
        *current = settings;
        Ok(())
    }

    pub fn open_device_selector(&self) -> Result<()> {
        self.platform.open_device_selector()
    }
}

/// Also writes the configuration again if the equalizer is on: uninstalling AVE UI empties its file.
fn load_settings(path: &Path, config_dir: Option<&Path>) -> Result<EqualizerSettings> {
    if !path.exists() {
        return Ok(EqualizerSettings::default());
    }

    let mut settings: EqualizerSettings = serde_yaml::from_str(&std::fs::read_to_string(path)?)?;
    settings.gains = sanitize_gains(&settings.gains);

    if settings.enabled
        && let Some(dir) = config_dir
    {
        write_config(dir, &settings).log_error();
    }
    Ok(settings)
}

/// Equalizer APO applies its files as soon as they change. The one of the user only changes once,
/// the first time the equalizer is used.
fn write_config(dir: &Path, settings: &EqualizerSettings) -> Result<()> {
    std::fs::write(
        dir.join(OWN_FILE),
        own_file(settings.enabled, &settings.gains),
    )?;
    if !settings.enabled {
        return Ok(());
    }

    let main_path = dir.join(MAIN_FILE);
    let main = match std::fs::read(&main_path) {
        Ok(content) => Some(content),
        Err(err) if err.kind() == ErrorKind::NotFound => None,
        Err(err) => return Err(err.into()),
    };
    let Some(loading) = load_own_file(main.as_deref().unwrap_or_default()) else {
        return Ok(());
    };

    let backup_path = dir.join(BACKUP_FILE);
    if let Some(original) = main
        && !backup_path.exists()
    {
        std::fs::write(backup_path, original)?;
    }
    std::fs::write(main_path, loading)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for each test, deleted at the end.
    struct ConfigDir(PathBuf);

    impl ConfigDir {
        fn create(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("ave-equalizer-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn read(&self, file: &str) -> Option<String> {
            std::fs::read_to_string(self.0.join(file)).ok()
        }

        fn write(&self, file: &str, content: &str) {
            std::fs::write(self.0.join(file), content).unwrap();
        }

        fn set(&self, enabled: bool, bass: f32) {
            let mut gains = vec![0.0; BANDS.len()];
            gains[0] = bass;
            write_config(&self.0, &EqualizerSettings { enabled, gains }).unwrap();
        }
    }

    impl Drop for ConfigDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_first_use_loads_our_file_and_keeps_a_copy_of_the_original() {
        let dir = ConfigDir::create("first");
        dir.write(MAIN_FILE, "Preamp: -3 dB\r\n");

        dir.set(true, 5.0);
        assert!(dir.read(OWN_FILE).unwrap().contains("31 5;"));
        let main = dir.read(MAIN_FILE).unwrap();
        assert_eq!(main, "Preamp: -3 dB\r\nInclude: ave-ui.txt\r\n");
        assert_eq!(dir.read(BACKUP_FILE).unwrap(), "Preamp: -3 dB\r\n");
    }

    #[test]
    fn later_changes_only_touch_our_file() {
        let dir = ConfigDir::create("later");
        dir.write(MAIN_FILE, "Preamp: -3 dB\r\n");
        dir.set(true, 5.0);

        // the user keeps editing it, the copy stays the original one
        dir.write(MAIN_FILE, "Include: ave-ui.txt\r\nPreamp: -1 dB");
        dir.set(true, 7.5);
        assert!(dir.read(OWN_FILE).unwrap().contains("31 7.5;"));
        let main = dir.read(MAIN_FILE).unwrap();
        assert_eq!(main, "Include: ave-ui.txt\r\nPreamp: -1 dB");
        assert_eq!(dir.read(BACKUP_FILE).unwrap(), "Preamp: -3 dB\r\n");
    }

    #[test]
    fn turning_it_off_stops_the_effect_without_touching_the_main_file() {
        let dir = ConfigDir::create("off");
        dir.write(MAIN_FILE, "Preamp: -3 dB\r\n");
        dir.set(false, 5.0);
        assert!(!dir.read(OWN_FILE).unwrap().contains("GraphicEQ"));
        assert_eq!(dir.read(MAIN_FILE).unwrap(), "Preamp: -3 dB\r\n");
        assert_eq!(dir.read(BACKUP_FILE), None);
    }

    #[test]
    fn it_comes_back_when_its_file_was_emptied() {
        let dir = ConfigDir::create("again");
        dir.set(true, 5.0);
        dir.write(
            OWN_FILE,
            "# AVE UI was uninstalled, this file does nothing.",
        );

        dir.write("equalizer.yml", "enabled: true\ngains: [4.0]");
        let settings = load_settings(&dir.0.join("equalizer.yml"), Some(&dir.0)).unwrap();
        assert!(settings.enabled);
        assert!(dir.read(OWN_FILE).unwrap().contains("31 4; 62 0;"));
    }

    #[test]
    fn nothing_is_written_before_the_first_use() {
        let dir = ConfigDir::create("unused");
        let settings = load_settings(&dir.0.join("equalizer.yml"), Some(&dir.0)).unwrap();
        assert_eq!(settings, EqualizerSettings::default());

        dir.write("equalizer.yml", "enabled: false\ngains: [4.0]");
        load_settings(&dir.0.join("equalizer.yml"), Some(&dir.0)).unwrap();
        assert_eq!(dir.read(OWN_FILE), None);
    }

    #[test]
    fn it_works_without_a_main_file() {
        let dir = ConfigDir::create("empty");
        dir.set(true, 5.0);
        assert_eq!(dir.read(MAIN_FILE).unwrap(), "Include: ave-ui.txt\r\n");
        assert_eq!(dir.read(BACKUP_FILE), None);
    }
}
