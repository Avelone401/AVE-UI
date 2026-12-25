/// this macro slowness the build/check on dev so we split this
/// to this separated file to avoid slowness when editting main.rs
pub fn get_context() -> tauri::Context {
    let mut context = tauri::generate_context!();
    crate::ui_icons::add_to(&mut context);
    context
}
