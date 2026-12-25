//! Data that only the current user, on this computer, can read.

use slu_utils::windows::Com;
use windows::{
    Security::Cryptography::{CryptographicBuffer, DataProtection::DataProtectionProvider},
    core::HSTRING,
};

use crate::error::Result;

/// Descriptor scoping protected data to the current Windows user account,
/// on this machine only (equivalent to DPAPI's per-user scope).
const PROTECTION_DESCRIPTOR: &str = "LOCAL=user";

/// Runs `f` on a fresh STA thread and returns its result.
/// Blocks the calling thread until the spawned thread finishes.
pub fn sta_call<F, T>(f: F) -> Result<T>
where
    F: FnOnce() -> Result<T> + Send + 'static,
    T: Send + 'static,
{
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        tx.send(Com::run_with_context(f)).ok();
    });
    rx.recv().map_err(|e| e.to_string())?
}

/// Encrypts `plaintext` so that only the current user, on this machine, can
/// decrypt it back (via [`decrypt`]). Must be called from an STA thread.
pub fn encrypt(plaintext: &[u8]) -> Result<Vec<u8>> {
    let provider =
        DataProtectionProvider::CreateOverloadExplicit(&HSTRING::from(PROTECTION_DESCRIPTOR))?;
    let input = CryptographicBuffer::CreateFromByteArray(plaintext)?;
    let protected = provider.ProtectAsync(&input)?.join()?;

    let mut output = windows_core::Array::<u8>::new();
    CryptographicBuffer::CopyToByteArray(&protected, &mut output)?;
    Ok(output.to_vec())
}

/// Decrypts data previously produced by [`encrypt`]. Must be called from an STA thread.
pub fn decrypt(ciphertext: &[u8]) -> Result<Vec<u8>> {
    let provider = DataProtectionProvider::new()?;
    let input = CryptographicBuffer::CreateFromByteArray(ciphertext)?;
    let plain = provider.UnprotectAsync(&input)?.join()?;

    let mut output = windows_core::Array::<u8>::new();
    CryptographicBuffer::CopyToByteArray(&plain, &mut output)?;
    Ok(output.to_vec())
}
