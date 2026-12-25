use seelen_core::system_state::{MediaDevice, PlayingSoundChannel};

use crate::error::Result;

/// OS contract of the audio devices module.
pub trait MediaDevicesSystem: Sized + Send + Sync {
    /// Builds the native struct. Never fails: no OS calls here, resources are acquired in `init`.
    fn create() -> Self;

    /// Loads the devices and starts listening their changes, reported through `on_event`.
    /// Called once; the subscriptions live as long as `self`.
    fn init<F>(&mut self, on_event: F) -> Result<()>
    where
        F: Fn(MediaDevicesSysEvent) + Send + Sync + 'static;

    /// Capture devices (microphones), with their sessions.
    fn inputs(&self) -> Vec<MediaDevice>;

    /// Render devices (speakers, headphones), with their sessions.
    fn outputs(&self) -> Vec<MediaDevice>;

    /// `role` is one of `multimedia`, `communications` or `console`.
    fn set_default_device(&self, device_id: &str, role: &str) -> Result<()>;

    /// Toggles the mute of the device, or of one of its sessions.
    fn toggle_mute(&self, device_id: &str, session_id: Option<&str>) -> Result<()>;

    /// Sets the volume (`0.0..=1.0`) of the device, or of one of its sessions.
    fn set_volume_level(&self, device_id: &str, session_id: Option<&str>, level: f32)
    -> Result<()>;

    /// Changes the volume of an app on every output where it plays. Returns one of them (the
    /// default, if it plays there) or `None` when the app isn't playing.
    fn change_channel(
        &self,
        channel_id: &str,
        change: VolumeChange,
    ) -> Result<Option<PlayingSoundChannel>>;

    /// Changes the volume of the default multimedia output.
    fn change_default_output(&self, change: VolumeChange) -> Result<()>;
}

/// What a volume key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeChange {
    Up,
    Down,
    ToggleMute,
}

impl VolumeChange {
    /// The step of Windows.
    const STEP: f32 = 0.02;

    /// Volume and mute after the change. Like in Windows, raising the volume also unmutes.
    pub fn apply(self, volume: f32, muted: bool) -> (f32, bool) {
        match self {
            Self::Up => (Self::step(volume, Self::STEP), false),
            Self::Down => (Self::step(volume, -Self::STEP), muted),
            Self::ToggleMute => (volume, !muted),
        }
    }

    /// Rounded to whole percents, so the steps don't drift.
    fn step(volume: f32, by: f32) -> f32 {
        (((volume + by) * 100.0).round() / 100.0).clamp(0.0, 1.0)
    }
}

/// Raw OS notifications: they only signal a change, the manager queries the devices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaDevicesSysEvent {
    /// Any device, session, volume or default device changed.
    Changed,
    /// The default multimedia output changed (also reported as `Changed`).
    DefaultOutputChanged,
}

#[derive(Debug, Clone)]
pub enum MediaDevicesEvent {
    Changed {
        inputs: Vec<MediaDevice>,
        outputs: Vec<MediaDevice>,
    },
    DefaultOutputChanged,
    /// The volume keys were used on the primary channel.
    PrimaryChannelUsed(PlayingSoundChannel),
}

#[cfg(test)]
mod tests {
    use super::VolumeChange::{Down, ToggleMute, Up};

    #[test]
    fn fifty_steps_go_from_silence_to_the_maximum() {
        let mut volume = 0.0;
        for _ in 0..50 {
            volume = Up.apply(volume, false).0;
        }
        assert_eq!(volume, 1.0);
        assert_eq!(Up.apply(volume, false).0, 1.0);

        for _ in 0..50 {
            volume = Down.apply(volume, false).0;
        }
        assert_eq!(volume, 0.0);
        assert_eq!(Down.apply(volume, false).0, 0.0);
    }

    #[test]
    fn only_raising_the_volume_unmutes() {
        assert_eq!(Up.apply(0.5, true), (0.52, false));
        assert_eq!(Down.apply(0.5, true), (0.48, true));
    }

    #[test]
    fn muting_keeps_the_volume() {
        assert_eq!(ToggleMute.apply(0.37, false), (0.37, true));
        assert_eq!(ToggleMute.apply(0.37, true), (0.37, false));
    }
}
