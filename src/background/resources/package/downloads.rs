//! Files that a resource links instead of containing them: icons of the icon packs and wallpapers.

use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::LazyLock,
    time::Duration,
};

use seelen_core::resource::{Icon, IconPack, IconPackEntry, SluResource, Wallpaper};
use url::Url;

use crate::{error::Result, utils::date_based_hex_id};

const DOWNLOAD_MAX_ATTEMPTS: u32 = 3;
const DOWNLOAD_RETRY_DELAY: Duration = Duration::from_secs(2);
/// Videos can be hundreds of MB.
const WALLPAPER_TIMEOUT: Duration = Duration::from_secs(3600);

static HTTP_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent(concat!("AVE-UI/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("failed to build reqwest client")
});

pub async fn download_remote_icons(pack: &mut IconPack) -> Result<()> {
    if pack.remote_entries.is_empty() || pack.downloaded {
        return Ok(());
    }

    let folder_to_store = pack.metadata.directory()?;
    let mut entries = Vec::new();

    for entry in &pack.remote_entries {
        let mut new_entry = entry.clone();

        match &mut new_entry {
            IconPackEntry::Unique(entry) => {
                if let Some(icon) = &mut entry.icon {
                    *icon = download_entry_icons(icon, &folder_to_store).await?;
                }
            }
            IconPackEntry::Shared(entry) => {
                entry.icon = download_entry_icons(&entry.icon, &folder_to_store).await?;
            }
            IconPackEntry::Custom(entry) => {
                entry.icon = download_entry_icons(&entry.icon, &folder_to_store).await?;
            }
        }

        entries.push(new_entry);
    }

    pack.entries = entries;
    pack.downloaded = true;
    pack.save().await?;
    Ok(())
}

pub async fn download_remote_wallpapers(wallpaper: &mut Wallpaper) -> Result<()> {
    if wallpaper.url.is_none() && wallpaper.thumbnail_url.is_none() {
        return Ok(());
    }

    let folder_to_store = wallpaper.metadata.directory()?;

    if let Some(url) = &wallpaper.url {
        wallpaper.filename = Some(download_wallpaper_file(url, &folder_to_store).await?);
    }

    // the thumbnail is not essential, so failures are only logged
    if let Some(url) = &wallpaper.thumbnail_url {
        match download_wallpaper_file(url, &folder_to_store).await {
            Ok(filename) => wallpaper.thumbnail_filename = Some(filename),
            Err(err) => log::error!("Failed to download wallpaper thumbnail: {err}"),
        }
    }

    wallpaper.save().await?;
    Ok(())
}

// download remote icon url and save it on the parent path + random hash.
async fn download_entry_icons(icon: &Icon, folder_to_store: &Path) -> Result<Icon> {
    let mut resolved = icon.clone();

    let download_filename = async |url: &str| -> Result<String> {
        Ok(download_icon(url, folder_to_store)
            .await?
            .file_name()
            .ok_or("Could not get file name")?
            .to_string_lossy()
            .to_string())
    };

    if let Some(url) = &icon.base {
        resolved.base = download_filename(url).await.ok();
    }

    if let Some(url) = &icon.light {
        resolved.light = download_filename(url).await.ok();
    }

    if let Some(url) = &icon.dark {
        resolved.dark = download_filename(url).await.ok()
    }

    if let Some(url) = &icon.mask {
        resolved.mask = download_filename(url).await.ok();
    }

    Ok(resolved)
}

/// Returns the path of the downloaded icon, once checked that it is an image.
async fn download_icon(url: &str, folder_to_store: &Path) -> Result<PathBuf> {
    if !folder_to_store.is_dir() {
        return Err("Folder to store is not a directory".into());
    }

    let bytes = HTTP_CLIENT
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;

    let format = image::guess_format(&bytes)?;
    let icon = image::load_from_memory_with_format(&bytes, format)?;
    let extension = format
        .extensions_str()
        .first()
        .ok_or("Could not get extension")?;

    let icon_path = folder_to_store.join(format!("{}.{}", date_based_hex_id(), extension));
    icon.save(&icon_path)?;
    Ok(icon_path)
}

/// Returns the name of the downloaded file.
async fn download_wallpaper_file(url: &Url, folder_to_store: &Path) -> Result<String> {
    let extension = wallpaper_extension(url).ok_or("The link is not an image nor a video")?;
    std::fs::create_dir_all(folder_to_store)?;

    for attempt in 1..DOWNLOAD_MAX_ATTEMPTS {
        match try_download_wallpaper_file(url, folder_to_store, &extension).await {
            Ok(filename) => return Ok(filename),
            Err(err) => {
                log::warn!(
                    "Failed to download asset (attempt {attempt}/{DOWNLOAD_MAX_ATTEMPTS}): {err}"
                );
                tokio::time::sleep(DOWNLOAD_RETRY_DELAY).await;
            }
        }
    }

    // Last attempt: let the error propagate directly instead of tracking it manually.
    try_download_wallpaper_file(url, folder_to_store, &extension).await
}

async fn try_download_wallpaper_file(
    url: &Url,
    folder_to_store: &Path,
    extension: &str,
) -> Result<String> {
    let mut response = HTTP_CLIENT
        .get(url.as_str())
        .timeout(WALLPAPER_TIMEOUT)
        .send()
        .await?
        .error_for_status()?;

    let filename = format!("{}.{}", date_based_hex_id(), extension);

    // Stream chunks to disk to avoid buffering the whole file in memory.
    let mut file = std::fs::File::create(folder_to_store.join(&filename))?;
    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk)?;
    }
    file.flush()?;

    Ok(filename)
}

/// Extension of the linked file, only if it is one of the wallpaper formats.
fn wallpaper_extension(url: &Url) -> Option<String> {
    let (_, extension) = url.path().rsplit_once('.')?;
    let extension = extension.to_lowercase();
    let supported = Wallpaper::SUPPORTED_IMAGES.contains(&extension.as_str())
        || Wallpaper::SUPPORTED_VIDEOS.contains(&extension.as_str());
    supported.then_some(extension)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_wallpaper_formats_are_downloaded() {
        let extension = |url: &str| wallpaper_extension(&Url::parse(url).unwrap());

        assert_eq!(
            extension("https://example.com/a/lake.jpg"),
            Some("jpg".into())
        );
        assert_eq!(
            extension("https://example.com/lake.v2.WEBM?size=big"),
            Some("webm".into())
        );
        for not_supported in [
            "https://example.com/setup.exe",
            "https://example.com/lake",
            "https://example.com/v1.2/lake",
            "https://example.com/",
        ] {
            assert_eq!(extension(not_supported), None, "{not_supported}");
        }
    }
}
