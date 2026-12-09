use std::hash::{BuildHasher, RandomState};

use gpui_kit::Context;
use loom_audio::Command;
use loom_domain::{RepeatMode, ShuffleMode, ShuffleSeed};

use super::{ModesChanged, PlayerBar};

impl PlayerBar {
    pub(super) fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        let (shuffle, command) = match self.shuffle {
            ShuffleMode::Off => (ShuffleMode::On, Command::EnableShuffle(random_seed())),
            ShuffleMode::On => (ShuffleMode::Off, Command::DisableShuffle),
        };
        self.shuffle = shuffle;
        self.send(command);
        self.modes_changed(cx);
    }

    pub(super) fn cycle_repeat(&mut self, cx: &mut Context<Self>) {
        self.repeat = match self.repeat {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        };
        self.send(Command::SetRepeat(self.repeat));
        self.modes_changed(cx);
    }

    pub(super) fn modes_changed(&self, cx: &mut Context<Self>) {
        cx.emit(ModesChanged {
            shuffle: self.shuffle,
            repeat: self.repeat,
        });
        cx.notify();
    }
}

pub(super) fn random_seed() -> ShuffleSeed {
    ShuffleSeed(RandomState::new().hash_one(()))
}
