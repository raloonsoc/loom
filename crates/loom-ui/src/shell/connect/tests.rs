use std::sync::Arc;

use loom_domain::{CredentialKind, Server, ServerUrl, Settings};
use rune::{Env, Key, KeyEvent, KeyPlatform, Mods, Runtime};

use super::{
    API_KEY_INPUT_ID, API_KEY_METHOD_ID, CONNECT_TASK, ConnectFailure, ConnectForm, ConnectStatus,
    PASSWORD_INPUT_ID, PASSWORD_METHOD_ID, SUBMIT_BUTTON_ID, URL_INPUT_ID, USERNAME_INPUT_ID,
};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{
    API_KEY, FakeConnector, MemorySettings, PASSWORD, UNREACHABLE_URL, USERNAME, VALID_URL,
    WRONG_API_KEY, WRONG_PASSWORD, saved_server,
};
use crate::shell::test_support::manual_app;
use crate::shell::{INITIAL_SIZE, LibraryContent, LibraryView, Page, Screen, Shell, Startup};
use crate::{ConnectError, ServerConnector, SettingsStore};

mod secrets;

const MALFORMED_URL: &str = "music.example.com";
const SPINNER_ID: &str = "connect-spinner";

fn manual_runtime(
    connector: Arc<FakeConnector>,
    saved_server: Option<Server>,
) -> (Runtime<Shell>, Arc<ManualExecutor>) {
    let startup = Startup {
        saved_server,
        settings: Settings::default(),
        output_device: None,
        updater: None,
        media: None,
    };
    let conn: Arc<dyn ServerConnector> = connector;
    let store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
    let (app, executor) = manual_app(startup, conn, store);
    let mut runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    runtime.set_key_platform(KeyPlatform::Mac);
    runtime.frame(0.0);
    (runtime, executor)
}

fn open_form() -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    let connector = Arc::new(FakeConnector::default());
    let (runtime, executor) = manual_runtime(Arc::clone(&connector), None);
    (runtime, executor, connector)
}

fn click(runtime: &mut Runtime<Shell>, key: &str) {
    assert!(runtime.try_click(key).is_ok(), "{key} is clickable");
    runtime.frame(0.0);
}

fn type_into(runtime: &mut Runtime<Shell>, key: &str, value: &str) {
    click(runtime, key);
    runtime.key(KeyEvent {
        key: Key::Text(value.to_owned()),
        mods: Mods::default(),
    });
    runtime.frame(0.0);
}

fn press_enter(runtime: &mut Runtime<Shell>) {
    runtime.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
}

fn submit(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    click(runtime, SUBMIT_BUTTON_ID);
    executor.run_pending();
    runtime.frame(0.0);
}

fn fill_password_form(runtime: &mut Runtime<Shell>, url: &str, password: &str) {
    type_into(runtime, URL_INPUT_ID, url);
    type_into(runtime, USERNAME_INPUT_ID, USERNAME);
    type_into(runtime, PASSWORD_INPUT_ID, password);
}

fn fill_api_key_form(runtime: &mut Runtime<Shell>, api_key: &str) {
    type_into(runtime, URL_INPUT_ID, VALID_URL);
    click(runtime, API_KEY_METHOD_ID);
    type_into(runtime, API_KEY_INPUT_ID, api_key);
}

fn status(runtime: &Runtime<Shell>) -> Option<ConnectStatus> {
    match &runtime.state.screen {
        Screen::Connect(form) => Some(form.status),
        Screen::Library { .. } => None,
    }
}

fn connect_form(runtime: &Runtime<Shell>) -> Option<&ConnectForm> {
    match &runtime.state.screen {
        Screen::Connect(form) => Some(form),
        Screen::Library { .. } => None,
    }
}

fn library_server(runtime: &Runtime<Shell>) -> Option<Server> {
    match &runtime.state.screen {
        Screen::Library { server, .. } => Some(server.clone()),
        Screen::Connect(_) => None,
    }
}

