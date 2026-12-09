use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::Sizable;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::{
    AnyElement, App, AppContext, Context, InteractiveElement, IntoElement, ParentElement, Rgba,
    SharedString, StatefulInteractiveElement, Styled, Task, TestSupportExt, Window, div, px,
};
use loom_update::{AvailableUpdate, PreparedUpdate, UpdateError};

use super::AppShell;
use crate::theme::palette;
use crate::updater::Updater;

pub(super) const UPDATE_CHECK_INTERVAL: Duration = Duration::from_mins(15);
pub(super) const UPDATE_PILL_ID: &str = "title-bar-update";
const UPDATING_LABEL: &str = "Updating…";
const PILL_HEIGHT: f32 = 26.0;
const PILL_PADDING_X: f32 = 12.0;
const PILL_GAP: f32 = 8.0;
const PILL_MARGIN_RIGHT: f32 = 8.0;
const PILL_TEXT_SIZE: f32 = 12.0;
const MARKER_SIZE: f32 = 7.0;

struct PillColors {
    background: Rgba,
    border: Rgba,
    text: Rgba,
    marker: Rgba,
}

pub(super) struct SelfUpdates {
    updater: Arc<dyn Updater>,
    pub(super) stage: UpdateStage,
    prepared: Option<PreparedUpdate>,
    _checks: Task<()>,
}

pub(super) enum UpdateStage {
    Hidden,
    Available(AvailableUpdate, SharedString),
    Preparing(AvailableUpdate, SharedString),
    Failed(AvailableUpdate, SharedString),
}

impl UpdateStage {
    fn available(update: AvailableUpdate) -> Self {
        let message = format!("Update to {}", update.version).into();
        Self::Available(update, message)
    }

    fn preparing(update: AvailableUpdate) -> Self {
        Self::Preparing(update, SharedString::new_static(UPDATING_LABEL))
    }

    fn failed(update: AvailableUpdate) -> Self {
        let message = format!("Update to {} failed · Retry", update.version).into();
        Self::Failed(update, message)
    }
}

impl AppShell {
    pub(super) fn start_update_checks(
        updater: Arc<dyn Updater>,
        cx: &mut Context<Self>,
    ) -> SelfUpdates {
        let checker = Arc::clone(&updater);
        let checks = cx.spawn(async move |shell, cx| {
            loop {
                let check = Arc::clone(&checker);
                let found = cx.background_spawn(async move { check.check() }).await;
                if shell
                    .update(cx, |shell, cx| shell.offer_update(found, cx))
                    .is_err()
                {
                    return;
                }
                cx.background_executor().timer(UPDATE_CHECK_INTERVAL).await;
            }
        });
        SelfUpdates {
            updater,
            stage: UpdateStage::Hidden,
            prepared: None,
            _checks: checks,
        }
    }

