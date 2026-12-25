use serde::Serialize;

/// What the Discord app of the user says about their voice chat.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscordVoice {
    pub status: DiscordStatus,
    /// Reason given by Discord if it didn't accept the connection.
    pub error: Option<String>,
    /// Name of the voice channel where the user is, empty for the calls that have no name.
    pub channel: Option<String>,
    pub muted: bool,
    pub deafened: bool,
    /// The others are hearing the user. With push to talk, while the key is pressed.
    pub speaking: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), ts(repr(enum = name)))]
pub enum DiscordStatus {
    /// The id of the application is not on the settings, or Discord doesn't know it.
    #[default]
    NoApplication,
    /// The user has to accept the connection on Discord, see `DiscordConnect`.
    NoPermission,
    /// Discord is showing the window where the user accepts the connection.
    AskingPermission,
    /// Discord is not running.
    Closed,
    Connected,
}
