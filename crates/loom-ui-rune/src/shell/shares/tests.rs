use crate::MusicLibrary;
use loom_domain::{AlbumId, Settings, ShareTarget};
use rune::Key;
use rune::KeyEvent;
use rune::Mods;

use super::LINK_COPIED;
use crate::fixtures::{FakeLibrary, share_url};
use crate::shell::action_menu::MenuTarget;
use crate::shell::test_support::{open_library, pump, require_fixture, settle};

const SHARE_KEY: &str = "s";
const FIRST_ALBUM: &str = "album-0";

fn open(
    library: FakeLibrary,
) -> (
    rune::Runtime<crate::Shell>,
    std::sync::Arc<crate::background::manual::ManualExecutor>,
    std::sync::Arc<crate::fixtures::FakeConnector>,
) {
    require_fixture(open_library(library, Settings::default()))
}

fn album_target(connector: &crate::fixtures::FakeConnector) -> Option<MenuTarget> {
    let album = FIRST_ALBUM.parse::<AlbumId>().ok()?;
    let detail = connector.library.album(&album).ok()?;
    Some(MenuTarget::Album(Box::new(detail.album)))
}

fn open_menu(runtime: &mut rune::Runtime<crate::Shell>, target: MenuTarget) {
    runtime.update(|shell, tx| {
        shell.open_action_menu(target, (12.0, 12.0), tx);
    });
    settle(runtime);
}

fn press_share(runtime: &mut rune::Runtime<crate::Shell>) {
    runtime.key(KeyEvent {
        key: Key::Text(SHARE_KEY.into()),
        mods: Mods::NONE,
    });
    runtime.frame(0.0);
}

#[test]
fn sharing_an_album_copies_its_link() {
    let (mut runtime, executor, connector) = open(FakeLibrary::default());
    let board = rune::clipboard::memory();
    runtime.use_clipboard(&board);
    let Some(target) = album_target(&connector) else {
        unreachable!("the test setup is available");
    };
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.extras.shares.available())
    );
    open_menu(&mut runtime, target);
    press_share(&mut runtime);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let copied = board.text().map(|text| text.to_string());
    assert_eq!(copied.as_deref(), Some(share_url(0).as_str()));
    assert_eq!(
        connector.library.extras.shared(),
        AlbumId::try_from(FIRST_ALBUM)
            .map(loom_domain::ShareTarget::Album)
            .into_iter()
            .collect::<Vec<_>>()
    );
    assert_eq!(
        runtime
            .state
            .notice
            .as_ref()
            .map(|notice| notice.message.as_str()),
        Some(LINK_COPIED)
    );
    let listed = runtime
        .state
        .browser()
        .map(|browser| browser.extras.shares.list.clone());
    assert_eq!(listed.as_ref().map(Vec::len), Some(1));
    assert_eq!(
        listed
            .as_ref()
            .and_then(|list| list.first().map(|share| share.url.clone())),
        Some(share_url(0))
    );
}

#[test]
fn copying_from_the_list_keeps_the_servers_link() {
    let (mut runtime, executor, connector) = open(FakeLibrary::default());
    let board = rune::clipboard::memory();
    runtime.use_clipboard(&board);
    let Some(target) = album_target(&connector) else {
        unreachable!("the test setup is available");
    };
    open_menu(&mut runtime, target);
    press_share(&mut runtime);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    board.set_text("sentinel");
    runtime.update(|shell, tx| shell.copy_share(0, tx));
    runtime.frame(0.0);
    let copied = board.text().map(|text| text.to_string());
    assert_eq!(copied.as_deref(), Some(share_url(0).as_str()));
}

#[test]
fn a_server_without_sharing_does_not_offer_it_or_show_an_error() {
    let (mut runtime, executor, connector) = open(FakeLibrary::without_sharing());
    let board = rune::clipboard::memory();
    runtime.use_clipboard(&board);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| !browser.extras.shares.available())
    );
    assert!(runtime.state.notice.is_none());
    let Some(target) = album_target(&connector) else {
        unreachable!("the test setup is available");
    };
    open_menu(&mut runtime, target.clone());
    let elements = format!("{:#?}", runtime.elements());
    assert!(!elements.contains("Share link"));
    press_share(&mut runtime);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(connector.library.extras.shared(), Vec::new());
    assert!(board.text().is_none());
    assert!(runtime.state.notice.is_none());
    let album = require_fixture(AlbumId::try_from(FIRST_ALBUM).ok());
    runtime.update(move |shell, _| shell.create_share(ShareTarget::Album(album)));
    pump(&mut runtime, &executor);
    assert_eq!(connector.library.extras.shared(), Vec::new());
    assert!(runtime.state.notice.is_none());
}
