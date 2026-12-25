use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
};

use serde::{Deserialize, Serialize};
use slu_utils::{Debounce, debounce};

use crate::{
    error::{Result, ResultLogExt},
    event_manager,
    system_modules::start::{StartMenuEvent, StartMenuManager},
    utils::{constants::SEELEN_COMMON, lock_free::SyncVec},
};

use super::imp;

/// Bumped when the format of [`IconExtractorRequest`] changes, or when icons that weren't found
/// before can be, so they are tried again.
const FAILURES_CACHE_FILE: &str = "icon_failures5.yml";

/// File extensions that are per-file (each has its own unique icon).
/// Everything else is per-extension (all files of that type share the same shell icon).
const PER_FILE_EXTENSIONS: &[&str] = &["exe", "lnk", "url"];

/// The file of the Windows `path,index` icon notation (e.g. `"file.ico,0"` → `"file.ico"`),
/// `None` for the normal paths.
fn file_of_indexed_icon(path: &Path) -> Option<&Path> {
    let (file, index) = path.to_str()?.rsplit_once(',')?;
    index.trim().parse::<i32>().ok()?;
    Some(Path::new(file))
}

/// The extension of a file that has the same icon as all the files of its type.
fn type_with_shared_icon(path: &Path) -> Option<String> {
    if file_of_indexed_icon(path).is_some() {
        return None; // one of the icons inside of the file
    }
    let extension = path.extension()?.to_string_lossy().to_lowercase();
    (!PER_FILE_EXTENSIONS.contains(&extension.as_str())).then_some(extension)
}

pub struct IconExtractor {
    failures: SyncVec<IconExtractorRequest>,
    save_failures: Debounce<()>,
}

/// Represents a request to extract an icon.
///
/// - `AppUMID`: extract by application user model ID.
/// - `Path`: extract from a specific file path (used for exe/lnk/url).
/// - `Extension`: marks an entire file extension as failed (e.g. `"js"` covers all `*.js` files).
///   This avoids storing hundreds of individual path failures for non-executable file types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum IconExtractorRequest {
    AppUMID(String),
    Path(PathBuf),
    /// Glob-like failure record: any file with this extension should be skipped.
    Extension(String),
}

#[derive(Debug, Clone)]
pub struct IconExtractorTask {
    request: IconExtractorRequest,
    /// When `true` this is a revalidation attempt; extraction errors are silently ignored
    /// (they are already known failures and will be re-recorded if they still fail).
    revalidating: bool,
}

event_manager!(IconExtractor, IconExtractorTask);

impl IconExtractor {
    fn create() -> Self {
        let mut extractor = Self {
            failures: SyncVec::new(),
            save_failures: debounce(
                |_| {
                    let path = SEELEN_COMMON.app_cache_dir().join(FAILURES_CACHE_FILE);
                    if let Ok(file) = std::fs::File::create(&path) {
                        serde_yaml::to_writer(file, &Self::instance().failures.to_vec())
                            .log_error();
                    }
                },
                std::time::Duration::from_secs(2),
            ),
        };

        extractor.init().log_error();

        Self::subscribe(|task| {
            let m = Self::instance();
            if m.is_failed(&task.request) {
                return;
            }

            let Err(err) = Self::process(&task.request) else {
                return;
            };
            if !m.record_failure(task.request) {
                log::debug!("There is no file to extract its icon: {err}");
                return;
            }
            m.save_failures.call(());
            if !task.revalidating {
                log::error!("Failed to extract icon: {err}");
            }
        });

        StartMenuManager::subscribe(|event| {
            if matches!(event, StartMenuEvent::ItemsRefreshed) {
                Self::instance().revalidate_property_store_failures();
            }
        });

        extractor
    }

    pub fn init(&mut self) -> Result<()> {
        let cached = SEELEN_COMMON.app_cache_dir().join(FAILURES_CACHE_FILE);
        if cached.exists() {
            let buff = std::fs::read(cached)?;
            let failures = serde_yaml::from_slice::<Vec<IconExtractorRequest>>(&buff)?;
            self.failures = failures.into();
        }
        Ok(())
    }

