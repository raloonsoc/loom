use loom_domain::{MusicFolderId, ScanStatus, Settings, ShareTarget, TrackCount};

use super::super::SettingsSection;
use super::{Opened, TestResult, click, text_present};
use crate::fixtures::{AUDIOBOOKS_FOLDER, FakeLibrary, SCAN_POLLS, share_url};
use crate::shell::shares::LINK_COPIED;
use crate::shell::{LibraryView, SCAN_POLL_INTERVAL};

pub(super) const ALL_FOLDERS_ID: &str = "music-folder-all";
pub(super) const START_SCAN_ID: &str = "library-scan-start";
const AUDIOBOOKS_INDEX: usize = 1;
const ONE_FOLDER_NOTE: &str = "This server keeps all its music in one folder.";
const EMPTY_SHARES_NOTE: &str = "Nothing shared yet. Use Share link on an album or a track.";
const SHARED_LINKS_TITLE: &str = "Shared links";
const SCAN_CARD_TITLE: &str = "Library scan";

pub(super) fn folder_choice_id(index: usize) -> String {
    format!("music-folder-{index}")
}

fn shared_link_key(index: usize) -> String {
    format!("shared-link-{index}")
}

fn albums_count(opened: &Opened) -> Option<usize> {
    opened
        .runtime
        .state
        .browser()?
        .view_page(LibraryView::Albums)?
        .albums
        .as_ref()
        .map(|list| list.albums.len())
}

fn audiobooks() -> MusicFolderId {
    MusicFolderId::try_from(AUDIOBOOKS_FOLDER)
        .unwrap_or_else(|_| unreachable!("the fixture folder id is valid"))
}

#[test]
fn choosing_a_folder_limits_albums_and_saves_it() {
    let mut opened = Opened::memory(FakeLibrary::with_music_folders(), Settings::default());
    assert_eq!(albums_count(&opened), Some(3));
    opened.open_section(SettingsSection::Library);
    assert!(opened.runtime.presented(ALL_FOLDERS_ID).is_some());
    assert!(
        opened
            .runtime
            .presented(&folder_choice_id(AUDIOBOOKS_INDEX))
            .is_some()
    );
    assert!(text_present(&opened.runtime, "Music folders"));
    click(&mut opened.runtime, &folder_choice_id(AUDIOBOOKS_INDEX));
    opened.pump();
    assert_eq!(
        opened.connector.library.extras.chosen_folder(),
        Some(audiobooks())
    );
    assert_eq!(albums_count(&opened), Some(1));
    assert_eq!(
        opened.store.saved_music_folders(),
        vec![(audiobooks_server_id(&opened), Some(audiobooks()))]
    );

    click(&mut opened.runtime, ALL_FOLDERS_ID);
    opened.pump();
    assert_eq!(opened.connector.library.extras.chosen_folder(), None);
    assert_eq!(albums_count(&opened), Some(3));
}

fn audiobooks_server_id(opened: &Opened) -> loom_domain::ServerId {
    match &opened.runtime.state.screen {
        crate::Screen::Library { server, .. } => server.id.clone(),
        crate::Screen::Connect(_) => unreachable!("the library is open"),
    }
}

#[test]
fn a_saved_folder_limits_the_library_after_restart() {
    let mut server = super::fixture_server();
    server.music_folder = Some(audiobooks());
    let connector = std::sync::Arc::new(crate::fixtures::FakeConnector::with_library(
        FakeLibrary::with_music_folders(),
    ));
    let executor = std::sync::Arc::new(crate::background::manual::ManualExecutor::new());
    let store: std::sync::Arc<dyn crate::SettingsStore> =
        std::sync::Arc::new(crate::fixtures::MemorySettings::default());
    let app = crate::shell::app_with_executor(
        crate::shell::Startup {
            saved_server: Some(server),
            settings: Settings::default(),
            output_device: None,
            updater: None,
            media: None,
        },
        connector as std::sync::Arc<dyn crate::ServerConnector>,
        store,
        executor.clone() as std::sync::Arc<dyn crate::Executor>,
    );
    let mut runtime = app.headless_runtime(crate::shell::INITIAL_SIZE, rune::Env::default());
    crate::shell::test_support::pump(&mut runtime, &executor);
    crate::shell::test_support::settle(&mut runtime);
    let browser = runtime.state.browser();
    assert_eq!(
        browser.map(|b| b.folders.chosen.clone()),
        Some(Some(audiobooks()))
    );
    assert_eq!(
        browser
            .and_then(|b| b.view_page(LibraryView::Albums))
            .and_then(|p| p.albums.as_ref())
            .map(|list| list.albums.len()),
        Some(1)
    );
}

#[test]
fn a_server_with_one_folder_offers_no_choice() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Library);
    assert!(opened.runtime.presented(ALL_FOLDERS_ID).is_none());
    assert!(text_present(&opened.runtime, ONE_FOLDER_NOTE));
}

