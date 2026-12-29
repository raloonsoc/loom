use std::collections::VecDeque;
use std::error::Error;
use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use super::security_tool::{CommandOutput, CommandRunner, SecurityTool};
use super::{CredentialStoreError, KeyringBackend, SecretBackend, SecurityToolBackend};
use crate::data_scope::DataScope;
use crate::test_support::UnavailableBackend;

const NEW: &str = "test.new";
const OLD: &str = "test.old";
const ACCOUNT: &str = "0a1b2c";
const SECRET: &str = "s3cr3t";
const STORED: &str = "loom-hex:733363723374\n";
const OK: i32 = 0;
const NOT_FOUND: i32 = 44;
const DENIED: i32 = 128;
const LEGACY_READ: &str = "legacy read";
const AWKWARD_SECRETS: [&str; 7] = [
    "\"quoted\" 'single'",
    "back\\slash\\",
    "with spaces ",
    "line\nbreak\n",
    "emoji 🎧 ñ",
    "",
    "loom-hex:41",
];
const INSTALLED: &str = "io.github.raloonsoc.loom";
const INSTALLED_OLD: &str = "loom";
const DEVELOPMENT: &str = "io.github.raloonsoc.loom.dev";
const DEVELOPMENT_OLD: &str = "loom-dev";
const LONG_SECRET_BYTES: usize = 1_500;
const OVERSIZED_SECRET_BYTES: usize = 8_192;

type Call = (String, Option<String>);

#[derive(Clone, Default)]
struct Script {
    calls: Arc<Mutex<Vec<Call>>>,
    replies: Arc<Mutex<VecDeque<(i32, String)>>>,
}

impl Script {
    fn replying(replies: &[(i32, &str)]) -> Self {
        let script = Self::default();
        script
            .replies
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(replies.iter().map(|(code, out)| (*code, (*out).to_owned())));
        script
    }

    fn record(&self, call: String, input: Option<&str>) {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((call, input.map(str::to_owned)));
    }

    fn calls(&self) -> Vec<Call> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn commands(&self) -> Vec<String> {
        self.calls().into_iter().map(|(call, _)| call).collect()
    }
}

impl CommandRunner for Script {
    fn run(&self, arguments: &[&str], input: Option<&str>) -> io::Result<CommandOutput> {
        self.record(arguments.join(" "), input);
        let (code, stdout) = self
            .replies
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
            .ok_or_else(|| io::Error::other("unexpected command"))?;

        Ok(CommandOutput {
            code: Some(code),
            stdout: stdout.into_bytes(),
        })
    }
}

struct Legacy {
    script: Script,
    secret: Option<&'static str>,
}

impl SecretBackend for Legacy {
    fn set(&self, _account: &str, _secret: &str) -> Result<(), CredentialStoreError> {
        Err(CredentialStoreError::Keyring)
    }

    fn get(&self, _account: &str) -> Result<Option<String>, CredentialStoreError> {
        self.script.record(LEGACY_READ.to_owned(), None);
        Ok(self.secret.map(str::to_owned))
    }

    fn delete(&self, _account: &str) -> Result<(), CredentialStoreError> {
        Err(CredentialStoreError::Keyring)
    }
}

fn backend(script: &Script, legacy: Option<&'static str>) -> SecurityToolBackend {
    let legacy = Legacy {
        script: script.clone(),
        secret: legacy,
    };
    SecurityToolBackend::new(script.clone(), NEW, OLD, legacy)
}

fn commands_of_a_session(scope: DataScope) -> Result<Vec<String>, Box<dyn Error>> {
    let script = Script::replying(&[
        (NOT_FOUND, ""),
        (OK, ""),
        (OK, STORED),
        (OK, ""),
        (NOT_FOUND, ""),
    ]);
    let legacy = Legacy {
        script: script.clone(),
        secret: None,
    };
    let backend = SecurityToolBackend::scoped(scope, script.clone(), legacy);

    backend.get(ACCOUNT)?;
    backend.set(ACCOUNT, SECRET)?;
    backend.delete(ACCOUNT)?;

    Ok(script
        .calls()
        .into_iter()
        .map(|(call, input)| input.unwrap_or(call))
        .collect())
}

fn session_on(service: &str, legacy_service: &str) -> Vec<String> {
    vec![
        find(service),
        LEGACY_READ.to_owned(),
        format!("add-generic-password -U -s {service} -a {ACCOUNT} -w {STORED}"),
        find(service),
        remove(service),
        remove(legacy_service),
    ]
}

fn find(service: &str) -> String {
    format!("find-generic-password -s {service} -a {ACCOUNT} -w")
}

fn remove(service: &str) -> String {
    format!("delete-generic-password -s {service} -a {ACCOUNT}")
}

