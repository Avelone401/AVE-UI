use slu_utils::windows::WindowsString;
use std::{
    io::BufRead,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
};

use image::RgbaImage;
use seelen_core::{resource::Icon, system_state::StartMenuItem};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
use windows::Win32::{
    Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES,
    UI::{
        Controls::{IImageList, ILD_TRANSPARENT},
        Shell::{
            ExtractIconExW, SHFILEINFOW, SHGFI_SYSICONINDEX, SHGSI_SYSICONINDEX, SHGetFileInfoW,
            SHGetImageList, SHGetStockIconInfo, SHIL_JUMBO, SHSTOCKICONID, SHSTOCKICONINFO,
            SIID_SHIELD,
        },
        WindowsAndMessaging::HICON,
    },
};
use windows_core::Owned;

use crate::{
    error::{Result, ResultLogExt},
    resources::{RESOURCES, system_icon_pack::FILE_ICON},
    system_modules::start::StartMenuManager,
    utils::{constants::SEELEN_COMMON, date_based_hex_id},
    windows_api::{
        WindowsApi,
        aumid_registry::{RegisteredAumid, program_of_tray_icon},
        icon::convert_hicon_to_rgba_image,
        msix::MsixAppsManager,
        types::AppUserModelId,
    },
};

use super::{crop_transparent_borders, is_aproximately_a_square, is_glyph_image, save_as_webp};

/// Failures of these apps can be fixed by a start menu refresh (their shortcut was not found yet).
pub fn depends_on_start_menu(app_id: &str) -> bool {
    AppUserModelId::from(app_id.to_owned()).is_property_store()
}

pub(super) fn extract_icon_from_module(path: &Path, index: i32) -> Result<RgbaImage> {
    let path = WindowsString::from(path);
    unsafe {
        let mut hicon = HICON::default();
        let extracted = ExtractIconExW(path.as_pcwstr(), index, Some(&mut hicon), None, 1);
        if extracted == 0 || hicon.is_invalid() {
            return Err(format!("Icon index {index} not found").into());
        }
        let hicon = Owned::new(hicon);

        let image = crop_transparent_borders(&convert_hicon_to_rgba_image(&hicon)?);
        Ok(image)
    }
}

/// Icon of the system stock icon `id` (e.g. the UAC shield), as provided by the current Windows version.
fn get_stock_icon(id: SHSTOCKICONID) -> Result<RgbaImage> {
    let mut info = SHSTOCKICONINFO {
        cbSize: std::mem::size_of::<SHSTOCKICONINFO>() as u32,
        ..Default::default()
    };
    unsafe { SHGetStockIconInfo(id, SHGSI_SYSICONINDEX, &mut info)? };
    get_jumbo_icon(info.iSysImageIndex)
}

/// Icon at `index` of the system image list, at the biggest size available (up to 256x256).
fn get_jumbo_icon(index: i32) -> Result<RgbaImage> {
    unsafe {
        let image_list: IImageList = SHGetImageList(SHIL_JUMBO as i32)?;
        // if 256x256 icon is not available, will use the icons with the most color depth and size
        // this is useful for some icons where color depth is less than 32,
        // example: icon of 124x124 16bits and other 64x64 32bits this will return the 32bits icon
        // color depth is prioritized over size
        let icon = Owned::new(image_list.GetIcon(index, ILD_TRANSPARENT.0)?);
        Ok(crop_transparent_borders(&convert_hicon_to_rgba_image(
            &icon,
        )?))
    }
}

pub(super) fn get_shell_icon(path: &Path) -> Result<RgbaImage> {
    unsafe {
        let normalized = path
            .canonicalize()?
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_owned();
        let path = WindowsString::from(normalized);

        let mut file_info = SHFILEINFOW::default();
        let result = SHGetFileInfoW(
            path.as_pcwstr(),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut file_info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX,
        );

        if result == 0 {
            return Err("Failed to get file information".into());
        }

        // file_info.iIcon = 0 is a valid icon but it is the default icon for files on Windows
        // so we will handle this as no icon to avoid generate unnecessary artifacts
        if file_info.iIcon == 0 {
            return Err("Icon index is 0".into());
        }

        get_jumbo_icon(file_info.iIcon)
    }
}

