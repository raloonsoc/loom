use std::error::Error;
use std::sync::{Arc, Mutex, PoisonError};

use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext, WindowOptions};
use loom_domain::{Credentials, Server, ServerId, ServerUrl};

use super::AppShell;
use crate::keymap::bind_keys;
use crate::server_connector::{ConnectError, ServerConnector};

pub(super) const VALID_URL: &str = "https://music.example.com";
pub(super) const UNREACHABLE_URL: &str = "https://offline.example.com";
pub(super) const USERNAME: &str = "alice";
pub(super) const PASSWORD: &str = "correct horse";
pub(super) const WRONG_PASSWORD: &str = "wrong horse";
const SERVER_ID: &str = "server-1";

#[derive(Default)]
pub(super) struct FakeConnector {
    attempts: Mutex<Vec<ServerUrl>>,
}

impl FakeConnector {
    pub(super) fn attempts(&self) -> Vec<ServerUrl> {
        self.attempts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl ServerConnector for FakeConnector {
    fn connect(&self, url: ServerUrl, credentials: Credentials) -> Result<Server, ConnectError> {
        self.attempts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(url.clone());

        if url.as_str() != VALID_URL {
            return Err(ConnectError::Unreachable);
        }
        if credentials.expose_password() != PASSWORD {
            return Err(ConnectError::WrongCredentials);
        }

        Ok(Server {
            id: ServerId::try_from(SERVER_ID).map_err(|_| ConnectError::NotSaved)?,
            url,
            username: credentials.username,
        })
    }
}

pub(super) fn saved_server() -> Result<Server, Box<dyn Error>> {
    Ok(Server {
        id: ServerId::try_from(SERVER_ID)?,
        url: ServerUrl::try_from(VALID_URL)?,
        username: USERNAME.to_owned(),
    })
}

pub(super) fn open_shell(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
    saved_server: Option<Server>,
) -> gpui_kit::Result<(AnyWindowHandle, Entity<AppShell>)> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys(cx)
    })?;
    cx.update(|cx| {
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| AppShell::new(connector, saved_server, window, cx))
        })
    })
}
