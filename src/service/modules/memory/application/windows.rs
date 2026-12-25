use std::ffi::c_void;

use windows::Win32::{
    Foundation::NTSTATUS,
    Security::{SE_INCREASE_QUOTA_NAME, SE_PROF_SINGLE_PROCESS_NAME},
    System::Memory::SetSystemFileCacheSize,
};

use crate::{error::Result, modules::memory::domain::MemorySystem, windows_api::WindowsApi};

/// Class of `NtSetSystemInformation` that runs a [`MemoryListCommand`].
const SYSTEM_MEMORY_LIST_INFORMATION: i32 = 80;

pub struct WindowsMemory;

impl MemorySystem for WindowsMemory {
    fn create() -> Self {
        Self
    }

    fn free_unused(&self) -> Result<()> {
        WindowsApi::enable_privilege(SE_PROF_SINGLE_PROCESS_NAME)?;
        WindowsApi::enable_privilege(SE_INCREASE_QUOTA_NAME)?;

        run_memory_list_command(MemoryListCommand::EmptyWorkingSets)?;
        // the documented way to flush the cache of files is to ask for this size
        unsafe { SetSystemFileCacheSize(usize::MAX, usize::MAX, 0)? };
        // Only the part that Windows itself would reuse first. Without the rest of the list every
        // program would have to be read again from the disk.
        run_memory_list_command(MemoryListCommand::PurgeLowPriorityStandbyList)
    }
}

/// Values of the native `SYSTEM_MEMORY_LIST_COMMAND`.
#[repr(i32)]
#[derive(Debug, Clone, Copy)]
enum MemoryListCommand {
    EmptyWorkingSets = 2,
    PurgeLowPriorityStandbyList = 5,
}

fn run_memory_list_command(command: MemoryListCommand) -> Result<()> {
    // not part of the metadata used by windows-rs
    windows_core::link!("ntdll.dll" "system" fn NtSetSystemInformation(class: i32, information: *const c_void, length: u32) -> NTSTATUS);

    let value = command as i32;
    let status = unsafe {
        NtSetSystemInformation(
            SYSTEM_MEMORY_LIST_INFORMATION,
            &value as *const i32 as *const c_void,
            size_of::<i32>() as u32,
        )
    };
    status.ok()?;
    Ok(())
}