#[test]
fn writes_the_encoded_secret_through_standard_input_and_reads_it_back() -> Result<(), Box<dyn Error>>
{
    let script = Script::replying(&[(OK, ""), (OK, STORED)]);

    backend(&script, None).set(ACCOUNT, SECRET)?;

    let add = format!("add-generic-password -U -s {NEW} -a {ACCOUNT} -w loom-hex:733363723374\n");
    assert_eq!(
        script.calls(),
        vec![("-i".to_owned(), Some(add)), (find(NEW), None)]
    );

    Ok(())
}

#[test]
fn rejects_an_account_that_could_inject_a_command() {
    for account in ["a b", "a\nb", "a\"b", "a\\b", "a'b", ""] {
        let script = Script::default();
        let backend = backend(&script, None);

        assert!(matches!(
            backend.set(account, SECRET),
            Err(CredentialStoreError::InvalidAccount)
        ));
        assert!(backend.get(account).is_err());
        assert!(backend.delete(account).is_err());
        assert_eq!(script.calls().len(), 0);
    }
}

#[test]
fn rejects_a_secret_that_would_be_truncated_without_running_anything() {
    let script = Script::default();

    let result = backend(&script, None).set(ACCOUNT, &"a".repeat(OVERSIZED_SECRET_BYTES));

    assert!(matches!(result, Err(CredentialStoreError::SecretTooLong)));
    assert_eq!(script.calls().len(), 0);
}

#[test]
fn a_write_that_reads_back_differently_fails_and_is_removed() {
    let script = Script::replying(&[(OK, ""), (OK, "loom-hex:7333\n"), (OK, "")]);

    let result = backend(&script, None).set(ACCOUNT, SECRET);

    assert!(matches!(result, Err(CredentialStoreError::Unverified)));
    assert_eq!(script.commands().last(), Some(&remove(NEW)));
}

#[test]
fn a_missing_item_after_a_successful_exit_is_a_failed_write() {
    let script = Script::replying(&[(OK, ""), (NOT_FOUND, ""), (NOT_FOUND, "")]);

    let result = backend(&script, None).set(ACCOUNT, SECRET);

    assert!(matches!(result, Err(CredentialStoreError::Unverified)));
}

#[test]
fn a_failed_write_command_reports_the_keychain_as_unavailable() {
    let script = Script::replying(&[(DENIED, "")]);

    let result = backend(&script, None).set(ACCOUNT, SECRET);

    assert!(matches!(result, Err(CredentialStoreError::Unavailable)));
}

#[test]
fn reads_the_new_item_without_touching_the_old_one() -> Result<(), Box<dyn Error>> {
    let script = Script::replying(&[(OK, STORED)]);

    let secret = backend(&script, Some("old")).get(ACCOUNT)?;

    assert_eq!(secret.as_deref(), Some(SECRET));
    assert_eq!(script.commands(), vec![find(NEW)]);

    Ok(())
}

#[test]
fn reports_nothing_when_neither_item_exists() -> Result<(), Box<dyn Error>> {
    let script = Script::replying(&[(NOT_FOUND, "")]);

    assert_eq!(backend(&script, None).get(ACCOUNT)?, None);
    assert_eq!(script.commands(), vec![find(NEW), LEGACY_READ.to_owned()]);

    Ok(())
}

#[test]
fn a_denied_read_is_unavailable_and_leaves_the_old_item_alone() {
    let script = Script::replying(&[(DENIED, "")]);

    let result = backend(&script, Some(SECRET)).get(ACCOUNT);

    assert!(matches!(result, Err(CredentialStoreError::Unavailable)));
    assert_eq!(script.commands(), vec![find(NEW)]);
}

#[test]
fn a_denied_old_item_keeps_it() {
    let script = Script::replying(&[(NOT_FOUND, "")]);
    let backend = SecurityToolBackend::new(script.clone(), NEW, OLD, UnavailableBackend);

    let result = backend.get(ACCOUNT);

    assert!(matches!(result, Err(CredentialStoreError::Unavailable)));
    assert_eq!(script.commands(), vec![find(NEW)]);
}

#[test]
fn migrates_the_old_item_and_deletes_it_only_after_reading_the_new_one_back()
-> Result<(), Box<dyn Error>> {
    let script = Script::replying(&[(NOT_FOUND, ""), (OK, ""), (OK, STORED), (OK, "")]);

    let secret = backend(&script, Some(SECRET)).get(ACCOUNT)?;

    assert_eq!(secret.as_deref(), Some(SECRET));
    assert_eq!(
        script.commands(),
        vec![
            find(NEW),
            LEGACY_READ.to_owned(),
            "-i".to_owned(),
            find(NEW),
            remove(OLD),
        ]
    );

    Ok(())
}

