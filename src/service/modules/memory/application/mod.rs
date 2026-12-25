#[cfg(windows)]
mod windows;

use std::{
    sync::{LazyLock, Mutex, TryLockError},
    time::Instant,
};

use crate::error::Result;

use super::domain::MemorySystem;

#[cfg(windows)]
type Platform = windows::WindowsMemory;

pub struct MemoryManager {
    /// One at a time, a second request while the first one is running would do the work twice.
    platform: Mutex<Platform>,
}

impl MemoryManager {
    pub fn instance() -> &'static Self {
        static MANAGER: LazyLock<MemoryManager> = LazyLock::new(MemoryManager::create);
        &MANAGER
    }

    fn create() -> Self {
        Self {
            platform: Mutex::new(Platform::create()),
        }
    }

    /// Does nothing if it's already running.
    pub fn free_unused(&self) -> Result<()> {
        let platform = match self.platform.try_lock() {
            Ok(platform) => platform,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return Ok(()),
        };
        let start = Instant::now();
        let result = platform.free_unused();
        // the caller may have stopped waiting
        match &result {
            Ok(()) => log::info!("Unused memory freed in {:?}", start.elapsed()),
            Err(err) => log::error!("Failed to free the unused memory: {err:?}"),
        }
        result
    }
}
