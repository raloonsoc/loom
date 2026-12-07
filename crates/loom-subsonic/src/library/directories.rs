use loom_domain::{DirectoryId, Folder, FolderContents, Track};
use serde::Deserialize;

use super::{SongPayload, WireId};
use crate::SubsonicError;

#[derive(Debug, Deserialize)]
pub(crate) struct IndexesPayload {
    indexes: Option<Indexes>,
}

#[derive(Debug, Deserialize)]
struct Indexes {
    #[serde(default)]
    index: Vec<Index>,
    #[serde(default)]
    child: Vec<ChildPayload>,
}

#[derive(Debug, Deserialize)]
struct Index {
    #[serde(default)]
    artist: Vec<IndexEntry>,
}

#[derive(Debug, Deserialize)]
struct IndexEntry {
    id: WireId,
    name: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct DirectoryPayload {
    directory: Directory,
}

#[derive(Debug, Deserialize)]
struct Directory {
    #[serde(default)]
    child: Vec<ChildPayload>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChildPayload {
    #[serde(default)]
    is_dir: bool,
    #[serde(flatten)]
    song: SongPayload,
}

impl IndexesPayload {
    pub(crate) fn into_contents(self) -> Result<FolderContents, SubsonicError> {
        let Some(Indexes { index, child }) = self.indexes else {
            return Ok(FolderContents::default());
        };
        let mut contents = contents(child)?;
        let indexed = index
            .into_iter()
            .flat_map(|index| index.artist)
            .map(|entry| {
                Ok(Folder {
                    id: DirectoryId::try_from(String::from(entry.id))?,
                    name: entry.name,
                })
            })
            .collect::<Result<Vec<_>, SubsonicError>>()?;
        contents.folders.splice(0..0, indexed);
        Ok(contents)
    }
}

impl DirectoryPayload {
    pub(crate) fn into_contents(self) -> Result<FolderContents, SubsonicError> {
        contents(self.directory.child)
    }
}

fn contents(children: Vec<ChildPayload>) -> Result<FolderContents, SubsonicError> {
    children
        .into_iter()
        .try_fold(FolderContents::default(), |mut contents, child| {
            if child.is_dir {
                contents.folders.push(Folder {
                    id: DirectoryId::try_from(child.song.id)?,
                    name: child.song.title,
                });
            } else {
                contents.tracks.push(Track::try_from(child.song)?);
            }
            Ok(contents)
        })
}

#[cfg(test)]
mod tests {
    use loom_domain::FolderContents;

    use super::{DirectoryPayload, IndexesPayload};
    use crate::{SubsonicError, parse_response};

    const INDEXES: &str = include_str!("../../tests/fixtures/navidrome_get_indexes.json");
    const DIRECTORY: &str = include_str!("../../tests/fixtures/navidrome_get_music_directory.json");
    const WITHOUT_INDEXES: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1"}}"#;

    fn names(contents: &FolderContents) -> (Vec<&str>, Vec<&str>) {
        (
            contents
                .folders
                .iter()
                .map(|folder| folder.name.as_str())
                .collect(),
            contents
                .tracks
                .iter()
                .map(|track| track.title.as_str())
                .collect(),
        )
    }

    #[test]
    fn lists_the_top_folders_of_every_index_and_loose_root_tracks() -> Result<(), SubsonicError> {
        let contents = parse_response::<IndexesPayload>(INDEXES)?.into_contents()?;

        assert_eq!(
            names(&contents),
            (vec!["Beach House", "Joni Mitchell"], vec!["Loose Track"])
        );

        Ok(())
    }

    #[test]
    fn splits_a_directory_into_subfolders_and_tracks_in_server_order() -> Result<(), SubsonicError>
    {
        let contents = parse_response::<DirectoryPayload>(DIRECTORY)?.into_contents()?;

        assert_eq!(
            names(&contents),
            (vec!["Blue", "Court and Spark"], vec!["Intro", "Outro"])
        );
        assert_eq!(
            contents.folders.first().map(|folder| folder.id.as_ref()),
            Some("dir-blue")
        );

        Ok(())
    }

    #[test]
    fn a_server_without_indexes_has_an_empty_root() -> Result<(), SubsonicError> {
        let contents = parse_response::<IndexesPayload>(WITHOUT_INDEXES)?.into_contents()?;

        assert_eq!(contents, FolderContents::default());

        Ok(())
    }
}
