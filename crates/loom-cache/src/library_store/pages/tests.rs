use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use loom_domain::{
    AlbumCopy, AlbumId, AlbumSort, ArtistCopy, ArtistCredits, ArtistDetail, ArtistId, ArtistInfo,
    BitDepth, Bitrate, ChannelCount, Contributor, ContributorRole, CoverArtId, CreditedArtist,
    Decibels, Favorite, Hertz, Peak, PlaylistId, Rating, ReplayGain, SongsCopy, Track, TrackFormat,
    TrackId, TrackOrigin,
};

use crate::library_store::LibraryStore;
use crate::library_store::tests::{
    FILE, TestResult, albums, artist, full_album, plain_album, playlist, scope,
};
use crate::test_support::TemporaryDirectory;

fn plain_song(id: &str) -> Result<Track, Box<dyn Error>> {
    Ok(Track {
        id: TrackId::try_from(id)?,
        title: format!("Song {id}"),
        album: None,
        album_id: None,
        artists: ArtistCredits::default(),
        album_artists: ArtistCredits::default(),
        contributors: Vec::new(),
        track_number: None,
        disc_number: None,
        year: None,
        genre: None,
        duration: None,
        cover_art: None,
        favorite: Favorite::Unstarred,
        rating: Rating::Unrated,
        replay_gain: ReplayGain::default(),
        format: TrackFormat::default(),
        last_played: None,
        origin: TrackOrigin::Library,
    })
}

fn credited(id: Option<&str>, name: &str) -> Result<CreditedArtist, Box<dyn Error>> {
    Ok(CreditedArtist {
        id: id.map(ArtistId::try_from).transpose()?,
        name: name.to_owned(),
    })
}

fn full_song(id: &str) -> Result<Track, Box<dyn Error>> {
    Ok(Track {
        album: Some("Bridge over Troubled Water".to_owned()),
        album_id: Some(AlbumId::try_from("al-1")?),
        artists: ArtistCredits {
            display: Some("Simon & Garfunkel".to_owned()),
            artists: vec![
                credited(Some("ar-1"), "Paul Simon")?,
                credited(None, "Art Garfunkel")?,
            ],
        },
        album_artists: credited(Some("ar-2"), "Simon & Garfunkel")?.into(),
        contributors: vec![
            Contributor {
                role: ContributorRole::DjMixer,
                sub_role: None,
                artist: credited(Some("ar-3"), "Roy Halee")?,
            },
            Contributor {
                role: ContributorRole::Other("Whistler".to_owned()),
                sub_role: Some("Solo".to_owned()),
                artist: credited(None, "Someone")?,
            },
        ],
        track_number: Some(3),
        disc_number: Some(2),
        year: Some(1970),
        genre: Some("Folk".to_owned()),
        duration: Some(Duration::from_millis(183_512)),
        cover_art: Some(CoverArtId::try_from("al-1")?),
        favorite: Favorite::Starred,
        rating: Rating::Four,
        replay_gain: ReplayGain {
            track_gain: Some(Decibels::try_from(-7.13)?),
            album_gain: Some(Decibels::try_from(-6.8)?),
            track_peak: Some(Peak::try_from(0.988_123)?),
            album_peak: Some(Peak::try_from(1.01)?),
        },
        format: TrackFormat {
            suffix: Some("flac".to_owned()),
            bit_rate: Some(Bitrate::try_from(923)?),
            bit_depth: Some(BitDepth::try_from(24)?),
            sample_rate: Some(Hertz::try_from(96_000)?),
            channels: Some(ChannelCount::try_from(2)?),
        },
        last_played: Some("2026-12-04T21:14:03.123456789Z".parse()?),
        origin: TrackOrigin::Podcast,
        ..plain_song(id)?
    })
}

fn songs(ids: &[&str]) -> Result<Vec<Arc<Track>>, Box<dyn Error>> {
    ids.iter().map(|id| Ok(Arc::new(plain_song(id)?))).collect()
}

fn rows(store: &LibraryStore, table: &str) -> Result<i64, Box<dyn Error>> {
    let count = format!("SELECT count(*) FROM {table}");
    Ok(store.connection.query_row(&count, [], |row| row.get(0))?)
}

#[test]
fn the_songs_of_every_page_are_there_after_loom_is_opened_again() -> TestResult {
    let folder = TemporaryDirectory::new();
    let path = folder.path.join(FILE);
    let scope = scope("server-1", None)?;
    let server = &scope.server;
    let (simon, road) = (ArtistId::try_from("ar-1")?, PlaylistId::try_from("pl-1")?);
    let full = Arc::new(full_song("so-1")?);
    let album = AlbumCopy {
        album: full_album("al-1")?,
        tracks: vec![Arc::clone(&full)],
    };
    let detail = ArtistDetail {
        artist: artist("ar-1")?,
        albums: vec![full_album("al-1")?, plain_album("al-2")?],
    };
    let info = ArtistInfo {
        biography: Some("Born in 1941".to_owned()),
        similar_artists: vec![artist("ar-7")?],
        last_fm_url: None,
        music_brainz_id: Some("mbid".to_owned()),
    };
    let twice = vec![songs(&["so-2"])?.remove(0), Arc::clone(&full), full.clone()];
    let mut store = LibraryStore::open(path.clone())?;
    store.save_songs(&scope, &twice)?;
    store.save_album(server, &album)?;
    store.save_playlist_songs(server, &road, &twice)?;
    store.save_artist(server, &detail)?;
    store.save_artist_info(server, &simon, &info)?;
    store.save_top_songs(server, &simon, &album.tracks)?;
    drop(store);

    let kept = LibraryStore::open(path)?.load_songs(&scope)?;

    assert_eq!(
        kept,
        SongsCopy {
            catalog: Some(twice.clone()),
            albums: [(album.album.id.clone(), album.clone())].into(),
            artists: [(
                simon,
                ArtistCopy {
                    detail: Some(detail),
                    info: Some(info),
                    top_songs: Some(album.tracks),
                }
            )]
            .into(),
            playlists: [(road, twice)].into(),
        }
    );
    Ok(())
}