fn get_icon_from_url_file(path: &Path) -> Result<RgbaImage> {
    let file = std::fs::File::open(path)?;
    let reader = std::io::BufReader::new(file);

    let mut icon_file = None;
    let mut icon_idx: Option<i32> = None;

    // in theory .url files are encoded in UTF-8 so we don't need to use OsString
    for line in reader.lines() {
        let line = line?;
        if let Some(stripped) = line.strip_prefix("IconFile=") {
            icon_file = Some(PathBuf::from(stripped));
        } else if let Some(stripped) = line.strip_prefix("IconIndex=") {
            icon_idx = Some(stripped.parse()?);
        }
    }

    let icon_file = icon_file.ok_or("Url does not have IconFile")?;
    extract_icon_from_module(&icon_file, icon_idx.unwrap_or(0))
}

/// Parses Windows-style `path,index` icon notation (e.g. `C:\foo\bar.ico,0`).
///
/// Returns `(path, index)` only when the string ends with `,<integer>` **and** the path
/// before the comma points to an existing file.
fn parse_path_with_icon_index(raw: &Path) -> Option<(PathBuf, i32)> {
    let s = raw.to_str()?;
    let comma = s.rfind(',')?;
    let index: i32 = s[comma + 1..].trim().parse().ok()?;
    let path = PathBuf::from(s[..comma].trim());
    if path.exists() && !path.is_dir() {
        Some((path, index))
    } else {
        None
    }
}

/// Extracts an icon from a file at a specific resource index and saves it.
///
/// `key` is the original `path,index` string (e.g. `C:\foo\bar.ico,0`) used as the lookup
/// key in RESOURCES, so different indices of the same file are stored independently.
/// `path` is the actual file path without the index suffix.
fn extract_from_module_with_index(key: &Path, path: &Path, index: i32) -> Result<()> {
    if RESOURCES.has_app_icon(None, Some(key)) {
        return Ok(());
    }

    let filestem = path.file_stem().ok_or("Failed to get file stem")?;
    let gen_icon_filename = format!(
        "{}_{}.webp",
        filestem.to_string_lossy(),
        date_based_hex_id()
    );

    log::trace!("Extracting icon (index {index}) for {:?}", path.file_name());

    let image = extract_icon_from_module(path, index)?;
    let image = crop_transparent_borders(&image);

    let gen_icon = Icon {
        base: Some(gen_icon_filename.clone()),
        is_aproximately_square: is_aproximately_a_square(&image),
        ..Default::default()
    };

    save_as_webp(
        &image,
        &SEELEN_COMMON
            .system_icon_pack_path()
            .join(&gen_icon_filename),
    )?;
    RESOURCES.add_system_app_icon(None, Some(key), gen_icon);
    Ok(())
}

/// If the shortcuts to a file can use the icon of the file itself. For the others (folders, parts of
/// the system, files without a type...) the shell gives the right one for the shortcut.
fn has_icon_to_share(target: &Path) -> bool {
    let extension = target.extension().map(|ext| ext.to_ascii_lowercase());
    extension.is_some_and(|ext| ext != "ico" && ext != "lnk") && !target.is_dir()
}

