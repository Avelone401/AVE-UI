//! AVE UI is based on Seelen UI and both can be installed, but they can't run at the same time: each
//! one replaces the taskbar. The first time, AVE UI also offers to take what the user had there.

mod application;
mod domain;

pub use application::{Next, is_waiting_for_the_user, run};