#[test]
fn a_song_in_several_pages_is_kept_once() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let scope = scope("server-1", None)?;
    let road = PlaylistId::try_from("pl-1")?;
    store.save_songs(&scope, &songs(&["so-1", "so-2"])?)?;
    store.save_playlist_songs(&scope.server, &road, &songs(&["so-2", "so-1", "so-2"])?)?;

    assert_eq!(rows(&store, "songs")?, 2);
    let kept = store.load_songs(&scope)?;
    let catalog = kept.catalog.ok_or("the songs are kept")?;
    assert!(Arc::ptr_eq(&catalog[1], &kept.playlists[&road][0]));
    Ok(())
}

#[test]
fn the_newest_answer_about_a_song_counts_in_every_page() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let scope = scope("server-1", None)?;
    let road = PlaylistId::try_from("pl-1")?;
    store.save_songs(&scope, &songs(&["so-1"])?)?;
    let renamed = Arc::new(Track {
        title: "Renamed".to_owned(),
        ..plain_song("so-1")?
    });

    store.save_playlist_songs(&scope.server, &road, &[Arc::clone(&renamed)])?;

    assert_eq!(store.load_songs(&scope)?.catalog, Some(vec![renamed]));
    Ok(())
}

#[test]
fn the_songs_of_another_folder_or_server_are_not_shown() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let everything = scope("server-1", None)?;
    let jazz = scope("server-1", Some("jazz"))?;
    let other = scope("server-2", None)?;
    store.save_songs(&everything, &songs(&["so-1", "so-2"])?)?;
    store.save_songs(&jazz, &songs(&["so-2"])?)?;
    store.save_album(
        &everything.server,
        &AlbumCopy {
            album: plain_album("al-1")?,
            tracks: songs(&["so-1"])?,
        },
    )?;

    let kept = store.load_songs(&jazz)?;
    assert_eq!(kept.catalog, Some(songs(&["so-2"])?));
    assert_eq!(kept.albums.len(), 1);
    assert_eq!(store.load_songs(&other)?, SongsCopy::default());
    Ok(())
}

#[test]
fn what_the_server_deleted_takes_its_songs_with_it() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let scope = scope("server-1", None)?;
    let server = &scope.server;
    let (gone, stays) = (PlaylistId::try_from("pl-1")?, PlaylistId::try_from("pl-2")?);
    store.save_playlists(server, &[playlist("pl-1")?, playlist("pl-2")?])?;
    store.save_playlist_songs(server, &gone, &songs(&["so-1", "so-2"])?)?;
    store.save_playlist_songs(server, &stays, &songs(&["so-2"])?)?;
    store.save_albums(&scope, AlbumSort::Title, &albums(&["al-1", "al-2"])?)?;
    for (album, song) in [("al-1", "so-3"), ("al-2", "so-4")] {
        let album = AlbumCopy {
            album: plain_album(album)?,
            tracks: songs(&[song])?,
        };
        store.save_album(server, &album)?;
    }

    store.save_playlists(server, &[playlist("pl-2")?])?;
    store.save_albums(&scope, AlbumSort::Title, &albums(&["al-2"])?)?;

    let kept = store.load_songs(&scope)?;
    assert_eq!(kept.playlists.keys().collect::<Vec<_>>(), [&stays]);
    assert_eq!(
        kept.albums.keys().map(AsRef::as_ref).collect::<Vec<&str>>(),
        ["al-2"]
    );
    assert_eq!(rows(&store, "songs")?, 2);
    Ok(())
}

#[test]
fn a_song_changed_here_is_changed_in_every_page_of_its_server() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let scopes = [scope("server-1", None)?, scope("server-2", None)?];
    let before = songs(&["so-1", "so-2"])?;
    for scope in &scopes {
        store.save_songs(scope, &before)?;
    }

    store.set_track_favorite(&scopes[0].server, &before[1].id, Favorite::Starred)?;
    store.set_track_rating(&scopes[0].server, &before[1].id, Rating::Five)?;

    let changed = Arc::new(Track {
        favorite: Favorite::Starred,
        rating: Rating::Five,
        ..plain_song("so-2")?
    });
    assert_eq!(
        store.load_songs(&scopes[0])?.catalog,
        Some(vec![Arc::clone(&before[0]), changed])
    );
    assert_eq!(store.load_songs(&scopes[1])?.catalog, Some(before.clone()));

    store.save_songs(&scopes[0], &before)?;
    assert_eq!(store.load_songs(&scopes[0])?.catalog, Some(before));
    Ok(())
}

#[test]
fn signing_out_deletes_the_songs_too() -> TestResult {
    let mut store = LibraryStore::open_in_memory()?;
    let scopes = [scope("server-1", None)?, scope("server-2", None)?];
    for scope in &scopes {
        store.save_songs(scope, &songs(&["so-1"])?)?;
    }

    store.forget(&scopes[0].server)?;
    store.save_songs(&scopes[0], &songs(&["so-1"])?)?;

    assert_eq!(store.load_songs(&scopes[0])?, SongsCopy::default());
    assert_eq!(rows(&store, "songs")?, 1);
    assert_eq!(rows(&store, "entries")?, 1);
    Ok(())
}
