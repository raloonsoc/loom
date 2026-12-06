use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use loom_domain::{MediaControlRequest, PlaybackState};
use zbus::blocking::connection;
use zbus::interface;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{ObjectPath, Value};

use super::artwork_url;
use super::mpris_state::{Continuity, MprisState, micros, seek_request};
use crate::{RequestSender, Track};

const BUS_NAME: &str = "org.mpris.MediaPlayer2.loom";
const OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";
const IDENTITY: &str = "Loom";
const PLAYBACK_RATE: f64 = 1.0;
const FULL_VOLUME: f64 = 1.0;

#[derive(Debug)]
pub(super) enum Update {
    Track(Track),
    Playback {
        state: PlaybackState,
        position: Duration,
    },
    Clear,
}

struct Root {
    identity: &'static str,
    can_quit: bool,
    can_raise: bool,
    has_track_list: bool,
    supported_uri_schemes: Vec<String>,
    supported_mime_types: Vec<String>,
}

#[interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    #[zbus(property)]
    fn can_quit(&self) -> bool {
        self.can_quit
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        self.can_raise
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        self.has_track_list
    }

    #[zbus(property)]
    fn identity(&self) -> &str {
        self.identity
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        self.supported_uri_schemes.clone()
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        self.supported_mime_types.clone()
    }
}

struct Player {
    state: MprisState,
    requests: RequestSender,
    rate: f64,
    volume: f64,
    can_control: bool,
}

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    fn next(&self) {
        self.requests.deliver(MediaControlRequest::Next);
    }

    fn previous(&self) {
        self.requests.deliver(MediaControlRequest::Previous);
    }

    fn pause(&self) {
        self.requests.deliver(MediaControlRequest::Pause);
    }

    fn play_pause(&self) {
        self.requests.deliver(MediaControlRequest::Toggle);
    }

    fn stop(&self) {
        self.requests.deliver(MediaControlRequest::Stop);
    }

    fn play(&self) {
        self.requests.deliver(MediaControlRequest::Play);
    }

    fn seek(&self, offset: i64) {
        if let Some(request) = seek_request(offset) {
            self.requests.deliver(request);
        }
    }

    fn set_position(&self, track_id: ObjectPath<'_>, position: i64) {
        let track_id = track_id.into_owned();
        if let Some(request) = self.state.position_request(track_id.as_str(), position) {
            self.requests.deliver(request);
        }
    }

    #[zbus(property)]
    fn playback_status(&self) -> &str {
        self.state.status()
    }

    #[zbus(property)]
    fn rate(&self) -> f64 {
        self.rate
    }

    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        self.rate
    }

    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        self.rate
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.volume
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<&'static str, Value<'_>> {
        metadata(&self.state)
    }

    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        micros(self.state.position(Instant::now()))
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        self.state.track().is_some()
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        self.state.track().is_some()
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        self.state.track().is_some()
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        self.state.track().is_some()
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        self.state.track().is_some()
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        self.can_control
    }

    #[zbus(signal)]
    async fn seeked(emitter: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;
}

fn metadata(state: &MprisState) -> HashMap<&'static str, Value<'static>> {
    let mut metadata = HashMap::new();
    if let Ok(track_id) = ObjectPath::try_from(state.track_id()) {
        metadata.insert("mpris:trackid", Value::from(track_id));
    }
    let Some(track) = state.track() else {
        return metadata;
    };
    metadata.insert("xesam:title", Value::from(track.title.clone()));
    if let Some(artist) = &track.artist {
        metadata.insert("xesam:artist", Value::from(vec![artist.clone()]));
    }
    if let Some(album) = &track.album {
        metadata.insert("xesam:album", Value::from(album.clone()));
    }
    if let Some(duration) = track.duration {
        metadata.insert("mpris:length", Value::from(micros(duration)));
    }
    if let Some(url) = track.artwork.as_deref().and_then(artwork_url) {
        metadata.insert("mpris:artUrl", Value::from(url));
    }
    metadata
}

pub(super) fn serve(requests: RequestSender, updates: &Receiver<Update>) -> zbus::Result<()> {
    let root = Root {
        identity: IDENTITY,
        can_quit: false,
        can_raise: false,
        has_track_list: false,
        supported_uri_schemes: Vec::new(),
        supported_mime_types: Vec::new(),
    };
    let player = Player {
        state: MprisState::new(Instant::now()),
        requests,
        rate: PLAYBACK_RATE,
        volume: FULL_VOLUME,
        can_control: true,
    };
    let connection = connection::Builder::session()?
        .name(BUS_NAME)?
        .serve_at(OBJECT_PATH, root)?
        .serve_at(OBJECT_PATH, player)?
        .build()?;
    let player = connection
        .object_server()
        .interface::<_, Player>(OBJECT_PATH)?;
    let emitter = player.signal_emitter();
    for update in updates {
        let now = Instant::now();
        match update {
            Update::Track(track) => {
                player.get_mut().state.set_track(track, now);
                report(zbus::block_on(player.get().metadata_changed(emitter)));
            }
            Update::Playback { state, position } => {
                let continuity = player.get_mut().state.set_playback(state, position, now);
                report(zbus::block_on(
                    player.get().playback_status_changed(emitter),
                ));
                if continuity == Continuity::Jumped {
                    report(zbus::block_on(Player::seeked(emitter, micros(position))));
                }
            }
            Update::Clear => {
                player.get_mut().state.clear(now);
                report(zbus::block_on(player.get().metadata_changed(emitter)));
                report(zbus::block_on(
                    player.get().playback_status_changed(emitter),
                ));
            }
        }
    }
    Ok(())
}

fn report(result: zbus::Result<()>) {
    if let Err(error) = result {
        tracing::warn!(%error, "could not notify MPRIS clients");
    }
}
