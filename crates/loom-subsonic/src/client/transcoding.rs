use std::time::Duration;

use loom_domain::{
    AudioCodec, AuthenticatedUrl, OpenSubsonicExtension, StreamFormat, StreamQuality, TrackId,
};
use serde::{Deserialize, Serialize};

use super::{CLIENT_NAME, SubsonicClient};
use crate::SubsonicError;

const DECISION_ENDPOINT: &str = "getTranscodeDecision";
const STREAM_ENDPOINT: &str = "getTranscodeStream";
const MEDIA_ID_PARAM: &str = "mediaId";
const MEDIA_TYPE_PARAM: &str = "mediaType";
const TRANSCODE_PARAMS_PARAM: &str = "transcodeParams";
const OFFSET_PARAM: &str = "offset";
const SONG_MEDIA_TYPE: &str = "song";
const HTTP_PROTOCOL: &str = "http";
const BITS_PER_KILOBIT: u32 = 1_000;
const NO_LIMIT: u32 = 0;
const PREFERRED_FORMATS: [StreamFormat; 2] = [StreamFormat::Opus, StreamFormat::Mp3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranscodeRequest<'a> {
    pub quality: StreamQuality,
    pub decodable: &'a [AudioCodec],
    pub offset: Option<Duration>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranscodePlan {
    DirectPlay(AuthenticatedUrl),
    Transcode {
        url: AuthenticatedUrl,
        offset: Option<Duration>,
    },
    Unplayable,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ClientInfo<'a> {
    name: &'a str,
    platform: &'a str,
    max_audio_bitrate: u32,
    max_transcoding_audio_bitrate: u32,
    direct_play_profiles: [DirectPlayProfile<'a>; 1],
    transcoding_profiles: Vec<TranscodingProfile>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DirectPlayProfile<'a> {
    containers: [&'a str; 0],
    audio_codecs: Vec<&'a str>,
    protocols: [&'a str; 1],
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TranscodingProfile {
    container: &'static str,
    audio_codec: &'static str,
    protocol: &'static str,
}

impl From<StreamFormat> for TranscodingProfile {
    fn from(format: StreamFormat) -> Self {
        let container = match format {
            StreamFormat::Mp3 => "mp3",
            StreamFormat::Opus => "ogg",
        };
        Self {
            container,
            audio_codec: format.codec().name(),
            protocol: HTTP_PROTOCOL,
        }
    }
}

impl<'a> From<&TranscodeRequest<'a>> for ClientInfo<'a> {
    fn from(request: &TranscodeRequest<'a>) -> Self {
        let max_bitrate = request.quality.bitrate().map_or(NO_LIMIT, |bitrate| {
            bitrate.kbps().saturating_mul(BITS_PER_KILOBIT)
        });
        let mut formats = Vec::new();
        for format in request
            .quality
            .format()
            .into_iter()
            .chain(PREFERRED_FORMATS)
        {
            if request.decodable.contains(&format.codec()) && !formats.contains(&format) {
                formats.push(format);
            }
        }
        Self {
            name: CLIENT_NAME,
            platform: std::env::consts::OS,
            max_audio_bitrate: max_bitrate,
            max_transcoding_audio_bitrate: max_bitrate,
            direct_play_profiles: [DirectPlayProfile {
                containers: [],
                audio_codecs: request.decodable.iter().map(|codec| codec.name()).collect(),
                protocols: [HTTP_PROTOCOL],
            }],
            transcoding_profiles: formats.into_iter().map(TranscodingProfile::from).collect(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DecisionPayload {
    transcode_decision: Decision,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Decision {
    can_direct_play: bool,
    can_transcode: bool,
    transcode_params: Option<String>,
    error_reason: Option<String>,
}

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the decision request fails or the server
    /// reports an error response.
    #[tracing::instrument(skip_all, fields(track_id = %id))]
    pub fn transcode_plan(
        &self,
        id: &TrackId,
        request: &TranscodeRequest<'_>,
    ) -> Result<Option<TranscodePlan>, SubsonicError> {
        if !self
            .capabilities()
            .supports(OpenSubsonicExtension::Transcoding)
        {
            return Ok(None);
        }
        let payload: DecisionPayload = self.post_json(
            DECISION_ENDPOINT,
            &[
                (MEDIA_ID_PARAM, id.as_ref()),
                (MEDIA_TYPE_PARAM, SONG_MEDIA_TYPE),
            ],
            &ClientInfo::from(request),
        )?;
        let decision = payload.transcode_decision;
        if decision.can_direct_play {
            return self
                .stream_url(id, StreamQuality::Original)
                .map(|url| Some(TranscodePlan::DirectPlay(url)));
        }
        let Some(params) = decision.transcode_params.filter(|_| decision.can_transcode) else {
            tracing::warn!(reason = ?decision.error_reason, "the server cannot play this track");
            return Ok(Some(TranscodePlan::Unplayable));
        };
        let offset = request
            .offset
            .map(|offset| Duration::from_secs(offset.as_secs()));
        self.transcode_stream_url(id, &params, offset)
            .map(|url| Some(TranscodePlan::Transcode { url, offset }))
    }

    fn transcode_stream_url(
        &self,
        id: &TrackId,
        params: &str,
        offset: Option<Duration>,
    ) -> Result<AuthenticatedUrl, SubsonicError> {
        let offset = offset.map(|offset| offset.as_secs().to_string());
        let mut parameters = vec![
            (MEDIA_ID_PARAM, id.as_ref()),
            (MEDIA_TYPE_PARAM, SONG_MEDIA_TYPE),
            (TRANSCODE_PARAMS_PARAM, params),
        ];
        if let Some(offset) = offset.as_deref() {
            parameters.push((OFFSET_PARAM, offset));
        }
        self.authenticated_url(STREAM_ENDPOINT, &parameters)
    }
}
