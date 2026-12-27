use std::time::{Duration, Instant};

use loom_domain::{
    Advance, AuthenticatedUrl, DecodedFormat, OutputRoute, PlaybackEvent, SpatialAudio,
    SpatialContainer, StreamHealth, StreamQuality, Surround, SurroundKind, Track,
};

use super::{Current, NativeVoice, Voice, Worker};
use crate::{
    AudioOutput, LoadId, NativePhase, NativeRequest, NativeStatus,
    engine::state::{Input, State},
};

const ROUTE_CHECK_INTERVAL: Duration = Duration::from_secs(1);
const FULL_AMPLITUDE: f32 = 1.0;
const STEREO_CHANNELS: u8 = 2;

pub(super) struct NativePlan {
    container: SpatialContainer,
    url: AuthenticatedUrl,
    route: OutputRoute,
}

impl NativeVoice {
    pub(super) fn opening() -> Self {
        Self {
            opening_since: Some(Instant::now()),
            surround: None,
            device: None,
            route_checked: Instant::now(),
        }
    }
}

impl<O: AudioOutput> Worker<O> {
    pub(super) fn native_plan(&self, track: &Track) -> Option<NativePlan> {
        if self.native.is_none()
            || self.refused.as_ref() == Some(&track.id)
            || self.quality != StreamQuality::Original
            || self.spatial_audio == SpatialAudio::Off
            || track.is_live()
        {
            return None;
        }
        let container = track.format.spatial_container()?;
        let route = self.output.route();
        if !self.spatial_audio.allows(&route) {
            return None;
        }
        let url = self.source.original(track)?;
        Some(NativePlan {
            container,
            url,
            route,
        })
    }

    pub(super) fn native_amplitude(&self) -> f32 {
        (self.volume.gain() * self.normalized_amplitude()).min(FULL_AMPLITUDE)
    }

    pub(super) fn launch_native(&mut self, mut current: Current, plan: NativePlan) {
        self.output.stop();
        let in_place = self
            .current
            .as_ref()
            .is_some_and(|playing| playing.is_native() && playing.track == current.track);
        let load = LoadId(current.generation.0);
        let amplitude = self.native_amplitude();
        let position = current.base;
        let device = plan.route.device;
        if let Voice::Native(voice) = &mut current.voice {
            voice.device.clone_from(&device);
        }
        self.current = Some(current);
        let playing = self.wants_native_playing();
        let Some(native) = self.native.as_mut() else {
            return;
        };
        if in_place {
            native.set_output(device);
            native.set_amplitude(amplitude);
            native.seek(load, position);
        } else {
            native.load(NativeRequest {
                load,
                url: plan.url,
                container: plan.container,
                position,
                amplitude,
                device,
            });
        }
        native.set_playing(playing);
    }

    pub(super) fn wants_native_playing(&self) -> bool {
        matches!(self.state, State::Playing | State::Buffering)
    }

    pub(super) fn silence_native(&mut self) {
        if self.current.as_ref().is_some_and(Current::is_native)
            && let Some(native) = self.native.as_mut()
        {
            native.stop();
        }
    }

    pub(super) fn tick_native(&mut self, now: Instant) {
        let Some(status) = self.native.as_mut().map(|native| native.status()) else {
            return;
        };
        let Some(current) = &self.current else {
            return;
        };
        let Voice::Native(voice) = &current.voice else {
            return;
        };
        let opening_since = voice.opening_since;
        let fresh = status.load == LoadId(current.generation.0);
        if fresh && status.phase == NativePhase::Failed {
            self.fall_back("the system player failed");
            return;
        }
        if !fresh || status.phase == NativePhase::Opening {
            if opening_since.is_some_and(|since| {
                now.saturating_duration_since(since) >= self.timing.native_open_timeout
            }) {
                self.fall_back("the system player did not open the song in time");
                return;
            }
            self.tick_loading(now);
            return;
        }
        if opening_since.is_some() {
            self.native_ready(status);
        } else {
            self.native_format_changed(status);
        }
        self.follow_native(status, now);
        self.follow_route(now);
    }