    fn offer_update(
        &mut self,
        found: Result<Option<AvailableUpdate>, UpdateError>,
        cx: &mut Context<Self>,
    ) {
        let Some(self_updates) = self.self_updates.as_mut() else {
            return;
        };
        let update = match found {
            Ok(Some(update)) => update,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "could not check for a Loom update");
                return;
            }
        };
        if !matches!(
            self_updates.stage,
            UpdateStage::Hidden | UpdateStage::Available(..)
        ) {
            return;
        }
        tracing::info!(version = %update.version, "a Loom update is available");
        self_updates.stage = UpdateStage::available(update);
        cx.notify();
    }

    fn restart_to_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(self_updates) = self.self_updates.as_mut() else {
            return;
        };
        let (UpdateStage::Available(update, _) | UpdateStage::Failed(update, _)) =
            &self_updates.stage
        else {
            return;
        };
        let update = update.clone();
        self_updates.stage = UpdateStage::preparing(update.clone());
        let updater = Arc::clone(&self_updates.updater);
        cx.spawn_in(window, async move |shell, cx| {
            let prepared = cx
                .background_spawn(async move { updater.prepare(&update) })
                .await;
            if shell
                .update_in(cx, |shell, window, cx| {
                    shell.finish_preparing(prepared, window, cx);
                })
                .is_err()
            {
                tracing::debug!("the window closed while the update was prepared");
            }
        })
        .detach();
        cx.notify();
    }

    fn finish_preparing(
        &mut self,
        prepared: Result<PreparedUpdate, UpdateError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(self_updates) = self.self_updates.as_mut() else {
            return;
        };
        let prepared = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                tracing::error!(%error, "could not prepare the Loom update");
                if let UpdateStage::Preparing(update, _) = &self_updates.stage {
                    self_updates.stage = UpdateStage::failed(update.clone());
                }
                cx.notify();
                return;
            }
        };
        self_updates.prepared = Some(prepared);
        if self.close_window(window, cx) {
            self.relaunch_into_update();
            window.remove_window();
        }
    }

    pub(super) fn relaunch_into_update(&mut self) {
        let Some(self_updates) = self.self_updates.as_mut() else {
            return;
        };
        let Some(prepared) = self_updates.prepared.take() else {
            return;
        };
        if let Err(error) = self_updates.updater.apply(&prepared) {
            tracing::error!(%error, "could not start the updated Loom");
        }
    }

    pub(super) fn render_update_pill(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let self_updates = self.self_updates.as_ref()?;
        let (message, colors) = match &self_updates.stage {
            UpdateStage::Hidden => return None,
            UpdateStage::Available(_, message) => (message, PillColors::offer(cx)),
            UpdateStage::Preparing(_, message) => (message, PillColors::busy(cx)),
            UpdateStage::Failed(_, message) => (message, PillColors::failure(cx)),
        };
        let busy = matches!(self_updates.stage, UpdateStage::Preparing(..));
        let marker = if busy {
            Spinner::new()
                .xsmall()
                .color(colors.marker.into())
                .into_any_element()
        } else {
            div()
                .size(px(MARKER_SIZE))
                .rounded_full()
                .bg(colors.marker)
                .into_any_element()
        };
        let pill = div()
            .id(UPDATE_PILL_ID)
            .test_support()
            .mr(px(PILL_MARGIN_RIGHT))
            .h(px(PILL_HEIGHT))
            .px(px(PILL_PADDING_X))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(PILL_GAP))
            .rounded_full()
            .border_1()
            .border_color(colors.border)
            .bg(colors.background)
            .text_size(px(PILL_TEXT_SIZE))
            .text_color(colors.text)
            .child(marker)
            .child(message.clone());
        if busy {
            return Some(pill.into_any_element());
        }
        let hover = palette(cx).hover_background;
        Some(
            pill.cursor_pointer()
                .hover(move |pill| pill.bg(hover))
                .on_click(cx.listener(|shell, _, window, cx| {
                    shell.restart_to_update(window, cx);
                }))
                .into_any_element(),
        )
    }
}

impl PillColors {
    fn offer(cx: &App) -> Self {
        let palette = palette(cx);
        Self {
            background: palette.raised_surface,
            border: palette.border,
            text: palette.text,
            marker: palette.accent,
        }
    }

    fn busy(cx: &App) -> Self {
        let palette = palette(cx);
        Self {
            background: palette.raised_surface,
            border: palette.border,
            text: palette.muted_text,
            marker: palette.muted_text,
        }
    }

    fn failure(cx: &App) -> Self {
        let palette = palette(cx);
        Self {
            background: palette.danger_surface,
            border: palette.danger_border,
            text: palette.danger_text,
            marker: palette.danger,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};

    use gpui_kit as gpui;
    use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};
    use loom_update::{AppVersion, AvailableUpdate, PreparedUpdate, Sha256Digest, UpdateError};

    use super::{UPDATE_PILL_ID, UpdateStage};
    use crate::app_shell::AppShell;
    use crate::app_shell::test_support::{
        FakeConnector, bounds_of, click, fake_media, open_shell_with_updater,
    };
    use crate::app_shell::title_bar::TITLE_BAR_ID;
    use crate::updater::Updater;

    const NEXT: AppVersion = AppVersion::new(0, 2, 0);

    #[derive(Default)]
    struct FakeUpdater {
        published: Option<AvailableUpdate>,
        prepare_fails: bool,
        prepared: AtomicUsize,
        applied: Mutex<Vec<AppVersion>>,
    }

    impl FakeUpdater {
        fn publishing(update: AvailableUpdate) -> Self {
            Self {
                published: Some(update),
                ..Self::default()
            }
        }

        fn applied(&self) -> Vec<AppVersion> {
            self.applied
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }
    }

    impl Updater for FakeUpdater {
        fn check(&self) -> Result<Option<AvailableUpdate>, UpdateError> {
            Ok(self.published.clone())
        }

