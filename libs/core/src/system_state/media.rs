use std::path::PathBuf;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MediaPlayerOwner {
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MediaPlayerTimeline {
    /// The starting timestamp in nanoseconds (aparently it's always 0)
    pub start: i64,
    /// The total duration of the media item in nanoseconds
    pub end: i64,
    /// Current playback position in nanoseconds
    pub position: i64,
    /// The earliest timestamp at which the current media item can currently seek to. (in nanoseconds)
    pub min_seek: i64,
    /// The furthest timestamp at which the content can currently seek to. (in nanoseconds)
    pub max_seek: i64,
    pub last_updated_time: i64,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MediaPlayer {
    pub umid: String,
    pub title: String,
    pub author: String,
    pub thumbnail: Option<PathBuf>,
    pub owner: MediaPlayerOwner,
    pub timeline: MediaPlayerTimeline,
    pub playing: bool,
    pub default: bool,
    pub available_controls: MediaPlayerAvailableControls,
}

#[derive(Debug, Default, Clone, Serialize)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MediaPlayerAvailableControls {
    /// Playback can be started or resumed (explicit play, not a toggle).
    pub play: bool,
    /// Playback can be paused (explicit pause, not a toggle).
    pub pause: bool,
    /// Playback can be stopped, usually resetting the position to the start.
    pub stop: bool,
    /// The player can start recording (e.g. a DVR or a recording app).
    pub record: bool,
    /// The player can fast forward (scan forward faster than normal speed).
    pub fast_forward: bool,
    /// The player can rewind (scan backwards).
    pub rewind: bool,
    /// The player can skip to the previous track/item.
    pub previous: bool,
    /// The player can skip to the next track/item.
    pub next: bool,
    /// The player can switch to the next channel (TV, radio or live stream apps).
    pub channel_up: bool,
    /// The player can switch to the previous channel (TV, radio or live stream apps).
    pub channel_down: bool,
    /// A single command can switch between playing and paused.
    pub toggle_play_pause: bool,
    /// Shuffle (random order) can be turned on or off.
    pub shuffle: bool,
    /// The repeat mode (none / track / list) can be changed.
    pub repeat: bool,
    /// The playback speed can be changed (e.g. 0.5x, 1.5x, 2x).
    pub playback_rate: bool,
    /// The playback position can be changed (jump to a point in the timeline).
    pub seek: bool,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MediaDeviceSession {
    /// Windows session identifier. Not unique: the sessions of the processes of a same
    /// app usually share it (e.g. Discord).
    pub id: String,
    /// Unique per session.
    pub instance_id: String,
    /// The app owning the session: shared by all the sessions of a same app, even when
    /// their `id` differs. Volume and mute commands apply to every session of the app.
    pub app_id: String,
    /// Like `app_id`, but it stays the same after restarting or updating the app, so it can be
    /// saved in the settings.
    pub channel_id: String,
    pub process_id: u32,
    pub name: String,
    pub icon_path: Option<PathBuf>,
    pub is_system: bool,
    pub volume: f32,
    pub muted: bool,
}

/// Where the primary sound channel is playing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PlayingSoundChannel {
    pub device_id: String,
    /// Instance id of one of the sessions of the app, all of them have the same volume.
    pub session_id: String,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), ts(repr(enum = name)))]
pub enum MediaDeviceType {
    Input,
    Output,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MediaDevice {
    pub id: String,
    pub name: String,
    pub r#type: MediaDeviceType,
    pub is_default_multimedia: bool,
    pub is_default_communications: bool,
    pub sessions: Vec<MediaDeviceSession>,
    pub volume: f32,
    pub muted: bool,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AudioWaveform {
    /// Mono PCM samples from the ring buffer (2048 values), each in [-1.0, 1.0].
    pub samples: Vec<f32>,
    /// FFT magnitude bins (128 values) in dBFS. Typical range: [-120.0, 0.0].
    pub frequencies: Vec<f32>,
}

/// What a small visualizer draws. Much lighter than `AudioWaveform`.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AudioSpectrum {
    /// How loud every band is, from the low tones to the high ones: 0 (silence) to 100.
    pub bands: Vec<u8>,
}

/// Equalizer of everything the computer plays. The sound is processed by Equalizer APO, a separate
/// program that the user has to install and attach to the sound devices.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Equalizer {
    /// Whether Equalizer APO is installed, nothing can be changed without it.
    pub installed: bool,
    /// GUIDs of the sound devices it is attached to, in lower case. The id of a `MediaDevice` ends
    /// with its GUID.
    pub devices: Vec<String>,
    /// Center of each band in Hz, from the low tones to the high ones.
    pub bands: Vec<u32>,
    /// How much a band can be raised or lowered, in dB.
    pub max_gain: f32,
    pub enabled: bool,
    /// Gain of each band in dB.
    pub gains: Vec<f32>,
}
