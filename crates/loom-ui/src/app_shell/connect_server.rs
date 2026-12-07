use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, SharedString, Styled, Subscription, Window, div, px, svg,
};
use loom_domain::{CredentialKind, Credentials, ServerUrl};
use thiserror::Error;

use super::settings::controls::{Choice, segmented};
use super::{AppShell, Screen};
use crate::assets::IconName;
use crate::server_connector::{ConnectError, Session};
use crate::theme::palette;

const TITLE: &str = "Connect to a server";
const SUBTITLE: &str =
    "Loom streams from Subsonic and OpenSubsonic servers like Navidrome, Gonic, and Airsonic.";
const URL_LABEL: &str = "Server URL";
const URL_PLACEHOLDER: &str = "https://music.example.com";
const USERNAME_LABEL: &str = "Username";
const PASSWORD_LABEL: &str = "Password";
const API_KEY_LABEL: &str = "API key";
const METHOD_LABEL: &str = "Sign in with";
const PASSWORD_METHOD_LABEL: &str = "Password";
const API_KEY_METHOD_LABEL: &str = "API key";
const SUBMIT_LABEL: &str = "Connect";
const CONNECTING_LABEL: &str = "Connecting…";

pub(super) const URL_INPUT_ID: &str = "connect-url";
pub(super) const USERNAME_INPUT_ID: &str = "connect-username";
pub(super) const PASSWORD_INPUT_ID: &str = "connect-password";
pub(super) const API_KEY_INPUT_ID: &str = "connect-api-key";
pub(super) const PASSWORD_METHOD_ID: &str = "connect-method-password";
pub(super) const API_KEY_METHOD_ID: &str = "connect-method-api-key";
pub(super) const SUBMIT_BUTTON_ID: &str = "connect-submit";
const ERROR_ID: &str = "connect-error";