/// returns the path of the icon extracted from the executable or copied if is an UWP app.
///
/// If the icon already exists, it returns the path instead overriding, this is needed for allow user custom icons.
///
/// umid on this case only applys to Property Store umid
pub fn extract_from_file(origin: &Path) -> Result<()> {
    if !origin.exists() || origin.is_dir() {
        // Handle Windows path,index notation (e.g. "C:\path\app.exe,2" or "file.ico,0")
        if let Some((real_path, index)) = parse_path_with_icon_index(origin) {
            return extract_from_module_with_index(origin, &real_path, index);
        }
        return Err(format!("File not found: {}", origin.display()).into());
    }

    let origin_ext = match origin.extension() {
        Some(ext) => ext.to_string_lossy().to_lowercase(),
        // no extension === no icon
        None => return Ok(()),
    };

    // ico files are by itself an icon
    if origin_ext == "ico" {
        return Ok(());
    }

    let is_exe_file = origin_ext == "exe";
    let is_lnk_file = origin_ext == "lnk";
    let is_url_file = origin_ext == "url";

    if is_exe_file || is_lnk_file || is_url_file {
        if RESOURCES.has_app_icon(None, Some(origin)) {
            return Ok(());
        }
    } else if RESOURCES.has_shared_file_icon(origin) {
        return Ok(());
    }

    let file_name = origin.file_name().ok_or("Failed to get file name")?;
    let filestem = origin.file_stem().ok_or("Failed to get file stem")?;

    let gen_icon_filename = format!(
        "{}_{}.webp",
        filestem.to_string_lossy(),
        date_based_hex_id()
    );
    let mut gen_icon = Icon {
        base: Some(gen_icon_filename.clone()),
        ..Default::default()
    };

    log::trace!("Extracting icon for {file_name:?}");

    if origin_ext == "url" {
        let image = get_icon_from_url_file(origin)?;
        gen_icon.is_aproximately_square = is_aproximately_a_square(&image);
        save_as_webp(
            &image,
            &SEELEN_COMMON
                .system_icon_pack_path()
                .join(&gen_icon_filename),
        )?;
        RESOURCES.add_system_app_icon(None, Some(origin), gen_icon);
        return Ok(());
    }

    let mut umid = None;
    if is_lnk_file {
        umid = WindowsApi::get_file_umid(origin).ok();
        let has_custom_icon = WindowsApi::resolve_lnk_custom_icon_path(origin).is_ok();

        if !has_custom_icon {
            let (target, ..) = WindowsApi::resolve_lnk_target(origin)?;
            if has_icon_to_share(&target) {
                match extract_from_file(&target) {
                    // e.g. the websites without an icon have the one of their type
                    Err(err) if !RESOURCES.has_shared_file_icon(&target) => return Err(err),
                    _ => RESOURCES.add_system_icon_redirect(umid, origin, &target),
                }
                return Ok(());
            }
        }
    }

    // consent.exe has no icon, the native taskbar shows the UAC shield for its prompts (#1980)
    let icon = if is_exe_file && file_name.eq_ignore_ascii_case("consent.exe") {
        get_stock_icon(SIID_SHIELD)
    } else {
        // try get the icon directly from the file
        get_shell_icon(origin)
    };
    let icon = match icon {
        Err(_) if !is_exe_file && !is_lnk_file => {
            RESOURCES.add_system_file_icon(
                &origin_ext,
                Icon {
                    base: Some(FILE_ICON.to_owned()),
                    ..Default::default()
                },
            );
            return Ok(());
        }
        icon => icon?,
    };
    gen_icon.is_aproximately_square = is_aproximately_a_square(&icon);

    if is_exe_file || is_lnk_file {
        save_as_webp(
            &icon,
            &SEELEN_COMMON
                .system_icon_pack_path()
                .join(&gen_icon_filename),
        )?;
        RESOURCES.add_system_app_icon(umid.as_deref(), Some(origin), gen_icon);
    } else {
        let gen_icon_filename = format!("{}_{}.webp", origin_ext, date_based_hex_id());
        save_as_webp(
            &icon,
            &SEELEN_COMMON
                .system_icon_pack_path()
                .join(&gen_icon_filename),
        )?;
        gen_icon.base = Some(gen_icon_filename);
        RESOURCES.add_system_file_icon(&origin_ext, gen_icon);
    }

    Ok(())
}

