use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use loom_domain::{
    Album, AlbumId, AlbumMetadata, AlbumSort, Artist, ArtistCredits, ArtistId, CoverArtId,
    CreditedArtist, Dated, DiscTitle, ExplicitStatus, Favorite, HomeShelf, LibraryCopy,
    MusicFolderId, Playlist, PlaylistId, PlaylistVisibility, Rating, ReleaseDate, ReleaseType,
    ServerFeature, ServerId,
};
use rusqlite::Connection;

use super::file::VERSION_PRAGMA;
use super::{LibraryScope, LibraryStore};
use crate::test_support::TemporaryDirectory;

pub(super) type TestResult = Result<(), Box<dyn Error>>;

pub(super) const FILE: &str = "library.sqlite3";
const NEW_YEAR: &str = "2027-01-01";
const NEWER_VERSION: i64 = 99;
const DAMAGED_FILE: &[u8] = b"this is not the library of anyone, and it is long enough to be read";
const MANY_ALBUMS: usize = 1_000;
const PAGE_OF_THE_ALBUMS: usize = 3 * 4096;
const DAMAGE: u8 = 0xff;

pub(super) fn scope(server: &str, folder: Option<&str>) -> Result<LibraryScope, Box<dyn Error>> {
    Ok(LibraryScope {
        server: ServerId::try_from(server)?,
        folder: folder.map(MusicFolderId::try_from).transpose()?,
    })
}

pub(super) fn plain_album(id: &str) -> Result<Album, Box<dyn Error>> {
    Ok(Album {
        id: AlbumId::try_from(id)?,
        name: format!("Album {id}"),
        artists: ArtistCredits::default(),
        year: None,
        genres: Vec::new(),
        track_count: None,
        duration: None,
        cover_art: None,
        rating: Rating::Unrated,
        favorite: Favorite::Unstarred,
        last_played: None,
        metadata: AlbumMetadata::default(),
    })
}

pub(super) fn full_album(id: &str) -> Result<Album, Box<dyn Error>> {
    Ok(Album {
        artists: ArtistCredits {
            display: Some("Simon & Garfunkel".to_owned()),
            artists: vec![
                CreditedArtist {
                    id: Some(ArtistId::try_from("ar-simon")?),
                    name: "Paul Simon".to_owned(),
                },
                CreditedArtist {
                    id: None,
                    name: "Art Garfunkel".to_owned(),
                },
            ],
        },
        year: Some(1970),
        genres: vec!["Folk".to_owned(), "Rock, Pop".to_owned()],
        track_count: Some(11),
        duration: Some(Duration::from_mins(37)),
        cover_art: Some(CoverArtId::try_from("al-bridge")?),
        rating: Rating::Four,
        favorite: Favorite::Starred,
        last_played: Some("2026-12-04T21:14:03.123456789Z".parse()?),
        metadata: AlbumMetadata {
            sort_name: Some("bridge over troubled water".to_owned()),
            disc_titles: vec![DiscTitle {
                disc: 2,
                title: "Live".to_owned(),
            }],
            release_types: vec![
                ReleaseType::Album,
                ReleaseType::Other("Broadcast".to_owned()),
            ],
            original_release_date: Some(ReleaseDate::new(1970, Some(1), Some(26))?),
            record_labels: vec!["Columbia".to_owned()],
            moods: vec!["Calm".to_owned(), String::new()],
            explicit_status: ExplicitStatus::Clean,
        },
        ..plain_album(id)?
    })
}

pub(super) fn artist(id: &str) -> Result<Artist, Box<dyn Error>> {
    Ok(Artist {
        id: ArtistId::try_from(id)?,
        name: format!("Artist {id}"),
        album_count: Some(3),
        cover_art: Some(CoverArtId::try_from(id)?),
        favorite: Favorite::Unstarred,
    })
}

pub(super) fn playlist(id: &str) -> Result<Playlist, Box<dyn Error>> {
    Ok(Playlist {
        id: PlaylistId::try_from(id)?,
        name: format!("Playlist {id}"),
        owner: Some("alice".to_owned()),
        comment: None,
        track_count: 12,
        duration: Duration::from_mins(50),
        cover_art: None,
        visibility: PlaylistVisibility::Public,
    })
}

pub(super) fn albums(ids: &[&str]) -> Result<Vec<Album>, Box<dyn Error>> {
    ids.iter().map(|id| plain_album(id)).collect()
}

fn kept_albums(
    store: &mut LibraryStore,
    scope: &LibraryScope,
) -> Result<Option<Vec<Album>>, Box<dyn Error>> {
    Ok(store.load(scope, AlbumSort::Title)?.albums)
}

