use std::{
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
};

use seelen_core::chrono::{DateTime, Utc};
use seelen_core::resource::{
    CustomIconPackEntry, Icon, IconPack, IconPackEntry, ResourceText, SharedIconPackEntry,
    SluResource, UniqueIconPackEntry,
};

use crate::{
    error::{Result, ResultLogExt},
    resources::{RESOURCES, ResourceManager},
    utils::constants::SEELEN_COMMON,
};

/// Icon of the files that no program opens, the shell doesn't have one for them.
pub const FILE_ICON: &str = "file.svg";

static SAVE_SYSTEM_ICON_PACK: LazyLock<slu_utils::Throttle<()>> = LazyLock::new(|| {
    slu_utils::throttle(
        |()| {
            let pack = RESOURCES.system_icon_pack.lock().clone();
            if let Some(pack) = pack {
                crate::get_tokio_handle().spawn(async move {
                    pack.save().await.log_error();
                });
            }
        },
        std::time::Duration::from_secs(1),
    )
});

impl ResourceManager {
    fn with_system_pack<F, T>(&self, cb: F) -> T
    where
        F: FnOnce(&mut IconPack) -> T,
    {
        let mut guard = self.system_icon_pack.lock();
        cb(Arc::make_mut(
            guard
                .as_mut()
                .expect("System icon pack should always exist."),
        ))
    }

    fn request_save_system_icon_pack(&self) {
        SAVE_SYSTEM_ICON_PACK.call(());
    }

    /// Ensures default icons exist in the system icon pack directory.
    /// When `override_icons` is true, bundled icons always replace existing files
    /// (used on app start so updated bundled assets aren't left stale); otherwise
    /// files are only written if missing, to avoid redundant disk writes on the
    /// frequent icon-pack-changed reloads.
    fn sanitize_default_icons(sys_icons_path: &Path, override_icons: bool) -> Result<()> {
        std::fs::create_dir_all(sys_icons_path)?;

        let ensure_icon = |filename: &str| {
            let icon_path = sys_icons_path.join(filename);
            if override_icons || !icon_path.exists() {
                std::fs::copy(
                    SEELEN_COMMON
                        .app_resource_dir()
                        .join("static/icons")
                        .join(filename),
                    icon_path,
                )?;
            }
            Result::Ok(())
        };

        ensure_icon("missing.svg")?;
        ensure_icon(FILE_ICON)?;
        ensure_icon("url.svg")?;
        ensure_icon("folder.svg")?;
        ensure_icon("desktop_light.svg")?;
        ensure_icon("desktop_dark.svg")?;

        ensure_icon("start_menu.svg")?;
        ensure_icon("start_menu_dark.svg")?;
        ensure_icon("start_menu_mask.svg")?;

        ensure_icon("music_thumbnail.svg")?;
        ensure_icon("music_thumbnail_mask.svg")?;

        ensure_icon("trash_bin_empty_light.svg")?;
        ensure_icon("trash_bin_empty_dark.svg")?;
        ensure_icon("trash_bin_full_light.svg")?;
        ensure_icon("trash_bin_full_dark.svg")?;
        Ok(())
    }

    /// Ensures default icon entries exist in the icon pack
    fn sanitize_default_entries(system_pack: &mut IconPack) {
        // Ensure missing icon is set
        system_pack.missing = Some(Icon {
            base: Some("missing.svg".to_owned()),
            ..Default::default()
        });

        // add_entry will override if exists, or create if not
        system_pack.add_entry(IconPackEntry::Shared(SharedIconPackEntry {
            extension: "url".to_string(),
            icon: Icon {
                base: Some("url.svg".to_owned()),
                ..Default::default()
            },
        }));

        system_pack.add_entry(IconPackEntry::Custom(CustomIconPackEntry {
            key: "@seelen/weg::start-menu".to_owned(),
            icon: Icon {
                light: Some("start_menu.svg".to_owned()),
                dark: Some("start_menu_dark.svg".to_owned()),
                mask: Some("start_menu_mask.svg".to_owned()),
                ..Default::default()
            },
        }));

        system_pack.add_entry(IconPackEntry::Custom(CustomIconPackEntry {
            key: "@seelen/weg::folder".to_owned(),
            icon: Icon {
                base: Some("folder.svg".to_owned()),
                mask: Some("folder.svg".to_owned()),
                ..Default::default()
            },
        }));

        system_pack.add_entry(IconPackEntry::Custom(CustomIconPackEntry {
            key: "@seelen/weg::show-desktop".to_owned(),
            icon: Icon {
                light: Some("desktop_light.svg".to_owned()),
                dark: Some("desktop_dark.svg".to_owned()),
                ..Default::default()
            },
        }));

        system_pack.add_entry(IconPackEntry::Custom(CustomIconPackEntry {
            key: "defaultPlayerThumbnail".to_owned(),
            icon: Icon {
                base: Some("music_thumbnail.svg".to_owned()),
                mask: Some("music_thumbnail_mask.svg".to_owned()),
                is_aproximately_square: true,
                ..Default::default()
            },
        }));

        system_pack.add_entry(IconPackEntry::Custom(CustomIconPackEntry {
            key: "bin::empty".to_owned(),
            icon: Icon {
                light: Some("trash_bin_empty_light.svg".to_owned()),
                dark: Some("trash_bin_empty_dark.svg".to_owned()),
                ..Default::default()
            },
        }));

        system_pack.add_entry(IconPackEntry::Custom(CustomIconPackEntry {
            key: "bin::full".to_owned(),
            icon: Icon {
                light: Some("trash_bin_full_light.svg".to_owned()),
                dark: Some("trash_bin_full_dark.svg".to_owned()),
                ..Default::default()
            },
        }));
    }

