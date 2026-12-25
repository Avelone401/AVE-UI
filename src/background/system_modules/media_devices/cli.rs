pub use slu_ipc::commands::VolumeCli;
use slu_ipc::commands::VolumeCommand;

use crate::{error::Result, state::FULL_STATE};

use super::{domain::VolumeChange, get_manager};

pub fn process(cmd: VolumeCli) -> Result<()> {
    let change = match cmd.command {
        VolumeCommand::Up => VolumeChange::Up,
        VolumeCommand::Down => VolumeChange::Down,
        VolumeCommand::ToggleMute => VolumeChange::ToggleMute,
    };
    let state = FULL_STATE.load();
    get_manager().change_primary_channel(state.settings.primary_sound_channel.as_ref(), change)
}