/// Extracts and saves the icon of the app with the specified app user model id.
pub fn extract_from_app_id(app_id: &str) -> Result<()> {
    let aumid = AppUserModelId::from(app_id.to_owned());
    match &aumid {
        AppUserModelId::Appx(app_umid) => {
            let msix_manager = MsixAppsManager::instance();
            let path = msix_manager.get_app_path(app_umid)?;
            {
                // the apps of a package can share the program, each one of them has its own icon
                if RESOURCES.has_app_icon(Some(aumid.as_str()), None) {
                    return Ok(());
                }
            }

            log::trace!("Extracting icon for {app_umid:?}");
            let mut gen_icon = Icon::default();
            let (light_path, dark_path) = msix_manager.get_app_icon_path(app_umid)?;

            let name = date_based_hex_id();

            let light_rgba = image::open(&light_path)?.to_rgba8();
            let light_rgba = crop_transparent_borders(&light_rgba);

            if light_path != dark_path {
                let dark_rgba = image::open(&dark_path)?.to_rgba8();
                let dark_rgba = crop_transparent_borders(&dark_rgba);

                save_as_webp(
                    &light_rgba,
                    &SEELEN_COMMON
                        .system_icon_pack_path()
                        .join(format!("{name}_light.webp")),
                )?;
                save_as_webp(
                    &dark_rgba,
                    &SEELEN_COMMON
                        .system_icon_pack_path()
                        .join(format!("{name}_dark.webp")),
                )?;

                gen_icon.light = Some(format!("{name}_light.webp"));
                gen_icon.dark = Some(format!("{name}_dark.webp"));
            } else {
                save_as_webp(
                    &light_rgba,
                    &SEELEN_COMMON
                        .system_icon_pack_path()
                        .join(format!("{name}.webp")),
                )?;
                gen_icon.base = Some(format!("{name}.webp"));
            }

            gen_icon.is_aproximately_square = is_aproximately_a_square(&light_rgba);

            RESOURCES.add_system_app_icon(Some(app_umid), path.as_deref(), gen_icon);
            Ok(())
        }
        AppUserModelId::PropertyStore(app_umid) => {
            if RESOURCES.has_app_icon(Some(app_umid), None) {
                return Ok(());
            }
            icon_sources(app_umid)
                .any(|source| source.share_with(app_umid).ok_logged().is_some())
                .then_some(())
                .ok_or(format!("No icon found for umid {app_umid}").into())
        }
    }
}

const SYSTEM_SETTINGS_UMID: &str =
    "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";

/// Where the icon of an app id that isn't of a packaged app can be taken from.
#[derive(Debug, PartialEq, Eq)]
enum IconSource {
    /// Program or shortcut.
    File(PathBuf),
    /// Packaged app, by its umid.
    App(String),
    /// Picture that the program registered for its notifications.
    Picture(PathBuf),
}

/// The places where the icon can be, the best one goes first. They are only searched while
/// the previous ones fail.
fn icon_sources(umid: &str) -> impl Iterator<Item = IconSource> {
    let start = StartMenuManager::instance();
    let registered = LazyLock::new(move || RegisteredAumid::open(umid));

    (0..)
        .map_while(move |step| {
            Some(match step {
                0 => start.get_by_file_umid(umid).map(IconSource::from),
                1 => program_from_path_id(umid).map(IconSource::File),
                2 => running_program(umid).map(IconSource::File),
                // extra ids of a packaged app, as the ones that Phone Link has for each phone app
                3 => umid
                    .split_once('!')
                    .and_then(|(family, _)| start.get_by_package_family(family))
                    .map(IconSource::from),
                4 => (registered.as_ref())
                    .and_then(|registered| registered.display_name())
                    .and_then(|name| start.get_by_display_name(&name))
                    .map(IconSource::from),
                5 => (registered.as_ref())
                    .and_then(|registered| registered.icon())
                    .map(IconSource::Picture),
                // the shell deletes the picture of a tray icon together with the icon
                6 => program_of_tray_icon(umid).map(IconSource::File),
                // the parts of Windows without an icon are managed on its settings
                7 => umid
                    .starts_with("Windows.")
                    .then(|| IconSource::App(SYSTEM_SETTINGS_UMID.to_owned())),
                _ => return None,
            })
        })
        .flatten()
}

