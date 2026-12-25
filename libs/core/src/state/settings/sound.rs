use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A channel of the volume mixer: everything that an app plays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SoundChannel {
    /// The `channelId` of the sessions of the app, the same after restarting or updating it.
    pub id: String,
    /// Name to show, also while the app isn't playing.
    pub name: String,
}
