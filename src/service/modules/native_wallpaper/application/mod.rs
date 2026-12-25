//! All the work runs on a single worker thread: it owns the native layer and the saved state,
//! so requests are serialized without locks.

#[cfg(windows)]
mod windows;

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
    },
};

use crossbeam_channel::{Sender, bounded, unbounded};

use crate::{error::Result, platform};

use super::domain::{NativeWallpaperSystem, OriginalWallpaper, SavedState, black_bmp, paths_eq};

#[cfg(windows)]
type Platform = windows::WindowsNativeWallpaper;

const STATE_FILENAME: &str = "state.json";
const BLACK_FILENAME: &str = "black.bmp";

pub struct NativeWallpaperManager {
    worker: Sender<Job>,
    is_changing_to_next: Arc<AtomicBool>,
}

impl NativeWallpaperManager {
    pub fn instance() -> &'static Self {
        static MANAGER: LazyLock<NativeWallpaperManager> =
            LazyLock::new(NativeWallpaperManager::create);
        &MANAGER
    }

    fn create() -> Self {
        Self::new(spawn_worker())
    }

    fn new(worker: Sender<Job>) -> Self {
        Self {
            worker,
            is_changing_to_next: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Sets the native wallpaper, `None` means black. Blocks until applied.
    pub fn set(&self, path: Option<PathBuf>) -> Result<()> {
        self.wait_for(|answer| Job::Set(path, answer))
    }

    /// Restores the user's original wallpaper, no-op if it was never changed. Blocks until restored.
    pub fn restore(&self) -> Result<()> {
        self.wait_for(Job::Restore)
    }

    /// Shows the next image of the user's slideshow on all the monitors, no-op without a slideshow.
    /// It takes around a second for each monitor, so it isn't waited, and it's ignored meanwhile.
    pub fn next(&self) -> Result<()> {
        if self.is_changing_to_next.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        let change = ChangeToNext(self.is_changing_to_next.clone());
        self.send(Job::Next(change))
    }

    fn wait_for(&self, job: impl FnOnce(Sender<Result<()>>) -> Job) -> Result<()> {
        let (answer, answered) = bounded(1);
        self.send(job(answer))?;
        answered.recv()?
    }

    fn send(&self, job: Job) -> Result<()> {
        self.worker
            .send(job)
            .map_err(|_| "Native wallpaper worker is not running")?;
        Ok(())
    }
}

enum Job {
    Set(Option<PathBuf>, Sender<Result<()>>),
    Restore(Sender<Result<()>>),
    Next(ChangeToNext),
}

/// A change to the next image, until it's dropped no other one is started.
struct ChangeToNext(Arc<AtomicBool>);

impl Drop for ChangeToNext {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

struct Worker {
    platform: Platform,
    folder: Option<PathBuf>,
    /// `Some` while the native wallpaper is managed by us.
    state: Option<SavedState>,
}

impl Worker {
    fn load(platform: Platform) -> Self {
        let folder = platform::local_data_dir()
            .map(|dir| dir.join("native-wallpaper"))
            .inspect_err(|err| log::error!("Native wallpaper folder unavailable: {err:?}"))
            .ok();
        let state = folder.as_ref().and_then(|folder| {
            let content = std::fs::read(folder.join(STATE_FILENAME)).ok()?;
            match serde_json::from_slice::<SavedState>(&content) {
                Ok(state) => {
                    log::info!("Found the user's wallpaper saved by a previous session");
                    Some(state)
                }
                Err(err) => {
                    log::error!("Invalid saved native wallpaper state: {err:?}");
                    None
                }
            }
        });
        Self {
            platform,
            folder,
            state,
        }
    }

    fn folder(&self) -> Result<&Path> {
        Ok(self
            .folder
            .as_deref()
            .ok_or("Native wallpaper folder unavailable")?)
    }

    fn set(&mut self, path: Option<PathBuf>) -> Result<()> {
        let target = match path {
            Some(path) if path.is_file() => path,
            _ => self.black_wallpaper()?,
        };
        let target_str = target.to_string_lossy().to_string();

        let current = self.platform.wallpapers()?;

        match &mut self.state {
            None => {
                self.state = Some(SavedState {
                    original: self.platform.snapshot(current.clone())?,
                    applied: None,
                });
            }
            Some(state) => {
                let by_monitor = state.wallpapers_to_restore(&current);
                if state.is_changed_externally(&current) {
                    log::info!(
                        "Native wallpaper was changed externally, saving it as the original"
                    );
                    state.original = self.platform.snapshot(by_monitor)?;
                    state.applied = None;
                } else {
                    state.original.by_monitor = by_monitor;
                }
            }
        }

        let state = self.state.as_mut().expect("state was set above");
        let already_applied = state.is_applied(&target_str)
            && current
                .iter()
                .all(|(_, wallpaper)| paths_eq(wallpaper, &target_str));
        if already_applied {
            return Ok(());
        }

        // persisted before touching the wallpaper, so a crash never loses the original one
        state.applied = Some(target_str.clone());
        self.save()?;

        log::debug!("Setting native wallpaper: {target_str}");
        self.platform.set_filled_wallpaper(&target_str)
    }

    fn restore(&mut self) -> Result<()> {
        let Some(state) = self.state.take() else {
            return Ok(());
        };

        log::info!("Restoring the user's native wallpaper");
        if let Err(err) = self.apply_original(&state.original) {
            // keep it to try again on the next restore
            self.state = Some(state);
            return Err(err);
        }

        if let Ok(folder) = self.folder() {
            let _ = std::fs::remove_file(folder.join(STATE_FILENAME));
        }
        Ok(())
    }

    fn next(&self) -> Result<()> {
        if !self.platform.is_slideshow_running()? {
            log::debug!("There is no slideshow to change to the next wallpaper");
            return Ok(());
        }
        for _ in self.platform.wallpapers()? {
            self.platform.advance_slideshow()?;
        }
        Ok(())
    }

    fn apply_original(&self, original: &OriginalWallpaper) -> Result<()> {
        self.platform.set_style(original)?;

        if let Some(slideshow) = &original.slideshow {
            match self.platform.set_slideshow(slideshow) {
                Ok(()) => return Ok(()),
                // e.g. its folder was deleted, the static wallpapers are restored instead
                Err(err) => log::error!("Failed to restore the slideshow: {err:?}"),
            }
        }

        let fallback = original
            .by_monitor
            .first()
            .map(|(_, wallpaper)| wallpaper.as_str())
            .unwrap_or_default();
        let same_for_all = original
            .by_monitor
            .iter()
            .all(|(_, wallpaper)| paths_eq(wallpaper, fallback));

        if same_for_all {
            return self.platform.set_wallpaper(None, fallback);
        }

        for (monitor, _) in self.platform.wallpapers()? {
            let wallpaper = original
                .by_monitor
                .iter()
                .find(|(saved, _)| saved.eq_ignore_ascii_case(&monitor))
                .map(|(_, wallpaper)| wallpaper.as_str())
                .unwrap_or(fallback);
            if let Err(err) = self.platform.set_wallpaper(Some(&monitor), wallpaper) {
                log::error!("Failed to restore the wallpaper of monitor {monitor}: {err:?}");
            }
        }
        Ok(())
    }

    fn save(&self) -> Result<()> {
        let folder = self.folder()?;
        std::fs::create_dir_all(folder)?;
        // replaced at once, a file that is only half written would lose the original wallpaper
        let new_file = folder.join(format!("{STATE_FILENAME}.new"));
        std::fs::write(&new_file, serde_json::to_vec_pretty(&self.state)?)?;
        std::fs::rename(new_file, folder.join(STATE_FILENAME))?;
        Ok(())
    }

    /// Solid black image, stretched by the `Fill` position.
    fn black_wallpaper(&self) -> Result<PathBuf> {
        let folder = self.folder()?;
        let path = folder.join(BLACK_FILENAME);
        if !path.is_file() {
            std::fs::create_dir_all(folder)?;
            std::fs::write(&path, black_bmp())?;
        }
        Ok(path)
    }
}

fn spawn_worker() -> Sender<Job> {
    let (tx, rx) = unbounded::<Job>();
    let spawned = std::thread::Builder::new()
        .name("Native Wallpaper".to_string())
        .spawn(move || {
            let mut platform = Platform::create();
            if let Err(err) = platform.init() {
                log::error!("Native wallpaper worker could not be initialized: {err:?}");
            }
            let mut worker = Worker::load(platform);
            for job in rx {
                match job {
                    Job::Set(path, answer) => {
                        let _ = answer.send(worker.set(path));
                    }
                    Job::Restore(answer) => {
                        let _ = answer.send(worker.restore());
                    }
                    Job::Next(_change) => {
                        if let Err(err) = worker.next() {
                            log::error!("Failed to change to the next wallpaper: {err:?}");
                        }
                    }
                }
            }
        });
    if let Err(err) = spawned {
        log::error!("Failed to spawn the native wallpaper worker: {err:?}");
    }
    tx
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use super::*;

    /// The images take around a second to change on each monitor, and a request that takes longer
    /// than a few seconds is sent again.
    #[test]
    fn the_change_to_the_next_wallpaper_is_not_waited_nor_repeated() {
        let (worker, requests) = unbounded();
        let manager = Arc::new(NativeWallpaperManager::new(worker));

        let (tx, asked) = bounded(1);
        std::thread::spawn({
            let manager = manager.clone();
            move || {
                for _ in 0..3 {
                    manager.next().unwrap();
                }
                tx.send(()).unwrap();
            }
        });
        assert!(
            asked.recv_timeout(Duration::from_secs(1)).is_ok(),
            "it waits until the images change"
        );
        assert_eq!(requests.len(), 1, "it's already changing");

        drop(requests.recv());
        manager.next().unwrap();
        assert_eq!(requests.len(), 1, "the previous change ended");
    }
}
