//! Discord lets the programs of the same computer follow and change the voice chat with a local
//! connection, after the user accepts it on a window of Discord.
//!
//! - https://docs.discord.com/developers/topics/rpc
//! - https://docs.discord.com/developers/topics/oauth2

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use seelen_core::system_state::{DiscordStatus, DiscordVoice};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite};

use crate::error::Result;

/// OS contract of the discord module.
pub trait DiscordSystem: Sized + Send + Sync {
    type Connection: AsyncRead + AsyncWrite + Send + Unpin + 'static;

    fn create() -> Self;

    /// Local connection of the running Discord, `None` if it is closed.
    async fn connect(&self) -> Option<Self::Connection>;

    /// Encrypts the data so only this user, on this computer, can read it.
    fn protect(&self, data: Vec<u8>) -> Result<Vec<u8>>;

    fn unprotect(&self, data: Vec<u8>) -> Result<Vec<u8>>;
}

#[derive(Debug, Clone)]
pub enum DiscordEvent {
    VoiceChanged(DiscordVoice),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// The user wants to be connected, so the permission can be asked.
    Connect,
    ToggleMute,
    ToggleDeafen,
    ApplicationChanged,
    /// Discord was opened, or the internet is back.
    TryAgain,
}

// =============================== Packets ===============================

pub const OP_HANDSHAKE: u32 = 0;
pub const OP_FRAME: u32 = 1;
pub const OP_CLOSE: u32 = 2;
pub const OP_PING: u32 = 3;
pub const OP_PONG: u32 = 4;

/// The biggest messages are the ones with the list of people of a channel.
const MAX_PACKET_SIZE: u32 = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub op: u32,
    pub body: Vec<u8>,
}

