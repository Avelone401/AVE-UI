use clap::Parser;
use slu_ipc::{
    AppIpc,
    commands::{AppCli, AppCommand},
    identity::{APP_EXE, APP_NAME},
    messages::{AppMessage, IpcResponse},
};

use crate::{
    cli::process_app_command,
    error::{Result, ResultLogExt},
    first_start::is_waiting_for_the_user,
    resources::package::install_resource_file,
    system_modules::system_tray::SystemTrayManager,
};

#[cfg(windows)]
use crate::windows_api::window_badges::WindowBadges;

pub struct SelfPipe;
impl SelfPipe {
    async fn handle_raw_cli_message(argv: Vec<String>) -> Result<()> {
        if argv.is_empty() {
            return Ok(());
        }

        // Normalize argv: always use a fixed program name as argv[0] for clap.
        // The first element may be an executable path (ave-ui.exe, aveui.exe, etc.)
        // or already a subcommand when called internally.
        let normalized: Vec<String> =
            if argv[0].ends_with(".exe") || argv[0].contains('\\') || argv[0].contains('/') {
                std::iter::once(APP_EXE.to_string())
                    .chain(argv.into_iter().skip(1))
                    .collect()
            } else {
                std::iter::once(APP_EXE.to_string()).chain(argv).collect()
            };

        if let Ok(cli) = AppCli::try_parse_from(normalized)
            && let Err(err) = process_app_command(cli.command).await
        {
            log::error!("Failed to process command: {err}");
            return Err(err);
        }
        Ok(())
    }

    async fn handle_message(message: AppMessage) -> IpcResponse {
        let is_quit = matches!(message, AppMessage::Command(AppCommand::Quit));
        if is_waiting_for_the_user() && !is_quit {
            return IpcResponse::Err(format!("{APP_NAME} has not started yet"));
        }

        match message {
            AppMessage::Cli(argv) => {
                if let Err(err) = Self::handle_raw_cli_message(argv).await {
                    return IpcResponse::Err(err.to_string());
                }
            }
            AppMessage::Command(cmd) => {
                if let Err(err) = process_app_command(cmd).await {
                    log::error!("Failed to process command: {err}");
                    return IpcResponse::Err(err.to_string());
                }
            }
            AppMessage::InstallResource(path) => {
                tokio::spawn(async move {
                    install_resource_file(&path).await.log_error();
                });
            }
            AppMessage::TrayChanged(event) => {
                SystemTrayManager::handle_tray_event(event);
            }
            // sent by the hook injected in explorer (`ITaskbarList3` calls), Windows only
            #[cfg(windows)]
            AppMessage::TaskbarButtonChanged(event) => {
                WindowBadges::instance().process_event(event);
            }
            AppMessage::Debug(_msg) => {}
        }

        IpcResponse::Success
    }

    pub fn start_listener() -> Result<()> {
        AppIpc::start(Self::handle_message)?;
        Ok(())
    }

    pub async fn request_open_settings() -> Result<()> {
        AppIpc::send(AppMessage::Command(AppCommand::Settings)).await?;
        Ok(())
    }
}