#[test]
fn shows_a_credentials_error_for_a_wrong_password() {
    let (mut runtime, executor, _) = open_form();
    fill_password_form(&mut runtime, VALID_URL, WRONG_PASSWORD);
    submit(&mut runtime, &executor);
    assert_eq!(
        status(&runtime),
        Some(ConnectStatus::Failed(ConnectFailure::Connection(
            ConnectError::WrongCredentials
        )))
    );
    assert!(matches!(&runtime.state.screen, Screen::Connect(_)));
    let Some(form) = connect_form(&runtime) else {
        unreachable!("the test setup is available");
    };
    assert_eq!(form.url.text, VALID_URL);
    assert_eq!(form.username.text, USERNAME);
    assert_eq!(form.password.expose_secret(str::to_owned), WRONG_PASSWORD);
}

#[test]
fn opens_the_library_with_an_api_key() {
    let (mut runtime, executor, _) = open_form();
    fill_api_key_form(&mut runtime, API_KEY);
    submit(&mut runtime, &executor);
    let server = library_server(&runtime);
    assert_eq!(
        server.as_ref().map(|server| server.credential_kind),
        Some(CredentialKind::ApiKey)
    );
    assert_eq!(
        server.map(|server| server.username),
        Some(USERNAME.to_owned())
    );
}

#[test]
fn shows_an_api_key_error_for_a_rejected_key() {
    let (mut runtime, executor, _) = open_form();
    fill_api_key_form(&mut runtime, WRONG_API_KEY);
    submit(&mut runtime, &executor);
    assert_eq!(
        status(&runtime),
        Some(ConnectStatus::Failed(ConnectFailure::Connection(
            ConnectError::InvalidApiKey
        )))
    );
    assert!(matches!(&runtime.state.screen, Screen::Connect(_)));
    let Some(form) = connect_form(&runtime) else {
        unreachable!("the test setup is available");
    };
    assert_eq!(form.credential_kind, CredentialKind::ApiKey);
    assert_eq!(form.api_key.expose_secret(str::to_owned), WRONG_API_KEY);
}

#[test]
fn shows_a_connection_error_for_an_unreachable_host() {
    let (mut runtime, executor, _) = open_form();
    fill_password_form(&mut runtime, UNREACHABLE_URL, PASSWORD);
    submit(&mut runtime, &executor);
    assert_eq!(
        status(&runtime),
        Some(ConnectStatus::Failed(ConnectFailure::Connection(
            ConnectError::Unreachable
        )))
    );
}

#[test]
fn opens_the_library_for_a_valid_server() {
    let (mut runtime, executor, _) = open_form();
    fill_password_form(&mut runtime, VALID_URL, PASSWORD);
    submit(&mut runtime, &executor);
    let server = library_server(&runtime);
    assert_eq!(
        server.as_ref().map(|server| server.url.as_str()),
        Some(VALID_URL)
    );
    assert_eq!(
        server.map(|server| server.username),
        Some(USERNAME.to_owned())
    );
    assert!(matches!(
        runtime.state.screen,
        Screen::Library {
            content: LibraryContent::Ready(_),
            ..
        }
    ));
}

#[test]
fn rejects_a_malformed_url_without_contacting_the_server() {
    let (mut runtime, executor, connector) = open_form();
    fill_password_form(&mut runtime, MALFORMED_URL, PASSWORD);
    submit(&mut runtime, &executor);
    assert_eq!(
        status(&runtime),
        Some(ConnectStatus::Failed(ConnectFailure::InvalidUrl))
    );
    assert_eq!(connector.attempts(), Vec::new());
    assert_eq!(executor.pending(), 0);
}

