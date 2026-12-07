use gpui_kit::{Context, Div, InteractiveElement, Window};

use super::AppShell;
use super::player_bar::PlayerShortcut;
use crate::keymap::{
    CycleRepeat, NextTrack, PreviousTrack, SeekBackward, SeekForward, ToggleMute, TogglePlayback,
    ToggleShuffle, VolumeDown, VolumeUp,
};

impl AppShell {
    fn run_player_shortcut(
        &mut self,
        shortcut: PlayerShortcut,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(bar) = self.player_bar().cloned() else {
            return;
        };
        bar.update(cx, |bar, cx| bar.run_shortcut(shortcut, window, cx));
    }
}

pub(super) fn on_playback_keys(element: Div, cx: &mut Context<AppShell>) -> Div {
    let run = |shortcut: PlayerShortcut| {
        move |shell: &mut AppShell, window: &mut Window, cx: &mut Context<AppShell>| {
            shell.run_player_shortcut(shortcut, window, cx);
        }
    };
    let toggle = run(PlayerShortcut::TogglePlayback);
    let next = run(PlayerShortcut::NextTrack);
    let previous = run(PlayerShortcut::PreviousTrack);
    let forward = run(PlayerShortcut::SeekForward);
    let backward = run(PlayerShortcut::SeekBackward);
    let louder = run(PlayerShortcut::VolumeUp);
    let quieter = run(PlayerShortcut::VolumeDown);
    let mute = run(PlayerShortcut::ToggleMute);
    let shuffle = run(PlayerShortcut::ToggleShuffle);
    let repeat = run(PlayerShortcut::CycleRepeat);
    element
        .on_action(
            cx.listener(move |shell, _: &TogglePlayback, window, cx| toggle(shell, window, cx)),
        )
        .on_action(cx.listener(move |shell, _: &NextTrack, window, cx| next(shell, window, cx)))
        .on_action(
            cx.listener(move |shell, _: &PreviousTrack, window, cx| previous(shell, window, cx)),
        )
        .on_action(
            cx.listener(move |shell, _: &SeekForward, window, cx| forward(shell, window, cx)),
        )
        .on_action(
            cx.listener(move |shell, _: &SeekBackward, window, cx| backward(shell, window, cx)),
        )
        .on_action(cx.listener(move |shell, _: &VolumeUp, window, cx| louder(shell, window, cx)))
        .on_action(cx.listener(move |shell, _: &VolumeDown, window, cx| quieter(shell, window, cx)))
        .on_action(cx.listener(move |shell, _: &ToggleMute, window, cx| mute(shell, window, cx)))
        .on_action(
            cx.listener(move |shell, _: &ToggleShuffle, window, cx| shuffle(shell, window, cx)),
        )
        .on_action(cx.listener(move |shell, _: &CycleRepeat, window, cx| repeat(shell, window, cx)))
}
