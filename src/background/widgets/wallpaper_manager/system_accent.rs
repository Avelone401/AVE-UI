//! Takes the accent color of the system from its own wallpaper, if the user wants it. For the
//! wallpapers that the widget draws `Monitor.svelte` does it.

use std::{
    path::{Path, PathBuf},
    sync::{OnceLock, mpsc},
    time::{Duration, SystemTime},
};

use seelen_core::system_state::Color;

use crate::{
    error::{Result, ResultLogExt},
    state::{FULL_STATE, StateEvent, StateManager, is_game_in_front},
    system_modules::system_settings::SystemSettings,
    utils::spawn_named_thread,
    virtual_desktops::native_wallpaper,
};

use super::{accent::accent_of, imp};

/// The system changes some of its settings one after the other for every wallpaper.
const SETTLE_TIME: Duration = Duration::from_millis(700);

/// Enough to see the colors of a picture.
const THUMBNAIL_SIZE: u32 = 96;

static REQUESTS: OnceLock<mpsc::Sender<()>> = OnceLock::new();

/// To be called when the wallpaper, or what the user wants, could have changed.
pub fn sync_accent() {
    // nothing is listened to until the user wants it for the first time
    if REQUESTS.get().is_none() && !is_wanted() {
        return;
    }
    let _ = REQUESTS.get_or_init(start).send(());
}

fn is_wanted() -> bool {
    FULL_STATE.load().settings.by_widget.wall.use_accent_color
        && !native_wallpaper::is_wall_enabled_on_primary()
        && !imp::is_accent_automatic()
}

fn start() -> mpsc::Sender<()> {
    let (sender, receiver) = mpsc::channel();
    spawn_named_thread("Wallpaper Accent", move || listen(receiver));

    imp::on_wallpaper_change(sync_accent);
    StateManager::subscribe(|event| {
        // it could be the end of a game
        if matches!(event, StateEvent::PerformanceModeChanged { .. }) {
            sync_accent();
        }
    });
    sender
}

fn listen(requests: mpsc::Receiver<()>) {
    let mut last = None;
    while requests.recv().is_ok() {
        while requests.recv_timeout(SETTLE_TIME).is_ok() {}
        if !is_wanted() {
            last = None;
        } else if !is_game_in_front() {
            // every window has to be painted again with the new color, a game would notice it
            follow_wallpaper(&mut last).log_error();
        }
    }
}

/// A picture, and when it was written: some programs always use the same file.
type Shown = (PathBuf, Option<SystemTime>);

fn follow_wallpaper(last: &mut Option<Shown>) -> Result<()> {
    let Some(path) = imp::primary_wallpaper()? else {
        return Ok(());
    };
    let written = path.metadata().and_then(|file| file.modified()).ok();
    let shown = Some((path, written));
    if *last == shown {
        return Ok(());
    }
    *last = shown;

    let Some((path, _)) = last else {
        return Ok(());
    };
    let Some(color) = accent_of_file(path)? else {
        log::trace!("The wallpaper has no color to use as accent: {path:?}");
        return Ok(());
    };
    let system = SystemSettings::instance();
    if system.get_colors()?.accent != color {
        log::trace!("Accent color taken from the wallpaper: {color:?}");
        system.set_accent_color(color)?;
    }
    Ok(())
}

fn accent_of_file(path: &Path) -> Result<Option<Color>> {
    let picture = imp::file_thumbnail(path, THUMBNAIL_SIZE)?;
    let accent = accent_of(picture.pixels().map(|pixel| pixel.0));
    Ok(accent.map(|[r, g, b]| Color { r, g, b, a: 255 }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    #[test]
    fn the_accent_is_read_from_the_file_of_the_wallpaper() {
        let path = std::env::temp_dir().join(format!("ave-accent-{}.png", uuid::Uuid::new_v4()));
        RgbImage::from_fn(640, 360, |x, _| match x < 200 {
            true => Rgb([235, 120, 30]),
            false => Rgb([90, 90, 92]),
        })
        .save(&path)
        .unwrap();
        let accent = accent_of_file(&path);
        std::fs::remove_file(&path).unwrap();

        let Color { r, g, b, .. } = accent.unwrap().unwrap();
        let is_near = |value: u8, expected: u8| value.abs_diff(expected) < 12;
        assert!(
            is_near(r, 235) && is_near(g, 120) && is_near(b, 30),
            "{r}, {g}, {b}"
        );
    }

    #[test]
    fn a_wallpaper_that_was_deleted_is_an_error() {
        assert!(accent_of_file(Path::new("C:\\missing\\ave-wallpaper.png")).is_err());
    }
}
