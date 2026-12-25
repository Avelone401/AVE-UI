//! One connection with Discord, from the greeting until one of the two ends it.

use std::convert::Infallible;

use futures::future::BoxFuture;
use seelen_core::system_state::{DiscordStatus, DiscordVoice};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncRead, AsyncWrite, AsyncWriteExt, WriteHalf},
    sync::mpsc::{UnboundedReceiver, unbounded_channel},
    task::JoinHandle,
};

use crate::system_modules::discord::domain::{
    Login, Message, OP_CLOSE, OP_FRAME, OP_HANDSHAKE, OP_PING, OP_PONG, Order, Packet, Pkce,
    Request, VoiceSession,
};

/// `Invalid Client ID`
const CLOSE_INVALID_APPLICATION: u64 = 4000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// Discord was closed, or it is not running.
    Closed,
    /// The user didn't accept the connection yet, or Discord refused it.
    NoPermission(Option<String>),
    /// There is no id of the application, or Discord doesn't know it.
    NoApplication(Option<String>),
    ApplicationChanged,
    /// The user wants to be asked, or to be asked again as the window of Discord is not there anymore.
    AskAgain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginError {
    /// Discord doesn't accept it anymore, the user has to give the permission again.
    Rejected(String),
    /// Without internet, or the server has a problem.
    Unreachable(String),
}

/// What a connection needs from the rest of the app.
pub trait Environment: Sync {
    fn saved_login(&self, application_id: &str) -> Option<Login>;
    fn save_login(&self, login: Option<&Login>);
    /// Sends the body to the server that gives the logins.
    fn request_login(
        &self,
        application_id: String,
        body: String,
    ) -> BoxFuture<'static, Result<Login, LoginError>>;
    fn publish(&self, voice: DiscordVoice);
    fn now(&self) -> u64;
}

/// Lives until one of the two ends it. The permission is only asked if `may_ask`, that is turned
/// off then: the window of Discord can't be shown again without the user wanting it.
pub async fn run<C, E>(
    connection: C,
    application_id: &str,
    may_ask: &mut bool,
    environment: &E,
    orders: &mut UnboundedReceiver<Order>,
) -> End
where
    C: AsyncRead + AsyncWrite + Send + 'static,
    E: Environment,
{
    let mut client = Client::new(connection);

    let user_id = tokio::select! {
        user_id = client.log_in(application_id, may_ask, environment) => user_id,
        end = interruption(orders) => Err(end),
    };
    let ended = match user_id {
        Ok(user_id) => client.follow_voice(user_id, environment, orders).await,
        Err(end) => Err(end),
    };
    match ended {
        Ok(never) => match never {},
        Err(end) => end,
    }
}

/// What the user can do to end a login.
async fn interruption(orders: &mut UnboundedReceiver<Order>) -> End {
    loop {
        match orders.recv().await {
            Some(Order::ApplicationChanged) => return End::ApplicationChanged,
            Some(Order::Connect) => return End::AskAgain,
            Some(_) => {}
            None => return End::Closed,
        }
    }
}

struct Client<C> {
    incoming: UnboundedReceiver<Packet>,
    outgoing: WriteHalf<C>,
    reader: JoinHandle<()>,
    last_nonce: u64,
}

