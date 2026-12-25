//! The pictures of the apps. Same rules as `IconPackManager.getIconEntry` of the web parts.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Arc,
};

use seelen_core::resource::{Icon, IconPack, IconPackEntry, IconPackId, UniqueIconPackEntry};

/// From the most to the least important one.
pub fn active(packs: &[Arc<IconPack>], ids: &[IconPackId]) -> Vec<Arc<IconPack>> {
    let packs = ids
        .iter()
        .rev()
        .filter_map(|id| packs.iter().find(|pack| pack.id == *id));
    packs.cloned().collect()
}

/// `is_dark` is about the background that the picture will have.
pub fn find(
    packs: &[Arc<IconPack>],
    umid: Option<&str>,
    path: Option<&Path>,
    is_dark: bool,
) -> Option<PathBuf> {
    let mut umid = umid;
    let mut path = path.map(lowercase);
    let mut seen = HashSet::new();
    loop {
        if let Some(path) = &path
            && !seen.insert(path.clone())
        {
            // two shortcuts that go to each other
            return None;
        }

        let entry = packs.iter().find_map(|pack| {
            let entry = find_app(pack, umid, path.as_deref())?;
            (entry.redirect.is_some() || entry.icon.is_some()).then_some((pack, entry))
        });
        let Some((pack, entry)) = entry else {
            return find_kind(packs, path.as_deref()?, is_dark);
        };
        let Some(target) = &entry.redirect else {
            return picture(pack, entry.icon.as_ref()?, is_dark);
        };
        umid = None;
        path = Some(lowercase(target));
    }
}

fn lowercase(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

fn file_name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

fn find_app<'a>(
    pack: &'a IconPack,
    umid: Option<&str>,
    path: Option<&str>,
) -> Option<&'a UniqueIconPackEntry> {
    let apps = || {
        pack.entries.iter().filter_map(|entry| match entry {
            IconPackEntry::Unique(app) => Some(app),
            _ => None,
        })
    };
    let by_id = umid.and_then(|umid| apps().find(|app| app.umid.as_deref() == Some(umid)));
    by_id.or_else(|| {
        let path = path?;
        // many programs change of folder on every update
        let program = path.ends_with(".exe").then(|| file_name(path));
        apps().find(|app| {
            let mine = app.path.as_deref().map(lowercase);
            mine.is_some_and(|mine| mine == path || Some(file_name(&mine)) == program)
        })
    })
}

fn find_kind(packs: &[Arc<IconPack>], path: &str, is_dark: bool) -> Option<PathBuf> {
    let extension = Path::new(path).extension()?.to_str()?;
    packs.iter().find_map(|pack| {
        let icon = pack.entries.iter().find_map(|entry| match entry {
            IconPackEntry::Shared(kind) if kind.extension.to_lowercase() == extension => {
                Some(&kind.icon)
            }
            _ => None,
        })?;
        picture(pack, icon, is_dark)
    })
}

fn picture(pack: &IconPack, icon: &Icon, is_dark: bool) -> Option<PathBuf> {
    let own = if is_dark { &icon.dark } else { &icon.light };
    let name = own.as_ref().or(icon.base.as_ref())?;
    Some(pack.metadata.internal.path.join(name))
}

#[cfg(test)]
mod tests {
    use seelen_core::resource::SharedIconPackEntry;

    use super::*;

    fn pack(id: &str, entries: Vec<IconPackEntry>) -> Arc<IconPack> {
        let mut pack = IconPack {
            id: id.into(),
            entries,
            ..Default::default()
        };
        pack.metadata.internal.path = PathBuf::from(id);
        Arc::new(pack)
    }

    fn picture(name: &str) -> Icon {
        Icon {
            base: Some(name.into()),
            ..Default::default()
        }
    }

    fn entry(umid: Option<&str>, path: Option<&str>) -> UniqueIconPackEntry {
        UniqueIconPackEntry {
            umid: umid.map(Into::into),
            path: path.map(Into::into),
            redirect: None,
            icon: None,
            source_mtime: None,
        }
    }

    fn app(umid: Option<&str>, path: Option<&str>, name: &str) -> IconPackEntry {
        IconPackEntry::Unique(UniqueIconPackEntry {
            icon: Some(picture(name)),
            ..entry(umid, path)
        })
    }

    fn shortcut(path: &str, target: &str) -> IconPackEntry {
        IconPackEntry::Unique(UniqueIconPackEntry {
            redirect: Some(target.into()),
            ..entry(None, Some(path))
        })
    }

    fn kind(extension: &str, name: &str) -> IconPackEntry {
        IconPackEntry::Shared(SharedIconPackEntry {
            extension: extension.into(),
            icon: picture(name),
        })
    }

