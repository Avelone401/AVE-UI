mod debugger;
mod self_pipe;
pub mod shortcuts;
mod svc_pipe;

pub use self_pipe::SelfPipe;
pub use svc_pipe::ServicePipe;

use std::{path::PathBuf, sync::atomic::Ordering};

use slu_ipc::{
    AppIpc,
    commands::{AppCommand, WallpaperCli, WallpaperCommand},
    identity::APP_NAME,
    messages::AppMessage,
};

use crate::{
    error::Result,
    resources::cli as resources_cli,
    system_modules::media_devices::cli as volume_cli,
    virtual_desktops::cli as vd_cli,
    widgets::{
        cli as widget_cli, popups::cli as popups_cli, show_settings,
        task_switcher::cli as task_switcher_cli, wallpaper_manager::cli as wallpaper_cli,
        weg::cli as weg_cli, window_manager::cli as wm_cli,
    },
};

/// WARNING: ave-ui.exe CLI commands are deprecated.
///
/// Use `aveui` instead.
#[derive(Debug, clap::Parser)]
#[command(version, name = APP_NAME)]
struct MainCli {
    #[arg(long, default_value_t)]
    silent: bool,
    #[arg(long, default_value_t)]
    verbose: bool,
    /// Changes the wallpaper on the running instance.
    #[arg(long = NEXT_WALLPAPER_FLAG, default_value_t)]
    next_wallpaper: bool,
    /// Resource file (`.slu`) to install.
    file: Option<PathBuf>,
}

/// Flag used by the menu of the desktop, as `aveui.exe` would open a console window for a moment.
pub const NEXT_WALLPAPER_FLAG: &str = "next-wallpaper";

/// Called at startup by the main executable. If a file or an action is present it is forwarded
/// to the running instance via IPC and the process exits; otherwise returns Ok(())
/// so normal app startup continues.
pub async fn handle_console_client() -> Result<()> {
    use clap::Parser;
    let cli = match MainCli::try_parse() {
        Ok(cli) => cli,
        Err(e) => e.exit(),
    };

    if cli.silent {
        crate::SILENT.store(true, Ordering::SeqCst);
    }
    if cli.verbose {
        crate::VERBOSE.store(true, Ordering::SeqCst);
        println!("Received args: {:#?}", std::env::args().collect::<Vec<_>>());
        println!("Parsed CLI: {cli:#?}");
    }

    let message = if cli.next_wallpaper {
        Some(AppMessage::Command(AppCommand::Wallpaper(WallpaperCli {
            command: WallpaperCommand::Next,
        })))
    } else if let Some(file) = cli.file {
        // the running instance has another working directory
        Some(AppMessage::InstallResource(std::path::absolute(file)?))
    } else {
        None
    };

    if let Some(message) = message {
        AppIpc::send(message)
            .await
            .map_err(|_| format!("Can't establish connection, ensure {APP_NAME} is running."))?;
        std::process::exit(0);
    }

    Ok(())
}

pub async fn process_app_command(cmd: AppCommand) -> Result<()> {
    match cmd {
        AppCommand::Settings => {
            show_settings()?;
        }
        AppCommand::VirtualDesk(command) => {
            vd_cli::process(command)?;
        }
        AppCommand::Debugger(command) => {
            debugger::process(command)?;
        }
        AppCommand::WindowManager(command) => {
            wm_cli::process(command)?;
        }
        AppCommand::Weg(command) => {
            weg_cli::process(command)?;
        }
        AppCommand::Widget(command) => {
            widget_cli::run(command)?;
        }
        AppCommand::Resource(command) => {
            resources_cli::process(command).await?;
        }
        AppCommand::Popup(command) => {
            popups_cli::process(command)?;
        }
        AppCommand::TaskSwitcher(command) => {
            task_switcher_cli::process(command)?;
        }
        AppCommand::Wallpaper(command) => {
            wallpaper_cli::process(command)?;
        }
        AppCommand::Volume(command) => {
            volume_cli::process(command)?;
        }
        AppCommand::ToggleShortcutsPause => {
            shortcuts::toggle_pause()?;
        }
        // deferred so the IPC response reaches the client before the process goes down
        AppCommand::Quit => {
            tokio::spawn(async {
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                crate::tauri_handlers::Handlers::app_exit();
            });
        }
        AppCommand::Restart => {
            tokio::spawn(async {
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                crate::tauri_handlers::Handlers::app_restart();
            });
        }
        _ => {
            return Err("Command does not support instance execution".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[test]
    fn the_app_knows_the_flag_of_the_desktop_menu() {
        let flag = format!("--{NEXT_WALLPAPER_FLAG}");
        assert!(MainCli::try_parse_from(["ave-ui.exe", flag.as_str()]).is_ok());
    }
}
