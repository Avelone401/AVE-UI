//! Commands of Seelen UI that need its servers: account, cloud backup and updates.
//!
//! AVE UI does not connect to them. The commands are still answered, as if nobody had signed in and
//! nothing had been published, so the widgets made for Seelen UI that call them keep working.

use seelen_core::system_state::{BackupStatus, SeelenSession};

use crate::error::Result;

impl crate::tauri_handlers::Handlers {
    pub fn get_seelen_session() -> Option<SeelenSession> {
        None
    }

    pub fn seelen_login() -> Result<()> {
        Err("There are no accounts in AVE UI".into())
    }

    pub async fn seelen_logout() -> Result<()> {
        Ok(())
    }

    pub fn get_backup_status() -> BackupStatus {
        BackupStatus { last_sync: None }
    }

    pub async fn check_for_updates() -> Result<bool> {
        Ok(false)
    }

    pub async fn install_last_available_update() -> Result<()> {
        Err("There is no update available".into())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    fn source_files(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                source_files(&path, found);
            } else if path
                .extension()
                .is_some_and(|ext| ext == "rs" || ext == "html")
            {
                found.push(path);
            }
        }
    }

    #[test]
    fn no_program_knows_the_servers_of_seelen() {
        // written in two parts, this file is also checked
        let domain = concat!("seelen", ".io");
        let mut files = Vec::new();
        for folder in ["background", "service", "slu", "hook_dll"] {
            source_files(
                &Path::new(env!("CARGO_MANIFEST_DIR")).join(folder),
                &mut files,
            );
        }
        assert!(files.len() > 100, "the sources were not found");
        for path in files {
            let source = std::fs::read_to_string(&path).unwrap();
            assert!(!source.contains(domain), "{} uses it", path.display());
        }
    }

    #[test]
    fn the_app_has_no_updater() {
        let config = include_str!("../tauri.conf.json");
        assert!(!config.contains("\"updater\""));
        let manifest = include_str!("../Cargo.toml");
        assert!(!manifest.contains("tauri-plugin-updater"));
    }
}
