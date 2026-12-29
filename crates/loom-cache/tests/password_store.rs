use std::error::Error;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use loom_cache::{DataScope, PasswordStore};
use loom_domain::{CredentialKind, Credentials, Server, ServerId, ServerUrl};

const URL: &str = "https://music.example.com";
const USERNAME: &str = "loom-keyring-test";
const PASSWORD: &str = "loom-keyring-test-password";

struct TemporaryDirectory {
    path: PathBuf,
}

impl TemporaryDirectory {
    fn new(name: &str) -> Self {
        Self {
            path: std::env::temp_dir().join(name),
        }
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
#[ignore = "requires access to the real operating system keyring"]
fn round_trips_through_the_real_os_keyring() -> Result<(), Box<dyn Error>> {
    let unique = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let name = format!("loom-keyring-test-{}-{unique}", std::process::id());
    let id = ServerId::try_from(name.clone())?;
    let server = Server {
        id,
        url: ServerUrl::try_from(URL)?,
        username: USERNAME.to_owned(),
        credential_kind: CredentialKind::Password,
        music_folder: None,
    };
    let directory = TemporaryDirectory::new(&name);
    let store = PasswordStore::new(DataScope::Development, directory.path.clone());
    let credentials = Credentials::new(USERNAME, PASSWORD);

    store.save(&server.id, &credentials)?;

    assert!(!directory.path.join(server.id.as_ref()).exists());
    assert_eq!(store.load(&server)?, Some(credentials));

    store.delete(&server.id)?;

    assert_eq!(store.load(&server)?, None);

    Ok(())
}
