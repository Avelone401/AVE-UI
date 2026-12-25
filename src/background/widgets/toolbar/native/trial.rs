//! A crash while the bar is drawn takes all AVE UI with it, and then every start would end the same
//! way. The file that it leaves makes the next start use the web bar.

use std::{path::PathBuf, time::Duration};

pub struct Trial {
    file: PathBuf,
}

impl Trial {
    /// `None` when the last one crashed. It's asked once per start, the one after can try again.
    pub fn begin(file: PathBuf) -> Option<Self> {
        if file.exists() {
            let _ = std::fs::remove_file(&file);
            return None;
        }
        // if it can't be written, the next start just doesn't know that this one crashed
        let _ = std::fs::write(&file, "");
        Some(Self { file })
    }

    /// The windows exist before anything is drawn on them, so a crash soon after still counts.
    pub fn end_after(self, time: Duration) {
        std::thread::spawn(move || {
            std::thread::sleep(time);
            self.end();
        });
    }

    fn end(&self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_a_crash_one_start_goes_without_it() {
        let file = std::env::temp_dir().join(format!("ave-trial-{}", uuid::Uuid::new_v4()));

        assert!(Trial::begin(file.clone()).is_some());
        // it crashed, nobody ended it
        assert!(Trial::begin(file.clone()).is_none());

        let trial = Trial::begin(file.clone()).expect("it can be tried again");
        trial.end();
        assert!(!file.exists());

        let trial = Trial::begin(file.clone()).expect("the last one ended well");
        trial.end();
    }

    #[test]
    fn a_crash_of_the_first_drawings_still_counts() {
        let file = std::env::temp_dir().join(format!("ave-trial-{}", uuid::Uuid::new_v4()));

        let trial = Trial::begin(file.clone()).expect("nothing crashed yet");
        trial.end_after(Duration::from_millis(300));
        assert!(file.exists());

        std::thread::sleep(Duration::from_millis(1500));
        assert!(!file.exists());
    }
}
