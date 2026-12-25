//! Names that make AVE UI a program of its own.
//!
//! AVE UI is based on Seelen UI and both can be installed on the same computer, so every name the
//! system can see (folders, locks, pipes, tasks, ports, window messages) is declared here and is
//! different from the one used by Seelen UI. Read them from here, never write them by hand.

/// Name shown to the user.
pub const APP_NAME: &str = "AVE UI";
/// Bundle identifier, also the name of the data folders. Must match `tauri.conf.json`.
pub const APP_ID: &str = "io.github.avelone401.ave-ui";
pub const APP_EXE: &str = "ave-ui.exe";

/// Name of the service, also the name of its Task Scheduler task.
pub const SERVICE_NAME: &str = "AVE UI Service";
pub const SERVICE_EXE: &str = "ave-ui-service.exe";
/// Task Scheduler folder of the service task.
pub const TASK_FOLDER: &str = r"\AVE UI";

/// Library injected into Explorer (system tray and native taskbar guard).
pub const HOOK_DLL: &str = "avehk.dll";
/// Start of the file name of every copy of [`HOOK_DLL`].
pub const HOOK_DLL_STEM: &str = "avehk";

pub const APP_PIPE: &str = "ave-ui";
pub const SERVICE_PIPE: &str = "ave-ui-service";

/// Port of the local HTTP and events server.
pub const LOCAL_API_PORT: u16 = 37_174;

/// Lock held by the app while it runs on the session.
pub fn instance_mutex(session_id: u32) -> String {
    format!(r"Local\AVE-UI-Instance-{session_id}")
}

/// Lock held by the service while it runs on the session.
pub fn service_mutex(session_id: u32) -> String {
    format!(r"Local\AVE-UI-Service-Instance-{session_id}")
}

/// Names of the installed Seelen UI. Only used to recognize it, never to change it.
pub mod seelen {
    pub const APP_NAME: &str = "Seelen UI";
    pub const APP_ID: &str = "com.seelen.seelen-ui";
    pub const APP_EXE: &str = "seelen-ui.exe";
    pub const SERVICE_NAME: &str = "Seelen UI Service";
    pub const SERVICE_EXE: &str = "slu-service.exe";
    pub const TASK_FOLDER: &str = r"\Seelen";

    pub fn instance_mutex(session_id: u32) -> String {
        format!(r"Local\Seelen-UI-Instance-{session_id}")
    }

    pub fn service_mutex(session_id: u32) -> String {
        format!(r"Local\Seelen-UI-Service-Instance-{session_id}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAURI_CONFIG: &str = include_str!("../../../src/tauri.conf.json");
    const APP_MANIFEST: &str = include_str!("../../../src/Cargo.toml");
    const HOOK_MANIFEST: &str = include_str!("../../../src/hook_dll/Cargo.toml");
    const APP_PACKAGE: &str = include_str!("../../../package.json");
    const INSTALLER: &str = include_str!("../../../src/templates/installer.nsi");
    const INSTALLER_HOOKS: &str = include_str!("../../../src/templates/installer-hooks.nsh");

    #[test]
    fn shares_no_name_with_seelen() {
        let ours = [
            APP_NAME.to_owned(),
            APP_ID.to_owned(),
            APP_EXE.to_owned(),
            SERVICE_NAME.to_owned(),
            SERVICE_EXE.to_owned(),
            TASK_FOLDER.to_owned(),
            HOOK_DLL.to_owned(),
            APP_PIPE.to_owned(),
            SERVICE_PIPE.to_owned(),
            instance_mutex(1),
            service_mutex(1),
            crate::taskbar_guard::ATTACH_MESSAGE.to_owned(),
            crate::taskbar_guard::DETACH_MESSAGE.to_owned(),
        ];
        for name in ours {
            let lower = name.to_lowercase();
            assert!(
                !lower.contains("seelen") && !lower.contains("slu"),
                "{name} is a Seelen UI name"
            );
        }
        // the port of Seelen UI
        assert_ne!(LOCAL_API_PORT, 37_074);
    }

    #[test]
    fn matches_the_bundle_configuration() {
        let config: serde_json::Value = serde_json::from_str(TAURI_CONFIG).unwrap();
        assert_eq!(config["productName"], APP_NAME);
        assert_eq!(config["identifier"], APP_ID);

        let package: serde_json::Value = serde_json::from_str(APP_PACKAGE).unwrap();
        let version = package["version"].as_str().unwrap();
        assert!(APP_MANIFEST.contains(&format!("\nversion = \"{version}\"\n")));
    }

    /// The installed Seelen UI owns the `.slu` files and its own link scheme.
    #[test]
    fn registers_no_file_type_nor_link_scheme() {
        let config: serde_json::Value = serde_json::from_str(TAURI_CONFIG).unwrap();
        assert!(config["bundle"]["fileAssociations"].is_null());
        assert!(config["plugins"]["deep-link"].is_null());
    }

    /// The installer closes the programs that it replaces, the ones of Seelen UI must keep running.
    #[test]
    fn installer_only_handles_our_programs() {
        for script in [INSTALLER, INSTALLER_HOOKS] {
            for name in [
                seelen::APP_EXE,
                seelen::SERVICE_EXE,
                "sluhk",
                "seelen_ui",
                "seelen.io",
            ] {
                assert!(!script.contains(name), "the installer uses {name}");
            }
        }
        for name in [APP_EXE, SERVICE_EXE, HOOK_DLL] {
            assert!(
                INSTALLER_HOOKS.contains(name),
                "the installer ignores {name}"
            );
        }
    }

    #[test]
    fn matches_the_built_binaries() {
        for exe in [APP_EXE, SERVICE_EXE] {
            let name = exe.strip_suffix(".exe").unwrap();
            assert!(
                APP_MANIFEST.contains(&format!("[[bin]]\nname = \"{name}\"")),
                "{name} is not a binary of src/Cargo.toml"
            );
        }
        assert!(HOOK_MANIFEST.contains(&format!("name = \"{HOOK_DLL_STEM}\"")));
        assert_eq!(HOOK_DLL, format!("{HOOK_DLL_STEM}.dll"));
    }
}
