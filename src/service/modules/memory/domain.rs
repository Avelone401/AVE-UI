use crate::error::Result;

/// OS contract of the memory module.
pub trait MemorySystem: Sized + Send + Sync {
    /// Builds the native struct. Never fails: no OS calls here.
    fn create() -> Self;

    /// Frees the memory that isn't being used right now. Nothing is lost, the programs read back
    /// what they need, so they can be slower for a moment.
    fn free_unused(&self) -> Result<()>;
}
