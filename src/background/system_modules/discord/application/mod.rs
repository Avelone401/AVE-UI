mod connection;
#[cfg(windows)]
mod windows;

use std::{
    path::PathBuf,
    sync::LazyLock,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use futures::future::BoxFuture;
use reqwest::{StatusCode, header::CONTENT_TYPE};
use seelen_core::system_state::{DiscordStatus, DiscordVoice};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::{
    error::{Result, ResultLogExt},
    event_manager, get_tokio_handle,
    platform::window::Window,
    state::{FULL_STATE, StateEvent, StateManager},
    system_modules::{
        apps::{UserAppWinEvent, UserAppsManager},
        network::{NetworkEvent, NetworkManager},
    },
    utils::{constants::SEELEN_COMMON, lock_free::TracedMutex},
};

use self::connection::{End, Environment, LoginError};
use super::domain::{DiscordEvent, DiscordSystem, Login, Order};

#[cfg(windows)]
type Platform = windows::WindowsDiscord;

const LOGIN_URL: &str = "https://discord.com/api/oauth2/token";
const LOGIN_TIMEOUT: Duration = Duration::from_secs(20);

/// Discord starts to listen some seconds after showing its window. Nothing is done after the last
/// try, until Discord is opened again.
const RETRY_AFTER_SECS: [u64; 6] = [1, 2, 4, 8, 15, 30];

pub struct DiscordManager {
    platform: Platform,
    voice: TracedMutex<DiscordVoice>,
    application_id: TracedMutex<String>,
    orders: UnboundedSender<Order>,
}

event_manager!(DiscordManager, DiscordEvent);

impl DiscordManager {
    pub fn instance() -> &'static Self {
        static MANAGER: LazyLock<DiscordManager> = LazyLock::new(|| {
            let (tx, rx) = unbounded_channel();
            let m = DiscordManager::create(tx);
            m.init(rx);
            m
        });
        &MANAGER
    }

    fn create(orders: UnboundedSender<Order>) -> Self {
        Self {
            platform: Platform::create(),
            voice: TracedMutex::new(DiscordVoice {
                status: status_before_connecting(
                    &FULL_STATE.load().settings.discord_application_id,
                ),
                ..Default::default()
            }),
            application_id: TracedMutex::new(String::new()),
            orders,
        }
    }

    fn init(&self, orders: UnboundedReceiver<Order>) {
        get_tokio_handle().spawn(async move { Self::instance().run(orders).await });

        StateManager::subscribe(|event| {
            if let StateEvent::SettingsChanged { settings } = event {
                let manager = Self::instance();
                if settings.discord_application_id != *manager.application_id.lock() {
                    manager.order(Order::ApplicationChanged);
                }
            }
        });

        // the windows are only followed when the manager exists
        UserAppsManager::instance();
        UserAppsManager::subscribe(|event| {
            if let UserAppWinEvent::Added(window) = event {
                let manager = Self::instance();
                if manager.voice().status == DiscordStatus::Closed
                    && is_discord(&Window::from(window))
                {
                    manager.order(Order::TryAgain);
                }
            }
        });

        // an old login can't be renewed without internet
        NetworkManager::instance();
        NetworkManager::subscribe(|event| {
            if let NetworkEvent::InternetChanged { has_internet: true } = event {
                Self::instance().order(Order::TryAgain);
            }
        });
    }

    pub fn voice(&self) -> DiscordVoice {
        self.voice.lock().clone()
    }

    pub fn order(&self, order: Order) {
        self.orders.send(order).ok();
    }

    async fn run(&self, mut orders: UnboundedReceiver<Order>) {
        let mut may_ask = false;
        let mut retries = RETRY_AFTER_SECS.iter();

        loop {
            let application_id = FULL_STATE.load().settings.discord_application_id.clone();
            *self.application_id.lock() = application_id.clone();

            let started = Instant::now();
            let end = if !is_application_id(&application_id) {
                self.save_login(None);
                End::NoApplication(None)
            } else if let Some(connection) = self.platform.connect().await {
                connection::run(connection, &application_id, &mut may_ask, self, &mut orders).await
            } else {
                End::Closed
            };
            log::trace!("Discord connection ended: {end:?}");
            // it was working, so Discord could be restarting to update itself
            if was_working(self.voice().status, started.elapsed()) {
                retries = RETRY_AFTER_SECS.iter();
            }

            let (status, error) = match &end {
                End::Closed => (DiscordStatus::Closed, None),
                End::NoPermission(error) => (DiscordStatus::NoPermission, error.clone()),
                End::NoApplication(error) => (DiscordStatus::NoApplication, error.clone()),
                End::ApplicationChanged | End::AskAgain => {
                    may_ask = end == End::AskAgain;
                    retries = RETRY_AFTER_SECS.iter();
                    continue;
                }
            };
            self.publish(DiscordVoice {
                status,
                error,
                ..Default::default()
            });

            let is_closed = end == End::Closed;
            let wait = is_closed.then(|| retries.next()).flatten();
            match wait_for_a_reason(&mut orders, is_closed, wait.copied()).await {
                Reason::Retry => {}
                Reason::Order(order) => {
                    may_ask = match order {
                        Order::Connect => true,
                        Order::ApplicationChanged => false,
                        _ => may_ask,
                    };
                    retries = RETRY_AFTER_SECS.iter();
                }
                Reason::AppIsClosing => return,
            }
        }
    }
}

