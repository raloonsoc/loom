use super::album_detail::AlbumPage;
use super::album_grid::card_id;
use super::library::LibraryContent;
use super::{AppShell, Screen, Startup};
use crate::keymap::bind_keys;
use crate::{SettingsStore, SystemMedia, Updater};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, ElementId, Entity, Pixels, Subscription, TestAppContext,
    VisualTestContext, WindowOptions,
};
use loom_domain::{Server, Settings, StartView};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

pub(super) use crate::fixtures::*;

pub(super) fn open_shell(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
    saved_server: Option<Server>,
) -> gpui_kit::Result<(AnyWindowHandle, Entity<AppShell>)> {
    open_shell_with(cx, connector, &Arc::default(), saved_server)
}

pub(super) fn open_shell_with(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
    settings: &Arc<MemorySettings>,
    saved_server: Option<Server>,
) -> gpui_kit::Result<(AnyWindowHandle, Entity<AppShell>)> {
    let (media, _probe) = fake_media();
    open_shell_with_media(cx, connector, settings, saved_server, media)
}

pub(super) fn open_shell_with_media(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
    settings: &Arc<MemorySettings>,
    saved_server: Option<Server>,
    media: SystemMedia,
) -> gpui_kit::Result<(AnyWindowHandle, Entity<AppShell>)> {
    open_shell_with_updater(cx, connector, settings, saved_server, media, None)
}

pub(super) fn open_shell_with_updater(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
    settings: &Arc<MemorySettings>,
    saved_server: Option<Server>,
    media: SystemMedia,
    updater: Option<Arc<dyn Updater>>,
) -> gpui_kit::Result<(AnyWindowHandle, Entity<AppShell>)> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys(cx)
    })?;
    let startup = Startup {
        saved_server,
        settings: settings.saved().unwrap_or(Settings {
            start_view: StartView::Albums,
            ..Settings::default()
        }),
        output_device: settings.saved_output_device(),
    };
    let store = Arc::clone(settings) as Arc<dyn SettingsStore>;
    let opened = cx.update(|cx| {
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| AppShell::new(connector, store, startup, media, updater, window, cx))
        })
    })?;
    set_window_active(cx, opened.0, true);
    Ok(opened)
}

pub(super) struct OpenedAlbum {
    pub(super) window: AnyWindowHandle,
    pub(super) shell: Entity<AppShell>,
    pub(super) connector: Arc<FakeConnector>,
}

impl OpenedAlbum {
    pub(super) fn album_page(&self, cx: &TestAppContext) -> Option<Entity<AlbumPage>> {
        cx.read(|cx| match &self.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.album.as_ref().map(|(page, _)| page.clone()),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }
}

pub(super) fn open_first_album(cx: &mut TestAppContext) -> Option<OpenedAlbum> {
    open_first_album_from(cx, Arc::new(FakeConnector::default()))
}

pub(super) fn open_first_album_from(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
) -> Option<OpenedAlbum> {
    open_first_album_with(cx, connector, &Arc::default())
}

pub(super) fn open_first_album_with(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
    settings: &Arc<MemorySettings>,
) -> Option<OpenedAlbum> {
    let server = saved_server().ok()?;
    let (window, shell) =
        open_shell_with(cx, Arc::clone(&connector), settings, Some(server)).ok()?;
    cx.run_until_parked();
    click(cx, window, card_id(0))?;

    Some(OpenedAlbum {
        window,
        shell,
        connector,
    })
}

const FRAME: Duration = Duration::from_micros(16_667);
const FRAMES_IN_A_SECOND: usize = 60;

#[derive(Default)]
pub(super) struct Redraws {
    notified: Rc<Cell<bool>>,
    watches: Vec<Subscription>,
}

impl Redraws {
    pub(super) fn watch<T: 'static>(mut self, entity: &Entity<T>, cx: &mut TestAppContext) -> Self {
        let notified = Rc::clone(&self.notified);
        let watch = cx.update(|cx| cx.observe(entity, move |_, _| notified.set(true)));
        self.watches.push(watch);
        self
    }

    pub(super) fn in_a_second(&self, cx: &mut TestAppContext, window: AnyWindowHandle) -> usize {
        (0..FRAMES_IN_A_SECOND)
            .filter(|_| {
                self.notified.set(false);
                cx.executor().advance_clock(FRAME);
                cx.run_until_parked();
                let frame = cx.update_window(window, |_, window, cx| {
                    window.simulate_next_frame(cx);
                    window.render_frame(cx);
                });
                frame.is_ok() && self.notified.get()
            })
            .count()
    }
}

pub(super) fn set_window_active(cx: &mut TestAppContext, window: AnyWindowHandle, active: bool) {
    if active {
        let activated = cx.update_window(window, |_, window, _| window.activate_window());
        assert!(activated.is_ok(), "the window is open");
        cx.run_until_parked();
    } else {
        VisualTestContext::from_window(window, cx).deactivate_window();
    }
}

pub(super) fn bounds_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: impl Into<ElementId>,
) -> Option<Bounds<Pixels>> {
    let id = id.into();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.try_find(id).map(|element| element.bounds())
    })
    .ok()
    .flatten()
}

pub(super) fn top_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: impl Into<ElementId>,
) -> Option<Pixels> {
    bounds_of(cx, window, id).map(|bounds| bounds.top())
}

pub(super) fn click(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: impl Into<ElementId>,
) -> Option<()> {
    let id = id.into();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(id, cx);
    })
    .ok()?;
    cx.run_until_parked();
    Some(())
}
