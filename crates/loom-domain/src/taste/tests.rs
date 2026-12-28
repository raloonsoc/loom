use std::collections::HashSet;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jiff::civil::date;

use super::{DailyMix, DailySeed, Taste, scores};
use crate::credits::{ArtistCredits, CreditedArtist};
use crate::id::{IdError, TrackId};
use crate::library::{Favorite, Track, TrackOrigin};
use crate::listening::{Listen, ListenEnd};
use crate::queue::tests::track;

const NOW: Duration = Duration::from_hours(500_000);
const LENGTH: Duration = Duration::from_mins(3);
const DAY: Duration = Duration::from_hours(24);
const ARTISTS: usize = 20;
const TRACKS_PER_ARTIST: usize = 12;

fn now() -> SystemTime {
    UNIX_EPOCH + NOW
}

fn today() -> DailySeed {
    DailySeed::from(date(2027, 1, 15))
}

fn tomorrow() -> DailySeed {
    DailySeed::from(date(2027, 1, 16))
}

fn by(id: &str, artists: &[&str]) -> Result<Track, IdError> {
    let artists = artists
        .iter()
        .map(|name| CreditedArtist {
            id: None,
            name: (*name).to_owned(),
        })
        .collect();
    Ok(Track {
        artists: ArtistCredits::new(None, artists),
        duration: Some(LENGTH),
        ..track(id)?
    })
}

fn library(artists: usize, tracks_per_artist: usize) -> Result<Vec<Track>, IdError> {
    (0..artists)
        .flat_map(|artist| (0..tracks_per_artist).map(move |number| (artist, number)))
        .map(|(artist, number)| {
            by(
                &format!("artist-{artist:02}-track-{number:02}"),
                &[&format!("Artist {artist:02}")],
            )
        })
        .collect()
}

fn listen(track: &Track, ago: Duration, heard: Duration, end: ListenEnd) -> Listen {
    Listen {
        track: track.id.clone(),
        started_at: now() - ago,
        heard,
        length: Some(LENGTH),
        end,
    }
}

fn finished(track: &Track, ago: Duration) -> Listen {
    listen(track, ago, LENGTH, ListenEnd::Finished)
}

fn skipped(track: &Track, ago: Duration) -> Listen {
    listen(track, ago, Duration::from_secs(5), ListenEnd::Skipped)
}

fn weight(taste: &Taste<'_>, id: &TrackId) -> f64 {
    taste
        .songs
        .iter()
        .find(|song| &song.track.id == id)
        .map_or(0.0, |song| scores::weight(taste, song))
}

fn artist_index(taste: &Taste<'_>, name: &str) -> Option<usize> {
    let key = super::artist_key(name);
    taste
        .artists
        .iter()
        .position(|artist| super::artist_key(&artist.name) == key)
}

fn likes_artist(taste: &Taste<'_>, name: &str) -> f64 {
    artist_index(taste, name).map_or(0.0, |index| taste.artists[index].liking)
}

fn are_tied(taste: &Taste<'_>, first: &str, second: &str) -> bool {
    artist_index(taste, first)
        .zip(artist_index(taste, second))
        .is_some_and(|(first, second)| taste.artists[first].ties.contains_key(&second))
}

fn ids(mixes: &[DailyMix]) -> Vec<TrackId> {
    mixes
        .iter()
        .flat_map(|mix| mix.tracks.iter().map(|track| track.id.clone()))
        .collect()
}

#[test]
fn a_library_without_history_gets_four_mixes() -> Result<(), IdError> {
    let tracks = library(ARTISTS, TRACKS_PER_ARTIST)?;

    let mixes = Taste::new(&tracks, &[], now()).mixes(today());

    assert_eq!(mixes.len(), 4);
    for mix in &mixes {
        assert!(mix.tracks.len() >= 10);
        assert!(mix.tracks.len() <= 50);
        assert!(
            mix.tracks
                .iter()
                .any(|track| track.artists.display.as_deref() == Some(mix.artist.as_str()))
        );
        assert!(!mix.featuring.contains(&mix.artist));
    }
    Ok(())
}

#[test]
fn a_song_is_not_repeated_across_mixes() -> Result<(), IdError> {
    let tracks = library(ARTISTS, TRACKS_PER_ARTIST)?;

    let chosen = ids(&Taste::new(&tracks, &[], now()).mixes(today()));
    let unique: HashSet<&TrackId> = chosen.iter().collect();

    assert_eq!(unique.len(), chosen.len());
    Ok(())
}

#[test]
fn the_same_day_gives_the_same_mixes_whatever_order_the_server_sends() -> Result<(), IdError> {
    let tracks = library(ARTISTS, TRACKS_PER_ARTIST)?;
    let history = vec![finished(&tracks[3], DAY), skipped(&tracks[40], DAY * 2)];
    let mut shuffled = tracks.clone();
    shuffled.reverse();
    let mut later = history.clone();
    later.reverse();

    let first = Taste::new(&tracks, &history, now()).mixes(today());
    let second = Taste::new(&shuffled, &later, now()).mixes(today());

    assert_ne!(first, []);
    assert_eq!(first, second);
    Ok(())
}

#[test]
fn the_next_day_gives_different_mixes() -> Result<(), IdError> {
    let tracks = library(ARTISTS, TRACKS_PER_ARTIST)?;
    let taste = Taste::new(&tracks, &[], now());

    assert_ne!(ids(&taste.mixes(today())), ids(&taste.mixes(tomorrow())));
    Ok(())
}

