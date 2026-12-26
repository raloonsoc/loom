mod failure;
#[cfg(test)]
mod tests;
mod view;

use std::sync::Arc;

use loom_domain::{CredentialKind, Credentials, ServerUrl};
use rune::{SecretInput, TextEdit, Tx};

pub use failure::ConnectFailure;
pub(super) use view::render;

use super::Shell;
use super::screen::Screen;
use crate::background::Change;
use crate::{ConnectError, Session};

const CONNECT_TASK: &str = "loom-connect";

pub(crate) const URL_INPUT_ID: &str = "connect-url";
pub(crate) const USERNAME_INPUT_ID: &str = "connect-username";
pub(crate) const PASSWORD_INPUT_ID: &str = "connect-password";
pub(crate) const API_KEY_INPUT_ID: &str = "connect-api-key";
pub(crate) const PASSWORD_METHOD_ID: &str = "connect-method-password";
pub(crate) const API_KEY_METHOD_ID: &str = "connect-method-api-key";
pub(crate) const SUBMIT_BUTTON_ID: &str = "connect-submit";
pub(crate) const ERROR_ID: &str = "connect-error";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectStatus {
    Idle,
    Connecting,
    Failed(ConnectFailure),
}

pub struct ConnectForm {
    pub url: TextEdit,
    pub username: TextEdit,
    pub password: SecretInput,
    pub api_key: SecretInput,
    pub credential_kind: CredentialKind,
    pub status: ConnectStatus,
}

impl Default for ConnectForm {
    fn default() -> Self {
        Self {
            url: TextEdit::new(String::new()),
            username: TextEdit::new(String::new()),
            password: SecretInput::empty().single_line(),
            api_key: SecretInput::empty().single_line(),
            credential_kind: CredentialKind::Password,
            status: ConnectStatus::Idle,
        }
    }
}

impl ConnectForm {
    fn request(&self) -> Result<(ServerUrl, Credentials), ConnectFailure> {
        let url =
            ServerUrl::try_from(self.url.text.as_str()).map_err(|_| ConnectFailure::InvalidUrl)?;
        let credentials = match self.credential_kind {
            CredentialKind::Password => Credentials::new(
                self.username.text.clone(),
                self.password.expose_secret(str::to_owned),
            ),
            CredentialKind::ApiKey => {
                Credentials::api_key(self.api_key.expose_secret(str::to_owned))
            }
        };
        Ok((url, credentials))
    }
}

pub(super) fn select_credential_kind(shell: &mut Shell, kind: CredentialKind, _: &mut Tx) {
    let Screen::Connect(form) = &mut shell.screen else {
        return;
    };
    if form.status == ConnectStatus::Connecting || form.credential_kind == kind {
        return;
    }
    form.credential_kind = kind;
}

impl Shell {
    pub(super) fn submit_connect(&mut self) {
        let Screen::Connect(form) = &mut self.screen else {
            return;
        };
        if form.status == ConnectStatus::Connecting {
            return;
        }
        let (url, credentials) = match form.request() {
            Ok(request) => request,
            Err(failure) => {
                form.status = ConnectStatus::Failed(failure);
                return;
            }
        };
        form.status = ConnectStatus::Connecting;

        let connector = Arc::clone(&self.connector);
        match self.background.run(
            CONNECT_TASK,
            move || connector.connect(url, credentials),
            Shell::finish_connect,
        ) {
            Ok(task) => task.detach(),
            Err(error) => {
                tracing::warn!(%error, "could not start connecting to the server");
                if let Screen::Connect(form) = &mut self.screen {
                    form.status = ConnectStatus::Failed(ConnectError::Unreachable.into());
                }
            }
        }
    }

    fn finish_connect(&mut self, result: Result<Session, ConnectError>, tx: &mut Tx) -> Change {
        let connecting = match &self.screen {
            Screen::Connect(form) => form.status == ConnectStatus::Connecting,
            Screen::Library { .. } => false,
        };
        if !connecting {
            return Change::Silent;
        }
        match result {
            Ok(session) => {
                let page = super::screen::Page::from(self.settings.start_view);
                let now = tx.wall_time();
                super::library::open_session(self, session, page, now);
                Change::Visible
            }
            Err(error) => {
                if let Screen::Connect(form) = &mut self.screen {
                    form.status = ConnectStatus::Failed(error.into());
                }
                Change::Visible
            }
        }
    }
}