impl From<Arc<StartMenuItem>> for IconSource {
    fn from(item: Arc<StartMenuItem>) -> Self {
        match &item.umid {
            Some(umid) if item.path.as_os_str().is_empty() => IconSource::App(umid.clone()),
            _ => IconSource::File(item.path.clone()),
        }
    }
}

impl IconSource {
    fn share_with(&self, umid: &str) -> Result<()> {
        let shared = match self {
            IconSource::File(path) => {
                extract_from_file(path)?;
                RESOURCES.has_app_icon(Some(umid), None)
                    || RESOURCES.add_system_icon_alias(umid, None, Some(path))
            }
            IconSource::App(app_umid) => {
                // the ids that aren't of an installed app are looked for on other apps, that could
                // send back here forever
                if AppUserModelId::from(app_umid.clone()).is_property_store() {
                    return Err(format!("{app_umid} is not installed").into());
                }
                extract_from_app_id(app_umid)?;
                RESOURCES.add_system_icon_alias(umid, Some(app_umid), None)
            }
            IconSource::Picture(path) => {
                let icon = save_picture(&read_picture(path)?)?;
                RESOURCES.add_system_app_icon(Some(umid), None, icon);
                true
            }
        };
        shared
            .then_some(())
            .ok_or(format!("{self:?} has no icon for {umid}").into())
    }
}

/// Some ids are the path of the program, with the known folders replaced by their guid.
fn program_from_path_id(umid: &str) -> Option<PathBuf> {
    let path = WindowsApi::resolve_guid_path(umid.replace('/', "\\")).ok()?;
    (path.is_absolute() && path.is_file()).then_some(path)
}

/// The programs that never set their id play media with the name of their file as id.
fn running_program(umid: &str) -> Option<PathBuf> {
    if !umid.to_lowercase().ends_with(".exe") {
        return None;
    }
    let mut system = sysinfo::System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    system
        .processes()
        .values()
        .filter_map(|process| process.exe())
        .find(|exe| {
            exe.file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case(umid))
        })
        .map(Path::to_path_buf)
}

/// The files of the other types are shown by the shell with the icon of their type.
fn has_icon_of_its_own(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("ico"))
}

/// An image, or a file with icons that can be followed by `,index`.
fn read_picture(location: &Path) -> Result<RgbaImage> {
    let picture = match parse_path_with_icon_index(location) {
        // the first icon is the one of the file itself, the shell has it on a bigger size
        Some((path, 0)) if has_icon_of_its_own(&path) => get_shell_icon(&path)?,
        Some((path, index)) => extract_icon_from_module(&path, index)?,
        None => match image::ImageReader::open(location)?
            .with_guessed_format()?
            .decode()
        {
            Ok(picture) => picture.to_rgba8(),
            Err(_) => get_shell_icon(location)?,
        },
    };
    Ok(crop_transparent_borders(&picture))
}

/// Saves a picture on the pack. The black or white glyphs are saved on both colors, as they would
/// disappear over the surfaces of the opposite theme.
fn save_picture(picture: &RgbaImage) -> Result<Icon> {
    let name = date_based_hex_id();
    let save = |picture: &RgbaImage, suffix: &str| -> Result<Option<String>> {
        let file = format!("{name}{suffix}.webp");
        save_as_webp(picture, &SEELEN_COMMON.system_icon_pack_path().join(&file))?;
        Ok(Some(file))
    };

    if is_gray_glyph(picture) {
        return Ok(Icon {
            light: save(&painted(picture, 0), "_light")?,
            dark: save(&painted(picture, 255), "_dark")?,
            ..Default::default()
        });
    }
    Ok(Icon {
        base: save(picture, "")?,
        is_aproximately_square: is_aproximately_a_square(picture),
        ..Default::default()
    })
}

fn is_gray_glyph(picture: &RgbaImage) -> bool {
    let is_gray = |pixel: &image::Rgba<u8>| pixel[0] == pixel[1] && pixel[1] == pixel[2];
    is_glyph_image(picture)
        && picture
            .pixels()
            .find(|pixel| pixel[3] > 0)
            .is_some_and(is_gray)
        // a full square is a picture, not a shape
        && picture.pixels().any(|pixel| pixel[3] == 0)
}

