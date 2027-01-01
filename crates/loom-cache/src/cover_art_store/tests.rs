use std::error::Error;
use std::fs::{self, File};
use std::io::{self, Cursor, Read};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use loom_domain::{CoverArtId, ServerId};

use super::{CHECK_INTERVAL, CoverArtStore, CoverKey, Freshness, PARTIAL_EXTENSION, StoredCover};
use crate::test_support::TemporaryDirectory;

const COVER: &str = "al-1";
const FIRST_SERVER: &str = "server-1";
const SECOND_SERVER: &str = "server-2";
const ARTWORK: &[u8] = b"complete artwork";
const NEWER_ARTWORK: &[u8] = b"newer artwork";
const SMALL_CAPACITY: u64 = 40;
const COVER_SIZE: usize = 16;
const EVICTION_COVERS: [&str; 3] = ["al-1", "al-2", "al-3"];
const SMALL_SIDE: u32 = 400;
const LARGE_SIDE: u32 = 1200;

type TestResult = Result<(), Box<dyn Error>>;

struct FailingHalfway {
    sent: bool,
}

impl Read for FailingHalfway {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.sent {
            return Err(io::Error::other("connection dropped"));
        }
        self.sent = true;
        let half = &ARTWORK[..ARTWORK.len() / 2];
        buffer[..half.len()].copy_from_slice(half);
        Ok(half.len())
    }
}

fn failing_halfway() -> FailingHalfway {
    FailingHalfway { sent: false }
}

fn key(server: &str, cover: &str) -> Result<CoverKey, Box<dyn Error>> {
    Ok(CoverKey {
        server: ServerId::try_from(server)?,
        cover: CoverArtId::try_from(cover)?,
        side: NonZeroU32::new(SMALL_SIDE).ok_or("the side is not zero")?,
    })
}

fn checked(bytes: &[u8]) -> StoredCover {
    StoredCover {
        bytes: bytes.to_vec(),
        freshness: Freshness::Checked,
    }
}

fn age(store: &CoverArtStore, key: &CoverKey, age: Duration) -> TestResult {
    let date = SystemTime::now()
        .checked_sub(age)
        .ok_or("the date is valid")?;
    File::options()
        .write(true)
        .open(store.path_for(key))?
        .set_modified(date)?;
    Ok(())
}

fn files_under(directory: &TemporaryDirectory) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(&directory.path)? {
        let path = entry?.path();
        if path.is_dir() {
            for entry in fs::read_dir(path)? {
                files.push(entry?.path());
            }
        } else {
            files.push(path);
        }
    }
    Ok(files)
}

#[test]
fn servers_and_sizes_do_not_share_a_cover() -> TestResult {
    let directory = TemporaryDirectory::new();
    let store = CoverArtStore::new(directory.path.clone());
    let small = key(FIRST_SERVER, COVER)?;
    let large = CoverKey {
        side: NonZeroU32::new(LARGE_SIDE).ok_or("the side is not zero")?,
        ..small.clone()
    };
    let elsewhere = key(SECOND_SERVER, COVER)?;

    store.store(&small, ARTWORK)?;

    assert!(store.contains(&small));
    assert!(!store.contains(&large));
    assert!(!store.contains(&elsewhere));
    Ok(())
}

#[test]
fn a_cover_is_there_when_loom_opens_again() -> TestResult {
    let directory = TemporaryDirectory::new();
    let cover = key(FIRST_SERVER, COVER)?;
    let stored = CoverArtStore::new(directory.path.clone()).store(&cover, ARTWORK)?;

    let store = CoverArtStore::new(directory.path.clone());
    store.list();

    assert_eq!(stored, Some(store.path_for(&cover)));
    assert!(store.contains(&cover));
    assert_eq!(store.read(&cover)?, Some(checked(ARTWORK)));
    Ok(())
}

#[test]
fn a_cover_is_checked_once_a_day() -> TestResult {
    let directory = TemporaryDirectory::new();
    let cover = key(FIRST_SERVER, COVER)?;
    let before = CoverArtStore::new(directory.path.clone());
    before.store(&cover, ARTWORK)?;
    age(&before, &cover, CHECK_INTERVAL)?;

    let store = CoverArtStore::new(directory.path.clone());
    assert_eq!(store.freshness(&cover), Some(Freshness::Due));
    store.confirm(&cover)?;
    assert_eq!(store.freshness(&cover), Some(Freshness::Checked));

    let again = CoverArtStore::new(directory.path.clone());
    assert_eq!(again.freshness(&cover), Some(Freshness::Checked));
    Ok(())
}