#[test]
fn opens_the_library_directly_when_a_server_is_saved() -> Result<(), Box<dyn std::error::Error>> {
    let server = saved_server()?;
    let connector = Arc::new(FakeConnector::default());
    let (mut runtime, executor) = manual_runtime(Arc::clone(&connector), Some(server.clone()));
    assert_eq!(library_server(&runtime), Some(server.clone()));
    assert!(matches!(
        runtime.state.screen,
        Screen::Library {
            content: LibraryContent::Connecting,
            ..
        }
    ));
    executor.run_pending();
    runtime.frame(0.0);
    assert!(matches!(&runtime.state.screen, Screen::Library { .. }));
    let Screen::Library {
        server: shown,
        content,
        ..
    } = &runtime.state.screen
    else {
        return Err("the screen changed".into());
    };
    assert_eq!(shown, &server);
    assert!(matches!(content, LibraryContent::Ready(_)));
    assert_eq!(connector.attempts(), Vec::new());
    Ok(())
}

#[test]
fn shows_the_resume_failure_for_a_saved_server_that_is_unreachable()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = saved_server()?;
    let url = ServerUrl::try_from(UNREACHABLE_URL)?;
    server.url = url;
    let connector = Arc::new(FakeConnector::default());
    let (mut runtime, executor) = manual_runtime(Arc::clone(&connector), Some(server));
    executor.run_pending();
    runtime.frame(0.0);
    assert!(matches!(
        runtime.state.screen,
        Screen::Library {
            content: LibraryContent::Failed(ConnectError::Unreachable),
            ..
        }
    ));
    assert_eq!(connector.attempts(), Vec::new());
    Ok(())
}

#[test]
fn enter_in_any_field_submits() {
    for field in [URL_INPUT_ID, USERNAME_INPUT_ID, PASSWORD_INPUT_ID] {
        let (mut runtime, executor, connector) = open_form();
        fill_password_form(&mut runtime, VALID_URL, PASSWORD);
        click(&mut runtime, field);
        press_enter(&mut runtime);
        executor.run_pending();
        runtime.frame(0.0);
        assert!(
            matches!(runtime.state.screen, Screen::Library { .. }),
            "Enter in {field} submits the form"
        );
        assert_eq!(
            connector.attempts().len(),
            1,
            "Enter in {field} connects once"
        );
    }

    let (mut runtime, executor, connector) = open_form();
    fill_api_key_form(&mut runtime, API_KEY);
    click(&mut runtime, API_KEY_INPUT_ID);
    press_enter(&mut runtime);
    executor.run_pending();
    runtime.frame(0.0);
    assert!(matches!(runtime.state.screen, Screen::Library { .. }));
    assert_eq!(connector.attempts().len(), 1);
}

#[test]
fn double_submit_connects_once() {
    let (mut runtime, executor, connector) = open_form();
    fill_password_form(&mut runtime, VALID_URL, PASSWORD);
    click(&mut runtime, SUBMIT_BUTTON_ID);
    assert_eq!(status(&runtime), Some(ConnectStatus::Connecting));
    click(&mut runtime, SUBMIT_BUTTON_ID);
    assert_eq!(connector.attempts(), Vec::new());
    executor.run_pending();
    runtime.frame(0.0);
    assert_eq!(connector.attempts().len(), 1);
    assert!(matches!(runtime.state.screen, Screen::Library { .. }));
}