fn painted(glyph: &RgbaImage, gray: u8) -> RgbaImage {
    let mut glyph = glyph.clone();
    for pixel in glyph.pixels_mut() {
        pixel.0 = [gray, gray, gray, pixel[3]];
    }
    glyph
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    fn picture(pixels: &[[u8; 4]]) -> RgbaImage {
        RgbaImage::from_fn(pixels.len() as u32, 1, |x, _| Rgba(pixels[x as usize]))
    }

    #[test]
    fn only_the_shapes_without_color_are_repainted() {
        assert!(is_gray_glyph(&picture(&[
            [255, 255, 255, 255],
            [255, 255, 255, 90],
            [0; 4]
        ])));
        assert!(is_gray_glyph(&picture(&[[0, 0, 0, 255], [0; 4]])));

        assert!(
            !is_gray_glyph(&picture(&[[200, 0, 0, 255], [0; 4]])),
            "one color"
        );
        assert!(!is_gray_glyph(&picture(&[
            [255, 255, 255, 255],
            [0, 120, 215, 255],
            [0; 4]
        ])));
        assert!(
            !is_gray_glyph(&picture(&[[255, 255, 255, 255]])),
            "full square"
        );
    }

    #[test]
    fn a_repainted_shape_keeps_its_transparency() {
        let white = picture(&[[255, 255, 255, 255], [255, 255, 255, 90], [0; 4]]);
        assert_eq!(
            painted(&white, 0),
            picture(&[[0, 0, 0, 255], [0, 0, 0, 90], [0; 4]])
        );
    }

    #[test]
    fn a_shortcut_uses_the_icon_of_its_target_only_if_it_has_one() {
        assert!(has_icon_to_share(Path::new(r"C:\Apps\app.exe")));
        assert!(has_icon_to_share(Path::new(r"C:\Notes\notes.txt")));
        assert!(has_icon_to_share(Path::new(r"C:\Links\site.url")));

        assert!(!has_icon_to_share(Path::new(r"C:\Windows")), "folder");
        assert!(!has_icon_to_share(Path::new(r"C:\Apps\App.ICO")));
        assert!(!has_icon_to_share(Path::new(r"C:\Apps\other.lnk")));
        assert!(!has_icon_to_share(Path::new(r"C:\Apps\LICENSE")));
        assert!(!has_icon_to_share(Path::new("")), "part of the system");
    }

    /// The shell has the same picture for all the libraries, whatever icons they have inside.
    #[test]
    fn the_first_icon_of_a_library_is_the_one_inside() {
        let library = Path::new(&std::env::var("SystemRoot").unwrap())
            .join("System32")
            .join("imageres.dll");
        let first = PathBuf::from(format!("{},0", library.display()));
        assert_eq!(
            read_picture(&first).unwrap(),
            crop_transparent_borders(&extract_icon_from_module(&library, 0).unwrap())
        );
    }

    #[test]
    fn an_app_is_taken_by_its_shortcut_or_by_its_umid() {
        let mut item = StartMenuItem {
            path: PathBuf::from(r"C:\Start Menu\App.lnk"),
            umid: Some("App".to_owned()),
            toast_activator: None,
            target: None,
            display_name: "App".to_owned(),
        };
        assert_eq!(
            IconSource::from(Arc::new(item.clone())),
            IconSource::File(item.path.clone())
        );
        item.path = PathBuf::new();
        assert_eq!(
            IconSource::from(Arc::new(item)),
            IconSource::App("App".to_owned())
        );
    }

    /// The icon of an unknown id is looked for on other apps, that could send back to the same id.
    #[test]
    fn an_app_that_is_not_installed_is_not_looked_for_again() {
        let missing = "Missing.App_8wekyb3d8bbwe!App";
        let error = IconSource::App(missing.to_owned())
            .share_with(missing)
            .unwrap_err();
        assert!(error.to_string().contains("not installed"), "{error}");
    }
}
