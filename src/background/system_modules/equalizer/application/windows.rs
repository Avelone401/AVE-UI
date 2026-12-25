use std::{ffi::OsString, path::PathBuf};

use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};

use crate::{error::Result, platform::shell};

use super::super::domain::EqualizerSystem;

const REGISTRY_KEY: &str = r"SOFTWARE\EqualizerAPO";
/// The second one is its name on the versions before 1.4.
const DEVICE_SELECTORS: [&str; 2] = ["DeviceSelector.exe", "Configurator.exe"];

pub struct EqualizerApo;

impl EqualizerApo {
    fn registry() -> Option<RegKey> {
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(REGISTRY_KEY)
            .ok()
    }

    fn folder(value: &str) -> Option<PathBuf> {
        let path: OsString = Self::registry()?.get_value(value).ok()?;
        Some(PathBuf::from(path)).filter(|path| path.is_dir())
    }
}

impl EqualizerSystem for EqualizerApo {
    fn create() -> Self {
        Self
    }

    fn config_dir(&self) -> Option<PathBuf> {
        Self::folder("ConfigPath")
    }

    fn attached_devices(&self) -> Vec<String> {
        Self::registry()
            .and_then(|key| key.open_subkey("Child APOs").ok())
            .map(|devices| {
                devices
                    .enum_keys()
                    .flatten()
                    .map(|guid| guid.to_lowercase())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn open_device_selector(&self) -> Result<()> {
        let folder = Self::folder("InstallPath").ok_or("Equalizer APO is not installed")?;
        let program = DEVICE_SELECTORS
            .iter()
            .map(|name| folder.join(name))
            .find(|path| path.is_file())
            .ok_or("Equalizer APO has no device selector")?;
        shell::open(&program.to_string_lossy())
    }
}