impl<C: AsyncRead + AsyncWrite + Send + 'static> Client<C> {
    fn new(connection: C) -> Self {
        let (mut read, outgoing) = tokio::io::split(connection);
        let (tx, incoming) = unbounded_channel();
        // a packet that is half read can't be left, so it doesn't share its task with the orders
        let reader = tokio::spawn(async move {
            while let Ok(packet) = Packet::read(&mut read).await {
                if tx.send(packet).is_err() {
                    break;
                }
            }
        });
        Self {
            incoming,
            outgoing,
            reader,
            last_nonce: 0,
        }
    }

    /// Returns the id of the user.
    async fn log_in(
        &mut self,
        application_id: &str,
        may_ask: &mut bool,
        environment: &impl Environment,
    ) -> Result<String, End> {
        self.greet(application_id).await?;

        if let Some(login) = environment.saved_login(application_id) {
            if let Some(user_id) = self.use_saved_login(login, environment).await? {
                return Ok(user_id);
            }
            environment.save_login(None);
        }

        if !std::mem::take(may_ask) {
            return Err(End::NoPermission(None));
        }
        environment.publish(DiscordVoice {
            status: DiscordStatus::AskingPermission,
            ..Default::default()
        });

        let refused = |reason: String| End::NoPermission(Some(reason));
        let pkce = Pkce::new(rand::random());
        let answer = self.ask(pkce.authorize(application_id)).await?;
        let answer = answer.map_err(refused)?;
        let code = answer["code"].as_str().unwrap_or_default();
        let login = environment
            .request_login(
                application_id.to_owned(),
                pkce.exchange_body(application_id, code),
            )
            .await
            .map_err(
                |(LoginError::Rejected(reason) | LoginError::Unreachable(reason))| refused(reason),
            )?;
        environment.save_login(Some(&login));
        self.authenticate(&login).await?.map_err(refused)
    }

    async fn greet(&mut self, application_id: &str) -> Result<(), End> {
        let greeting = json!({ "v": 1, "client_id": application_id });
        self.write(OP_HANDSHAKE, &greeting).await?;
        while self.next().await?.evt.as_deref() != Some("READY") {}
        Ok(())
    }

    /// `None` if the user has to give the permission again.
    async fn use_saved_login(
        &mut self,
        mut login: Login,
        environment: &impl Environment,
    ) -> Result<Option<String>, End> {
        let now = environment.now();
        let mut can_renew = true;

        loop {
            if !can_renew || !login.should_renew(now) {
                match self.authenticate(&login).await? {
                    Ok(user_id) => return Ok(Some(user_id)),
                    Err(_) if !can_renew => return Ok(None),
                    // maybe the user removed the permission, the server knows it
                    Err(_) => login.expires_at = now,
                }
            }

            can_renew = false;
            let request =
                environment.request_login(login.application_id.clone(), login.renew_body());
            match request.await {
                Ok(renewed) => {
                    environment.save_login(Some(&renewed));
                    login = renewed;
                }
                Err(error) => {
                    log::warn!("The login of Discord was not renewed: {error:?}");
                    match error {
                        _ if !login.is_expired(now) => {}
                        LoginError::Rejected(_) => return Ok(None),
                        LoginError::Unreachable(_) => return Err(End::Closed),
                    }
                }
            }
        }
    }

    async fn authenticate(&mut self, login: &Login) -> Result<Result<String, String>, End> {
        let args = json!({ "access_token": login.access_token });
        let answer = self.ask(Request::new("AUTHENTICATE", args)).await?;
        Ok(answer.map(|data| data["user"]["id"].as_str().unwrap_or_default().to_owned()))
    }

    async fn follow_voice(
        &mut self,
        user_id: String,
        environment: &impl Environment,
        orders: &mut UnboundedReceiver<Order>,
    ) -> Result<Infallible, End> {
        let mut session = VoiceSession::new(user_id);
        for request in VoiceSession::first_requests() {
            self.send(&request).await?;
        }

        loop {
            tokio::select! {
                packet = self.incoming.recv() => {
                    let Some(message) = self.on_packet(packet).await? else {
                        continue;
                    };
                    if let Some(reason) = message.error() {
                        log::warn!("Discord refused {}: {reason}", message.cmd);
                    }
                    for request in session.on_message(&message) {
                        self.send(&request).await?;
                    }
                    environment.publish(session.voice().clone());
                }
                order = orders.recv() => match order {
                    Some(Order::ToggleMute) => {
                        self.send(&session.toggle_mute()).await?;
                    }
                    Some(Order::ToggleDeafen) => {
                        self.send(&session.toggle_deafen()).await?;
                    }
                    Some(Order::Connect | Order::TryAgain) => {}
                    Some(Order::ApplicationChanged) => return Err(End::ApplicationChanged),
                    None => return Err(End::Closed),
                },
            }
        }
    }

    /// Waits for the answer, the inner error is the reason of Discord.
    async fn ask(&mut self, request: Request) -> Result<Result<Value, String>, End> {
        let nonce = self.send(&request).await?;
        loop {
            let message = self.next().await?;
            if message.nonce.as_ref() == Some(&nonce) {
                return Ok(match message.error() {
                    Some(reason) => Err(reason.to_owned()),
                    None => Ok(message.data),
                });
            }
        }
    }

    async fn next(&mut self) -> Result<Message, End> {
        loop {
            let packet = self.incoming.recv().await;
            if let Some(message) = self.on_packet(packet).await? {
                return Ok(message);
            }
        }
    }

    async fn on_packet(&mut self, packet: Option<Packet>) -> Result<Option<Message>, End> {
        let packet = packet.ok_or(End::Closed)?;
        match packet.op {
            OP_FRAME => Ok(serde_json::from_slice(&packet.body).ok()),
            OP_PING => {
                self.write_packet(Packet {
                    op: OP_PONG,
                    ..packet
                })
                .await?;
                Ok(None)
            }
            OP_CLOSE => {
                let reason: Value = serde_json::from_slice(&packet.body).unwrap_or_default();
                log::warn!("Discord closed the connection: {reason}");
                if reason["code"].as_u64() == Some(CLOSE_INVALID_APPLICATION) {
                    let message = reason["message"].as_str().map(str::to_owned);
                    return Err(End::NoApplication(message));
                }
                Err(End::Closed)
            }
            _ => Ok(None),
        }
    }

    /// Returns the nonce that its answer will have.
    async fn send(&mut self, request: &Request) -> Result<String, End> {
        #[derive(Serialize)]
        struct WithNonce<'a> {
            nonce: &'a str,
            #[serde(flatten)]
            request: &'a Request,
        }

        self.last_nonce += 1;
        let nonce = self.last_nonce.to_string();
        let body = WithNonce {
            nonce: &nonce,
            request,
        };
        self.write(OP_FRAME, &body).await?;
        Ok(nonce)
    }

    async fn write(&mut self, op: u32, body: &impl Serialize) -> Result<(), End> {
        let packet = Packet::new(op, body).map_err(|_| End::Closed)?;
        self.write_packet(packet).await
    }

    async fn write_packet(&mut self, packet: Packet) -> Result<(), End> {
        let written = self.outgoing.write_all(&packet.to_bytes()).await;
        written.map_err(|_| End::Closed)
    }
}

