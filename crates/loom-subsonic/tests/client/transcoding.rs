use std::error::Error;
use std::time::Duration;

use loom_domain::{AudioCodec, Bitrate, StreamFormat, StreamQuality, TrackId};
use loom_subsonic::{SubsonicClient, TranscodePlan, TranscodeRequest};
use mockito::{Matcher, Mock, ServerGuard};
use serde_json::Value;

use crate::support::{PING_PATH, common_query_matchers, credentials, query_param, server_url};

const EXTENSIONS_PATH: &str = "/rest/getOpenSubsonicExtensions";
const DECISION_PATH: &str = "/rest/getTranscodeDecision";
const TRACK_ID: &str = "tr-42";
const TRANSCODE_PARAMS: &str = "eyJmIjoibXAzIn0.c2ln-_";
const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const NAVIDROME_PING_OK: &str = include_str!("../fixtures/navidrome_ping_ok.json");
const EXTENSIONS_WITH_TRANSCODING: &str =
    include_str!("../fixtures/navidrome_open_subsonic_extensions_transcoding.json");
const EXTENSIONS_WITHOUT_TRANSCODING: &str =
    include_str!("../fixtures/navidrome_open_subsonic_extensions.json");
const TRANSCODE: &str = include_str!("../fixtures/navidrome_get_transcode_decision.json");
const DIRECT_PLAY: &str = include_str!("../fixtures/navidrome_get_transcode_decision_direct.json");
const UNPLAYABLE: &str =
    include_str!("../fixtures/navidrome_get_transcode_decision_unplayable.json");
const DECODABLE: [AudioCodec; 2] = [AudioCodec::Mp3, AudioCodec::Flac];
const SEEK_TARGET: Duration = Duration::from_secs(120);

fn capped(format: StreamFormat) -> StreamQuality {
    StreamQuality::Capped {
        bitrate: Bitrate::KBPS_128,
        format,
    }
}

fn open_subsonic_client(
    server: &mut ServerGuard,
    extensions: &str,
) -> Result<SubsonicClient, Box<dyn Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(NAVIDROME_PING_OK)
        .create();
    server
        .mock("GET", EXTENSIONS_PATH)
        .match_query(common_query_matchers())
        .with_body(extensions)
        .create();
    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

fn decision(server: &mut ServerGuard, body: &str) -> Mock {
    server
        .mock("POST", DECISION_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("mediaId".into(), TRACK_ID.into()),
            Matcher::UrlEncoded("mediaType".into(), "song".into()),
        ]))
        .match_header("content-type", Matcher::Regex("application/json".into()))
        .with_body(body)
        .expect(1)
        .create()
}