impl Packet {
    pub fn new(op: u32, body: &impl Serialize) -> Result<Self> {
        Ok(Self {
            op,
            body: serde_json::to_vec(body)?,
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let size = self.body.len() as u32;
        [&self.op.to_le_bytes(), &size.to_le_bytes(), &self.body[..]].concat()
    }

    pub async fn read(from: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let op = from.read_u32_le().await?;
        let size = from.read_u32_le().await?;
        if size > MAX_PACKET_SIZE {
            return Err(format!("Discord packet is too big: {size} bytes").into());
        }
        let mut body = vec![0; size as usize];
        from.read_exact(&mut body).await?;
        Ok(Self { op, body })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Message {
    pub cmd: String,
    pub evt: Option<String>,
    pub data: Value,
    pub nonce: Option<String>,
}

impl Message {
    pub fn error(&self) -> Option<&str> {
        (self.evt.as_deref() == Some("ERROR"))
            .then(|| self.data["message"].as_str().unwrap_or("unknown error"))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Request {
    pub cmd: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evt: Option<&'static str>,
    pub args: Value,
}

impl Request {
    pub fn new(cmd: &'static str, args: Value) -> Self {
        Self {
            cmd,
            evt: None,
            args,
        }
    }

    fn subscribe(evt: &'static str, args: Value) -> Self {
        Self {
            cmd: "SUBSCRIBE",
            evt: Some(evt),
            args,
        }
    }
}

// =============================== Voice ===============================

/// Follows the voice chat with the messages of Discord.
pub struct VoiceSession {
    user_id: String,
    channel_id: Option<String>,
    voice: DiscordVoice,
}

impl VoiceSession {
    pub fn new(user_id: String) -> Self {
        Self {
            user_id,
            channel_id: None,
            voice: DiscordVoice {
                status: DiscordStatus::Connected,
                ..Default::default()
            },
        }
    }

    pub fn voice(&self) -> &DiscordVoice {
        &self.voice
    }

    /// What has to be asked when the connection starts.
    pub fn first_requests() -> Vec<Request> {
        vec![
            Request::subscribe("VOICE_CHANNEL_SELECT", json!({})),
            Request::subscribe("VOICE_SETTINGS_UPDATE", json!({})),
            Request::new("GET_VOICE_SETTINGS", json!({})),
            Self::get_channel(),
        ]
    }

    fn get_channel() -> Request {
        Request::new("GET_SELECTED_VOICE_CHANNEL", json!({}))
    }

    /// Returns what has to be asked next.
    pub fn on_message(&mut self, message: &Message) -> Vec<Request> {
        let data = &message.data;
        match (message.cmd.as_str(), message.evt.as_deref()) {
            ("GET_VOICE_SETTINGS" | "SET_VOICE_SETTINGS", None)
            | ("DISPATCH", Some("VOICE_SETTINGS_UPDATE")) => {
                if let Some(muted) = data["mute"].as_bool() {
                    self.voice.muted = muted;
                }
                if let Some(deafened) = data["deaf"].as_bool() {
                    self.voice.deafened = deafened;
                }
                vec![]
            }
            ("DISPATCH", Some("VOICE_CHANNEL_SELECT")) => match data["channel_id"].as_str() {
                // only its id is here
                Some(_) => vec![Self::get_channel()],
                None => self.set_channel(None),
            },
            ("GET_SELECTED_VOICE_CHANNEL", None) => {
                let name = data["name"].as_str().unwrap_or_default();
                self.set_channel(data["id"].as_str().map(|id| (id, name)))
            }
            ("DISPATCH", Some(evt @ ("SPEAKING_START" | "SPEAKING_STOP"))) => {
                if self.channel_id.is_some() && data["user_id"].as_str() == Some(&self.user_id) {
                    self.voice.speaking = evt == "SPEAKING_START";
                }
                vec![]
            }
            _ => vec![],
        }
    }

    fn set_channel(&mut self, channel: Option<(&str, &str)>) -> Vec<Request> {
        self.voice.channel = channel.map(|(_, name)| name.to_owned());

        let id = channel.map(|(id, _)| id.to_owned());
        if self.channel_id == id {
            return vec![];
        }
        self.voice.speaking = false;

        let old = std::mem::replace(&mut self.channel_id, id);
        let changes = [("UNSUBSCRIBE", &old), ("SUBSCRIBE", &self.channel_id)];
        changes
            .into_iter()
            .filter_map(|(cmd, id)| Some((cmd, id.as_ref()?)))
            .flat_map(|(cmd, id)| {
                ["SPEAKING_START", "SPEAKING_STOP"].map(|evt| Request {
                    cmd,
                    evt: Some(evt),
                    args: json!({ "channel_id": id }),
                })
            })
            .collect()
    }

    pub fn toggle_mute(&self) -> Request {
        let args = if self.voice.deafened {
            json!({ "mute": false, "deaf": false })
        } else {
            json!({ "mute": !self.voice.muted })
        };
        Request::new("SET_VOICE_SETTINGS", args)
    }

    pub fn toggle_deafen(&self) -> Request {
        Request::new(
            "SET_VOICE_SETTINGS",
            json!({ "deaf": !self.voice.deafened }),
        )
    }
}

// =============================== Login ===============================

/// Has to be written on the page of the application too.
const REDIRECT_URI: &str = "http://localhost";
const SCOPES: [&str; 3] = ["rpc", "rpc.voice.read", "rpc.voice.write"];
/// The login is renewed before its last day, the computer could be without internet then.
const RENEW_BEFORE_SECS: u64 = 24 * 60 * 60;

/// Secret of a login request: only who created it can use the code that Discord gives.
/// https://www.rfc-editor.org/rfc/rfc7636
pub struct Pkce {
    verifier: String,
    challenge: String,
}

impl Pkce {
    pub fn new(random: [u8; 32]) -> Self {
        let verifier = BASE64_URL_SAFE_NO_PAD.encode(random);
        let challenge = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
        Self {
            verifier,
            challenge,
        }
    }

    pub fn authorize(&self, application_id: &str) -> Request {
        Request::new(
            "AUTHORIZE",
            json!({
                "client_id": application_id,
                "scopes": SCOPES,
                "code_challenge": self.challenge,
                "code_challenge_method": "S256",
            }),
        )
    }

    /// Body of the request that changes the code for the login.
    pub fn exchange_body(&self, application_id: &str, code: &str) -> String {
        form(&[
            ("grant_type", "authorization_code"),
            ("client_id", application_id),
            ("code", code),
            ("redirect_uri", REDIRECT_URI),
            ("code_verifier", &self.verifier),
        ])
    }
}

/// It doesn't implement `Debug` as it can't end on the logs.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Login {
    pub application_id: String,
    pub access_token: String,
    pub refresh_token: String,
    /// Seconds since the unix epoch.
    pub expires_at: u64,
}

impl Login {
    pub fn from_response(application_id: &str, body: &[u8], now: u64) -> Result<Self> {
        #[derive(Deserialize)]
        struct Response {
            access_token: String,
            refresh_token: String,
            expires_in: u64,
        }

        let response: Response = serde_json::from_slice(body)?;
        Ok(Self {
            application_id: application_id.to_owned(),
            access_token: response.access_token,
            refresh_token: response.refresh_token,
            expires_at: now.saturating_add(response.expires_in),
        })
    }

    pub fn should_renew(&self, now: u64) -> bool {
        now.saturating_add(RENEW_BEFORE_SECS) > self.expires_at
    }

    pub fn is_expired(&self, now: u64) -> bool {
        now >= self.expires_at
    }

    pub fn renew_body(&self) -> String {
        form(&[
            ("grant_type", "refresh_token"),
            ("client_id", &self.application_id),
            ("refresh_token", &self.refresh_token),
        ])
    }
}

fn form(fields: &[(&str, &str)]) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "190320984123768832";

    fn dispatch(evt: &str, data: Value) -> Message {
        Message {
            cmd: "DISPATCH".into(),
            evt: Some(evt.into()),
            data,
            nonce: None,
        }
    }

    fn answer(cmd: &str, data: Value) -> Message {
        Message {
            cmd: cmd.into(),
            data,
            nonce: Some("1".into()),
            ..Default::default()
        }
    }

    fn on_channel(id: &str, name: &str) -> VoiceSession {
        let mut session = VoiceSession::new(ME.into());
        session.on_message(&answer(
            "GET_SELECTED_VOICE_CHANNEL",
            json!({ "id": id, "name": name, "type": 2 }),
        ));
        session
    }

    fn requests(list: &[Request]) -> Vec<String> {
        list.iter()
            .map(|r| {
                let evt = r.evt.map(|e| format!(" {e}")).unwrap_or_default();
                format!("{}{evt} {}", r.cmd, r.args)
            })
            .collect()
    }

    #[tokio::test]
    async fn a_packet_is_read_as_it_was_written() {
        let packet = Packet::new(OP_FRAME, &json!({ "cmd": "ş" })).unwrap();
        let bytes = packet.to_bytes();
        assert_eq!(bytes[..8], [1, 0, 0, 0, 12, 0, 0, 0]);

        let two = [
            bytes.clone(),
            Packet::new(OP_PING, &json!(7)).unwrap().to_bytes(),
        ]
        .concat();
        let mut from = two.as_slice();
        assert_eq!(Packet::read(&mut from).await.unwrap(), packet);
        assert_eq!(Packet::read(&mut from).await.unwrap().op, OP_PING);
        assert!(Packet::read(&mut from).await.is_err(), "nothing else");
    }

    #[tokio::test]
    async fn a_packet_that_is_too_big_is_not_loaded() {
        let bytes = [OP_FRAME.to_le_bytes(), u32::MAX.to_le_bytes()].concat();
        let error = Packet::read(&mut bytes.as_slice()).await.unwrap_err();
        assert!(format!("{error:?}").contains("too big"));
    }

    #[test]
    fn knows_the_errors() {
        let error = Message {
            evt: Some("ERROR".into()),
            ..answer(
                "AUTHORIZE",
                json!({ "code": 5000, "message": "OAuth2 Error" }),
            )
        };
        assert_eq!(error.error(), Some("OAuth2 Error"));
        assert_eq!(answer("AUTHORIZE", json!({ "message": "x" })).error(), None);
    }

    #[test]
    fn asks_everything_when_the_connection_starts() {
        assert_eq!(
            requests(&VoiceSession::first_requests()),
            [
                "SUBSCRIBE VOICE_CHANNEL_SELECT {}",
                "SUBSCRIBE VOICE_SETTINGS_UPDATE {}",
                "GET_VOICE_SETTINGS {}",
                "GET_SELECTED_VOICE_CHANNEL {}",
            ]
        );
    }

    #[test]
    fn follows_the_microphone_and_the_headphones() {
        let mut session = VoiceSession::new(ME.into());
        session.on_message(&answer(
            "GET_VOICE_SETTINGS",
            json!({ "mute": true, "deaf": false }),
        ));
        assert!(session.voice().muted && !session.voice().deafened);

        session.on_message(&dispatch(
            "VOICE_SETTINGS_UPDATE",
            json!({ "mute": false, "deaf": true }),
        ));
        assert!(!session.voice().muted && session.voice().deafened);

        // the answers can have only what was changed
        session.on_message(&answer("SET_VOICE_SETTINGS", json!({ "mute": true })));
        assert!(session.voice().muted && session.voice().deafened);
    }

    #[test]
    fn listens_the_channel_where_the_user_is() {
        let mut session = VoiceSession::new(ME.into());
        let next = session.on_message(&answer(
            "GET_SELECTED_VOICE_CHANNEL",
            json!({ "id": "801", "name": "Sohbet", "type": 2 }),
        ));
        assert_eq!(session.voice().channel.as_deref(), Some("Sohbet"));
        assert_eq!(
            requests(&next),
            [
                r#"SUBSCRIBE SPEAKING_START {"channel_id":"801"}"#,
                r#"SUBSCRIBE SPEAKING_STOP {"channel_id":"801"}"#,
            ]
        );
    }

    #[test]
    fn on_another_channel_stops_listening_the_old_one() {
        let mut session = on_channel("801", "Sohbet");
        let next = session.on_message(&dispatch(
            "VOICE_CHANNEL_SELECT",
            json!({ "channel_id": "802", "guild_id": "700" }),
        ));
        assert_eq!(requests(&next), ["GET_SELECTED_VOICE_CHANNEL {}"]);

        let next = session.on_message(&answer(
            "GET_SELECTED_VOICE_CHANNEL",
            json!({ "id": "802", "name": "Oyun" }),
        ));
        assert_eq!(session.voice().channel.as_deref(), Some("Oyun"));
        assert_eq!(
            requests(&next),
            [
                r#"UNSUBSCRIBE SPEAKING_START {"channel_id":"801"}"#,
                r#"UNSUBSCRIBE SPEAKING_STOP {"channel_id":"801"}"#,
                r#"SUBSCRIBE SPEAKING_START {"channel_id":"802"}"#,
                r#"SUBSCRIBE SPEAKING_STOP {"channel_id":"802"}"#,
            ]
        );
    }

    #[test]
    fn the_same_channel_is_not_listened_twice() {
        let mut session = on_channel("801", "Sohbet");
        let next = session.on_message(&answer(
            "GET_SELECTED_VOICE_CHANNEL",
            json!({ "id": "801", "name": "Yeni ad" }),
        ));
        assert_eq!(session.voice().channel.as_deref(), Some("Yeni ad"));
        assert_eq!(requests(&next), Vec::<String>::new());
    }

    #[test]
    fn out_of_the_channel_nobody_speaks() {
        for leave in [
            dispatch(
                "VOICE_CHANNEL_SELECT",
                json!({ "channel_id": null, "guild_id": null }),
            ),
            answer("GET_SELECTED_VOICE_CHANNEL", Value::Null),
        ] {
            let mut session = on_channel("801", "Sohbet");
            session.on_message(&dispatch("SPEAKING_START", json!({ "user_id": ME })));
            assert!(session.voice().speaking);

            let next = session.on_message(&leave);
            assert_eq!(session.voice().channel, None);
            assert!(!session.voice().speaking);

            // it was already on its way, and nobody will say when it stops
            session.on_message(&dispatch("SPEAKING_START", json!({ "user_id": ME })));
            assert!(!session.voice().speaking);
            assert_eq!(
                requests(&next),
                [
                    r#"UNSUBSCRIBE SPEAKING_START {"channel_id":"801"}"#,
                    r#"UNSUBSCRIBE SPEAKING_STOP {"channel_id":"801"}"#,
                ]
            );
        }
    }

    #[test]
    fn a_call_without_name_is_a_channel_too() {
        for name in [json!(""), Value::Null] {
            let mut session = VoiceSession::new(ME.into());
            session.on_message(&answer(
                "GET_SELECTED_VOICE_CHANNEL",
                json!({ "id": "5", "name": name, "type": 1 }),
            ));
            assert_eq!(session.voice().channel.as_deref(), Some(""));
        }
    }

    #[test]
    fn only_the_voice_of_the_user_counts() {
        let mut session = on_channel("801", "Sohbet");
        session.on_message(&dispatch("SPEAKING_START", json!({ "user_id": "555" })));
        assert!(!session.voice().speaking);

        session.on_message(&dispatch("SPEAKING_START", json!({ "user_id": ME })));
        session.on_message(&dispatch("SPEAKING_STOP", json!({ "user_id": "555" })));
        assert!(session.voice().speaking);

        session.on_message(&dispatch("SPEAKING_STOP", json!({ "user_id": ME })));
        assert!(!session.voice().speaking);
    }

    #[test]
    fn an_error_changes_nothing() {
        let mut session = on_channel("801", "Sohbet");
        let next = session.on_message(&Message {
            evt: Some("ERROR".into()),
            ..answer(
                "GET_SELECTED_VOICE_CHANNEL",
                json!({ "code": 1000, "message": "?" }),
            )
        });
        assert_eq!(session.voice().channel.as_deref(), Some("Sohbet"));
        assert_eq!(requests(&next), Vec::<String>::new());
    }

    #[test]
    fn the_buttons_do_the_same_as_the_ones_of_discord() {
        let with = |muted: bool, deafened: bool| {
            let mut session = VoiceSession::new(ME.into());
            session.on_message(&answer(
                "GET_VOICE_SETTINGS",
                json!({ "mute": muted, "deaf": deafened }),
            ));
            (
                requests(&[session.toggle_mute()])[0].clone(),
                requests(&[session.toggle_deafen()])[0].clone(),
            )
        };
        let set = |args: &str| format!("SET_VOICE_SETTINGS {args}");
        assert_eq!(
            with(false, false),
            (set(r#"{"mute":true}"#), set(r#"{"deaf":true}"#))
        );
        assert_eq!(
            with(true, false),
            (set(r#"{"mute":false}"#), set(r#"{"deaf":true}"#))
        );
        // without hearing the others nobody can talk, so the microphone brings both back
        let both = set(r#"{"deaf":false,"mute":false}"#);
        assert_eq!(with(false, true), (both.clone(), set(r#"{"deaf":false}"#)));
        assert_eq!(with(true, true), (both, set(r#"{"deaf":false}"#)));
    }

    /// Example of the appendix B of the RFC 7636.
    #[test]
    fn the_login_request_has_the_challenge_of_its_secret() {
        let pkce = Pkce::new([
            116, 24, 223, 180, 151, 153, 224, 37, 79, 250, 96, 125, 216, 173, 187, 186, 22, 212,
            37, 77, 105, 214, 191, 240, 91, 88, 5, 88, 83, 132, 141, 121,
        ]);
        let request = pkce.authorize("42");
        assert_eq!(request.cmd, "AUTHORIZE");
        assert_eq!(
            request.args,
            json!({
                "client_id": "42",
                "scopes": ["rpc", "rpc.voice.read", "rpc.voice.write"],
                "code_challenge": "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM",
                "code_challenge_method": "S256",
            })
        );
        assert_eq!(
            pkce.exchange_body("42", "a b&c"),
            "grant_type=authorization_code&client_id=42&code=a+b%26c&\
             redirect_uri=http%3A%2F%2Flocalhost&\
             code_verifier=dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
        );
    }

    #[test]
    fn a_login_is_renewed_on_its_last_day() {
        let body = br#"{"access_token":"A","token_type":"Bearer","expires_in":604800,"refresh_token":"R+1","scope":"rpc"}"#;
        let login = Login::from_response("42", body, 1_000).unwrap();
        assert_eq!(login.access_token, "A");
        assert_eq!(login.expires_at, 605_800);
        assert_eq!(
            login.renew_body(),
            "grant_type=refresh_token&client_id=42&refresh_token=R%2B1"
        );

        assert!(!login.should_renew(1_000));
        assert!(!login.should_renew(519_399));
        assert!(login.should_renew(519_401) && !login.is_expired(519_401));
        assert!(login.is_expired(605_800));
        assert!(login.is_expired(u64::MAX));
    }

    #[test]
    fn an_answer_that_is_not_a_login_is_an_error() {
        assert!(Login::from_response("42", br#"{"error":"invalid_grant"}"#, 0).is_err());
        assert!(Login::from_response("42", b"<html>", 0).is_err());
    }
}