    pub fn instance() -> &'static IconExtractor {
        static ICON_EXTRACTOR: LazyLock<IconExtractor> = LazyLock::new(IconExtractor::create);
        &ICON_EXTRACTOR
    }

    pub fn request(&self, request: IconExtractorRequest) {
        Self::send(IconExtractorTask {
            request,
            revalidating: false,
        });
    }

    /// Returns true if this request is already known to fail and should be skipped.
    fn is_failed(&self, request: &IconExtractorRequest) -> bool {
        if self.failures.contains(request) {
            return true;
        }
        // For generic file paths, also check if the whole extension has been marked as failed.
        let IconExtractorRequest::Path(path) = request else {
            return false;
        };
        type_with_shared_icon(path).is_some_and(|extension| {
            (self.failures).contains(&IconExtractorRequest::Extension(extension))
        })
    }

    /// Records a failure, for the files that share the icon of their type as a failure of the whole
    /// type (`Extension`). Returns `false` if there was nothing to record: a file that doesn't
    /// exist says nothing about its type, and it could be there the next time.
    fn record_failure(&self, request: IconExtractorRequest) -> bool {
        let failure = match request {
            IconExtractorRequest::Path(path) => {
                if !file_of_indexed_icon(&path).unwrap_or(&path).is_file() {
                    return false;
                }
                match type_with_shared_icon(&path) {
                    Some(extension) => IconExtractorRequest::Extension(extension),
                    None => IconExtractorRequest::Path(path),
                }
            }
            request => request,
        };
        if !self.failures.contains(&failure) {
            self.failures.push(failure);
        }
        true
    }

    pub fn clear_failures(&self) {
        self.failures.clear();
        let path = SEELEN_COMMON.app_cache_dir().join(FAILURES_CACHE_FILE);
        std::fs::remove_file(path).log_error();
    }

    /// Re-queues all `AppUMID(PropertyStore)` failures so they are retried after the
    /// start menu has been refreshed. The entries are removed from the failures list
    /// first so `is_failed` does not skip them immediately.
    fn revalidate_property_store_failures(&self) {
        let to_retry: Vec<IconExtractorRequest> = self
            .failures
            .to_vec()
            .into_iter()
            .filter(|r| matches!(r, IconExtractorRequest::AppUMID(id) if imp::depends_on_start_menu(id)))
            .collect();

        if to_retry.is_empty() {
            return;
        }

        log::debug!(
            "Revalidating {} PropertyStore UMID icon failure(s) after start menu refresh",
            to_retry.len()
        );

        self.failures.retain(|r| !to_retry.contains(r));
        self.save_failures.call(());
        for request in to_retry {
            Self::send(IconExtractorTask {
                request,
                revalidating: true,
            });
        }
    }

    fn process(request: &IconExtractorRequest) -> Result<()> {
        match request {
            IconExtractorRequest::AppUMID(umid) => {
                imp::extract_from_app_id(umid)?;
            }
            IconExtractorRequest::Path(path) => {
                imp::extract_from_file(path)?;
            }
            IconExtractorRequest::Extension(_) => {
                // Extension entries are failure markers, not actionable requests.
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extractor() -> IconExtractor {
        IconExtractor {
            failures: SyncVec::new(),
            save_failures: debounce(|_| {}, std::time::Duration::from_secs(2)),
        }
    }

    /// A file of this project, with something added at the end of its path.
    fn existing(name: &str, suffix: &str) -> IconExtractorRequest {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(name);
        assert!(path.is_file());
        IconExtractorRequest::Path(PathBuf::from(format!("{}{suffix}", path.display())))
    }

    fn missing(name: &str) -> IconExtractorRequest {
        IconExtractorRequest::Path(PathBuf::from(format!(r"C:\missing folder\{name}")))
    }

    #[test]
    fn the_files_of_a_type_without_icon_are_not_tried_again() {
        let extractor = extractor();
        extractor.record_failure(existing("Cargo.toml", ""));
        assert!(extractor.is_failed(&missing("other.TOML")));
        assert!(!extractor.is_failed(&existing("build.rs", "")));
    }

    #[test]
    fn a_missing_file_can_be_tried_again_as_the_others_of_its_type() {
        let extractor = extractor();
        extractor.record_failure(missing("deleted.toml"));
        extractor.record_failure(missing("deleted.exe"));
        extractor.record_failure(missing("deleted.dll,3"));
        assert!(!extractor.is_failed(&missing("deleted.toml")));
        assert!(!extractor.is_failed(&existing("Cargo.toml", "")));
        assert!(!extractor.is_failed(&missing("deleted.exe")));
        assert!(!extractor.is_failed(&missing("deleted.dll,3")));
    }

    #[test]
    fn a_missing_icon_inside_of_a_file_says_nothing_about_the_others() {
        let extractor = extractor();
        extractor.record_failure(existing("Cargo.toml", ",3"));
        assert!(extractor.is_failed(&existing("Cargo.toml", ",3")));
        assert!(!extractor.is_failed(&existing("Cargo.toml", ",4")));
        assert!(!extractor.is_failed(&existing("Cargo.toml", "")));
    }
}
