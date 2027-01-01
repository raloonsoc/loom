use loom_domain::{Normalization, PlayContext, Track, Volume};

use super::Worker;
use crate::AudioOutput;

const NEUTRAL_AMPLITUDE: f32 = 1.0;

impl<O: AudioOutput> Worker<O> {
    pub(super) fn set_volume(&mut self, volume: Volume) {
        self.volume = volume;
        self.apply_levels();
    }

    pub(super) fn set_normalization(&mut self, normalization: Normalization) {
        self.normalization = normalization;
        self.apply_levels();
    }

    pub(super) fn apply_levels(&mut self) {
        let normalization = self.normalized_amplitude();
        let amplitude = self.native_amplitude();
        self.apply_levels_around_the_current();
        let Some(current) = &self.current else {
            return;
        };
        current.set_levels(self.volume, normalization);
        if current.is_native()
            && let Some(native) = self.native.as_mut()
        {
            native.set_amplitude(amplitude);
        }
    }

    pub(super) fn normalized_amplitude(&self) -> f32 {
        self.queue.current().map_or(NEUTRAL_AMPLITUDE, |track| {
            self.amplitude_between(
                self.queue.played().last(),
                track,
                self.queue.upcoming().next(),
            )
        })
    }

    pub(super) fn amplitude_between(
        &self,
        before: Option<&Track>,
        track: &Track,
        after: Option<&Track>,
    ) -> f32 {
        let same_album = |neighbour: Option<&Track>| {
            track.album_id.is_some()
                && neighbour.is_some_and(|neighbour| neighbour.album_id == track.album_id)
        };
        let context = if same_album(before) || same_album(after) {
            PlayContext::AlbumRun
        } else {
            PlayContext::Mixed
        };
        self.normalization.amplitude(track.replay_gain, context)
    }

    fn apply_levels_around_the_current(&self) {
        if let Some(leaving) = &self.leaving {
            leaving.set_volume(self.volume);
        }
        if let (Some(next), Some(following)) = (&self.next, self.queue.following()) {
            next.current
                .set_levels(self.volume, self.amplitude_of_next(following));
        }
    }

    pub(super) fn amplitude_of_next(&self, following: &Track) -> f32 {
        self.amplitude_between(
            self.queue.current(),
            following,
            self.queue.upcoming().nth(1),
        )
    }
}
