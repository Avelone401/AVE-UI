use std::path::PathBuf;

pub fn is_windows_10() -> bool {
    matches!(os_info::get().version(), os_info::Version::Semantic(_, _, x) if (&10240..&22000).contains(&x))
}

#[allow(dead_code)]
pub fn is_windows_11() -> bool {
    matches!(os_info::get().version(), os_info::Version::Semantic(_, _, x) if x >= &22000)
}

pub fn has_fixed_runtime() -> bool {
    std::env::var_os("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER").is_some()
}

/// Fixed WebView2 runtime shipped in the `runtime` folder next to the executable, if any.
pub fn get_fixed_runtime_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let install_dir = exe.parent()?;
    let read_dir = install_dir.join("runtime").read_dir().ok()?;
    let runtime = read_dir.last()?.ok()?.path();
    if runtime.join("msedgewebview2.exe").exists() {
        Some(runtime)
    } else {
        None
    }
}

pub fn was_installed_using_msix() -> bool {
    static CACHE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CACHE.get_or_init(|| {
        std::env::current_exe().is_ok_and(|p| p.with_file_name("AppxManifest.xml").exists())
    })
}

pub fn was_installed_using_nsis() -> bool {
    static CACHE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CACHE.get_or_init(|| {
        // The NSIS template writes its uninstaller as `uninstall.exe` next to the main binary
        // (`WriteUninstaller "$INSTDIR\uninstall.exe"` in `templates/installer.nsi`).
        std::env::current_exe().is_ok_and(|p| p.with_file_name("uninstall.exe").exists())
    })
}