impl<C> Drop for Client<C> {
    fn drop(&mut self) {
        self.reader.abort();
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::VecDeque, time::Duration};

    use tokio::{io::DuplexStream, sync::mpsc::UnboundedSender, time::timeout};

    use super::*;
    use crate::utils::lock_free::TracedMutex;

    const APP: &str = "123456789012345678";
    const NOW: u64 = 1_000_000;

    struct FakeApp {
        saved: TracedMutex<Option<Login>>,
        answers: TracedMutex<VecDeque<Result<Login, LoginError>>>,
        bodies: TracedMutex<Vec<String>>,
        published: TracedMutex<Vec<DiscordVoice>>,
    }

    impl FakeApp {
        fn new(
            saved: Option<Login>,
            answers: impl IntoIterator<Item = Result<Login, LoginError>>,
        ) -> Self {
            Self {
                saved: TracedMutex::new(saved),
                answers: TracedMutex::new(answers.into_iter().collect()),
                bodies: TracedMutex::new(vec![]),
                published: TracedMutex::new(vec![]),
            }
        }

        fn saved_token(&self) -> Option<String> {
            self.saved.lock().as_ref().map(|l| l.access_token.clone())
        }

        fn last_voice(&self) -> DiscordVoice {
            self.published.lock().last().cloned().unwrap_or_default()
        }
    }

    impl Environment for FakeApp {
        fn saved_login(&self, application_id: &str) -> Option<Login> {
            assert_eq!(application_id, APP);
            self.saved.lock().clone()
        }

        fn save_login(&self, login: Option<&Login>) {
            *self.saved.lock() = login.cloned();
        }

        fn request_login(
            &self,
            _application_id: String,
            body: String,
        ) -> BoxFuture<'static, Result<Login, LoginError>> {
            self.bodies.lock().push(body);
            let answer = self.answers.lock().pop_front();
            Box::pin(async move { answer.expect("nobody should ask for a login") })
        }

        fn publish(&self, voice: DiscordVoice) {
            self.published.lock().push(voice);
        }