    pub fn ensure_system_icon_pack(&self, override_icons: bool) -> Result<()> {
        let mut guard = self.system_icon_pack.lock();
        let sys_icons_path = SEELEN_COMMON.system_icon_pack_path();

        // Create new pack if it doesn't exist
        if guard.is_none() {
            let mut system_pack = IconPack {
                id: "@system/icon-pack".into(),
                ..Default::default()
            };
            system_pack.metadata.display_name = ResourceText::En("System".to_string());
            system_pack.metadata.description =
                ResourceText::En("Icons from Windows and Program Files".to_string());
            system_pack.metadata.internal.path = sys_icons_path.to_path_buf();

            *guard = Some(Arc::new(system_pack));
        }

        // Always sanitize default icon entries and files
        let system_pack = Arc::make_mut(guard.as_mut().expect("System icon pack should exist"));
        Self::sanitize_default_entries(system_pack);
        Self::sanitize_default_icons(sys_icons_path, override_icons)?;

        self.request_save_system_icon_pack();
        Ok(())
    }

    pub fn add_system_app_icon(&self, umid: Option<&str>, path: Option<&Path>, icon: Icon) {
        if umid.is_none() && path.is_none() {
            return;
        }

        // Strip any `path,index` suffix before stat-ing the file so mtime is always valid.
        let source_mtime = path.map(strip_icon_index).as_deref().and_then(last_edit_at);
        self.with_system_pack(|system_pack| {
            system_pack.add_entry(IconPackEntry::Unique(UniqueIconPackEntry {
                umid: umid.map(|s| s.to_string()),
                path: path.map(|p| p.to_path_buf()),
                redirect: None,
                icon: Some(icon),
                source_mtime,
            }));
        });
        self.request_save_system_icon_pack();
        self.emit_icon_packs();
    }

    pub fn add_system_icon_redirect(&self, umid: Option<String>, origin: &Path, redirect: &Path) {
        let source_mtime = last_edit_at(origin);
        self.with_system_pack(|system_pack| {
            system_pack.add_entry(IconPackEntry::Unique(UniqueIconPackEntry {
                umid,
                path: Some(origin.to_path_buf()),
                redirect: Some(redirect.to_path_buf()),
                icon: None,
                source_mtime,
            }));
        });
        self.request_save_system_icon_pack();
        self.emit_icon_packs();
    }

    /// Gives to an app id the icon that another app or file already has on the pack. Returns false
    /// if there is no icon to share.
    pub fn add_system_icon_alias(
        &self,
        umid: &str,
        source_umid: Option<&str>,
        source_path: Option<&Path>,
    ) -> bool {
        let added = self.with_system_pack(|pack| add_alias(pack, umid, source_umid, source_path));
        if added {
            self.request_save_system_icon_pack();
            self.emit_icon_packs();
        }
        added
    }

    pub fn add_system_file_icon(&self, origin_extension: &str, icon: Icon) {
        self.with_system_pack(|system_pack| {
            system_pack.add_entry(IconPackEntry::Shared(SharedIconPackEntry {
                extension: origin_extension.to_string(),
                icon,
            }));
        });
        self.request_save_system_icon_pack();
        self.emit_icon_packs();
    }

    fn icon_exists(system_pack: &IconPack, icon: &Icon) -> bool {
        let root_path = &system_pack.metadata.internal.path;
        icon.base
            .as_ref()
            .is_some_and(|sub| root_path.join(sub).exists())
            || (icon
                .light
                .as_ref()
                .is_some_and(|sub| root_path.join(sub).exists())
                && icon
                    .dark
                    .as_ref()
                    .is_some_and(|sub| root_path.join(sub).exists()))
    }