#[test]
fn everything_is_there_after_loom_is_opened_again() -> TestResult {
    let folder = TemporaryDirectory::new();
    let path = folder.path.join(FILE);
    let scope = scope("server-1", None)?;
    let copy = LibraryCopy {
        albums: Some(vec![full_album("al-1")?, plain_album("al-2")?]),
        artists: Some(vec![artist("ar-1")?]),
        playlists: Some(vec![playlist("pl-1")?]),
        shelves: HashMap::from([(
            HomeShelf::Random,
            Dated {
                day: NEW_YEAR.parse()?,
                value: vec![full_album("al-9")?],
            },
        )]),
        featured: Some(Dated {
            day: NEW_YEAR.parse()?,
            value: full_album("al-5")?,
        }),
        offered: HashSet::from([ServerFeature::Folders, ServerFeature::Podcasts]),
    };
    let mut store = LibraryStore::open(path.clone())?;
    store.save_albums(
        &scope,
        AlbumSort::Title,
        copy.albums.as_deref().unwrap_or_default(),
    )?;
    store.save_artists(&scope, copy.artists.as_deref().unwrap_or_default())?;
    store.save_playlists(&scope.server, copy.playlists.as_deref().unwrap_or_default())?;
    for (shelf, albums) in &copy.shelves {
        store.save_shelf(&scope, *shelf, albums)?;
    }
    if let Some(featured) = &copy.featured {
        store.save_featured(&scope, featured)?;
    }
    store.save_features(&scope.server, &copy.offered)?;
    drop(store);

    let mut reopened = LibraryStore::open(path)?;

    assert!(reopened.has_albums(&scope)?);
    assert_eq!(reopened.load(&scope, AlbumSort::Title)?, copy);
    Ok(())
}

#[test]
fn nothing_kept_is_different_from_an_empty_library() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let scope = scope("server-1", None)?;
    assert_eq!(
        store.load(&scope, AlbumSort::Title)?,
        LibraryCopy::default()
    );
    assert!(!store.has_albums(&scope)?);

    store.save_albums(&scope, AlbumSort::Title, &[])?;

    assert_eq!(kept_albums(&mut store, &scope)?, Some(Vec::new()));
    Ok(())
}

#[test]
fn servers_and_music_folders_are_never_mixed() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let everything = scope("server-1", None)?;
    let jazz = scope("server-1", Some("jazz"))?;
    let other = scope("server-2", None)?;
    store.save_albums(&everything, AlbumSort::Title, &albums(&["al-1", "al-2"])?)?;
    store.save_albums(&jazz, AlbumSort::Title, &albums(&["al-2"])?)?;

    assert_eq!(
        kept_albums(&mut store, &everything)?,
        Some(albums(&["al-1", "al-2"])?)
    );
    assert_eq!(kept_albums(&mut store, &jazz)?, Some(albums(&["al-2"])?));
    assert_eq!(kept_albums(&mut store, &other)?, None);
    Ok(())
}

#[test]
fn playlists_are_the_same_in_every_music_folder() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let jazz = scope("server-1", Some("jazz"))?;
    store.save_playlists(&jazz.server, &[playlist("pl-1")?])?;

    assert_eq!(
        store.load(&jazz, AlbumSort::Title)?.playlists,
        Some(vec![playlist("pl-1")?])
    );
    Ok(())
}

#[test]
fn what_the_server_stops_offering_is_forgotten() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let jazz = scope("server-1", Some("jazz"))?;
    store.save_features(&jazz.server, &HashSet::from(ServerFeature::ALL))?;
    store.save_features(&jazz.server, &HashSet::from([ServerFeature::Radio]))?;

    assert_eq!(
        store.load(&jazz, AlbumSort::Title)?.offered,
        HashSet::from([ServerFeature::Radio])
    );
    store.save_features(&jazz.server, &HashSet::new())?;
    assert!(store.load(&jazz, AlbumSort::Title)?.offered.is_empty());
    Ok(())
}

#[test]
fn albums_in_another_order_are_not_shown_as_if_they_were_in_this_one() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let scope = scope("server-1", None)?;
    store.save_albums(&scope, AlbumSort::Title, &albums(&["al-1", "al-2"])?)?;
    store.save_albums(&scope, AlbumSort::MostPlayed, &albums(&["al-2", "al-1"])?)?;

    assert_eq!(kept_albums(&mut store, &scope)?, None);
    assert_eq!(
        store.load(&scope, AlbumSort::MostPlayed)?.albums,
        Some(albums(&["al-2", "al-1"])?)
    );
    Ok(())
}