const CARD_WIDTH: f32 = 420.0;
const CARD_PADDING: f32 = 32.0;
const CARD_RADIUS: f32 = 16.0;
const SECTION_GAP: f32 = 24.0;
const FIELD_GAP: f32 = 16.0;
const LABEL_GAP: f32 = 6.0;
const ICON_BOX_SIZE: f32 = 40.0;
const ICON_BOX_RADIUS: f32 = 10.0;
const ICON_SIZE: f32 = 20.0;
const TITLE_SIZE: f32 = 26.0;
const BODY_SIZE: f32 = 14.0;
const LABEL_SIZE: f32 = 13.0;
const ERROR_PADDING: f32 = 12.0;
const ERROR_RADIUS: f32 = 10.0;
const ERROR_DOT_SIZE: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub(super) enum ConnectFailure {
    #[error("Enter an address that starts with http:// or https://.")]
    InvalidUrl,
    #[error(transparent)]
    Connection(#[from] ConnectError),
}

impl ConnectFailure {
    const fn title(self) -> &'static str {
        match self {
            Self::InvalidUrl => "Check the server address",
            Self::Connection(ConnectError::WrongCredentials) => "Wrong username or password",
            Self::Connection(ConnectError::InvalidApiKey) => "Invalid API key",
            Self::Connection(ConnectError::UnsupportedSignIn) => "Sign-in method not supported",
            Self::Connection(ConnectError::Unreachable) => "Can't reach the server",
            Self::Connection(ConnectError::NotSubsonic) => "Not a Subsonic server",
            Self::Connection(ConnectError::Incompatible) => "Incompatible server",
            Self::Connection(ConnectError::Rejected) => "The server refused to connect",
            Self::Connection(ConnectError::NotSaved) => "Couldn't save the server",
            Self::Connection(ConnectError::PasswordMissing) => "Saved sign-in not found",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ConnectStatus {
    Idle,
    Connecting,
    Failed(ConnectFailure),
}

pub(super) struct ConnectForm {
    url: Entity<InputState>,
    username: Entity<InputState>,
    password: Entity<InputState>,
    api_key: Entity<InputState>,
    pub(super) credential_kind: CredentialKind,
    pub(super) status: ConnectStatus,
    _subscriptions: Vec<Subscription>,
}

impl ConnectForm {
    pub(super) fn new(window: &mut Window, cx: &mut Context<AppShell>) -> Self {
        let url = cx.new(|cx| InputState::new(window, cx).placeholder(URL_PLACEHOLDER));
        let username = cx.new(|cx| InputState::new(window, cx));
        let password = cx.new(|cx| InputState::new(window, cx).masked(true));
        let api_key = cx.new(|cx| InputState::new(window, cx).masked(true));
        let subscriptions = [&url, &username, &password, &api_key]
            .into_iter()
            .map(|input| cx.subscribe_in(input, window, AppShell::on_connect_input_event))
            .collect();

        Self {
            url,
            username,
            password,
            api_key,
            credential_kind: CredentialKind::Password,
            status: ConnectStatus::Idle,
            _subscriptions: subscriptions,
        }
    }

    fn request(&self, cx: &Context<AppShell>) -> Result<(ServerUrl, Credentials), ConnectFailure> {
        let url = ServerUrl::try_from(self.url.read(cx).value().as_ref())
            .map_err(|_| ConnectFailure::InvalidUrl)?;
        let credentials = match self.credential_kind {
            CredentialKind::Password => Credentials::new(
                self.username.read(cx).value().as_ref(),
                self.password.read(cx).value().as_ref(),
            ),
            CredentialKind::ApiKey => Credentials::api_key(self.api_key.read(cx).value().as_ref()),
        };

        Ok((url, credentials))
    }
}

impl AppShell {
    fn on_connect_input_event(
        &mut self,
        _input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, InputEvent::PressEnter { .. }) {
            self.submit_connect(window, cx);
        }
    }

    fn select_credential_kind(
        &mut self,
        kind: CredentialKind,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Screen::Connect(form) = &mut self.screen else {
            return;
        };
        if form.status == ConnectStatus::Connecting {
            return;
        }
        form.credential_kind = kind;
        cx.notify();
    }

    pub(super) fn submit_connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Screen::Connect(form) = &mut self.screen else {
            return;
        };
        if form.status == ConnectStatus::Connecting {
            return;
        }

        let (url, credentials) = match form.request(cx) {
            Ok(request) => request,
            Err(failure) => {
                form.status = ConnectStatus::Failed(failure);
                cx.notify();
                return;
            }
        };
        form.status = ConnectStatus::Connecting;
        cx.notify();

        let connector = Arc::clone(&self.connector);
        cx.spawn_in(window, async move |shell, cx| {
            let result = cx
                .background_spawn(async move { connector.connect(url, credentials) })
                .await;
            if shell
                .update_in(cx, |shell, window, cx| {
                    shell.finish_connect(result, window, cx);
                })
                .is_err()
            {
                tracing::debug!("the app shell closed before the connection finished");
            }
        })
        .detach();
    }

    fn finish_connect(
        &mut self,
        result: Result<Session, ConnectError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(session) => self.open_session(session, window, cx),
            Err(error) => {
                if let Screen::Connect(form) = &mut self.screen {
                    form.status = ConnectStatus::Failed(error.into());
                }
                cx.notify();
            }
        }
    }

    pub(super) fn render_connect(form: &ConnectForm, cx: &Context<Self>) -> impl IntoElement {
        let connecting = form.status == ConnectStatus::Connecting;

        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(CARD_WIDTH))
                    .p(px(CARD_PADDING))
                    .flex()
                    .flex_col()
                    .gap(px(SECTION_GAP))
                    .bg(palette(cx).surface)
                    .border_1()
                    .border_color(palette(cx).border)
                    .rounded(px(CARD_RADIUS))
                    .shadow_sm()
                    .child(Self::render_connect_header(cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(FIELD_GAP))
                            .child(Self::render_field(
                                URL_LABEL,
                                URL_INPUT_ID,
                                &form.url,
                                connecting,
                            ))
                            .child(Self::render_credential_kind(form, cx))
                            .children(Self::render_credential_fields(form, connecting)),
                    )
                    .children(match form.status {
                        ConnectStatus::Failed(failure) => Some(Self::render_failure(failure, cx)),
                        ConnectStatus::Idle | ConnectStatus::Connecting => None,
                    })
                    .child(
                        Button::new(SUBMIT_BUTTON_ID)
                            .primary()
                            .w_full()
                            .label(if connecting {
                                CONNECTING_LABEL
                            } else {
                                SUBMIT_LABEL
                            })
                            .loading(connecting)
                            .on_click(cx.listener(|shell, _, window, cx| {
                                shell.submit_connect(window, cx);
                            })),
                    ),
            )
    }

    fn render_credential_kind(form: &ConnectForm, cx: &Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(LABEL_SIZE))
                    .font_weight(FontWeight::MEDIUM)
                    .child(METHOD_LABEL),
            )
            .child(segmented(
                [
                    Choice {
                        value: CredentialKind::Password,
                        id: PASSWORD_METHOD_ID,
                        label: PASSWORD_METHOD_LABEL,
                    },
                    Choice {
                        value: CredentialKind::ApiKey,
                        id: API_KEY_METHOD_ID,
                        label: API_KEY_METHOD_LABEL,
                    },
                ],
                form.credential_kind,
                Self::select_credential_kind,
                cx,
            ))
    }

    fn render_credential_fields(form: &ConnectForm, connecting: bool) -> Vec<AnyElement> {
        match form.credential_kind {
            CredentialKind::Password => vec![
                Self::render_field(
                    USERNAME_LABEL,
                    USERNAME_INPUT_ID,
                    &form.username,
                    connecting,
                )
                .into_any_element(),
                Self::render_field(
                    PASSWORD_LABEL,
                    PASSWORD_INPUT_ID,
                    &form.password,
                    connecting,
                )
                .into_any_element(),
            ],
            CredentialKind::ApiKey => vec![
                Self::render_field(API_KEY_LABEL, API_KEY_INPUT_ID, &form.api_key, connecting)
                    .into_any_element(),
            ],
        }
    }

    fn render_connect_header(cx: &App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(LABEL_GAP))
            .child(
                div()
                    .size(px(ICON_BOX_SIZE))
                    .mb(px(FIELD_GAP))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(ICON_BOX_RADIUS))
                    .bg(palette(cx).icon_surface)
                    .child(
                        svg()
                            .path(IconName::Server.path())
                            .size(px(ICON_SIZE))
                            .text_color(palette(cx).text),
                    ),
            )
            .child(
                div()
                    .text_size(px(TITLE_SIZE))
                    .font_weight(FontWeight::BOLD)
                    .child(TITLE),
            )
            .child(
                div()
                    .text_size(px(BODY_SIZE))
                    .text_color(palette(cx).muted_text)
                    .child(SUBTITLE),
            )
    }

    fn render_field(
        label: &'static str,
        id: &'static str,
        input: &Entity<InputState>,
        disabled: bool,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(LABEL_GAP))
            .child(
                div()
                    .text_size(px(LABEL_SIZE))
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            )
            .child(
                Input::new(input)
                    .id(id)
                    .aria_label(label)
                    .disabled(disabled),
            )
    }

    fn render_failure(failure: ConnectFailure, cx: &App) -> impl IntoElement {
        div()
            .id(ERROR_ID)
            .p(px(ERROR_PADDING))
            .flex()
            .flex_col()
            .gap(px(LABEL_GAP))
            .rounded(px(ERROR_RADIUS))
            .border_1()
            .border_color(palette(cx).danger_border)
            .bg(palette(cx).danger_surface)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(LABEL_GAP))
                    .text_size(px(BODY_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette(cx).danger_text)
                    .child(
                        div()
                            .size(px(ERROR_DOT_SIZE))
                            .rounded_full()
                            .bg(palette(cx).danger),
                    )
                    .child(failure.title()),
            )
            .child(
                div()
                    .text_size(px(LABEL_SIZE))
                    .text_color(palette(cx).danger_text)
                    .child(SharedString::from(failure.to_string())),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
    use loom_domain::Server;

    use super::*;
    use loom_domain::CredentialKind;

    use crate::app_shell::test_support::{
        API_KEY, FakeConnector, PASSWORD, UNREACHABLE_URL, USERNAME, VALID_URL, WRONG_API_KEY,
        WRONG_PASSWORD, open_shell, saved_server,
    };

    const MALFORMED_URL: &str = "music.example.com";

    fn submit_form(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        url: &str,
        password: &str,
    ) -> gpui_kit::Result<()> {
        cx.update_window(window, |_, window, cx| {
            for (id, value) in [
                (URL_INPUT_ID, url),
                (USERNAME_INPUT_ID, USERNAME),
                (PASSWORD_INPUT_ID, password),
            ] {
                window.click(id, cx);
                window.input(value, cx);
            }
            window.click(SUBMIT_BUTTON_ID, cx);
        })?;
        cx.run_until_parked();
        Ok(())
    }

    fn submit_api_key_form(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        api_key: &str,
    ) -> gpui_kit::Result<()> {
        cx.update_window(window, |_, window, cx| {
            window.click(URL_INPUT_ID, cx);
            window.input(VALID_URL, cx);
            window.click(API_KEY_METHOD_ID, cx);
        })?;
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.click(API_KEY_INPUT_ID, cx);
            window.input(api_key, cx);
            window.click(SUBMIT_BUTTON_ID, cx);
        })?;
        cx.run_until_parked();
        Ok(())
    }

    fn status(shell: &Entity<AppShell>, cx: &TestAppContext) -> Option<ConnectStatus> {
        cx.read(|cx| match &shell.read(cx).screen {
            Screen::Connect(form) => Some(form.status),
            Screen::Library { .. } => None,
        })
    }

    fn library_server(shell: &Entity<AppShell>, cx: &TestAppContext) -> Option<Server> {
        cx.read(|cx| match &shell.read(cx).screen {
            Screen::Library { server, .. } => Some(server.clone()),
            Screen::Connect(_) => None,
        })
    }

    #[gpui::test]
    fn shows_a_credentials_error_for_a_wrong_password(cx: &mut TestAppContext) {
        let opened = open_shell(cx, Arc::default(), None);
        assert!(opened.is_ok(), "the app shell opens");
        let Ok((window, shell)) = opened else { return };

        assert!(submit_form(cx, window, VALID_URL, WRONG_PASSWORD).is_ok());

        assert_eq!(
            status(&shell, cx),
            Some(ConnectStatus::Failed(ConnectFailure::Connection(
                ConnectError::WrongCredentials
            )))
        );
    }

    #[gpui::test]
    fn opens_the_library_with_an_api_key(cx: &mut TestAppContext) {
        let opened = open_shell(cx, Arc::default(), None);
        assert!(opened.is_ok(), "the app shell opens");
        let Ok((window, shell)) = opened else { return };

        assert!(submit_api_key_form(cx, window, API_KEY).is_ok());

        let server = library_server(&shell, cx);
        assert_eq!(
            server.as_ref().map(|server| server.credential_kind),
            Some(CredentialKind::ApiKey)
        );
        assert_eq!(
            server.map(|server| server.username),
            Some(USERNAME.to_owned())
        );
    }

    #[gpui::test]
    fn shows_an_api_key_error_for_a_rejected_key(cx: &mut TestAppContext) {
        let opened = open_shell(cx, Arc::default(), None);
        assert!(opened.is_ok(), "the app shell opens");
        let Ok((window, shell)) = opened else { return };

        assert!(submit_api_key_form(cx, window, WRONG_API_KEY).is_ok());

        assert_eq!(
            status(&shell, cx),
            Some(ConnectStatus::Failed(ConnectFailure::Connection(
                ConnectError::InvalidApiKey
            )))
        );
    }

    #[gpui::test]
    fn shows_a_connection_error_for_an_unreachable_host(cx: &mut TestAppContext) {
        let opened = open_shell(cx, Arc::default(), None);
        assert!(opened.is_ok(), "the app shell opens");
        let Ok((window, shell)) = opened else { return };

        assert!(submit_form(cx, window, UNREACHABLE_URL, PASSWORD).is_ok());

        assert_eq!(
            status(&shell, cx),
            Some(ConnectStatus::Failed(ConnectFailure::Connection(
                ConnectError::Unreachable
            )))
        );
    }

    #[gpui::test]
    fn opens_the_library_for_a_valid_server(cx: &mut TestAppContext) {
        let opened = open_shell(cx, Arc::default(), None);
        assert!(opened.is_ok(), "the app shell opens");
        let Ok((window, shell)) = opened else { return };

        assert!(submit_form(cx, window, VALID_URL, PASSWORD).is_ok());

        let server = library_server(&shell, cx);
        assert_eq!(
            server.as_ref().map(|server| server.url.as_str()),
            Some(VALID_URL)
        );
        assert_eq!(
            server.map(|server| server.username),
            Some(USERNAME.to_owned())
        );
    }

    #[gpui::test]
    fn rejects_a_malformed_url_without_contacting_the_server(cx: &mut TestAppContext) {
        let connector = Arc::new(FakeConnector::default());
        let opened = open_shell(cx, Arc::clone(&connector), None);
        assert!(opened.is_ok(), "the app shell opens");
        let Ok((window, shell)) = opened else { return };

        assert!(submit_form(cx, window, MALFORMED_URL, PASSWORD).is_ok());

        assert_eq!(
            status(&shell, cx),
            Some(ConnectStatus::Failed(ConnectFailure::InvalidUrl))
        );
        assert_eq!(connector.attempts(), Vec::new());
    }

    #[gpui::test]
    fn opens_the_library_directly_when_a_server_is_saved(cx: &mut TestAppContext) {
        let server = saved_server().map_err(|error: Box<dyn Error>| error.to_string());
        assert!(server.is_ok(), "the saved server fixture is valid");
        let Ok(server) = server else { return };
        let connector = Arc::new(FakeConnector::default());

        let opened = open_shell(cx, Arc::clone(&connector), Some(server.clone()));
        assert!(opened.is_ok(), "the app shell opens");
        let Ok((_window, shell)) = opened else { return };

        assert_eq!(library_server(&shell, cx), Some(server));
        assert_eq!(connector.attempts(), Vec::new());
    }
}
