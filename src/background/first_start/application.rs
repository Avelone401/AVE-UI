use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use itertools::Itertools;
use slu_ipc::identity::seelen;
use tauri_plugin_dialog::{
    DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};

use super::domain::{self, Answer, ImportFailure};
use crate::{
    app::get_app_handle,
    error::Result,
    utils::{constants::SEELEN_COMMON, integrity::is_seelen_running},
};

/// Time given to Seelen UI to finish closing before asking again.
const CLOSING_TIME: Duration = Duration::from_secs(5);
const MAX_LISTED_FAILURES: usize = 8;

static WAITING_FOR_THE_USER: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Start,
    /// The user doesn't want to start now.
    Exit,
}

/// The rest of the app has not started yet, it can only answer that it is alive.
pub fn is_waiting_for_the_user() -> bool {
    WAITING_FOR_THE_USER.load(Ordering::Acquire)
}

/// Has to be called before creating anything on the user folders.
pub async fn run() -> Result<Next> {
    WAITING_FOR_THE_USER.store(true, Ordering::Release);
    let next = tokio::task::spawn_blocking(run_blocking).await;
    WAITING_FOR_THE_USER.store(false, Ordering::Release);
    next?
}

fn run_blocking() -> Result<Next> {
    while is_seelen_running() {
        log::info!(
            "{} is running, asking the user to close it",
            seelen::APP_NAME
        );
        if !ask_to_close_seelen() {
            return Ok(Next::Exit);
        }
        let deadline = Instant::now() + CLOSING_TIME;
        while is_seelen_running() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    let ours = SEELEN_COMMON.app_data_dir();
    if domain::was_answered(ours) {
        return Ok(Next::Start);
    }

    let theirs = ours.with_file_name(seelen::APP_ID);
    let answer = if domain::should_ask(ours, &theirs) {
        let Some(answer) = ask_what_to_take() else {
            return Ok(Next::Exit);
        };
        answer
    } else {
        Answer::StartClean
    };

    if answer == Answer::Import {
        let report = domain::import(&theirs, ours);
        log::info!(
            "Took {} wallpapers and the settings of {}, {} files failed",
            report.wallpapers,
            seelen::APP_NAME,
            report.failures.len()
        );
        if !report.failures.is_empty() {
            show_failures(&report.failures);
        }
    }
    domain::save_answer(ours, answer)?;
    Ok(Next::Start)
}

fn ask_to_close_seelen() -> bool {
    get_app_handle()
        .dialog()
        .message(t!("first_start.close_body", app = seelen::APP_NAME))
        .title(t!("first_start.close_title", app = seelen::APP_NAME))
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(
            t!("first_start.retry").to_string(),
            t!("cancel").to_string(),
        ))
        .blocking_show()
}

/// `None` if the user closed the question.
fn ask_what_to_take() -> Option<Answer> {
    let import = t!("first_start.import").to_string();
    let start_clean = t!("first_start.start_clean").to_string();
    let result = get_app_handle()
        .dialog()
        .message(t!("first_start.import_body", app = seelen::APP_NAME))
        .title(t!("first_start.import_title"))
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::YesNoCancelCustom(
            import.clone(),
            start_clean.clone(),
            t!("cancel").to_string(),
        ))
        .blocking_show_with_result();

    match result {
        MessageDialogResult::Custom(button) if button == import => Some(Answer::Import),
        MessageDialogResult::Custom(button) if button == start_clean => Some(Answer::StartClean),
        MessageDialogResult::Yes => Some(Answer::Import),
        MessageDialogResult::No => Some(Answer::StartClean),
        _ => None,
    }
}

fn show_failures(failures: &[ImportFailure]) {
    for failure in failures {
        log::error!("Could not take {:?}: {}", failure.path, failure.error);
    }
    let mut list = failures
        .iter()
        .take(MAX_LISTED_FAILURES)
        .map(|failure| failure.path.display())
        .join("\n");
    if failures.len() > MAX_LISTED_FAILURES {
        list.push_str("\n…");
    }
    get_app_handle()
        .dialog()
        .message(t!(
            "first_start.failures_body",
            app = seelen::APP_NAME,
            count = failures.len(),
            list = list
        ))
        .title(t!("first_start.failures_title"))
        .kind(MessageDialogKind::Warning)
        .blocking_show();
}
