use std::path::Path;

use futures::StreamExt;
use rayon::iter::{IntoParallelIterator, ParallelIterator};
use slu_utils::checksums::{CheckSums, calculate_sha256};

use crate::error::Result;

use tauri::Manager;
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

/// Minisign public key of AVE UI, set when a signed version is built (see `src/build.rs`).
const PUBLIC_KEY: Option<&str> = option_env!("AVE_UI_PUBLIC_KEY");

/// How the origin of the checksums file is verified.
#[derive(Debug, PartialEq)]
enum SignaturePolicy<'a> {
    /// The build has no key: damaged or missing files are detected, replaced checksums are not.
    ChecksumsOnly,
    /// The checksums must be signed by the owner of this public key.
    Signed(&'a str),
}

pub async fn ensure_bundle_files_integrity(app: &tauri::AppHandle) -> Result<()> {
    log::trace!("Validating bundle files integrity");

    let install_dir = app.path().resource_dir()?;
    let static_path = install_dir.join("static");

    let checksums_path = install_dir.join("SHA256SUMS");
    if !checksums_path.exists() {
        return Err("Checksums file not found".into());
    }

    if let SignaturePolicy::Signed(public_key) = signature_policy(PUBLIC_KEY)
        && !crate::is_local_dev()
    {
        let signature_path = install_dir.join("SHA256SUMS.sig");
        verify_external_signature(&checksums_path, &signature_path, public_key)?;
    }
    validate_directory_checksums(&static_path, &checksums_path).await?;

    Ok(())
}

fn signature_policy(public_key: Option<&str>) -> SignaturePolicy<'_> {
    match public_key {
        Some(key) if !key.is_empty() => SignaturePolicy::Signed(key),
        _ => SignaturePolicy::ChecksumsOnly,
    }
}

async fn validate_directory_checksums(base_path: &Path, checksums_path: &Path) -> Result<()> {
    log::trace!("Validating checksums for {}", base_path.display());

    let checksums_content = tokio::fs::read(checksums_path).await?;
    let expected_checksums = CheckSums::parse(&checksums_content)?;

    let root = base_path.parent().unwrap();
    let walk_path = base_path.to_path_buf();
    let files =
        tokio::task::spawn_blocking(move || crate::utils::collect_files(walk_path.as_path()))
            .await
            .map_err(|e| format!("Bundle files listing task failed: {e}"))?;

    let contents = futures::stream::iter(files)
        .map(|path| async move {
            let content = tokio::fs::read(&path).await.ok()?;
            Some((path, content))
        })
        .buffer_unordered(64)
        .filter_map(futures::future::ready)
        .collect::<Vec<_>>()
        .await;

    // Hashing is CPU bound, so it is spread between the cores off the runtime workers
    let hashes = tokio::task::spawn_blocking(move || {
        contents
            .into_par_iter()
            .map(|(path, content)| (path, calculate_sha256(&content)))
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|e| format!("Bundle files hashing task failed: {e}"))?;

    // Store checksums with the path relative to the bundle root
    let mut actual_checksums = CheckSums::new();
    for (path, hash) in hashes {
        let relative_path = path.strip_prefix(root).expect("Strip failed");
        actual_checksums.add_hash(hash, relative_path);
    }

    let diffs = expected_checksums.compare(&actual_checksums);
    if !diffs.is_empty() {
        log::error!("Checksums mismatch: {:#?}", diffs);
        return Err("Checksums does not match".into());
    }

    log::trace!("All Checksums validated successfully");
    Ok(())
}

fn verify_external_signature(file: &Path, signature_file: &Path, key_base64: &str) -> Result<()> {
    let checksums_content = std::fs::read(file)?;
    let signature_content = std::fs::read_to_string(signature_file)?;

    slu_utils::signature::verify_minisign(&checksums_content, &signature_content, key_base64)?;
    log::trace!("Signature verification successful for {}", file.display());
    Ok(())
}

pub fn show_bundle_integrity_dialog(app: &tauri::AppHandle) {
    app.dialog()
        .message(t!("runtime.files_integrity"))
        .title(t!("runtime.files_integrity_title"))
        .kind(MessageDialogKind::Error)
        .blocking_show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_is_only_required_by_builds_with_a_key() {
        assert_eq!(signature_policy(None), SignaturePolicy::ChecksumsOnly);
        assert_eq!(signature_policy(Some("")), SignaturePolicy::ChecksumsOnly);
        assert_eq!(
            signature_policy(Some("key")),
            SignaturePolicy::Signed("key")
        );
    }
}
