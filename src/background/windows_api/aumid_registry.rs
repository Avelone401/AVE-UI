//! App ids registered on `SOFTWARE\Classes\AppUserModelId`, by the programs that send notifications
//! without a start menu shortcut with that id.
//!
//! https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/send-local-toast-other-apps

use std::path::PathBuf;

use slu_utils::windows::WindowsString;
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
};

use super::WindowsApi;

/// What a program registered about one of its app ids.
pub struct RegisteredAumid {
    umid: String,
    /// The one of the user goes first, matching how the shell resolves `Classes`.
    keys: Vec<RegKey>,
}

impl RegisteredAumid {
    pub fn open(umid: &str) -> Option<Self> {
        // the names of the keys can't have backslashes, the ids made from a path use slashes
        let subkey = format!(
            r"SOFTWARE\Classes\AppUserModelId\{}",
            umid.replace('\\', "/")
        );
        let keys: Vec<RegKey> = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
            .into_iter()
            .filter_map(|root| RegKey::predef(root).open_subkey(&subkey).ok())
            .collect();
        (!keys.is_empty()).then(|| Self {
            umid: umid.to_owned(),
            keys,
        })
    }

    /// CLSID (without braces) of the `INotificationActivationCallback` of the app.
    pub fn custom_activator(&self) -> Option<String> {
        let clsid = self.value("CustomActivator")?;
        Some(
            clsid
                .trim_start_matches('{')
                .trim_end_matches('}')
                .to_owned(),
        )
    }

    /// Name shown on the notifications, on the language of the user.
    pub fn display_name(&self) -> Option<String> {
        resolve_value(&self.value("DisplayName")?)
    }

    /// Picture shown on the notifications: an image or a file with icons, followed by `,index` if
    /// it isn't the first one of them.
    pub fn icon(&self) -> Option<PathBuf> {
        let registered = self.value("IconUri").and_then(|uri| resolve_value(&uri));
        if let Some(uri) = registered {
            return Some(PathBuf::from(uri));
        }
        // the shell saves there the icons of the tray balloons, which it sends on its own
        let generated = std::env::temp_dir().join(format!("{}.png", self.umid));
        generated.is_file().then_some(generated)
    }

    fn value(&self, name: &str) -> Option<String> {
        self.keys
            .iter()
            .filter_map(|key| key.get_value::<String, _>(name).ok())
            .map(|value| value.trim().to_owned())
            .find(|value| !value.is_empty())
    }
}

/// Program of the tray icon that an id was generated for. The shell sends the balloons of the tray
/// icons as notifications of that id.
pub fn program_of_tray_icon(umid: &str) -> Option<PathBuf> {
    let icon = umid.strip_prefix("NotifyIconGeneratedAumid_")?;
    let path: String = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(format!(r"Control Panel\NotifyIconSettings\{icon}"))
        .ok()?
        .get_value("ExecutablePath")
        .ok()?;
    WindowsApi::resolve_guid_path(path)
        .ok()
        .filter(|program| program.is_file())
}

/// Resolves the resources and the environment variables of a registered text.
fn resolve_value(value: &str) -> Option<String> {
    if let Some(indirect) = as_indirect_string(value) {
        return WindowsApi::resolve_indirect_string(&indirect).ok();
    }
    let path = value.strip_prefix("file:///").unwrap_or(value);
    WindowsApi::resolve_environment_variables(&WindowsString::from_str(path))
        .ok()
        .map(|text| text.to_string())
}

/// Form of the resource references that the shell can load, `None` if the text isn't one of them.
fn as_indirect_string(value: &str) -> Option<String> {
    if value.starts_with('@') {
        return Some(value.to_owned());
    }
    value
        .starts_with("ms-resource:")
        .then(|| format!("@{{Windows?{value}}}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_references_are_loaded_by_the_shell() {
        let dll = r"@%ProgramFiles%\Windows Defender\Agent.dll,-12001";
        assert_eq!(as_indirect_string(dll).as_deref(), Some(dll));

        let package =
            "@{Microsoft.App_1.0_x64__8wekyb3d8bbwe?ms-resource://Microsoft.App/Files/logo.png}";
        assert_eq!(as_indirect_string(package).as_deref(), Some(package));

        // the ones without package are resources of Windows
        assert_eq!(
            as_indirect_string("ms-resource://Windows.UI/Files/images/logo.png").as_deref(),
            Some("@{Windows?ms-resource://Windows.UI/Files/images/logo.png}")
        );
    }

    #[test]
    fn names_and_paths_are_not_resource_references() {
        assert_eq!(as_indirect_string("Firefox"), None);
        assert_eq!(as_indirect_string(r"C:\Program Files\App\app.exe,0"), None);
        assert_eq!(as_indirect_string(r"%SystemRoot%\system32\icon.png"), None);
    }

    #[test]
    fn paths_are_resolved() {
        let windows = std::env::var("SystemRoot").unwrap();
        assert_eq!(
            resolve_value(r"%SystemRoot%\system32\icon.png"),
            Some(format!(r"{windows}\system32\icon.png"))
        );
        assert_eq!(
            resolve_value("file:///C:/App/logo.png").as_deref(),
            Some("C:/App/logo.png")
        );
    }
}