    /// Icon of an app and the program (or shortcut) that it was taken from.
    /// Internal recursive function, it doesn't acquire locks.
    fn find_app_icon<'a>(
        system_pack: &'a IconPack,
        umid: Option<&str>,
        path: Option<&Path>,
    ) -> Option<(&'a Icon, Option<&'a Path>)> {
        let lower_path = path.map(|p| p.to_string_lossy().to_lowercase());

        for entry in &system_pack.entries {
            let IconPackEntry::Unique(entry) = entry else {
                continue;
            };

            let mut found = None;
            if let (Some(entry_umid), Some(umid)) = (&entry.umid, umid)
                && entry_umid == umid
            {
                found = Some(entry);
            }

            if found.is_none()
                && lower_path.is_some()
                && entry
                    .path
                    .as_ref()
                    .map(|p| p.to_string_lossy().to_lowercase())
                    == lower_path
            {
                found = Some(entry);
            }

            if let Some(entry) = found {
                // Check if the entry's own source file was modified since the icon was cached.
                // We always compare against entry.path (not the caller-provided path) because an
                // entry can be found by UMID even when its stored path differs from the provided
                // path (e.g. the exe entry is found by UMID but the caller passes the lnk path).
                //
                // Use `continue` instead of `return false` so that a stale entry (e.g. a
                // leftover from a previous app version whose path has since changed) does not
                // short-circuit the search and prevent a later, valid entry for the same UMID
                // from being found.
                let entry_current_mtime = entry
                    .path
                    .as_deref()
                    .map(strip_icon_index)
                    .as_deref()
                    .and_then(last_edit_at);
                if let (Some(cached), Some(current)) = (entry.source_mtime, entry_current_mtime)
                    && cached != current
                {
                    continue;
                }

                if let Some(redirect) = &entry.redirect {
                    return Self::find_app_icon(system_pack, None, Some(redirect)).or_else(|| {
                        Self::find_shared_file_icon(system_pack, redirect).map(|icon| (icon, None))
                    });
                }

                if let Some(icon) = &entry.icon
                    && Self::icon_exists(system_pack, icon)
                {
                    return Some((icon, entry.path.as_deref()));
                }
            };
        }

        None
    }

    fn find_shared_file_icon<'a>(system_pack: &'a IconPack, path: &Path) -> Option<&'a Icon> {
        let extension = path.extension()?.to_string_lossy().to_lowercase();
        system_pack.entries.iter().find_map(|e| match e {
            IconPackEntry::Shared(s)
                if s.extension.to_lowercase() == extension
                    && Self::icon_exists(system_pack, &s.icon) =>
            {
                Some(&s.icon)
            }
            _ => None,
        })
    }

    /// Get icon pack by app user model id, filename or path
    pub fn has_app_icon(&self, umid: Option<&str>, path: Option<&Path>) -> bool {
        self.with_system_pack(|pack| Self::find_app_icon(pack, umid, path).is_some())
    }

    pub fn has_shared_file_icon(&self, path: &Path) -> bool {
        self.with_system_pack(|pack| Self::find_shared_file_icon(pack, path).is_some())
    }
}

/// see [`ResourceManager::add_system_icon_alias`]
fn add_alias(
    pack: &mut IconPack,
    umid: &str,
    source_umid: Option<&str>,
    source_path: Option<&Path>,
) -> bool {
    let Some((icon, path)) = ResourceManager::find_app_icon(pack, source_umid, source_path) else {
        return false;
    };
    let alias = UniqueIconPackEntry {
        umid: Some(umid.to_owned()),
        path: path.map(Path::to_path_buf),
        redirect: None,
        icon: Some(icon.clone()),
        source_mtime: path.map(strip_icon_index).as_deref().and_then(last_edit_at),
    };
    // the widgets take the first entry of the app id, so an outdated one would hide this
    pack.entries.retain(
        |entry| !matches!(entry, IconPackEntry::Unique(e) if e.umid.as_deref() == Some(umid)),
    );
    pack.add_entry(IconPackEntry::Unique(alias));
    true
}

fn last_edit_at(path: &Path) -> Option<DateTime<Utc>> {
    let meta = std::fs::metadata(path).ok()?;
    let date = meta.modified().ok()?;
    Some(date.into())
}

