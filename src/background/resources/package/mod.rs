//! Installs the resources shared as `.slu` files: themes, plugins, widgets, icon packs, wallpapers
//! and sound packs.

mod dialogs;
mod downloads;

use std::path::{Path, PathBuf};

use seelen_core::resource::{
    IconPack, Resource, ResourceId, ResourceKind, SluResource, SluResourceFile, Wallpaper,
};
use tauri::Listener;
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

use self::downloads::{download_remote_icons, download_remote_wallpapers};
use crate::{
    app::get_app_handle,
    error::{Result, ResultLogExt},
    get_tokio_handle,
    resources::RESOURCES,
    state::FULL_STATE,
    utils::constants::SEELEN_COMMON,
    widgets::trigger_dialog_backend,
};

const EXTENSION: &str = "slu";

/// Installs the file and tells the user how it went.
pub async fn install_resource_file(path: &Path) -> Result<()> {
    log::trace!("Installing resource: {}", path.display());
    let dialog_id = Uuid::new_v4();
    trigger_dialog_backend(dialogs::installing(dialog_id))?;

    let resource = match install(path).await {
        Ok(resource) => resource,
        Err(err) => {
            trigger_dialog_backend(dialogs::failed(dialog_id, &err.to_string())).log_error();
            return Err(err);
        }
    };

    let (kind, id) = (resource.kind, ResourceId::Remote(resource.id));
    let enable_event = format!("resource::{}::enable", resource.id);
    get_app_handle().once(enable_event.as_str(), move |_| {
        RESOURCES.enable_resource(kind, id.clone());
    });
    trigger_dialog_backend(dialogs::installed(
        dialog_id,
        &resource,
        FULL_STATE.load().locale(),
        &enable_event,
    ))
}

/// The resources watcher loads the files that are stored here.
async fn install(path: &Path) -> Result<Resource> {
    if !path.is_file() || path.extension().is_none_or(|ext| ext != EXTENSION) {
        return Err("Invalid file to load".into());
    }

    let file = SluResourceFile::load(path).await?;
    // the app would hide it, see `ResourceManager::themes` and the rest of the lists
    if file.resource.metadata.premium {
        return Err(t!("resource.needs_account").to_string().into());
    }

    let stored_path = store_on_user_folder(&file).await?;
    let folder = stored_path.parent().ok_or("Path has no parent directory")?;
    match file.resource.kind {
        ResourceKind::IconPack => {
            download_remote_icons(&mut IconPack::load(folder).await?).await?;
        }
        ResourceKind::Wallpaper => {
            download_remote_wallpapers(&mut Wallpaper::load(folder).await?).await?;
        }
        _ => {}
    }
    Ok(file.resource)
}

async fn store_on_user_folder(file: &SluResourceFile) -> Result<PathBuf> {
    let mut path_to_store = user_folder_of(&file.resource.kind).to_path_buf();
    match file.resource.kind {
        ResourceKind::IconPack | ResourceKind::Wallpaper => {
            path_to_store.push(file.resource.id.to_string());
            tokio::fs::create_dir_all(&path_to_store).await?;
            path_to_store.push(format!("metadata.{EXTENSION}"));
        }
        _ => path_to_store.push(format!("{}.{EXTENSION}", file.resource.id)),
    }
    file.store(&path_to_store).await?;
    Ok(path_to_store)
}

fn user_folder_of(kind: &ResourceKind) -> &Path {
    match kind {
        ResourceKind::Theme => SEELEN_COMMON.user_themes_path(),
        ResourceKind::IconPack => SEELEN_COMMON.user_icons_path(),
        ResourceKind::Widget => SEELEN_COMMON.user_widgets_path(),
        ResourceKind::Plugin => SEELEN_COMMON.user_plugins_path(),
        ResourceKind::Wallpaper => SEELEN_COMMON.user_wallpapers_path(),
        ResourceKind::SoundPack => SEELEN_COMMON.user_sounds_path(),
    }
}

impl crate::tauri_handlers::Handlers {
    /// Lets the user pick a `.slu` file and installs it.
    pub fn request_resource_install() -> Result<()> {
        get_app_handle()
            .dialog()
            .file()
            .set_title(t!("resource.pick_file"))
            .add_filter(t!("resource.files"), &[EXTENSION])
            .pick_file(|picked| {
                let Some(Ok(path)) = picked.map(|path| path.simplified().into_path()) else {
                    return;
                };
                get_tokio_handle().spawn(async move {
                    install_resource_file(&path).await.log_error();
                });
            });
        Ok(())
    }
}
