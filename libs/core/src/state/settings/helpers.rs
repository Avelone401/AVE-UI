use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A program of another developer that is started from the menu of the bar, with the arguments that
/// go straight to one of its functions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[cfg_attr(all(feature = "gen-binds", not(feature = "salvo")), derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct HelperProgram {
    pub id: uuid::Uuid,
    /// Text of the menu.
    pub name: String,
    /// The program, or a shortcut to it.
    pub path: PathBuf,
    #[serde(default)]
    pub args: String,
    /// Windows asks for administrator rights every time that it starts.
    #[serde(default)]
    pub elevated: bool,
}