enum Reason {
    Retry,
    Order(Order),
    AppIsClosing,
}

/// Waits until it is worth to connect again.
async fn wait_for_a_reason(
    orders: &mut UnboundedReceiver<Order>,
    is_closed: bool,
    retry_after_secs: Option<u64>,
) -> Reason {
    let retry = async {
        match retry_after_secs {
            Some(secs) => tokio::time::sleep(Duration::from_secs(secs)).await,
            None => std::future::pending().await,
        }
    };
    tokio::pin!(retry);

    loop {
        let order = tokio::select! {
            order = orders.recv() => order,
            _ = &mut retry => return Reason::Retry,
        };
        match order {
            Some(Order::Connect | Order::ApplicationChanged) => {}
            Some(Order::TryAgain) if is_closed => {}
            Some(_) => continue,
            None => return Reason::AppIsClosing,
        }
        return order.map_or(Reason::AppIsClosing, Reason::Order);
    }
}

impl Environment for DiscordManager {
    fn saved_login(&self, application_id: &str) -> Option<Login> {
        let encrypted = std::fs::read(login_path()).ok()?;
        let json = self.platform.unprotect(encrypted).ok()?;
        let login: Login = serde_json::from_slice(&json).ok()?;
        (login.application_id == application_id).then_some(login)
    }

    fn save_login(&self, login: Option<&Login>) {
        let path = login_path();
        let save = || -> Result<()> {
            match login {
                Some(login) => {
                    let encrypted = self.platform.protect(serde_json::to_vec(login)?)?;
                    std::fs::write(&path, encrypted)?;
                }
                None if path.exists() => std::fs::remove_file(&path)?,
                None => {}
            }
            Ok(())
        };
        save().log_error();
    }

    fn request_login(
        &self,
        application_id: String,
        body: String,
    ) -> BoxFuture<'static, std::result::Result<Login, LoginError>> {
        Box::pin(request_login(application_id, body))
    }

    fn publish(&self, voice: DiscordVoice) {
        let mut current = self.voice.lock();
        if *current != voice {
            *current = voice.clone();
            Self::send(DiscordEvent::VoiceChanged(voice));
        }
    }

    fn now(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs())
    }
}

async fn request_login(
    application_id: String,
    body: String,
) -> std::result::Result<Login, LoginError> {
    let send = async {
        let client = reqwest::Client::builder()
            .user_agent("voice-widget/1.0")
            .timeout(LOGIN_TIMEOUT)
            .build()?;
        let response = client
            .post(LOGIN_URL)
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await?;
        let status = response.status();
        reqwest::Result::Ok((status, response.bytes().await?))
    };

    let (status, answer) = send
        .await
        .map_err(|e| LoginError::Unreachable(e.without_url().to_string()))?;
    check_answer(status, &answer)?;
    Login::from_response(&application_id, &answer, DiscordManager::instance().now())
        .map_err(|_| LoginError::Unreachable("the answer is not a login".into()))
}

fn check_answer(status: StatusCode, answer: &[u8]) -> std::result::Result<(), LoginError> {
    let is_busy = [StatusCode::REQUEST_TIMEOUT, StatusCode::TOO_MANY_REQUESTS].contains(&status);
    if status.is_client_error() && !is_busy {
        return Err(LoginError::Rejected(refusal_reason(answer)));
    }
    if !status.is_success() {
        return Err(LoginError::Unreachable(status.to_string()));
    }
    Ok(())
}

