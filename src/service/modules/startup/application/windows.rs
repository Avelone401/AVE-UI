use std::path::Path;

use slu_ipc::identity::{SERVICE_NAME, TASK_FOLDER};
use slu_utils::windows::Com;
use windows::Win32::{
    Foundation::{VARIANT_FALSE, VARIANT_TRUE},
    System::TaskScheduler::{
        IExecAction2, ITaskDefinition, ITaskFolder, ITaskService, TASK_ACTION_EXEC,
        TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN, TASK_RUNLEVEL_HIGHEST,
        TASK_TRIGGER_LOGON, TaskScheduler,
    },
};
use windows_core::{BSTR, Interface};

use crate::{error::Result, modules::startup::domain::StartupSystem};

/// Startup through a Task Scheduler task, so the service runs elevated without a UAC prompt.
pub struct WindowsStartup;

impl WindowsStartup {
    unsafe fn get_task_service() -> Result<ITaskService> {
        unsafe {
            let task_service: ITaskService = Com::create_instance(&TaskScheduler)?;
            task_service.Connect(
                &Default::default(),
                &Default::default(),
                &Default::default(),
                &Default::default(),
            )?;
            Ok(task_service)
        }
    }

    /// The task left by a previous installation or start of the service.
    unsafe fn registered_definition(task_service: &ITaskService) -> Option<ITaskDefinition> {
        unsafe {
            task_service
                .GetFolder(&TASK_FOLDER.into())
                .and_then(|folder| folder.GetTask(&SERVICE_NAME.into()))
                .and_then(|task| task.Definition())
                .ok()
        }
    }

    /// Starting with Windows is a choice of the user: it is kept from the `registered` task and a
    /// task that didn't exist starts without it.
    unsafe fn build_definition(
        task_service: &ITaskService,
        service_path: &Path,
        registered: Option<&ITaskDefinition>,
    ) -> Result<ITaskDefinition> {
        unsafe {
            let task = task_service.NewTask(0)?;
            task.Principal()?.SetRunLevel(TASK_RUNLEVEL_HIGHEST)?;

            let settings = task.Settings()?;
            settings.SetPriority(2)?;
            settings.SetHidden(VARIANT_TRUE)?;
            settings.SetAllowDemandStart(VARIANT_TRUE)?;
            settings.SetDisallowStartIfOnBatteries(VARIANT_FALSE)?;
            settings.SetStopIfGoingOnBatteries(VARIANT_FALSE)?;

            if let Some(registered) = registered {
                task.SetTriggers(&registered.Triggers()?)?;
            }

            let actions = task.Actions()?;
            let exec_action: IExecAction2 = actions.Create(TASK_ACTION_EXEC)?.cast()?;
            exec_action.SetPath(&service_path.to_string_lossy().to_string().into())?;
            exec_action.SetArguments(&"--startup".into())?;
            Ok(task)
        }
    }

    unsafe fn set_logon_trigger(task: &ITaskDefinition, enabled: bool) -> Result<()> {
        unsafe {
            let triggers = task.Triggers()?;
            triggers.Clear()?;
            if enabled {
                triggers.Create(TASK_TRIGGER_LOGON)?;
            }
            Ok(())
        }
    }

    unsafe fn register_task(
        folder: &ITaskFolder,
        task_name: &str,
        task: &ITaskDefinition,
    ) -> Result<()> {
        unsafe {
            let mut task_xml = BSTR::new();
            task.XmlText(&mut task_xml)?;
            folder.RegisterTask(
                &task_name.into(),
                &task_xml,
                TASK_CREATE_OR_UPDATE.0,
                &Default::default(),
                &Default::default(),
                TASK_LOGON_INTERACTIVE_TOKEN,
                &Default::default(),
            )?;
            log::debug!("Registered task {task_name}");
            Ok(())
        }
    }
}

impl StartupSystem for WindowsStartup {
    fn create() -> Self {
        Self
    }

    fn register_service(&self) -> Result<()> {
        let service_path = std::env::current_exe()?;
        Com::run_with_context(|| unsafe {
            let task_service = Self::get_task_service()?;
            let registered = Self::registered_definition(&task_service);
            let task = Self::build_definition(&task_service, &service_path, registered.as_ref())?;
            // registering by path also creates our folder
            Self::register_task(
                &task_service.GetFolder(&"\\".into())?,
                &format!("{TASK_FOLDER}\\{SERVICE_NAME}"),
                &task,
            )
        })
    }

    fn set_run_on_logon(&self, enabled: bool) -> Result<()> {
        Com::run_with_context(|| unsafe {
            let task_service = Self::get_task_service()?;
            let folder = task_service.GetFolder(&TASK_FOLDER.into())?;
            let task = folder.GetTask(&SERVICE_NAME.into())?.Definition()?;
            Self::set_logon_trigger(&task, enabled)?;
            Self::register_task(&folder, SERVICE_NAME, &task)
        })
    }

    fn unregister_service(&self) -> Result<()> {
        Com::run_with_context(|| unsafe {
            let task_service = Self::get_task_service()?;
            if let Ok(folder) = task_service.GetFolder(&TASK_FOLDER.into()) {
                let _ = folder.DeleteTask(&SERVICE_NAME.into(), 0);
                let _ = task_service
                    .GetFolder(&"\\".into())?
                    .DeleteFolder(&TASK_FOLDER.into(), 0);
            }
            Ok(())
        })
    }
}

/// The definitions are only built in memory: nothing is registered on the system.
#[cfg(test)]
mod tests {
    use super::*;

    const SERVICE: &str = r"C:\Program Files\AVE UI\ave-ui-service.exe";

    fn starts_with_windows(task: &ITaskDefinition) -> bool {
        xml(task).contains("<LogonTrigger>")
    }

    fn xml(task: &ITaskDefinition) -> String {
        let mut text = BSTR::new();
        unsafe { task.XmlText(&mut text) }.unwrap();
        text.to_string()
    }

    #[test]
    fn a_new_task_does_not_start_with_windows() -> Result<()> {
        Com::run_with_context(|| unsafe {
            let task_service = WindowsStartup::get_task_service()?;
            let task = WindowsStartup::build_definition(&task_service, SERVICE.as_ref(), None)?;

            assert!(!starts_with_windows(&task));
            let xml = xml(&task);
            assert!(xml.contains(&format!("<Command>{SERVICE}</Command>")));
            assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
            Ok(())
        })
    }

    #[test]
    fn repairing_the_task_keeps_the_choice_of_the_user() -> Result<()> {
        Com::run_with_context(|| unsafe {
            let task_service = WindowsStartup::get_task_service()?;
            for enabled in [true, false] {
                let registered = WindowsStartup::build_definition(
                    &task_service,
                    r"C:\old\ave-ui-service.exe".as_ref(),
                    None,
                )?;
                WindowsStartup::set_logon_trigger(&registered, enabled)?;

                let repaired = WindowsStartup::build_definition(
                    &task_service,
                    SERVICE.as_ref(),
                    Some(&registered),
                )?;
                assert_eq!(starts_with_windows(&repaired), enabled);
                assert!(!xml(&repaired).contains(r"C:\old"));
            }
            Ok(())
        })
    }
}
