use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::Result;

/// OS contract of the equalizer module. The sound is processed by Equalizer APO, a separate
/// program; this app only writes its configuration files.
///
/// https://sourceforge.net/p/equalizerapo/wiki/Configuration%20reference/
pub trait EqualizerSystem: Sized + Send + Sync {
    /// Builds the native struct. Never fails: no OS calls here.
    fn create() -> Self;

    /// Folder of the configuration files, `None` when Equalizer APO isn't installed.
    fn config_dir(&self) -> Option<PathBuf>;

    /// GUIDs of the sound devices it is attached to, in lower case.
    fn attached_devices(&self) -> Vec<String>;

    /// Opens the program that attaches it to the sound devices.
    fn open_device_selector(&self) -> Result<()>;
}

/// What is remembered between sessions.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EqualizerSettings {
    pub enabled: bool,
    pub gains: Vec<f32>,
}

/// Center of each band in Hz, an octave apart.
pub const BANDS: [u32; 10] = [31, 62, 125, 250, 500, 1_000, 2_000, 4_000, 8_000, 16_000];
/// How much a band can be raised or lowered, in dB.
pub const MAX_GAIN: f32 = 12.0;

/// The file Equalizer APO reads.
pub const MAIN_FILE: &str = "config.txt";
/// Copy of the main file as it was before AVE UI changed it.
pub const BACKUP_FILE: &str = "config.before-ave-ui.txt";
/// The file of AVE UI, loaded from the main one.
pub const OWN_FILE: &str = "ave-ui.txt";

/// Lines of the main file as the installer leaves it: everything 6 dB lower, microphones included,
/// and an example that boosts the bass.
const FACTORY_LINES: [&str; 3] = [
    "Preamp: -6 dB",
    "Include: example.txt",
    "GraphicEQ: 25 0; 40 0; 63 0; 100 0; 160 0; 250 0; 400 0; 630 0; 1000 0; 1600 0; 2500 0; 4000 0; 6300 0; 10000 0; 16000 0",
];

/// One gain per band, in steps of half a dB.
pub fn sanitize_gains(gains: &[f32]) -> Vec<f32> {
    (0..BANDS.len())
        .map(|band| {
            let gain = gains.get(band).copied().unwrap_or(0.0);
            if !gain.is_finite() {
                return 0.0;
            }
            // the sum turns -0 into 0
            (gain.clamp(-MAX_GAIN, MAX_GAIN) * 2.0).round() / 2.0 + 0.0
        })
        .collect()
}

/// Content of [`OWN_FILE`].
pub fn own_file(enabled: bool, gains: &[f32]) -> String {
    let mut lines = vec!["# AVE UI writes this file, changes made here are lost.".to_owned()];

    if enabled && gains.iter().any(|gain| *gain != 0.0) {
        // only what is played: microphones (stage "capture") are processed by default too
        lines.push("Stage: post-mix".to_owned());

        // a raised band would go over the maximum volume and distort
        let highest = gains.iter().copied().fold(0.0, f32::max);
        if highest > 0.0 {
            lines.push(format!("Preamp: -{highest} dB"));
        }

        let bands: Vec<String> = BANDS
            .iter()
            .zip(gains)
            .map(|(hz, gain)| format!("{hz} {gain}"))
            .collect();
        lines.push(format!("GraphicEQ: {}", bands.join("; ")));

        // the initial one, for the lines that come after this file
        lines.push("Stage: post-mix capture".to_owned());
    }

    lines.join("\r\n") + "\r\n"
}