/// Strips the Windows `path,index` icon notation suffix if present, returning the real file path.
/// For example `"C:\foo\bar.ico,0"` → `PathBuf("C:\foo\bar.ico")`.
/// Paths without a `,<integer>` suffix are returned as-is.
fn strip_icon_index(path: &Path) -> std::borrow::Cow<'_, Path> {
    if let Some(s) = path.to_str()
        && let Some(comma) = s.rfind(',')
        && s[comma + 1..].trim().parse::<i32>().is_ok()
    {
        return std::borrow::Cow::Owned(PathBuf::from(&s[..comma]));
    }
    std::borrow::Cow::Borrowed(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pack on its own folder, which is removed at the end.
    struct TestPack(IconPack);

    impl TestPack {
        fn new(entries: Vec<IconPackEntry>) -> Self {
            let folder =
                std::env::temp_dir().join(format!("ave-icon-pack-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("spotify.webp"), "").unwrap();
            std::fs::write(folder.join("console.webp"), "").unwrap();

            let mut pack = IconPack::default();
            pack.metadata.internal.path = folder;
            pack.entries = entries;
            Self(pack)
        }

        fn has_icon(&self, umid: &str) -> bool {
            ResourceManager::find_app_icon(&self.0, Some(umid), None).is_some()
        }

        /// File of the icon shown for an app id, looked up as the widgets do.
        fn icon_of(&self, umid: &str) -> Option<&str> {
            self.0.entries.iter().find_map(|entry| match entry {
                IconPackEntry::Unique(e) if e.umid.as_deref() == Some(umid) => {
                    e.icon.as_ref()?.base.as_deref()
                }
                _ => None,
            })
        }
    }

    impl Drop for TestPack {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0.metadata.internal.path);
        }
    }

    fn icon(file: &str) -> Icon {
        Icon {
            base: Some(file.to_owned()),
            ..Default::default()
        }
    }

    fn app(umid: Option<&str>, path: &str, icon: Icon) -> IconPackEntry {
        IconPackEntry::Unique(UniqueIconPackEntry {
            umid: umid.map(str::to_owned),
            path: Some(PathBuf::from(path)),
            redirect: None,
            icon: Some(icon),
            source_mtime: None,
        })
    }

    fn shortcut(path: &str, target: &str) -> IconPackEntry {
        IconPackEntry::Unique(UniqueIconPackEntry {
            umid: None,
            path: Some(PathBuf::from(path)),
            redirect: Some(PathBuf::from(target)),
            icon: None,
            source_mtime: None,
        })
    }

    #[test]
    fn an_app_id_gets_the_icon_of_the_shortcut_of_its_program() {
        let mut pack = TestPack::new(vec![
            shortcut(r"C:\Start Menu\Spotify.lnk", r"C:\Spotify\Spotify.exe"),
            app(None, r"C:\Spotify\Spotify.exe", icon("spotify.webp")),
        ]);
        assert!(!pack.has_icon("Spotify.exe"));

        let source = Path::new(r"C:\Start Menu\Spotify.lnk");
        assert!(add_alias(&mut pack.0, "Spotify.exe", None, Some(source)));

        assert!(pack.has_icon("Spotify.exe"));
        assert_eq!(pack.icon_of("Spotify.exe"), Some("spotify.webp"));
        assert_eq!(pack.0.entries.len(), 3, "the other entries stay");
    }

    #[test]
    fn an_app_id_gets_the_icon_of_another_app() {
        let mut pack = TestPack::new(vec![app(
            Some("Family!Spotify"),
            r"C:\Spotify\Spotify.exe",
            icon("spotify.webp"),
        )]);
        assert!(add_alias(
            &mut pack.0,
            "Family!Toasts",
            Some("Family!Spotify"),
            None
        ));
        assert_eq!(pack.icon_of("Family!Toasts"), Some("spotify.webp"));
        assert_eq!(pack.icon_of("Family!Spotify"), Some("spotify.webp"));
    }

    #[test]
    fn an_app_id_gets_the_icon_of_a_kind_of_files() {
        let mut pack = TestPack::new(vec![
            shortcut(r"C:\Start Menu\Services.lnk", r"C:\Windows\services.msc"),
            IconPackEntry::Shared(SharedIconPackEntry {
                extension: "msc".to_owned(),
                icon: icon("console.webp"),
            }),
        ]);
        let source = Path::new(r"C:\Start Menu\Services.lnk");
        assert!(add_alias(&mut pack.0, "Services", None, Some(source)));
        assert_eq!(pack.icon_of("Services"), Some("console.webp"));
    }

    #[test]
    fn an_outdated_icon_of_the_app_id_does_not_hide_the_new_one() {
        let mut pack = TestPack::new(vec![
            app(Some("Spotify"), r"C:\Old\Spotify.exe", icon("deleted.webp")),
            app(None, r"C:\Spotify\Spotify.exe", icon("spotify.webp")),
        ]);
        let source = Path::new(r"C:\Spotify\Spotify.exe");
        assert!(add_alias(&mut pack.0, "Spotify", None, Some(source)));
        assert_eq!(pack.icon_of("Spotify"), Some("spotify.webp"));
    }

    #[test]
    fn nothing_is_shared_from_an_app_without_icon() {
        let mut pack = TestPack::new(vec![app(None, r"C:\App\app.exe", icon("deleted.webp"))]);
        let source = Path::new(r"C:\App\app.exe");
        assert!(!add_alias(&mut pack.0, "App", None, Some(source)));
        assert!(!pack.has_icon("App"));
        assert_eq!(pack.0.entries.len(), 1);
    }
}
