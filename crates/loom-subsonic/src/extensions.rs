use loom_domain::ServerCapabilities;
use serde::Deserialize;

#[derive(Deserialize)]
pub(crate) struct ExtensionsPayload {
    #[serde(rename = "openSubsonicExtensions", default)]
    extensions: Vec<ExtensionPayload>,
}

#[derive(Deserialize)]
struct ExtensionPayload {
    name: String,
}

impl ExtensionsPayload {
    pub(crate) fn into_capabilities(self) -> ServerCapabilities {
        self.extensions
            .into_iter()
            .filter_map(|ExtensionPayload { name }| {
                name.parse()
                    .inspect_err(|_| {
                        tracing::debug!(
                            extension = %name,
                            "ignoring unknown OpenSubsonic extension"
                        );
                    })
                    .ok()
            })
            .collect()
    }
}