        fn prepare(&self, update: &AvailableUpdate) -> Result<PreparedUpdate, UpdateError> {
            self.prepared.fetch_add(1, Ordering::Relaxed);
            if self.prepare_fails {
                return Err(UpdateError::DigestMismatch);
            }
            Ok(PreparedUpdate {
                version: update.version,
                package: std::env::temp_dir().join("Loom-setup.exe"),
            })
        }

        fn apply(&self, prepared: &PreparedUpdate) -> Result<(), UpdateError> {
            self.applied
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(prepared.version);
            Ok(())
        }
    }

    fn next_release() -> AvailableUpdate {
        AvailableUpdate {
            version: NEXT,
            download_url: "https://example.com/Loom-setup.exe".to_owned(),
            digest: Sha256Digest::of(b"loom"),
        }
    }

    fn open_with(
        cx: &mut TestAppContext,
        updater: &Arc<FakeUpdater>,
    ) -> Option<(AnyWindowHandle, Entity<AppShell>)> {
        let (media, _probe) = fake_media();
        let opened = open_shell_with_updater(
            cx,
            Arc::new(FakeConnector::default()),
            &Arc::default(),
            None,
            media,
            Some(Arc::clone(updater) as Arc<dyn Updater>),
        )
        .ok();
        cx.run_until_parked();
        opened
    }

    fn is_failed(shell: &Entity<AppShell>, cx: &TestAppContext) -> bool {
        cx.read(|cx| {
            shell.read(cx).self_updates.as_ref().is_some_and(|self_updates| {
                matches!(self_updates.stage, UpdateStage::Failed(ref update, _) if update.version == NEXT)
            })
        })
    }

    #[gpui::test]
    fn shows_a_newer_release_inside_the_title_bar_without_moving_the_page(cx: &mut TestAppContext) {
        let updater = Arc::new(FakeUpdater::publishing(next_release()));
        let opened = open_with(cx, &updater);
        assert!(opened.is_some());
        let Some((window, _shell)) = opened else {
            return;
        };

        let pill = bounds_of(cx, window, UPDATE_PILL_ID);
        let title_bar = bounds_of(cx, window, TITLE_BAR_ID);

        assert!(
            matches!((pill, title_bar), (Some(pill), Some(bar))
                if pill.top() >= bar.top() && pill.bottom() <= bar.bottom()),
            "pill {pill:?} sits inside the title bar {title_bar:?}"
        );
    }

    #[gpui::test]
    fn hides_the_update_pill_while_loom_is_up_to_date(cx: &mut TestAppContext) {
        let updater = Arc::new(FakeUpdater::default());
        let opened = open_with(cx, &updater);
        assert!(opened.is_some());
        let Some((window, _shell)) = opened else {
            return;
        };

        assert!(bounds_of(cx, window, UPDATE_PILL_ID).is_none());
    }

    #[gpui::test]
    fn restarting_installs_the_update_and_relaunches_after_closing(cx: &mut TestAppContext) {
        let updater = Arc::new(FakeUpdater::publishing(next_release()));
        let opened = open_with(cx, &updater);
        assert!(opened.is_some());
        let Some((window, _shell)) = opened else {
            return;
        };

        assert!(click(cx, window, UPDATE_PILL_ID).is_some());

        assert_eq!(updater.prepared.load(Ordering::Relaxed), 1);
        assert_eq!(updater.applied(), vec![NEXT]);
        assert!(
            cx.update_window(window, |_, _, _| ()).is_err(),
            "the window closes so the updated Loom can take over"
        );
    }

    #[gpui::test]
    fn a_failed_update_keeps_loom_open_and_offers_to_try_again(cx: &mut TestAppContext) {
        let updater = Arc::new(FakeUpdater {
            prepare_fails: true,
            ..FakeUpdater::publishing(next_release())
        });
        let opened = open_with(cx, &updater);
        assert!(opened.is_some());
        let Some((window, shell)) = opened else {
            return;
        };

        assert!(click(cx, window, UPDATE_PILL_ID).is_some());

        assert!(is_failed(&shell, cx));
        assert_eq!(updater.applied(), Vec::new());
        assert!(cx.update_window(window, |_, _, _| ()).is_ok());

        assert!(click(cx, window, UPDATE_PILL_ID).is_some());

        assert_eq!(updater.prepared.load(Ordering::Relaxed), 2);
    }
}
