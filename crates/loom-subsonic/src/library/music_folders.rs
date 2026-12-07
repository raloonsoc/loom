use loom_domain::{MusicFolder, MusicFolderId};
use serde::Deserialize;

use super::WireId;
use crate::SubsonicError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MusicFoldersPayload {
    music_folders: Option<MusicFolders>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MusicFolders {
    #[serde(default)]
    music_folder: Vec<MusicFolderPayload>,
}

#[derive(Debug, Deserialize)]
struct MusicFolderPayload {
    id: WireId,
    name: Option<String>,
}

impl MusicFoldersPayload {
    pub(crate) fn into_folders(self) -> Result<Vec<MusicFolder>, SubsonicError> {
        self.music_folders
            .into_iter()
            .flat_map(|folders| folders.music_folder)
            .map(MusicFolder::try_from)
            .collect()
    }
}

impl TryFrom<MusicFolderPayload> for MusicFolder {
    type Error = SubsonicError;

    fn try_from(payload: MusicFolderPayload) -> Result<Self, Self::Error> {
        let id = MusicFolderId::try_from(String::from(payload.id))?;
        let name = payload.name.unwrap_or_else(|| id.to_string());
        Ok(Self { id, name })
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::MusicFolder;

    use super::MusicFoldersPayload;
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str = include_str!("../../tests/fixtures/navidrome_get_music_folders.json");
    const GONIC_EMPTY: &str =
        include_str!("../../tests/fixtures/gonic_get_music_folders_empty.json");
    const TEXT_IDS: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","musicFolders":{"musicFolder":[{"id":"lib-a"}]}}}"#;

    fn parse(fixture: &str) -> Result<Vec<MusicFolder>, SubsonicError> {
        parse_response::<MusicFoldersPayload>(fixture)?.into_folders()
    }

    #[test]
    fn reads_numeric_folder_ids_and_names_from_navidrome() -> Result<(), SubsonicError> {
        let folders = parse(NAVIDROME)?;

        let named = folders
            .iter()
            .map(|folder| (folder.id.as_ref(), folder.name.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(named, [("1", "Music"), ("2", "Audiobooks")]);

        Ok(())
    }

    #[test]
    fn a_server_without_folders_lists_none() -> Result<(), SubsonicError> {
        assert_eq!(parse(GONIC_EMPTY)?, Vec::new());

        Ok(())
    }

    #[test]
    fn names_an_unnamed_folder_after_its_id() -> Result<(), SubsonicError> {
        let folders = parse(TEXT_IDS)?;

        assert_eq!(
            folders.first().map(|folder| folder.name.as_str()),
            Some("lib-a")
        );

        Ok(())
    }
}
