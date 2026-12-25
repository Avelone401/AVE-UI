use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};

use crate::{
    error::Result,
    system_modules::discord::domain::DiscordSystem,
    windows_api::protected_data::{decrypt, encrypt, sta_call},
};

pub struct WindowsDiscord;

impl DiscordSystem for WindowsDiscord {
    type Connection = NamedPipeClient;

    fn create() -> Self {
        Self
    }

    async fn connect(&self) -> Option<NamedPipeClient> {
        // each running Discord (stable, beta...) takes the first number that is free
        (0..10).find_map(|n| open(&format!(r"\\.\pipe\discord-ipc-{n}")))
    }

    fn protect(&self, data: Vec<u8>) -> Result<Vec<u8>> {
        sta_call(move || encrypt(&data))
    }

    fn unprotect(&self, data: Vec<u8>) -> Result<Vec<u8>> {
        sta_call(move || decrypt(&data))
    }
}

fn open(pipe: &str) -> Option<NamedPipeClient> {
    ClientOptions::new().open(pipe).ok()
}

#[cfg(test)]
mod tests {
    use slu_utils::windows::Com;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::windows::named_pipe::ServerOptions,
    };

    use super::*;

    #[tokio::test]
    async fn connects_only_if_the_other_side_is_there() {
        let pipe = format!(r"\\.\pipe\ave-ui-test-discord-{}", std::process::id());
        assert!(open(&pipe).is_none());

        let mut server = ServerOptions::new().create(&pipe).unwrap();
        let mut client = open(&pipe).unwrap();
        server.connect().await.unwrap();
        client.write_all(b"hi").await.unwrap();
        let mut read = [0; 2];
        server.read_exact(&mut read).await.unwrap();
        assert_eq!(&read, b"hi");
    }

    #[test]
    fn the_saved_login_cant_be_read_from_its_file() {
        // COM never ends while the app runs, what windows-rs keeps between the calls needs it
        Com::run_with_context(|| -> Result<()> {
            let system = WindowsDiscord::create();
            let secret = b"a very secret token".to_vec();
            let protected = system.protect(secret.clone())?;
            assert!(!protected.windows(6).any(|part| part == b"secret"));
            assert_eq!(system.unprotect(protected)?, secret);
            assert!(system.unprotect(b"something else".to_vec()).is_err());
            Ok(())
        })
        .unwrap();
    }
}
