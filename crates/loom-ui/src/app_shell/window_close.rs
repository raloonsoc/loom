use std::time::Duration;

use gpui_kit::{App, Context, Task, Window};

use super::library::LibraryContent;
use super::{AppShell, Screen};

const QUIT_SAVE_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Closing {
    #[default]
    Open,
    Saving,
    Closed,
}

impl AppShell {
    pub(super) fn guard_window_close(window: &Window, cx: &Context<Self>) {
        let shell = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            shell
                .update(cx, |shell, cx| shell.close_window(window, cx))
                .unwrap_or(true)
        });
    }

    pub(super) fn close_and_remove_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.close_window(window, cx) {
            window.remove_window();
        }
    }

    pub(super) fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match self.closing {
            Closing::Closed => return true,
            Closing::Saving => return false,
            Closing::Open => {}
        }
        self.save_pending_volume(window, cx);
        let saves: Vec<Task<()>> = [self.final_queue_save(cx), self.controls.saving.take()]
            .into_iter()
            .flatten()
            .collect();
        if saves.is_empty() {
            self.closing = Closing::Closed;
            return true;
        }
        self.closing = Closing::Saving;
        let timeout = cx.background_executor().timer(QUIT_SAVE_TIMEOUT);
        cx.spawn_in(window, async move |shell, cx| {
            for save in saves {
                save.await;
            }
            if shell
                .update_in(cx, |shell, window, _| shell.finish_closing(window))
                .is_err()
            {
                tracing::debug!("the window closed before the queue and settings were saved");
            }
        })
        .detach();
        cx.spawn_in(window, async move |shell, cx| {
            timeout.await;
            if shell
                .update_in(cx, |shell, window, _| shell.finish_closing(window))
                .is_err()
            {
                tracing::debug!("the window already closed");
            }
        })
        .detach();
        false
    }

    fn final_queue_save(&self, cx: &App) -> Option<Task<()>> {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return None;
        };
        browser.player_bar.as_ref()?.read(cx).save_queue(cx)
    }

    fn save_pending_volume(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pending = self
            .player_bar()
            .cloned()
            .and_then(|bar| bar.update(cx, |bar, _| bar.take_pending_volume()));
        if let Some(volume) = pending {
            self.remember_volume(volume, window, cx);
        }
    }

    fn finish_closing(&mut self, window: &mut Window) {
        if self.closing == Closing::Closed {
            return;
        }
        if self.closing == Closing::Saving {
            tracing::info!("closing the window after saving the play queue and settings");
        }
        self.closing = Closing::Closed;
        self.relaunch_into_update();
        window.remove_window();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use gpui_kit as gpui;
    use gpui_kit::{AppContext, TestAppContext, VisualTestContext};
    use loom_domain::PlaybackEvent;

    use crate::app_shell::player_bar::tests::{deliver, start_first_track};
    use crate::app_shell::test_support::{FakeConnector, open_first_album_from};

    const CLOSED_AT: Duration = Duration::from_secs(135);

    #[gpui::test]
    fn closing_the_window_saves_the_queue_at_the_current_position_first(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some());
        let Some((opened, _bar)) = started else {
            return;
        };
        deliver(
            &opened,
            cx,
            vec![PlaybackEvent::Progress {
                position: CLOSED_AT,
            }],
        );
        let saves_before = opened.connector.library.queue_saves().len();

        let closed_at_once = VisualTestContext::from_window(opened.window, cx).simulate_close();
        cx.run_until_parked();

        assert!(
            !closed_at_once,
            "the window waits for the queue to be saved"
        );
        let saves = opened.connector.library.queue_saves();
        assert_eq!(saves.len(), saves_before + 1);
        assert_eq!(saves.last().map(|saved| saved.position), Some(CLOSED_AT));
        assert!(
            cx.update_window(opened.window, |_, _, _| ()).is_err(),
            "the window closes once the queue is saved"
        );
    }

    #[gpui::test]
    fn quitting_with_the_shortcut_saves_the_queue_and_closes_the_window(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some());
        let Some((opened, _bar)) = started else {
            return;
        };
        let saves_before = opened.connector.library.queue_saves().len();

        cx.simulate_keystrokes(opened.window, "secondary-q");
        cx.run_until_parked();

        assert_eq!(
            opened.connector.library.queue_saves().len(),
            saves_before + 1
        );
        assert!(
            cx.update_window(opened.window, |_, _, _| ()).is_err(),
            "the window closes once the queue is saved"
        );
    }

    #[gpui::test]
    fn closing_the_window_with_nothing_playing_closes_at_once(cx: &mut TestAppContext) {
        let opened = open_first_album_from(cx, Arc::new(FakeConnector::default()));
        assert!(opened.is_some());
        let Some(opened) = opened else { return };

        let closed_at_once = VisualTestContext::from_window(opened.window, cx).simulate_close();

        assert!(closed_at_once);
        assert_eq!(opened.connector.library.queue_saves(), Vec::new());
    }
}
