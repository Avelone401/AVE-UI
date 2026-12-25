use slu_utils::windows::WindowsString;
use std::{path::PathBuf, time::Duration};

use windows::{
    ApplicationModel::AppInfo,
    Win32::{
        Foundation::{E_ACCESSDENIED, HANDLE, WAIT_OBJECT_0},
        Storage::Packaging::Appx::GetApplicationUserModelId,
        System::Threading::{
            OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
            PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
        },
        UI::WindowsAndMessaging::GetShellWindow,
    },
};
use windows_core::Owned;

use crate::{
    error::Result,
    platform::shell,
    utils::constants::SEELEN_COMMON,
    windows_api::{WindowsApi, types::AppUserModelId},
};

use super::Process;

/// Time that a terminated process has to be gone.
const EXIT_TIME: Duration = Duration::from_secs(3);
/// The same, when the user has to answer the prompt of Windows before.
const PROMPT_TIME: Duration = Duration::from_secs(60);

pub struct NativeProcess(u32);

impl NativeProcess {
    pub fn from_id(id: u32) -> Self {
        Self(id)
    }

    pub fn id(&self) -> u32 {
        self.0
    }

    pub fn exe_path(&self) -> Result<PathBuf> {
        let path_string = WindowsApi::exe_path_by_process(self.0)?;
        if path_string.is_empty() {
            return Err("exe path is empty".into());
        }
        Ok(PathBuf::from(path_string))
    }

    pub fn display_name(&self) -> Result<String> {
        let path = self.exe_path()?;
        match WindowsApi::get_executable_display_name(&path) {
            Ok(name) => Ok(name.trim_end_matches(".exe").to_owned()),
            Err(_) => Ok(path
                .file_stem()
                .ok_or("there is no file stem")?
                .to_string_lossy()
                .to_string()),
        }
    }

    pub fn is_frozen(&self) -> Result<bool> {
        WindowsApi::is_process_frozen(self.0)
    }

    pub fn created_at(&self) -> Result<u64> {
        WindowsApi::process_creation_time(self.0)
    }

    pub fn parent_id(&self) -> Result<u32> {
        WindowsApi::parent_process_id(self.0)
    }

    pub fn is_shell(&self) -> bool {
        WindowsApi::window_thread_process_id(unsafe { GetShellWindow() }).0 == self.0
    }

    pub fn kill(&self) -> Result<()> {
        // the id isn't given to another process while this handle is open, so the one that was
        // chosen is terminated no matter how long the user takes to answer the prompt
        let process = WindowsApi::open_process(PROCESS_SYNCHRONIZE, false, self.0)?;
        let time = match self.terminate() {
            Ok(()) => EXIT_TIME,
            Err(err) if err.code() == E_ACCESSDENIED => {
                self.terminate_as_admin()?;
                PROMPT_TIME
            }
            Err(err) => return Err(err.into()),
        };
        if unsafe { WaitForSingleObject(*process, time.as_millis() as u32) } != WAIT_OBJECT_0 {
            return Err("the process is still running".into());
        }
        Ok(())
    }

    fn terminate(&self) -> windows::core::Result<()> {
        unsafe {
            let process = Owned::new(OpenProcess(PROCESS_TERMINATE, false, self.0)?);
            TerminateProcess(*process, 1)
        }
    }

    /// A program that was opened as administrator can only be terminated by an administrator.
    fn terminate_as_admin(&self) -> Result<()> {
        let taskkill = SEELEN_COMMON.system_dir().join("taskkill.exe");
        let args = format!("/F /PID {}", self.0);
        shell::execute(&taskkill.to_string_lossy(), Some(&args), None, true)
    }
}

/// Windows only concepts of a process, use it only from Windows specific code.
pub trait WindowsProcessExt {
    fn open_handle(&self) -> Result<Owned<HANDLE>>;
    /// will fail if the process is owned by another user
    fn open_limited_handle(&self) -> Result<Owned<HANDLE>>;
    /// package app user model id, (appx, eg: "Microsoft.WindowsTerminal_8wekyb3d8bbwe!TerminalApp")
    fn package_app_user_model_id(&self) -> Result<AppUserModelId>;
    #[allow(dead_code)]
    fn package_app_info(&self) -> Result<AppInfo>;
}

impl WindowsProcessExt for Process {
    fn open_handle(&self) -> Result<Owned<HANDLE>> {
        WindowsApi::open_process(PROCESS_QUERY_INFORMATION, false, self.id())
    }

    fn open_limited_handle(&self) -> Result<Owned<HANDLE>> {
        WindowsApi::open_process(PROCESS_QUERY_LIMITED_INFORMATION, false, self.id())
    }

    fn package_app_user_model_id(&self) -> Result<AppUserModelId> {
        let hprocess = self.open_limited_handle()?;
        let mut len = 1024_u32;
        let mut id = WindowsString::new_to_fill(len as usize);
        unsafe { GetApplicationUserModelId(*hprocess, &mut len, Some(id.as_pwstr())).ok()? };
        Ok(AppUserModelId::Appx(id.to_string()))
    }

    fn package_app_info(&self) -> Result<AppInfo> {
        let app_info = AppInfo::GetFromAppUserModelId(&self.package_app_user_model_id()?.into())?;
        Ok(app_info)
    }
}

#[cfg(test)]
mod tests {
    use std::{os::windows::process::CommandExt, process::Command};

    use windows::Win32::System::Threading::CREATE_NO_WINDOW;

    use super::NativeProcess;

    #[test]
    fn a_killed_process_is_gone_when_kill_returns() {
        let mut child = Command::new("ping.exe")
            .args(["-n", "30", "127.0.0.1"])
            .creation_flags(CREATE_NO_WINDOW.0)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();

        let result = NativeProcess::from_id(child.id()).kill();
        let status = child.try_wait().unwrap();
        let _ = child.kill();

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(status.and_then(|status| status.code()), Some(1));
    }

    #[test]
    fn a_process_that_does_not_exist_can_not_be_killed() {
        // ids are multiples of four
        assert!(NativeProcess::from_id(u32::MAX).kill().is_err());
    }

    #[test]
    fn only_the_process_of_the_desktop_is_the_shell() {
        assert!(!NativeProcess::from_id(std::process::id()).is_shell());
    }
}