/// The answers of the server are not shown whole, just the texts that explain the problem.
fn refusal_reason(answer: &[u8]) -> String {
    let answer: serde_json::Value = serde_json::from_slice(answer).unwrap_or_default();
    ["error_description", "message", "error"]
        .into_iter()
        .find_map(|key| answer[key].as_str())
        .unwrap_or("unknown error")
        .to_owned()
}

fn login_path() -> PathBuf {
    SEELEN_COMMON.app_cache_dir().join("discord_login.bin")
}

/// Avoids to connect while the user is still writing it.
fn is_application_id(id: &str) -> bool {
    (17..=20).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_digit())
}

fn status_before_connecting(application_id: &str) -> DiscordStatus {
    if is_application_id(application_id) {
        DiscordStatus::Closed
    } else {
        DiscordStatus::NoApplication
    }
}

/// Only a connection that was working for a while makes it worth to start with the quick tries again.
fn was_working(status: DiscordStatus, lasted: Duration) -> bool {
    status == DiscordStatus::Connected && lasted > Duration::from_secs(10)
}

fn is_discord(window: &Window) -> bool {
    let name = window.process().exe_name().unwrap_or_default();
    ["discord.exe", "discordptb.exe", "discordcanary.exe"].contains(&name.to_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_ids_of_discord() {
        assert!(is_application_id("123456789012345678"));
        for id in ["", "1234", "12345678901234567x", "123456789012345678901"] {
            assert!(!is_application_id(id), "{id}");
        }
    }

    #[test]
    fn until_the_first_try_shows_nothing_if_it_is_configured() {
        assert_eq!(
            status_before_connecting("123456789012345678"),
            DiscordStatus::Closed
        );
        assert_eq!(status_before_connecting(""), DiscordStatus::NoApplication);
    }

    #[test]
    fn explains_why_the_login_was_refused() {
        let reason = |text: &str| refusal_reason(text.as_bytes());
        assert_eq!(
            reason(r#"{"error":"invalid_grant","error_description":"Invalid \"code\""}"#),
            r#"Invalid "code""#
        );
        assert_eq!(reason(r#"{"error":"invalid_client"}"#), "invalid_client");
        assert_eq!(reason("<html>"), "unknown error");
    }

    #[test]
    fn a_busy_server_does_not_mean_that_the_login_is_wrong() {
        let check = |status: u16| {
            let answer = br#"{"error":"invalid_grant"}"#;
            check_answer(StatusCode::from_u16(status).unwrap(), answer)
        };
        assert_eq!(check(200), Ok(()));
        for refused in [400, 401, 403] {
            let reason = "invalid_grant".to_owned();
            assert_eq!(check(refused), Err(LoginError::Rejected(reason)));
        }
        for busy in [408, 429, 500, 503] {
            let error = check(busy).unwrap_err();
            assert!(
                matches!(error, LoginError::Unreachable(_)),
                "{busy}: {error:?}"
            );
        }
    }

    #[test]
    fn a_connection_that_always_ends_at_once_is_not_tried_forever() {
        let (moment, while_) = (Duration::from_secs(1), Duration::from_secs(60));
        assert!(was_working(DiscordStatus::Connected, while_));
        assert!(!was_working(DiscordStatus::Connected, moment));
        // without internet every try takes long too
        assert!(!was_working(DiscordStatus::Closed, while_));
    }

    #[tokio::test]
    async fn only_the_useful_orders_end_the_wait() {
        let wait = async |sent: &[Order], is_closed: bool, retry: Option<u64>| {
            let (tx, mut rx) = unbounded_channel();
            for order in sent {
                tx.send(*order).unwrap();
            }
            drop(tx);
            match wait_for_a_reason(&mut rx, is_closed, retry).await {
                Reason::Retry => "retry".to_owned(),
                Reason::Order(order) => format!("{order:?}"),
                Reason::AppIsClosing => "closing".to_owned(),
            }
        };
        assert_eq!(
            wait(&[Order::ToggleMute, Order::Connect], true, None).await,
            "Connect"
        );
        assert_eq!(wait(&[Order::TryAgain], true, None).await, "TryAgain");
        // Discord was already open there, what is missing is the user
        assert_eq!(wait(&[Order::TryAgain], false, None).await, "closing");
        assert_eq!(
            wait(&[Order::ApplicationChanged], false, None).await,
            "ApplicationChanged"
        );
    }
}