    fn native_ready(&mut self, status: NativeStatus) {
        let Some(current) = self.current.as_mut() else {
            return;
        };
        if let Voice::Native(voice) = &mut current.voice {
            voice.opening_since = None;
            voice.surround = status.surround;
        }
        let format = self.native_format(status);
        self.became_ready(status.position, format);
    }

    fn native_format_changed(&mut self, status: NativeStatus) {
        let Some(current) = self.current.as_mut() else {
            return;
        };
        let Voice::Native(voice) = &mut current.voice else {
            return;
        };
        if voice.surround == status.surround {
            return;
        }
        voice.surround = status.surround;
        let track = current.track.clone();
        let format = self.native_format(status);
        self.events
            .publish(PlaybackEvent::StreamFormat { track, format });
    }

    fn follow_native(&mut self, status: NativeStatus, now: Instant) {
        if !matches!(
            self.state,
            State::Playing | State::Buffering | State::Paused
        ) {
            return;
        }
        if let Some(current) = self.current.as_mut() {
            current.base = status.position;
        }
        if status.phase == NativePhase::Ended && self.state != State::Paused {
            tracing::debug!("track reached its end in the system player");
            self.silence_native();
            self.current = None;
            self.advance(Advance::EndOfTrack);
            return;
        }
        let waiting = status.phase == NativePhase::Waiting;
        match self.state {
            State::Playing if waiting => {
                let since = *self.starved_since.get_or_insert(now);
                if now.saturating_duration_since(since) >= self.timing.buffering_delay {
                    self.buffering_since = Some(now);
                    self.apply(Input::Starved);
                    self.set_health(StreamHealth::Buffering);
                }
            }
            State::Playing => {
                self.starved_since = None;
                self.events.publish(PlaybackEvent::Progress {
                    position: status.position,
                });
            }
            State::Buffering if waiting => {
                if self.buffering_since.is_some_and(|since| {
                    now.saturating_duration_since(since) >= self.timing.stalled_delay
                }) {
                    self.set_health(StreamHealth::Stalled);
                }
            }
            State::Buffering => {
                self.buffering_since = None;
                self.starved_since = None;
                self.set_health(StreamHealth::Healthy);
                self.apply(Input::Refilled);
            }
            _ => {}
        }
    }

    fn follow_route(&mut self, now: Instant) {
        let Some(Current {
            voice: Voice::Native(voice),
            ..
        }) = self.current.as_mut()
        else {
            return;
        };
        if now.saturating_duration_since(voice.route_checked) < ROUTE_CHECK_INTERVAL {
            return;
        }
        voice.route_checked = now;
        let route = self.output.route();
        if !self.spatial_audio.allows(&route) {
            self.replan();
            return;
        }
        if voice.device == route.device {
            return;
        }
        voice.device.clone_from(&route.device);
        if let Some(native) = self.native.as_mut() {
            native.set_output(route.device);
        }
    }

    fn fall_back(&mut self, reason: &'static str) {
        let Some((track, opening, started)) = self
            .current
            .as_ref()
            .map(|current| (current.track.clone(), current.opening, current.started))
        else {
            return;
        };
        let position = self.position();
        tracing::warn!(%track, reason, "playing the song in stereo instead");
        self.silence_native();
        self.current = None;
        self.refused = Some(track);
        self.reopen_in_place(position, opening, started);
    }

    pub(super) fn replan(&mut self) {
        if self.state == State::Stopped || self.recovery.is_some() {
            return;
        }
        let Some(current) = &self.current else {
            return;
        };
        let wants_native = self
            .queue
            .current()
            .is_some_and(|track| self.native_plan(track).is_some());
        if wants_native == current.is_native() {
            return;
        }
        let position = self.position();
        self.open(Input::Seek, position);
    }

    fn native_format(&self, status: NativeStatus) -> DecodedFormat {
        let channels = self
            .queue
            .current()
            .and_then(|track| track.format.channels)
            .filter(|channels| channels.count() > STEREO_CHANNELS);
        let surround = match status.surround {
            Some(found) => Some(Surround {
                channels: channels.max(found.channels),
                ..found
            }),
            None => channels.map(|channels| Surround {
                kind: SurroundKind::Multichannel,
                channels: Some(channels),
            }),
        };
        DecodedFormat {
            surround,
            ..DecodedFormat::default()
        }
    }
}
