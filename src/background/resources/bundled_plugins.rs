//! Keeps the plugins of the app (`src/static/plugins`) loadable.

use std::{collections::HashMap, path::Path};

use seelen_core::resource::{Plugin, SluResource};

#[tokio::test]
async fn every_bundled_plugin_can_be_loaded() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("static/plugins");
    let mut plugins = HashMap::new();
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        let plugin = Plugin::load(&path)
            .await
            .unwrap_or_else(|err| panic!("{} can't be loaded: {err}", path.display()));
        let id = plugin.id.to_string();
        assert!(plugin.id.is_valid(), "{id}");
        let repeated = plugins.insert(id, serde_json::to_value(&plugin).unwrap());
        assert!(repeated.is_none(), "{}", path.display());
    }

    // both are the same item, just one of them shows the name
    let template = |id: &str| &plugins[id]["plugin"]["template"];
    assert!(template("@default/discord-voice").is_string());
    assert_eq!(
        template("@default/discord-voice"),
        template("@default/discord-voice-compact")
    );
    assert!(template("@default/power").is_string());
    assert_eq!(
        template("@default/power"),
        template("@default/power-compact")
    );
    assert!(template("@default/memory-usage").is_string());
    assert_eq!(
        template("@default/memory-usage"),
        template("@default/memory-usage-compact")
    );
    assert!(template("@default/user-menu-compact").is_string());
    assert!(template("@default/keyboard-selector-compact").is_string());
    assert!(template("@default/calendar-popup-compact").is_string());
}