#[test]
fn what_the_server_deleted_leaves_the_computer() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let scope = scope("server-1", None)?;
    store.save_albums(&scope, AlbumSort::Title, &albums(&["al-1", "al-2"])?)?;

    store.save_albums(&scope, AlbumSort::Title, &albums(&["al-2"])?)?;

    assert_eq!(kept_albums(&mut store, &scope)?, Some(albums(&["al-2"])?));
    let rows: i64 = store
        .connection
        .query_row("SELECT count(*) FROM albums", [], |row| row.get(0))?;
    assert_eq!(rows, 1);
    Ok(())
}

#[test]
fn the_same_albums_are_not_written_twice() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let scope = scope("server-1", None)?;
    store.save_albums(&scope, AlbumSort::Title, &albums(&["al-1", "al-2"])?)?;
    let written = store.connection.total_changes();

    store.save_albums(&scope, AlbumSort::Title, &albums(&["al-1", "al-2"])?)?;

    assert_eq!(store.connection.total_changes(), written);
    Ok(())
}

#[test]
fn a_change_made_here_lasts_until_the_server_says_something_else() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let scope = scope("server-1", None)?;
    let other = LibraryScope {
        server: ServerId::try_from("server-2")?,
        folder: None,
    };
    let before = albums(&["al-1", "al-2"])?;
    for scope in [&scope, &other] {
        store.save_albums(scope, AlbumSort::Title, &before)?;
        store.save_artists(scope, &[artist("ar-1")?])?;
    }

    store.set_album_favorite(&scope.server, &before[1].id, Favorite::Starred)?;
    store.set_album_rating(&scope.server, &before[1].id, Rating::Five)?;
    store.set_artist_favorite(
        &scope.server,
        &ArtistId::try_from("ar-1")?,
        Favorite::Starred,
    )?;

    let kept = store.load(&scope, AlbumSort::Title)?;
    let kept_albums = kept.albums.ok_or("the albums are kept")?;
    assert_eq!(kept_albums[0], before[0]);
    assert_eq!(kept_albums[1].favorite, Favorite::Starred);
    assert_eq!(kept_albums[1].rating, Rating::Five);
    let artists = kept.artists.ok_or("the artists are kept")?;
    assert_eq!(artists[0].favorite, Favorite::Starred);
    assert_eq!(
        store.load(&other, AlbumSort::Title)?.albums,
        Some(before.clone())
    );

    store.save_albums(&scope, AlbumSort::Title, &before)?;
    assert_eq!(store.load(&scope, AlbumSort::Title)?.albums, Some(before));
    Ok(())
}

#[test]
fn signing_out_deletes_it_all_and_a_late_answer_does_not_bring_it_back() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let everything = scope("server-1", None)?;
    let jazz = scope("server-1", Some("jazz"))?;
    let other = scope("server-2", None)?;
    for scope in [&everything, &jazz, &other] {
        store.save_albums(scope, AlbumSort::Title, &albums(&["al-1"])?)?;
    }

    store.forget(&everything.server)?;
    store.save_albums(&everything, AlbumSort::Title, &albums(&["al-1"])?)?;

    assert_eq!(kept_albums(&mut store, &everything)?, None);
    assert_eq!(kept_albums(&mut store, &jazz)?, None);
    assert_eq!(kept_albums(&mut store, &other)?, Some(albums(&["al-1"])?));
    Ok(())
}

#[test]
fn a_file_that_cannot_be_used_is_started_again() -> TestResult {
    let scope = scope("server-1", None)?;
    for spoil in [spoil_contents, spoil_version, spoil_pages] {
        let folder = TemporaryDirectory::new();
        let path = folder.path.join(FILE);
        let mut store = LibraryStore::open(path.clone())?;
        store.save_albums(&scope, AlbumSort::Title, &many_albums()?)?;
        drop(store);
        spoil(path.clone())?;

        let mut reopened = LibraryStore::open(path)?;

        assert_eq!(kept_albums(&mut reopened, &scope)?, None);
        reopened.save_albums(&scope, AlbumSort::Title, &albums(&["al-1"])?)?;
        assert_eq!(
            kept_albums(&mut reopened, &scope)?,
            Some(albums(&["al-1"])?)
        );
    }
    Ok(())
}

fn many_albums() -> Result<Vec<Album>, Box<dyn Error>> {
    (0..MANY_ALBUMS)
        .map(|index| full_album(&format!("al-{index}")))
        .collect()
}

fn spoil_contents(path: PathBuf) -> TestResult {
    Ok(fs::write(path, DAMAGED_FILE)?)
}

fn spoil_version(path: PathBuf) -> TestResult {
    Ok(Connection::open(path)?.pragma_update(None, VERSION_PRAGMA, NEWER_VERSION)?)
}

fn spoil_pages(path: PathBuf) -> TestResult {
    let mut contents = fs::read(&path)?;
    contents[PAGE_OF_THE_ALBUMS..].fill(DAMAGE);
    Ok(fs::write(path, contents)?)
}