#[test]
fn connecting_disables_the_form_and_ignores_method_changes() {
    let (mut runtime, executor, _) = open_form();
    fill_password_form(&mut runtime, VALID_URL, PASSWORD);
    click(&mut runtime, SUBMIT_BUTTON_ID);
    assert_eq!(status(&runtime), Some(ConnectStatus::Connecting));
    assert!(runtime.presented(SPINNER_ID).is_some());

    click(&mut runtime, API_KEY_METHOD_ID);
    assert!(matches!(&runtime.state.screen, Screen::Connect(_)));
    let Some(form) = connect_form(&runtime) else {
        unreachable!("the test setup is available");
    };
    assert_eq!(form.credential_kind, CredentialKind::Password);

    click(&mut runtime, PASSWORD_METHOD_ID);
    click(&mut runtime, USERNAME_INPUT_ID);
    runtime.key(KeyEvent {
        key: Key::Text("x".to_owned()),
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert!(matches!(&runtime.state.screen, Screen::Connect(_)));
    let Some(form) = connect_form(&runtime) else {
        unreachable!("the test setup is available");
    };
    assert_eq!(form.username.text, USERNAME);
    assert_eq!(form.password.expose_secret(str::to_owned), PASSWORD);
    executor.run_pending();
    runtime.frame(0.0);
}

#[test]
fn a_result_after_the_form_is_gone_is_ignored() -> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, executor, connector) = open_form();
    fill_password_form(&mut runtime, VALID_URL, PASSWORD);
    click(&mut runtime, SUBMIT_BUTTON_ID);
    assert_eq!(status(&runtime), Some(ConnectStatus::Connecting));
    let server = saved_server()?;
    runtime.update(|shell, _| {
        shell.screen = Screen::Library {
            server: server.clone(),
            page: Page::Library(LibraryView::Home),
            content: LibraryContent::Connecting,
        };
    });
    executor.run_pending();
    runtime.frame(0.0);
    assert_eq!(connector.attempts().len(), 1);
    assert!(matches!(
        runtime.state.screen,
        Screen::Library {
            content: LibraryContent::Connecting,
            ..
        }
    ));
    Ok(())
}

fn press_tab(runtime: &mut Runtime<Shell>) {
    runtime.key(KeyEvent {
        key: Key::Tab,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
}

#[test]
fn the_connect_button_is_a_tab_stop_that_answers_to_enter() {
    let (mut runtime, executor, connector) = open_form();
    fill_password_form(&mut runtime, VALID_URL, PASSWORD);
    press_tab(&mut runtime);
    assert_eq!(runtime.presented_focus_key(), Some(SUBMIT_BUTTON_ID));
    press_enter(&mut runtime);
    assert_eq!(status(&runtime), Some(ConnectStatus::Connecting));
    executor.run_pending();
    runtime.frame(0.0);
    assert_eq!(connector.attempts().len(), 1);
}

#[test]
fn a_rejected_password_keeps_the_focus_for_the_correction() {
    let (mut runtime, executor, _) = open_form();
    fill_password_form(&mut runtime, VALID_URL, WRONG_PASSWORD);
    press_enter(&mut runtime);
    assert_eq!(status(&runtime), Some(ConnectStatus::Connecting));
    executor.run_pending();
    runtime.frame(0.0);
    assert!(matches!(status(&runtime), Some(ConnectStatus::Failed(_))));
    assert_eq!(runtime.presented_focus_key(), Some(PASSWORD_INPUT_ID));
    runtime.key(KeyEvent {
        key: Key::Text("x".to_owned()),
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert_eq!(
        connect_form(&runtime).map(|form| form.password.expose_secret(str::to_owned)),
        Some(format!("{WRONG_PASSWORD}x"))
    );
}

#[test]
fn escape_and_a_click_on_the_button_keep_the_focus_in_the_field() {
    let (mut runtime, _, _) = open_form();
    click(&mut runtime, URL_INPUT_ID);
    runtime.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert_eq!(runtime.presented_focus_key(), Some(URL_INPUT_ID));
    click(&mut runtime, SUBMIT_BUTTON_ID);
    assert_eq!(runtime.presented_focus_key(), Some(URL_INPUT_ID));
}

#[test]
fn a_connection_that_cannot_start_shows_an_error() {
    let (mut runtime, executor, _) = open_form();
    executor.refuse(CONNECT_TASK);
    fill_password_form(&mut runtime, VALID_URL, PASSWORD);
    click(&mut runtime, SUBMIT_BUTTON_ID);
    assert_eq!(
        status(&runtime),
        Some(ConnectStatus::Failed(ConnectFailure::Connection(
            ConnectError::Unreachable
        )))
    );
}
