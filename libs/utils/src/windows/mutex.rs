use windows::Win32::{
    Foundation::{CloseHandle, E_ACCESSDENIED},
    System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE},
};

use super::WindowsString;

/// Whether some process holds a mutex with this name.
///
/// https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-openmutexw
pub fn mutex_exists(name: &str) -> bool {
    let name = WindowsString::from_str(name);
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, name.as_pcwstr()) } {
        Ok(handle) => {
            let _ = unsafe { CloseHandle(handle) };
            true
        }
        // it exists, but it was created with more privileges than ours
        Err(err) => err.code() == E_ACCESSDENIED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Threading::CreateMutexW;

    #[test]
    fn a_mutex_exists_until_it_is_closed() {
        let name = format!(r"Local\ave-ui-mutex-test-{}", std::process::id());
        assert!(!mutex_exists(&name));

        let wide = WindowsString::from_str(&name);
        let handle = unsafe { CreateMutexW(None, true, wide.as_pcwstr()) }.unwrap();
        assert!(mutex_exists(&name));

        unsafe { CloseHandle(handle) }.unwrap();
        assert!(!mutex_exists(&name));
    }
}