#[test]
fn a_failed_migration_returns_the_secret_and_keeps_the_old_item() -> Result<(), Box<dyn Error>> {
    let script = Script::replying(&[(NOT_FOUND, ""), (DENIED, "")]);

    let secret = backend(&script, Some(SECRET)).get(ACCOUNT)?;

    assert_eq!(secret.as_deref(), Some(SECRET));
    assert!(!script.commands().contains(&remove(OLD)));

    Ok(())
}

#[test]
fn a_failed_old_item_deletion_still_returns_the_secret() -> Result<(), Box<dyn Error>> {
    let script = Script::replying(&[(NOT_FOUND, ""), (OK, ""), (OK, STORED), (DENIED, "")]);

    let secret = backend(&script, Some(SECRET)).get(ACCOUNT)?;

    assert_eq!(secret.as_deref(), Some(SECRET));

    Ok(())
}

#[test]
fn sign_out_deletes_both_items() -> Result<(), Box<dyn Error>> {
    let script = Script::replying(&[(OK, ""), (NOT_FOUND, "")]);

    backend(&script, None).delete(ACCOUNT)?;

    assert_eq!(script.commands(), vec![remove(NEW), remove(OLD)]);

    Ok(())
}

#[test]
fn sign_out_deletes_the_old_item_even_when_the_new_one_cannot_be_deleted() {
    let script = Script::replying(&[(DENIED, ""), (OK, "")]);

    let result = backend(&script, None).delete(ACCOUNT);

    assert!(matches!(result, Err(CredentialStoreError::Unavailable)));
    assert_eq!(script.commands(), vec![remove(NEW), remove(OLD)]);
}

#[test]
fn the_installed_app_keeps_its_keychain_items() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        commands_of_a_session(DataScope::Installed)?,
        session_on(INSTALLED, INSTALLED_OLD)
    );

    Ok(())
}

#[test]
fn development_builds_never_touch_the_keychain_items_of_the_installed_app()
-> Result<(), Box<dyn Error>> {
    assert_eq!(
        commands_of_a_session(DataScope::Development)?,
        session_on(DEVELOPMENT, DEVELOPMENT_OLD)
    );

    Ok(())
}

#[test]
fn an_unrecognised_stored_value_is_an_error_that_does_not_show_it() {
    let script = Script::replying(&[(OK, "plain-value\n")]);

    let result = backend(&script, None).get(ACCOUNT);

    assert!(matches!(&result, Err(CredentialStoreError::Keyring)));
    assert!(!format!("{result:?}").contains("plain-value"));
}

struct RealItems {
    service: String,
    legacy_service: String,
}

impl RealItems {
    fn unique() -> Result<Self, Box<dyn Error>> {
        let unique = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let service = format!("loom-test-{}-{unique}", std::process::id());

        Ok(Self {
            legacy_service: format!("{service}-old"),
            service,
        })
    }

    fn backend(&self) -> SecurityToolBackend {
        SecurityToolBackend::new(
            SecurityTool,
            self.service.clone(),
            self.legacy_service.clone(),
            KeyringBackend::new(self.legacy_service.clone()),
        )
    }
}

impl Drop for RealItems {
    fn drop(&mut self) {
        let _ = self.backend().delete(ACCOUNT);
    }
}

#[test]
#[ignore = "requires access to the real macOS keychain"]
fn round_trips_and_migrates_through_the_real_keychain() -> Result<(), Box<dyn Error>> {
    let items = RealItems::unique()?;
    let backend = items.backend();
    let long = "x".repeat(LONG_SECRET_BYTES);

    for secret in AWKWARD_SECRETS.into_iter().chain([long.as_str()]) {
        backend.set(ACCOUNT, secret)?;
        assert_eq!(backend.get(ACCOUNT)?.as_deref(), Some(secret));
    }

    assert!(
        backend
            .set(ACCOUNT, &"a".repeat(OVERSIZED_SECRET_BYTES))
            .is_err()
    );
    assert_eq!(backend.get(ACCOUNT)?.as_deref(), Some(long.as_str()));

    backend.delete(ACCOUNT)?;
    assert_eq!(backend.get(ACCOUNT)?, None);

    let old = KeyringBackend::new(items.legacy_service.clone());
    for secret in ["6162", "emoji 🎧"] {
        old.set(ACCOUNT, secret)?;
        assert_eq!(backend.get(ACCOUNT)?.as_deref(), Some(secret));
        assert_eq!(old.get(ACCOUNT)?, None);
        assert_eq!(backend.get(ACCOUNT)?.as_deref(), Some(secret));
        backend.delete(ACCOUNT)?;
    }

    Ok(())
}