    fn found(packs: &[Arc<IconPack>], umid: Option<&str>, path: Option<&str>) -> Option<String> {
        let picture = find(packs, umid, path.map(Path::new), true)?;
        Some(picture.to_string_lossy().replace('\\', "/"))
    }

    #[test]
    fn the_last_active_pack_is_the_most_important() {
        let packs = [
            pack("@system/icon-pack", vec![app(Some("Spotify"), None, "a")]),
            pack("@me/pack", vec![app(Some("Spotify"), None, "b")]),
            pack("@me/other", vec![app(Some("Spotify"), None, "c")]),
        ];
        let ids = ["@system/icon-pack", "@me/pack", "@me/gone"].map(Into::into);
        let packs = active(&packs, &ids);
        let ids: Vec<String> = packs.iter().map(|pack| pack.id.to_string()).collect();
        assert_eq!(ids, ["@me/pack", "@system/icon-pack"]);
        assert_eq!(
            found(&packs, Some("Spotify"), None).as_deref(),
            Some("@me/pack/b")
        );
    }

    #[test]
    fn an_app_is_found_by_its_id_before_its_path() {
        let packs = [pack(
            "p",
            vec![
                app(None, Some(r"C:\Apps\Brave.exe"), "brave"),
                app(Some("Brave.App"), Some(r"C:\Apps\Brave.exe"), "web-app"),
            ],
        )];
        let path = Some(r"c:\apps\brave.exe");
        assert_eq!(
            found(&packs, Some("Brave.App"), path).as_deref(),
            Some("p/web-app")
        );
        assert_eq!(
            found(&packs, Some("Unknown"), path).as_deref(),
            Some("p/brave")
        );
        assert_eq!(found(&packs, Some("Unknown"), None), None);
        assert_eq!(found(&packs, None, None), None);
    }

    #[test]
    fn a_program_is_found_by_its_name_on_another_folder() {
        let packs = [pack(
            "p",
            vec![
                app(None, Some(r"C:\Old\mysteam.exe"), "mine"),
                app(None, Some(r"C:\Old\Steam.exe"), "steam"),
                app(None, Some(r"C:\Old\notes.txt"), "notes"),
            ],
        )];
        assert_eq!(
            found(&packs, None, Some(r"D:\New\steam.exe")).as_deref(),
            Some("p/steam")
        );
        assert_eq!(found(&packs, None, Some(r"D:\New\notes.txt")), None);
    }

    #[test]
    fn a_shortcut_has_the_picture_of_its_target() {
        let packs = [pack(
            "p",
            vec![
                shortcut(r"C:\Start\Spotify.lnk", r"C:\Apps\Spotify.exe"),
                app(None, Some(r"C:\Apps\Spotify.exe"), "spotify"),
                shortcut(r"C:\Start\a.lnk", r"C:\Start\b.lnk"),
                shortcut(r"C:\Start\b.lnk", r"C:\Start\a.lnk"),
                shortcut(r"C:\Start\self.lnk", r"C:\Start\self.lnk"),
            ],
        )];
        assert_eq!(
            found(&packs, None, Some(r"C:\Start\Spotify.lnk")).as_deref(),
            Some("p/spotify")
        );
        assert_eq!(found(&packs, None, Some(r"C:\Start\a.lnk")), None);
        assert_eq!(found(&packs, None, Some(r"C:\Start\self.lnk")), None);
    }

    #[test]
    fn other_files_have_the_picture_of_their_kind() {
        let packs = [pack("p", vec![kind("TXT", "text")])];
        assert_eq!(
            found(&packs, None, Some(r"C:\Desk\notes.txt")).as_deref(),
            Some("p/text")
        );
        assert_eq!(found(&packs, None, Some(r"C:\Desk\some.txt\notes")), None);
    }

    #[test]
    fn takes_the_picture_made_for_its_background() {
        let both = Icon {
            light: Some("light".into()),
            dark: Some("dark".into()),
            ..picture("base")
        };
        let packs = [pack(
            "p",
            vec![
                IconPackEntry::Unique(UniqueIconPackEntry {
                    icon: Some(both),
                    ..entry(Some("App"), None)
                }),
                app(Some("Other"), None, "base"),
            ],
        )];
        let name = |umid: &str, is_dark: bool| {
            find(&packs, Some(umid), None, is_dark)
                .and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
        };
        assert_eq!(name("App", true).as_deref(), Some("dark"));
        assert_eq!(name("App", false).as_deref(), Some("light"));
        assert_eq!(name("Other", true).as_deref(), Some("base"));
    }
}
