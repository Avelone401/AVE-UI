use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use slu_ipc::{IPC, ServiceIpc, identity::SERVICE_EXE, messages::SvcAction};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::{
    app::get_app_handle,
    error::Result,
    get_tokio_handle,
    platform::{shell, startup},
};

/// How long the service can take to open its IPC after it was asked to start.
const SERVICE_START_TIMEOUT: Duration = Duration::from_secs(10);

pub struct ServicePipe;

impl ServicePipe {
    /// will ignore any response
    pub fn request(message: SvcAction) -> Result<()> {
        get_tokio_handle().spawn(async move {
            if let Err(err) = ServiceIpc::send(message.clone()).await {
                log::error!("Error sending message to service {err}. Message: {message:?}");
            }
        });
        Ok(())
    }

    pub fn request_sync(message: SvcAction) -> Result<()> {
        ServiceIpc::send_blocking(message.clone())?.ok()?;
        Ok(())
    }

    pub fn is_running() -> bool {
        ServiceIpc::can_stablish_connection()
    }

    pub fn service_path() -> Result<PathBuf> {
        Ok(std::env::current_exe()?.with_file_name(SERVICE_EXE))
    }

    /// Starts the service and waits until it can receive messages. It only runs before the app if
    /// the user enabled the startup entry.
    pub async fn start_service() -> Result<()> {
        let service_path = Self::service_path()?;

        if let Err(err) = startup::launch_service(&service_path) {
            log::debug!("Can not start service via startup entry: {err}");
            let result = shell::execute(&service_path.to_string_lossy(), None, None, true);

            if let Err(err) = result {
                log::error!("First attempt to start service failed: {err}");
                let try_again = get_app_handle()
                    .dialog()
                    .message(t!("service.not_running_description"))
                    .title(t!("service.not_running"))
                    .kind(MessageDialogKind::Info)
                    .buttons(MessageDialogButtons::OkCustom(
                        t!("service.not_running_ok").to_string(),
                    ))
                    .blocking_show();

                if try_again {
                    shell::execute(&service_path.to_string_lossy(), None, None, true)?;
                }
                return Err(err);
            }
        }

        // both ways return before the service has started, and the messages sent until then are lost
        if !Self::wait_until_running(SERVICE_START_TIMEOUT).await {
            get_app_handle()
                .dialog()
                .message(t!("service.not_running_description"))
                .title(t!("service.not_running"))
                .kind(MessageDialogKind::Error)
                .buttons(MessageDialogButtons::Ok)
                .blocking_show();
            return Err("Service not running".into());
        }
        Ok(())
    }

    async fn wait_until_running(timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while !Self::is_running() {
            if Instant::now() >= deadline {
                return false;
            }
            log::debug!("Waiting for service IPC...");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        true
    }
}