#[test]
fn a_small_library_is_shared_between_several_mixes() -> Result<(), IdError> {
    let tracks = library(20, 6)?;

    let mixes = Taste::new(&tracks, &[], now()).mixes(today());

    assert_eq!(mixes.len(), 3);
    assert_eq!(ids(&mixes).len(), tracks.len());
    Ok(())
}

#[test]
fn only_library_music_makes_it_into_a_mix() -> Result<(), IdError> {
    let mut tracks = library(1, 30)?;
    tracks[0].origin = TrackOrigin::Podcast;

    let chosen = ids(&Taste::new(&tracks, &[], now()).mixes(today()));

    assert_ne!(chosen, []);
    assert!(!chosen.contains(&tracks[0].id));
    Ok(())
}

#[test]
fn too_few_songs_give_no_mixes() -> Result<(), IdError> {
    let tracks = library(3, 3)?;

    assert_eq!(Taste::new(&tracks, &[], now()).mixes(today()), []);
    Ok(())
}

#[test]
fn skipped_songs_rank_below_unheard_and_finished_ones() -> Result<(), IdError> {
    let tracks = library(1, 3)?;
    let history = vec![skipped(&tracks[0], DAY), finished(&tracks[2], DAY * 10)];

    let taste = Taste::new(&tracks, &history, now());

    assert!(weight(&taste, &tracks[0].id) < weight(&taste, &tracks[1].id));
    assert!(weight(&taste, &tracks[1].id) < weight(&taste, &tracks[2].id));
    Ok(())
}

#[test]
fn a_song_skipped_again_and_again_is_left_out() -> Result<(), IdError> {
    let tracks = library(1, 30)?;
    let history = vec![
        skipped(&tracks[0], Duration::from_mins(10)),
        skipped(&tracks[0], Duration::from_mins(20)),
    ];

    let chosen = ids(&Taste::new(&tracks, &history, now()).mixes(today()));

    assert_ne!(chosen, []);
    assert!(!chosen.contains(&tracks[0].id));
    Ok(())
}

#[test]
fn the_most_liked_artist_outranks_the_others() -> Result<(), IdError> {
    let tracks = library(ARTISTS, TRACKS_PER_ARTIST)?;
    let liked: Vec<Track> = tracks
        .iter()
        .map(|track| {
            let favorite = if track.artists.display.as_deref() == Some("Artist 07") {
                Favorite::Starred
            } else {
                Favorite::Unstarred
            };
            Track {
                favorite,
                ..track.clone()
            }
        })
        .collect();

    let taste = Taste::new(&liked, &[], now());

    assert!(likes_artist(&taste, "artist 07") > likes_artist(&taste, "artist 08"));
    Ok(())
}

#[test]
fn artists_sharing_a_song_or_played_in_a_row_go_together() -> Result<(), IdError> {
    let tracks = vec![
        by("duet", &["Ana", "Bo"])?,
        by("solo", &["Cy"])?,
        by("other", &["Dee"])?,
    ];
    let history = vec![
        finished(&tracks[1], Duration::from_mins(10)),
        finished(&tracks[2], Duration::from_secs(400)),
    ];

    let taste = Taste::new(&tracks, &history, now());

    assert!(are_tied(&taste, "Ana", "Bo"));
    assert!(are_tied(&taste, "Cy", "Dee"));
    assert!(!are_tied(&taste, "Ana", "Cy"));
    Ok(())
}

#[test]
fn on_repeat_holds_the_songs_played_well_at_least_twice() -> Result<(), IdError> {
    let tracks = library(2, 5)?;
    let mut history: Vec<Listen> = tracks[..5]
        .iter()
        .flat_map(|track| [finished(track, DAY), finished(track, DAY * 2)])
        .collect();
    history.push(finished(&tracks[0], DAY * 3));
    history.push(finished(&tracks[5], DAY));
    history.extend([skipped(&tracks[6], DAY), skipped(&tracks[6], DAY * 2)]);
    history.extend([
        finished(&tracks[7], DAY * 40),
        finished(&tracks[7], DAY * 41),
    ]);

    let repeated: Vec<TrackId> = Taste::new(&tracks, &history, now())
        .on_repeat()
        .into_iter()
        .map(|track| track.id)
        .collect();

    assert_eq!(repeated.len(), 5);
    assert_eq!(repeated.first(), Some(&tracks[0].id));
    assert!(tracks[..5].iter().all(|track| repeated.contains(&track.id)));
    Ok(())
}

#[test]
fn on_repeat_stays_empty_with_few_plays() -> Result<(), IdError> {
    let tracks = library(2, 5)?;
    let history: Vec<Listen> = tracks[..4]
        .iter()
        .flat_map(|track| [finished(track, DAY), finished(track, DAY * 2)])
        .collect();

    assert_eq!(Taste::new(&tracks, &history, now()).on_repeat(), []);
    Ok(())
}

#[test]
fn a_song_seeked_to_its_end_does_not_count_as_a_good_play() -> Result<(), IdError> {
    let tracks = library(1, 5)?;
    let history: Vec<Listen> = tracks
        .iter()
        .flat_map(|track| {
            let seeked = listen(track, DAY, Duration::from_secs(4), ListenEnd::Finished);
            [seeked.clone(), seeked]
        })
        .collect();

    assert_eq!(Taste::new(&tracks, &history, now()).on_repeat(), []);
    Ok(())
}