        fn now(&self) -> u64 {
            NOW
        }
    }

    fn login(access_token: &str, valid_for: u64) -> Login {
        Login {
            application_id: APP.into(),
            access_token: access_token.into(),
            refresh_token: format!("{access_token}-renew"),
            expires_at: NOW + valid_for,
        }
    }

    const WEEK: u64 = 7 * 24 * 60 * 60;

    /// The other side of the connection.
    struct FakeDiscord(DuplexStream);

    impl FakeDiscord {
        async fn packet(&mut self) -> Packet {
            timeout(Duration::from_secs(5), Packet::read(&mut self.0))
                .await
                .expect("the app didn't say anything")
                .unwrap()
        }

        /// The next request, that has to be the expected one.
        async fn expect(&mut self, cmd: &str) -> Value {
            let packet = self.packet().await;
            assert_eq!(packet.op, OP_FRAME);
            let request: Value = serde_json::from_slice(&packet.body).unwrap();
            assert_eq!(request["cmd"], cmd, "{request}");
            request
        }

        async fn send(&mut self, op: u32, body: Value) {
            let packet = Packet::new(op, &body).unwrap();
            self.0.write_all(&packet.to_bytes()).await.unwrap();
        }

        async fn answer(&mut self, request: &Value, evt: Option<&str>, data: Value) {
            let (cmd, nonce) = (&request["cmd"], &request["nonce"]);
            assert!(nonce.is_string(), "{request}");
            self.send(
                OP_FRAME,
                json!({ "cmd": cmd, "nonce": nonce, "evt": evt, "data": data }),
            )
            .await;
        }

        async fn dispatch(&mut self, evt: &str, data: Value) {
            self.send(
                OP_FRAME,
                json!({ "cmd": "DISPATCH", "nonce": null, "evt": evt, "data": data }),
            )
            .await;
        }

        async fn greet(&mut self) {
            let packet = self.packet().await;
            assert_eq!(packet.op, OP_HANDSHAKE);
            let body: Value = serde_json::from_slice(&packet.body).unwrap();
            assert_eq!(body, json!({ "v": 1, "client_id": APP }));
            self.dispatch("READY", json!({ "v": 1, "user": { "id": "9" } }))
                .await;
        }

        async fn accept_token(&mut self, token: &str) {
            let request = self.expect("AUTHENTICATE").await;
            assert_eq!(request["args"], json!({ "access_token": token }));
            self.answer(
                &request,
                None,
                json!({ "user": { "id": "9" }, "scopes": [] }),
            )
            .await;
        }

        async fn refuse(&mut self, cmd: &str, message: &str) {
            let request = self.expect(cmd).await;
            self.answer(
                &request,
                Some("ERROR"),
                json!({ "code": 1, "message": message }),
            )
            .await;
        }

        /// Answers what is asked when the connection starts.
        async fn start_voice(&mut self) {
            for _ in 0..2 {
                let request = self.expect("SUBSCRIBE").await;
                self.answer(&request, None, json!({ "evt": request["evt"] }))
                    .await;
            }
            let request = self.expect("GET_VOICE_SETTINGS").await;
            self.answer(&request, None, json!({ "mute": false, "deaf": false }))
                .await;
            let request = self.expect("GET_SELECTED_VOICE_CHANNEL").await;
            self.answer(&request, None, json!({ "id": "801", "name": "Sohbet" }))
                .await;
            self.expect("SUBSCRIBE").await;
            self.expect("SUBSCRIBE").await;
        }
    }

    /// Runs the app against the script of the other side, returns how it ended.
    async fn talk<F>(
        app: &FakeApp,
        may_ask: &mut bool,
        script: impl FnOnce(FakeDiscord, UnboundedSender<Order>) -> F,
    ) -> End
    where
        F: Future<Output = ()>,
    {
        let (ours, theirs) = tokio::io::duplex(64 * 1024);
        let (tx, mut orders) = unbounded_channel();
        let both = futures::future::join(
            run(ours, APP, may_ask, app, &mut orders),
            script(FakeDiscord(theirs), tx.clone()),
        );
        let (end, ()) = timeout(Duration::from_secs(10), both)
            .await
            .expect("the connection didn't end");
        end
    }

    #[tokio::test]
    async fn follows_the_voice_with_the_saved_login() {
        let app = FakeApp::new(Some(login("A", WEEK)), []);
        let end = talk(&app, &mut false, |mut discord, _orders| async move {
            discord.greet().await;
            discord.accept_token("A").await;
            discord.start_voice().await;
            discord
                .dispatch("SPEAKING_START", json!({ "user_id": "9" }))
                .await;
        })
        .await;

        assert_eq!(end, End::Closed);
        assert_eq!(
            app.last_voice(),
            DiscordVoice {
                status: DiscordStatus::Connected,
                channel: Some("Sohbet".into()),
                speaking: true,
                ..Default::default()
            }
        );
    }

    #[tokio::test]
    async fn the_permission_is_not_asked_without_the_user_wanting_it() {
        let app = FakeApp::new(None, []);
        let end = talk(&app, &mut false, |mut discord, _orders| async move {
            discord.greet().await;
        })
        .await;
        assert_eq!(end, End::NoPermission(None));
    }

    #[tokio::test]
    async fn asks_the_permission_and_saves_the_login() {
        let app = FakeApp::new(None, [Ok(login("B", WEEK))]);
        let seen = &app;
        let mut may_ask = true;
        let end = talk(&app, &mut may_ask, |mut discord, _orders| async move {
            discord.greet().await;
            let request = discord.expect("AUTHORIZE").await;
            assert_eq!(request["args"]["client_id"], APP);
            assert_eq!(seen.last_voice().status, DiscordStatus::AskingPermission);
            discord
                .answer(&request, None, json!({ "code": "THE-CODE" }))
                .await;
            discord.accept_token("B").await;
            discord.start_voice().await;
        })
        .await;

        assert_eq!(end, End::Closed);
        assert_eq!(app.saved_token().as_deref(), Some("B"));
        assert!(app.bodies.lock()[0].contains("code=THE-CODE"));
        assert_eq!(app.last_voice().status, DiscordStatus::Connected);
        assert!(!may_ask, "the window can't be shown again by itself");
    }

    #[tokio::test]
    async fn the_user_can_say_no() {
        let app = FakeApp::new(None, []);
        let mut may_ask = true;
        let end = talk(&app, &mut may_ask, |mut discord, _orders| async move {
            discord.greet().await;
            discord.refuse("AUTHORIZE", "access_denied").await;
        })
        .await;
        assert_eq!(end, End::NoPermission(Some("access_denied".into())));
        assert!(!may_ask);
    }

    #[tokio::test]
    async fn renews_the_login_on_its_last_day() {
        let app = FakeApp::new(Some(login("A", 60)), [Ok(login("B", WEEK))]);
        talk(&app, &mut false, |mut discord, _orders| async move {
            discord.greet().await;
            discord.accept_token("B").await;
        })
        .await;
        assert_eq!(app.saved_token().as_deref(), Some("B"));
        assert!(app.bodies.lock()[0].contains("refresh_token=A-renew"));
    }

    #[tokio::test]
    async fn a_login_that_isnt_renewed_is_used_until_it_expires() {
        let offline = || LoginError::Unreachable("no internet".into());
        let rejected = || LoginError::Rejected("invalid_client".into());

        for error in [offline(), rejected()] {
            let app = FakeApp::new(Some(login("A", 60)), [Err(error)]);
            talk(&app, &mut false, |mut discord, _orders| async move {
                discord.greet().await;
                discord.accept_token("A").await;
            })
            .await;
            assert_eq!(app.saved_token().as_deref(), Some("A"));
        }

        let only_greets = |mut discord: FakeDiscord, _: UnboundedSender<Order>| async move {
            discord.greet().await;
        };
        let app = FakeApp::new(Some(login("A", 0)), [Err(offline())]);
        let mut may_ask = true;
        let end = talk(&app, &mut may_ask, only_greets).await;
        assert_eq!(end, End::Closed, "it is tried again later");
        assert_eq!(app.saved_token().as_deref(), Some("A"));
        assert!(may_ask, "nothing was asked yet");

        let app = FakeApp::new(Some(login("A", 0)), [Err(rejected())]);
        let end = talk(&app, &mut false, only_greets).await;
        assert_eq!(end, End::NoPermission(None));
        assert_eq!(app.saved_token(), None);
    }

    #[tokio::test]
    async fn renews_a_login_that_discord_doesnt_accept() {
        let app = FakeApp::new(Some(login("A", WEEK)), [Ok(login("B", WEEK))]);
        let end = talk(&app, &mut false, |mut discord, _orders| async move {
            discord.greet().await;
            discord.refuse("AUTHENTICATE", "Invalid access token").await;
            discord.accept_token("B").await;
            discord.start_voice().await;
        })
        .await;
        assert_eq!(end, End::Closed);
        assert_eq!(app.last_voice().channel.as_deref(), Some("Sohbet"));
    }

    #[tokio::test]
    async fn forgets_a_login_that_cant_be_renewed() {
        let rejected = Err(LoginError::Rejected("invalid_grant".into()));
        let app = FakeApp::new(Some(login("A", WEEK)), [rejected]);
        let end = talk(&app, &mut false, |mut discord, _orders| async move {
            discord.greet().await;
            discord.refuse("AUTHENTICATE", "Invalid access token").await;
        })
        .await;
        assert_eq!(end, End::NoPermission(None));
        assert_eq!(app.saved_token(), None);
    }

    #[tokio::test]
    async fn knows_that_the_application_doesnt_exist() {
        let app = FakeApp::new(None, []);
        let end = talk(&app, &mut true, |mut discord, _orders| async move {
            discord.packet().await;
            let reason = json!({ "code": 4000, "message": "Invalid Client ID" });
            discord.send(OP_CLOSE, reason).await;
        })
        .await;
        assert_eq!(end, End::NoApplication(Some("Invalid Client ID".into())));
    }

    #[tokio::test]
    async fn does_what_the_buttons_say_and_answers_the_pings() {
        let app = FakeApp::new(Some(login("A", WEEK)), []);
        let end = talk(&app, &mut false, |mut discord, orders| async move {
            discord.greet().await;
            discord.accept_token("A").await;
            discord.start_voice().await;

            orders.send(Order::ToggleMute).unwrap();
            let request = discord.expect("SET_VOICE_SETTINGS").await;
            assert_eq!(request["args"], json!({ "mute": true }));
            discord
                .answer(&request, None, json!({ "mute": true }))
                .await;

            discord.send(OP_PING, json!({ "n": 7 })).await;
            let pong = discord.packet().await;
            assert_eq!((pong.op, pong.body), (OP_PONG, br#"{"n":7}"#.to_vec()));

            orders.send(Order::ToggleDeafen).unwrap();
            let request = discord.expect("SET_VOICE_SETTINGS").await;
            assert_eq!(request["args"], json!({ "deaf": true }));
            orders.send(Order::ApplicationChanged).unwrap();
            // stays open, the app is who has to end it
            assert!(Packet::read(&mut discord.0).await.is_err());
        })
        .await;
        assert_eq!(end, End::ApplicationChanged);
        assert!(app.last_voice().muted);
    }

    #[tokio::test]
    async fn wanting_to_connect_starts_the_login_again() {
        // while the saved login is tried, without asking
        let app = FakeApp::new(None, []);
        let end = talk(&app, &mut false, |mut discord, orders| async move {
            discord.packet().await;
            orders.send(Order::Connect).unwrap();
            assert!(Packet::read(&mut discord.0).await.is_err());
        })
        .await;
        assert_eq!(end, End::AskAgain);

        // when the window of Discord was closed without an answer
        let app = FakeApp::new(None, []);
        let end = talk(&app, &mut true, |mut discord, orders| async move {
            discord.greet().await;
            discord.expect("AUTHORIZE").await;
            orders.send(Order::Connect).unwrap();
            assert!(Packet::read(&mut discord.0).await.is_err());
        })
        .await;
        assert_eq!(end, End::AskAgain);
    }

    #[tokio::test]
    async fn another_application_ends_the_wait_for_the_user() {
        let app = FakeApp::new(None, []);
        let end = talk(&app, &mut true, |mut discord, orders| async move {
            discord.greet().await;
            discord.expect("AUTHORIZE").await;
            orders.send(Order::ToggleMute).unwrap();
            orders.send(Order::ApplicationChanged).unwrap();
            assert!(Packet::read(&mut discord.0).await.is_err());
        })
        .await;
        assert_eq!(end, End::ApplicationChanged);
    }
}