/// Content for [`MAIN_FILE`] that loads [`OWN_FILE`], `None` if the current one already does.
pub fn load_own_file(main: &[u8]) -> Option<Vec<u8>> {
    // the encoding of the file is unknown, it's only decoded to read it
    let text = String::from_utf8_lossy(main);
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();

    let loaded = lines.iter().any(|line| {
        line.strip_prefix("Include:")
            .is_some_and(|file| file.trim().eq_ignore_ascii_case(OWN_FILE))
    });
    if loaded {
        return None;
    }

    let mut content = Vec::new();
    if lines != FACTORY_LINES {
        content.extend_from_slice(main);
        if !main.is_empty() && !main.ends_with(b"\n") {
            content.extend_from_slice(b"\r\n");
        }
    }
    content.extend_from_slice(format!("Include: {OWN_FILE}\r\n").as_bytes());
    Some(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FACTORY: &str = "Preamp: -6 dB\r\nInclude: example.txt\r\nGraphicEQ: 25 0; 40 0; 63 0; 100 0; 160 0; 250 0; 400 0; 630 0; 1000 0; 1600 0; 2500 0; 4000 0; 6300 0; 10000 0; 16000 0";

    fn lines(text: &str) -> Vec<&str> {
        text.lines().filter(|line| !line.starts_with('#')).collect()
    }

    fn loaded(main: &str) -> Option<String> {
        load_own_file(main.as_bytes()).map(|text| String::from_utf8(text).unwrap())
    }

    #[test]
    fn the_volume_is_lowered_as_much_as_the_highest_band_is_raised() {
        let gains = [6.0, 4.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0, -3.0];
        assert_eq!(
            lines(&own_file(true, &gains)),
            [
                "Stage: post-mix",
                "Preamp: -6 dB",
                "GraphicEQ: 31 6; 62 4.5; 125 0; 250 0; 500 0; 1000 0; 2000 0; 4000 0; 8000 2; 16000 -3",
                "Stage: post-mix capture",
            ]
        );
    }

    #[test]
    fn lowering_bands_does_not_change_the_volume() {
        let mut gains = [0.0; 10];
        gains[3] = -4.0;
        assert!(!own_file(true, &gains).contains("Preamp"));
        assert!(own_file(true, &gains).contains("250 -4;"));
    }

    #[test]
    fn off_or_flat_leaves_the_sound_alone() {
        assert_eq!(lines(&own_file(false, &[6.0; 10])), [""; 0]);
        assert_eq!(lines(&own_file(true, &[0.0; 10])), [""; 0]);
        // the file explains itself to whoever opens it
        assert!(own_file(false, &[6.0; 10]).starts_with('#'));
    }

    #[test]
    fn gains_are_always_ten_valid_numbers() {
        assert_eq!(sanitize_gains(&[]), [0.0; 10]);
        assert_eq!(
            sanitize_gains(&[99.0, -99.0, f32::NAN, 0.3, -0.2, 3.0]),
            [12.0, -12.0, 0.0, 0.5, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0]
        );
        assert!(sanitize_gains(&[-0.2])[0].is_sign_positive());
        assert_eq!(sanitize_gains(&[1.0; 14]).len(), 10);
    }

    #[test]
    fn the_example_of_the_installer_is_replaced() {
        assert_eq!(loaded(FACTORY).unwrap(), "Include: ave-ui.txt\r\n");
        assert_eq!(loaded("").unwrap(), "Include: ave-ui.txt\r\n");
    }

    #[test]
    fn the_lines_of_the_user_are_kept() {
        assert_eq!(
            loaded("Preamp: -3 dB\r\nInclude: mine.txt").unwrap(),
            "Preamp: -3 dB\r\nInclude: mine.txt\r\nInclude: ave-ui.txt\r\n"
        );
        // not even the encoding is touched
        let main = b"# m\xfczik\r\nPreamp: -3 dB\r\n";
        let mut expected = main.to_vec();
        expected.extend_from_slice(b"Include: ave-ui.txt\r\n");
        assert_eq!(load_own_file(main).unwrap(), expected);
    }

    #[test]
    fn it_is_only_loaded_once() {
        assert_eq!(loaded("Include: ave-ui.txt\r\n"), None);
        assert_eq!(loaded("Preamp: -3 dB\n  Include:  AVE-UI.txt  \n"), None);
        assert!(loaded("# Include: ave-ui.txt\r\n").is_some());
    }
}
