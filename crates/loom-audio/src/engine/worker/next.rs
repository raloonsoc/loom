use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use loom_domain::{Advance, DecodedFormat, StreamHealth, Track, TrackFailure, TrackId};

use super::{Current, Opening, Voice, Worker};
use crate::{
    AudioOutput,
    engine::{Generation, Report, state::Input},
    output::Handover,
};

const LARGEST_SHARE_OF_A_SONG: u32 = 3;

pub(super) struct Next {
    pub(super) current: Current,
    opened: Option<(Duration, DecodedFormat)>,
}

impl Next {
    fn is_sounding(&self) -> bool {
        self.current
            .transport()
            .is_some_and(|transport| transport.is_sounding())
    }

    fn withdraw(&self) -> bool {
        self.current
            .transport()
            .is_none_or(|transport| transport.withdraw())
    }
}

impl<O: AudioOutput> Worker<O> {
    pub(super) fn prepare_next(&mut self, position: Duration) {
        if self.next.is_some() {
            return;
        }
        let (Some(playing), Some(following)) = (self.queue.current(), self.queue.following())
        else {
            return;
        };
        if playing.is_live()
            || following.is_live()
            || self.unfit_next.as_ref() == Some(&following.id)
        {
            return;
        }
        let Some(Voice::Samples {
            format,
            transport,
            longest_overlap,
        }) = self.current.as_ref().map(|current| &current.voice)
        else {
            return;
        };
        let longest_overlap = self
            .crossfade
            .between(playing, following)
            .min(*longest_overlap);
        let in_the_buffer = || {
            let frames = transport.buffered_samples() / usize::from(format.channels);
            format
                .sample_rate
                .duration_of(u64::try_from(frames).unwrap_or(u64::MAX))
        };
        let (remaining, overlap) = if transport.is_complete() {
            let remaining = in_the_buffer();
            let share = (position + remaining) / LARGEST_SHARE_OF_A_SONG;
            (Some(remaining), longest_overlap.min(share))
        } else {
            let remaining = playing
                .duration
                .map(|duration| duration.saturating_sub(position));
            (remaining, longest_overlap)
        };
        if remaining.is_none_or(|remaining| remaining > overlap + self.timing.next_track_lead) {
            return;
        }
        let overlap_frames =
            usize::try_from(format.sample_rate.frames_in(overlap)).unwrap_or(usize::MAX);
        let normalization = self.amplitude_of_next(following);
        let following = following.clone();
        if self.native_plan(&following).is_some() {
            self.unfit_next = Some(following.id);
            return;
        }
        self.launch_next(following, overlap_frames, normalization);
    }

    fn launch_next(&mut self, track: Track, overlap_frames: usize, normalization: f32) {
        tracing::debug!(track = %track.id, overlap_frames, "preparing the next track");
        let id = track.id.clone();
        let current = self.opening_of(&track, Duration::ZERO, Opening::Track, false);
        let (current, lane, job) = self.prepare_samples(current, track, normalization);
        let handed_over = self.relay.as_mut().is_some_and(|relay| {
            relay.send(Handover {
                lane,
                overlap_frames,
            })
        });
        self.next = Some(Next {
            current,
            opened: None,
        });
        if !handed_over {
            self.give_up_on_next(id);
            return;
        }
        if let Err(error) = job.spawn() {
            tracing::error!(%error, "failed to spawn the audio decoder of the next track");
            self.give_up_on_next(id);
        }
    }

    fn give_up_on_next(&mut self, track: TrackId) {
        self.drop_next();
        self.unfit_next = Some(track);
    }

    pub(super) fn is_about_next(&self, generation: Generation) -> bool {
        self.next
            .as_ref()
            .is_some_and(|next| next.current.generation == generation)
    }

    pub(super) fn on_next_report(&mut self, report: Report) {
        let Some(next) = self.next.as_mut() else {
            return;
        };
        match report {
            Report::Ready { position, format } => next.opened = Some((position, format)),
            Report::Failed(TrackFailure::Undecodable)
                if Self::can_convert(self.queue.following(), next.current.rendition) =>
            {
                let track = next.current.track.clone();
                tracing::info!(%track, "asking for a converted version of the next track");
                self.converted.insert(track);
                self.drop_next();
            }
            Report::Failed(_) | Report::Interrupted(_) => {
                let track = next.current.track.clone();
                tracing::info!(%track, "the next track could not be prepared, it will be opened when its turn comes");
                self.give_up_on_next(track);
            }
        }
    }

    pub(super) fn follow_next(&mut self) {
        if let Some(next) = self.next.take_if(|next| next.is_sounding()) {
            self.take_over(next);
        }
    }

    pub(super) fn end_track(&mut self) {
        match self.next.take() {
            Some(next) => self.take_over(next),
            None => self.advance(Advance::EndOfTrack),
        }
    }

    fn take_over(&mut self, next: Next) {
        self.leaving = self
            .current
            .take()
            .and_then(|current| current.transport().map(Arc::clone));
        self.recovery = None;
        self.unfit_next = None;
        self.clear_timers();
        let is_sounding = next.is_sounding();
        self.current = Some(next.current);
        self.queue.advance(Advance::EndOfTrack);
        self.publish_queue();
        if let Some((position, format)) = next.opened {
            self.became_ready(position, format);
        } else if !is_sounding {
            self.apply(Input::Load);
            self.set_health(StreamHealth::Healthy);
            self.loading_since = Some(Instant::now());
        }
    }

    pub(super) fn revise_next(&mut self) {
        let is_wanted = self.next.as_ref().is_none_or(|next| {
            self.queue
                .following()
                .is_some_and(|following| following.id == next.current.track)
        });
        if !is_wanted {
            self.replace_next();
        }
    }

    pub(super) fn replace_next(&mut self) {
        self.unfit_next = None;
        if let Some(next) = self.next.take()
            && !next.withdraw()
        {
            self.advance(Advance::EndOfTrack);
        }
    }

    pub(super) fn forget_next(&mut self) {
        self.drop_next();
        self.unfit_next = None;
        self.leaving = None;
        self.relay = None;
    }

    fn drop_next(&mut self) {
        if let Some(next) = self.next.take()
            && !next.withdraw()
        {
            tracing::debug!("the next track was already sounding");
        }
    }

    pub(super) fn drop_finished_songs(&mut self) {
        if let Some(relay) = self.relay.as_mut() {
            relay.drop_retired();
        }
        self.leaving.take_if(|leaving| leaving.is_drained());
    }

    pub(super) fn gate_next(&mut self) {
        if let Some(next) = &self.next {
            next.current.set_gate(self.state.gate());
        }
    }
}