#[test]
fn a_cover_deleted_by_hand_is_not_there() -> TestResult {
    let directory = TemporaryDirectory::new();
    let store = CoverArtStore::new(directory.path.clone());
    let cover = key(FIRST_SERVER, COVER)?;
    store.store(&cover, ARTWORK)?;
    fs::remove_file(store.path_for(&cover))?;

    assert_eq!(store.read(&cover)?, None);
    assert!(!store.contains(&cover));
    Ok(())
}

#[test]
fn a_discarded_cover_leaves_nothing() -> TestResult {
    let directory = TemporaryDirectory::new();
    let store = CoverArtStore::new(directory.path.clone());
    let cover = key(FIRST_SERVER, COVER)?;
    store.store(&cover, ARTWORK)?;

    store.discard(&cover);

    assert!(!store.contains(&cover));
    assert_eq!(files_under(&directory)?, Vec::<PathBuf>::new());
    Ok(())
}

#[test]
fn signing_out_deletes_the_covers_and_a_late_one_does_not_come_back() -> TestResult {
    let directory = TemporaryDirectory::new();
    let store = CoverArtStore::new(directory.path.clone());
    let gone = key(FIRST_SERVER, COVER)?;
    let stays = key(SECOND_SERVER, COVER)?;
    store.store(&gone, ARTWORK)?;
    store.store(&stays, NEWER_ARTWORK)?;

    store.forget(&gone.server)?;

    assert_eq!(store.store(&gone, ARTWORK)?, None);
    assert!(!store.contains(&gone));
    assert_eq!(files_under(&directory)?, [store.path_for(&stays)]);
    Ok(())
}

#[test]
fn a_failed_write_never_leaves_a_partial_file() -> TestResult {
    let directory = TemporaryDirectory::new();
    let store = CoverArtStore::new(directory.path.clone());
    let cover = key(FIRST_SERVER, COVER)?;

    assert!(store.store(&cover, failing_halfway()).is_err());

    assert!(!store.contains(&cover));
    assert_eq!(files_under(&directory)?, Vec::<PathBuf>::new());
    Ok(())
}

#[test]
fn a_failed_overwrite_keeps_the_previous_complete_artwork() -> TestResult {
    let directory = TemporaryDirectory::new();
    let store = CoverArtStore::new(directory.path.clone());
    let cover = key(FIRST_SERVER, COVER)?;
    store.store(&cover, ARTWORK)?;

    assert!(store.store(&cover, failing_halfway()).is_err());

    assert_eq!(store.read(&cover)?, Some(checked(ARTWORK)));
    Ok(())
}

#[test]
fn the_covers_not_seen_for_longest_make_room() -> TestResult {
    let directory = TemporaryDirectory::new();
    let covers = EVICTION_COVERS
        .into_iter()
        .map(|cover| key(FIRST_SERVER, cover))
        .collect::<Result<Vec<_>, _>>()?;
    let artwork = || Cursor::new(vec![0; COVER_SIZE]);
    let before = CoverArtStore::new(directory.path.clone());
    before.store(&covers[0], artwork())?;
    before.store(&covers[1], artwork())?;
    age(&before, &covers[0], CHECK_INTERVAL)?;
    age(&before, &covers[1], 2 * CHECK_INTERVAL)?;

    let store = CoverArtStore::with_capacity(directory.path.clone(), SMALL_CAPACITY);
    store.store(&covers[2], artwork())?;

    let kept: Vec<bool> = covers
        .iter()
        .map(|cover| store.path_for(cover).exists())
        .collect();
    assert_eq!(kept, [true, false, true]);
    Ok(())
}

#[test]
fn the_files_of_an_earlier_version_and_unfinished_ones_are_cleaned() -> TestResult {
    let directory = TemporaryDirectory::new();
    let cover = key(FIRST_SERVER, COVER)?;
    let before = CoverArtStore::new(directory.path.clone());
    before.store(&cover, ARTWORK)?;
    let earlier = blake3::hash(ARTWORK).to_hex();
    fs::write(directory.path.join(earlier.as_str()), ARTWORK)?;
    fs::write(
        before.path_for(&cover).with_extension(PARTIAL_EXTENSION),
        ARTWORK,
    )?;
    let foreign = directory.path.join("notes.txt");
    fs::write(&foreign, ARTWORK)?;

    CoverArtStore::new(directory.path.clone()).list();

    let mut left = files_under(&directory)?;
    left.sort();
    let mut expected = [foreign, before.path_for(&cover)];
    expected.sort();
    assert_eq!(left, expected);
    Ok(())
}