fn codec_names(values: &Value) -> Vec<&str> {
    values
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

fn declared_codecs(body: &Value) -> Vec<&str> {
    let direct = body["directPlayProfiles"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|profile| codec_names(&profile["audioCodecs"]));
    let transcoded = body["transcodingProfiles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|profile| profile["audioCodec"].as_str());
    direct.chain(transcoded).collect()
}

fn plan(
    client: &SubsonicClient,
    quality: StreamQuality,
    offset: Option<Duration>,
) -> Result<Option<TranscodePlan>, Box<dyn Error>> {
    let request = TranscodeRequest {
        quality,
        decodable: &DECODABLE,
        offset,
    };
    Ok(client.transcode_plan(&TrackId::try_from(TRACK_ID)?, &request)?)
}

#[test]
fn a_server_without_the_extension_never_receives_a_decision_request() -> Result<(), Box<dyn Error>>
{
    let mut server = mockito::Server::new();
    let client = open_subsonic_client(&mut server, EXTENSIONS_WITHOUT_TRANSCODING)?;
    let decision = server
        .mock("POST", DECISION_PATH)
        .match_query(Matcher::Any)
        .expect(0)
        .create();

    let plan = plan(&client, capped(StreamFormat::Mp3), None)?;

    assert_eq!(plan, None);
    decision.assert();

    Ok(())
}

#[test]
fn a_classic_server_never_receives_a_decision_request() -> Result<(), Box<dyn Error>> {
    let mut server = mockito::Server::new();
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();
    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    let decision = server
        .mock("POST", DECISION_PATH)
        .match_query(Matcher::Any)
        .expect(0)
        .create();

    assert_eq!(plan(&client, StreamQuality::Original, None)?, None);
    decision.assert();

    Ok(())
}

#[test]
fn declares_only_the_codecs_loom_decodes() -> Result<(), Box<dyn Error>> {
    let mut server = mockito::Server::new();
    let client = open_subsonic_client(&mut server, EXTENSIONS_WITH_TRANSCODING)?;
    let decision = server
        .mock("POST", DECISION_PATH)
        .match_query(Matcher::Any)
        .match_request(|request| {
            let Some(body) = request
                .body()
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
            else {
                return false;
            };
            let declared = declared_codecs(&body);
            !declared.is_empty()
                && declared
                    .iter()
                    .all(|codec| DECODABLE.iter().any(|known| known.name() == *codec))
        })
        .with_body(TRANSCODE)
        .expect(1)
        .create();

    plan(&client, capped(StreamFormat::Opus), None)?;

    decision.assert();

    Ok(())
}

#[test]
fn caps_the_bitrate_and_prefers_the_chosen_format() -> Result<(), Box<dyn Error>> {
    let mut server = mockito::Server::new();
    let client = open_subsonic_client(&mut server, EXTENSIONS_WITH_TRANSCODING)?;
    let decision = server
        .mock("POST", DECISION_PATH)
        .match_query(Matcher::Any)
        .match_body(Matcher::PartialJsonString(
            r#"{"maxAudioBitrate":128000,"maxTranscodingAudioBitrate":128000,"transcodingProfiles":[{"container":"mp3","audioCodec":"mp3","protocol":"http"}]}"#
                .into(),
        ))
        .with_body(TRANSCODE)
        .expect(1)
        .create();

    plan(&client, capped(StreamFormat::Mp3), None)?;

    decision.assert();

    Ok(())
}

#[test]
fn streams_the_transcode_the_server_chose_from_the_seek_offset() -> Result<(), Box<dyn Error>> {
    let mut server = mockito::Server::new();
    let client = open_subsonic_client(&mut server, EXTENSIONS_WITH_TRANSCODING)?;
    let decision = decision(&mut server, TRANSCODE);

    let plan = plan(&client, capped(StreamFormat::Mp3), Some(SEEK_TARGET))?;

    let Some(TranscodePlan::Transcode { url, offset }) = plan else {
        return Err(format!("expected a transcode, got {plan:?}").into());
    };
    let exposed = url.expose();
    assert!(exposed.contains("/rest/getTranscodeStream?"));
    assert_eq!(query_param(&exposed, "mediaId"), Some(TRACK_ID));
    assert_eq!(query_param(&exposed, "mediaType"), Some("song"));
    assert_eq!(
        query_param(&exposed, "transcodeParams"),
        Some(TRANSCODE_PARAMS)
    );
    assert_eq!(query_param(&exposed, "offset"), Some("120"));
    assert_eq!(offset, Some(SEEK_TARGET));
    decision.assert();

    Ok(())
}

#[test]
fn plays_the_original_file_when_the_server_allows_direct_play() -> Result<(), Box<dyn Error>> {
    let mut server = mockito::Server::new();
    let client = open_subsonic_client(&mut server, EXTENSIONS_WITH_TRANSCODING)?;
    let decision = decision(&mut server, DIRECT_PLAY);

    let plan = plan(&client, StreamQuality::Original, Some(SEEK_TARGET))?;

    let Some(TranscodePlan::DirectPlay(url)) = plan else {
        return Err(format!("expected direct play, got {plan:?}").into());
    };
    let exposed = url.expose();
    assert!(exposed.contains("/rest/stream?"));
    assert_eq!(query_param(&exposed, "format"), Some("raw"));
    decision.assert();

    Ok(())
}

#[test]
fn reports_a_track_the_server_can_neither_send_nor_transcode() -> Result<(), Box<dyn Error>> {
    let mut server = mockito::Server::new();
    let client = open_subsonic_client(&mut server, EXTENSIONS_WITH_TRANSCODING)?;
    let decision = decision(&mut server, UNPLAYABLE);

    assert_eq!(
        plan(&client, capped(StreamFormat::Mp3), None)?,
        Some(TranscodePlan::Unplayable)
    );
    decision.assert();

    Ok(())
}
