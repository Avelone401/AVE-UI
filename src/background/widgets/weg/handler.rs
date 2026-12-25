use std::path::PathBuf;

use seelen_core::{
    handlers::SeelenEvent,
    state::{HideMode, WegItemData},
    system_state::WindowIdentity,
};

use crate::{
    app::emit_to_webviews,
    error::Result,
    platform::{
        shell,
        window::{Window, WindowState},
    },
    state::WEG_ITEMS_MANAGER,
    system_modules::start::StartMenuManager,
    widgets::{
        permissions::{WidgetPerm, request_widget_permission},
        weg::SeelenWeg,
    },
};

fn item_to_pin(path: PathBuf, umid: Option<String>) -> Result<WegItemData> {
    // packaged apps have no path, only the umid
    let (umid, display_name) = if path.as_os_str().is_empty() {
        let umid = umid.ok_or("Invalid path")?;
        let display_name = StartMenuManager::instance()
            .get_by_file_umid(&umid)
            .map(|item| item.display_name.clone())
            .unwrap_or_else(|| umid.clone());
        (Some(umid), display_name)
    } else {
        if !path.exists() {
            return Err("Invalid path".into());
        }
        let umid = umid.or_else(|| shell::file_app_id(&path).ok());
        let display_name = shell::file_display_name(&path).unwrap_or_else(|_| {
            path.file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Unknown".to_string())
        });
        (umid, display_name)
    };

    Ok(WegItemData {
        id: uuid::Uuid::new_v4(),
        display_name,
        umid,
        path,
        pinned: true,
        prevent_pinning: false,
        relaunch: None,
    })
}

impl crate::tauri_handlers::Handlers {
    /// For the widgets that show or hide the dock, `None` keeps the current value.
    pub fn weg_set_behavior(
        webview: tauri::WebviewWindow,
        hidden: Option<bool>,
        hide_mode: Option<HideMode>,
        replace_toolbar: Option<bool>,
    ) -> Result<()> {
        request_widget_permission(&webview, WidgetPerm::ModifyConfiguration)?;
        SeelenWeg::update_settings(|dock| {
            dock.hidden = hidden.unwrap_or(dock.hidden);
            dock.hide_mode = hide_mode.unwrap_or(dock.hide_mode);
            dock.replace_toolbar = replace_toolbar.unwrap_or(dock.replace_toolbar);
        })
    }

    pub fn weg_close_app(webview: tauri::WebviewWindow, id: WindowIdentity) -> Result<()> {
        request_widget_permission(&webview, WidgetPerm::ManageAppWindows)?;
        Window::try_from(&id)?.close()
    }

    pub async fn weg_kill_app(webview: tauri::WebviewWindow, id: WindowIdentity) -> Result<()> {
        request_widget_permission(&webview, WidgetPerm::KillProcesses)?;
        // validated so a reused handle can't make it kill another process
        let process = Window::try_from(&id)?.app_process()?;
        if process.is_seelen() || process.is_shell() {
            return Err("the desktop and the bars depend on this process".into());
        }
        tokio::task::spawn_blocking(move || process.kill()).await?
    }

    pub fn weg_toggle_window_state(
        webview: tauri::WebviewWindow,
        id: WindowIdentity,
        was_focused: bool,
    ) -> Result<()> {
        request_widget_permission(&webview, WidgetPerm::ManageAppWindows)?;
        let window = Window::try_from(&id)?;
        // was_focused is intented to know if the window was focused before click on the dock item
        // on click the items makes the dock being focused.
        if was_focused {
            window.set_state_async(WindowState::Minimized)?;
        } else {
            window.unminimize()?;
            window.focus()?;
        }
        Ok(())
    }

    pub fn weg_raise_window(webview: tauri::WebviewWindow, id: WindowIdentity) -> Result<()> {
        request_widget_permission(&webview, WidgetPerm::ManageAppWindows)?;
        Window::try_from(&id)?.raise()
    }

    pub fn weg_pin_item(
        webview: tauri::WebviewWindow,
        path: PathBuf,
        umid: Option<String>,
    ) -> Result<()> {
        request_widget_permission(&webview, WidgetPerm::ModifyConfiguration)?;

        emit_to_webviews(SeelenEvent::WegAddItem, &item_to_pin(path, umid)?);
        Ok(())
    }

    pub fn weg_import_pinned_taskbar_items(webview: tauri::WebviewWindow) -> Result<usize> {
        request_widget_permission(&webview, WidgetPerm::ModifyConfiguration)?;
        let count = WEG_ITEMS_MANAGER.import_from_windows_taskbar()?;

        // Emit event to notify all webviews about the updated items
        if count > 0 {
            let items = WEG_ITEMS_MANAGER.get();
            emit_to_webviews(SeelenEvent::WegItemsChanged, items);
        }

        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_can_be_pinned_with_its_whole_name() {
        let name = format!("AVE.{}", uuid::Uuid::new_v4());
        let folder = std::env::temp_dir().join(&name);
        std::fs::create_dir(&folder).unwrap();
        let item = item_to_pin(folder.clone(), None);
        std::fs::remove_dir(&folder).unwrap();

        let item = item.unwrap();
        assert_eq!((item.display_name, item.umid), (name, None));
        assert_eq!((item.path, item.pinned), (folder, true));
    }

    #[test]
    fn what_does_not_exist_is_not_pinned() {
        assert!(item_to_pin(std::env::temp_dir().join("ave-none.txt"), None).is_err());
        assert!(item_to_pin(PathBuf::new(), None).is_err());
    }
}
