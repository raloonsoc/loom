use loom_domain::{OpenSubsonicExtension, ServerCapabilities};
use serde::Deserialize;

const WORD_TIMED_LYRICS_VERSION: u32 = 2;

#[derive(Deserialize)]
pub(crate) struct ExtensionsPayload {
    #[serde(rename = "openSubsonicExtensions", default)]
    extensions: Vec<ExtensionPayload>,
}

#[derive(Deserialize)]
struct ExtensionPayload {
    name: String,
    #[serde(default)]
    versions: Vec<u32>,
}

impl ExtensionPayload {
    fn unlocks(&self, extension: OpenSubsonicExtension) -> Option<OpenSubsonicExtension> {
        (extension == OpenSubsonicExtension::SongLyrics
            && self.versions.contains(&WORD_TIMED_LYRICS_VERSION))
        .then_some(OpenSubsonicExtension::WordTimedLyrics)
    }
}

impl ExtensionsPayload {
    pub(crate) fn into_capabilities(self) -> ServerCapabilities {
        self.extensions
            .into_iter()
            .filter_map(|payload| {
                let extension = payload
                    .name
                    .parse()
                    .inspect_err(|_| {
                        tracing::debug!(
                            extension = %payload.name,
                            "ignoring unknown OpenSubsonic extension"
                        );
                    })
                    .ok()?;
                Some([Some(extension), payload.unlocks(extension)])
            })
            .flatten()
            .flatten()
            .collect()
    }
}