#[test]
fn shared_links_are_listed_and_click_copies_link() -> TestResult {
    let board = rune::clipboard::memory();
    let mut opened = Opened::memory(FakeLibrary::for_a_listener(), Settings::default());
    opened.runtime.use_clipboard(&board);
    board.set_text("existing clipboard");
    opened.open_section(SettingsSection::Library);
    assert!(text_present(&opened.runtime, EMPTY_SHARES_NOTE));

    let album: loom_domain::AlbumId = "album-0".parse()?;
    opened
        .runtime
        .update(|shell, _| shell.create_share(ShareTarget::Album(album.clone())));
    opened.pump();
    assert_eq!(
        opened.connector.library.extras.shared(),
        vec![ShareTarget::Album(album)]
    );
    let key = shared_link_key(0);
    assert!(opened.runtime.presented(&key).is_some());
    assert!(text_present(&opened.runtime, SHARED_LINKS_TITLE));
    assert!(text_present(
        &opened.runtime,
        &format!("{} · 0 visits", share_url(0))
    ));
    assert!(text_present(&opened.runtime, "album-0"));
    click(&mut opened.runtime, &key);
    assert_eq!(
        board.text().map(|text| text.to_string()),
        Some(share_url(0))
    );
    assert_eq!(
        opened
            .runtime
            .state
            .notice
            .as_ref()
            .map(|n| n.message.as_str()),
        Some(LINK_COPIED)
    );
    Ok(())
}

#[test]
fn a_server_without_sharing_does_not_offer_shared_links_card() {
    let mut opened = Opened::memory(FakeLibrary::without_sharing(), Settings::default());
    opened.open_section(SettingsSection::Library);
    assert!(!text_present(&opened.runtime, SHARED_LINKS_TITLE));
    assert!(opened.runtime.presented(&shared_link_key(0)).is_none());
}

#[test]
fn shared_link_details_pluralize_visits_and_fall_back_to_url() {
    let mut opened = Opened::memory(FakeLibrary::for_a_listener(), Settings::default());
    let share = loom_domain::Share {
        id: "s1"
            .parse()
            .unwrap_or_else(|_| unreachable!("the share id is valid")),
        url: "https://music.example.test/share/abc".to_owned(),
        description: None,
        created: None,
        expires: None,
        visits: 1,
    };
    opened.runtime.update(|shell, _| {
        if let Some(browser) = shell.browser_mut() {
            let mut many = share.clone();
            many.id = "s2"
                .parse()
                .unwrap_or_else(|_| unreachable!("the share id is valid"));
            many.description = Some("Road trip".to_owned());
            many.visits = 4;
            browser.extras.shares.list.push(share);
            browser.extras.shares.list.push(many);
        }
    });
    opened.open_section(SettingsSection::Library);
    assert!(text_present(
        &opened.runtime,
        "https://music.example.test/share/abc · 1 visit"
    ));
    assert!(text_present(
        &opened.runtime,
        "https://music.example.test/share/abc · 4 visits"
    ));
    assert!(text_present(&opened.runtime, "Road trip"));
}

#[test]
fn scan_card_tracks_status_and_starts_scanning() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Library);
    assert!(text_present(&opened.runtime, SCAN_CARD_TITLE));
    assert!(opened.runtime.presented(START_SCAN_ID).is_some());
    assert!(opened.runtime.elements().iter().any(|e| {
        e.text
            .as_deref()
            .is_some_and(|t| t.contains("tracks in the library"))
    }));

    click(&mut opened.runtime, START_SCAN_ID);
    opened.pump();
    assert!(opened.runtime.presented(START_SCAN_ID).is_none());
    assert!(opened.runtime.elements().iter().any(|e| {
        e.text
            .as_deref()
            .is_some_and(|t| t.starts_with("Scanning…"))
    }));
    assert!(
        opened
            .runtime
            .state
            .browser()
            .and_then(|b| b.scan.status.as_ref())
            .is_some_and(|s| matches!(s, ScanStatus::Scanning { .. }))
    );

    for _ in 0..=SCAN_POLLS {
        opened.executor.advance(SCAN_POLL_INTERVAL);
        opened.pump();
    }
    assert!(opened.runtime.presented(START_SCAN_ID).is_some());
}

#[test]
fn scan_card_hidden_without_status_and_button_hidden_for_listener() {
    let mut no_status = Opened::memory(FakeLibrary::without_scan_status(), Settings::default());
    no_status.open_section(SettingsSection::Library);
    assert!(!text_present(&no_status.runtime, SCAN_CARD_TITLE));
    assert!(no_status.runtime.presented(START_SCAN_ID).is_none());

    let mut listener = Opened::memory(FakeLibrary::for_a_listener(), Settings::default());
    listener.open_section(SettingsSection::Library);
    assert!(text_present(&listener.runtime, SCAN_CARD_TITLE));
    assert!(listener.runtime.presented(START_SCAN_ID).is_none());
    assert!(listener.runtime.elements().iter().any(|e| {
        e.text
            .as_deref()
            .is_some_and(|t| t.contains("tracks in the library"))
    }));

    listener.runtime.update(|shell, _| {
        if let Some(browser) = shell.browser_mut() {
            browser.scan.status = Some(ScanStatus::Idle { tracks: None });
        }
    });
    listener.runtime.frame(0.0);
    assert!(text_present(&listener.runtime, "Not scanning"));
}

#[test]
fn scan_card_formats_track_counts_and_scanning_progress() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.runtime.update(|shell, _| {
        if let Some(browser) = shell.browser_mut() {
            browser.scan.status = Some(ScanStatus::Scanning { scanned: 42 });
        }
    });
    opened.open_section(SettingsSection::Library);
    assert!(text_present(&opened.runtime, "Scanning… 42 files so far"));
    assert!(opened.runtime.presented(START_SCAN_ID).is_none());

    let Some(nonzero) = std::num::NonZeroU64::new(7) else {
        unreachable!("the track count is nonzero");
    };
    opened.runtime.update(|shell, _| {
        if let Some(browser) = shell.browser_mut() {
            browser.scan.status = Some(ScanStatus::Idle {
                tracks: Some(TrackCount(nonzero)),
            });
        }
    });
    opened.runtime.frame(0.0);
    assert!(text_present(&opened.runtime, "7 tracks in the library"));
}
