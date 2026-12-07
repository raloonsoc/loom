use std::sync::Arc;

use gpui_kit::{AppContext, ClipboardItem, Context, EventEmitter, Task};
use loom_domain::{Share, ShareTarget};
use loom_subsonic::SubsonicError;

use crate::music_library::MusicLibrary;

pub(super) const LINK_COPIED: &str = "Share link copied to the clipboard.";
const SHARE_FAILED: &str = "Couldn't create a share link.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ShareEvent {
    Available,
    Notice(&'static str),
}

pub(super) struct Shares {
    library: Arc<dyn MusicLibrary>,
    pub(super) list: Vec<Share>,
    available: bool,
    loading: Option<Task<()>>,
    creating: Option<Task<()>>,
}

impl EventEmitter<ShareEvent> for Shares {}

impl Shares {
    pub(super) fn new(library: Arc<dyn MusicLibrary>, cx: &mut Context<Self>) -> Self {
        let mut shares = Self {
            library,
            list: Vec::new(),
            available: false,
            loading: None,
            creating: None,
        };
        shares.reload(cx);
        shares
    }

    pub(super) const fn available(&self) -> bool {
        self.available
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        let library = Arc::clone(&self.library);
        self.loading = Some(cx.spawn(async move |shares, cx| {
            let result = cx.background_spawn(async move { library.shares() }).await;
            if shares
                .update(cx, |shares, cx| shares.finish_loading(result, cx))
                .is_err()
            {
                tracing::debug!("the shares closed before they loaded");
            }
        }));
    }

    fn finish_loading(
        &mut self,
        result: Result<Vec<Share>, SubsonicError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(list) => {
                self.list = list;
                if !self.available {
                    self.available = true;
                    cx.emit(ShareEvent::Available);
                }
            }
            Err(error) => tracing::debug!(%error, "the server does not share links"),
        }
        cx.notify();
    }

    pub(super) fn create(&mut self, target: ShareTarget, cx: &mut Context<Self>) {
        if !self.available {
            return;
        }
        let library = Arc::clone(&self.library);
        self.creating = Some(cx.spawn(async move |shares, cx| {
            let result = cx
                .background_spawn(async move { library.create_share(&target) })
                .await;
            if shares
                .update(cx, |shares, cx| shares.finish_creating(result, cx))
                .is_err()
            {
                tracing::debug!("the shares closed before the link was created");
            }
        }));
    }

    fn finish_creating(
        &mut self,
        result: Result<Option<Share>, SubsonicError>,
        cx: &mut Context<Self>,
    ) {
        let share = match result {
            Ok(Some(share)) => share,
            Ok(None) => {
                tracing::warn!("the server created a share without returning it");
                cx.emit(ShareEvent::Notice(SHARE_FAILED));
                return;
            }
            Err(error) => {
                tracing::warn!(%error, "could not create a share link");
                cx.emit(ShareEvent::Notice(SHARE_FAILED));
                return;
            }
        };
        cx.write_to_clipboard(ClipboardItem::new_string(share.url.clone()));
        self.list.push(share);
        cx.emit(ShareEvent::Notice(LINK_COPIED));
        cx.notify();
    }

    pub(super) fn copy(&self, index: usize, cx: &mut Context<Self>) {
        let Some(share) = self.list.get(index) else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(share.url.clone()));
        cx.emit(ShareEvent::Notice(LINK_COPIED));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, TestAppContext};
    use loom_domain::{AlbumId, ShareTarget};

    use super::LINK_COPIED;
    use crate::app_shell::action_menu::MenuCommand;
    use crate::app_shell::album_detail::ALBUM_MORE_ID;
    use crate::app_shell::settings::{SettingsSection, shared_link_id};
    use crate::app_shell::test_support::{
        FakeConnector, FakeLibrary, OpenedAlbum, click, open_first_album_from, share_url,
    };

    const FIRST_ALBUM: &str = "album-0";
    const SHARE_KEY: &str = "s";

    fn open(cx: &mut TestAppContext, library: FakeLibrary) -> Option<OpenedAlbum> {
        open_first_album_from(cx, Arc::new(FakeConnector::with_library(library)))
    }

    fn share_album(cx: &mut TestAppContext, opened: &OpenedAlbum) {
        assert!(click(cx, opened.window, ALBUM_MORE_ID).is_some());
        let pressed = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.press(SHARE_KEY, cx);
        });
        assert!(pressed.is_ok(), "the window is open");
        cx.run_until_parked();
    }

    fn notice(cx: &TestAppContext, opened: &OpenedAlbum) -> Option<String> {
        cx.read(|cx| {
            opened
                .shell
                .read(cx)
                .notice
                .as_ref()
                .map(|notice| notice.message.to_string())
        })
    }

    #[gpui::test]
    fn sharing_an_album_copies_its_link(cx: &mut TestAppContext) {
        let opened = open(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        share_album(cx, &opened);

        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied, Some(share_url(0)));
        assert_eq!(
            opened.connector.library.extras.shared(),
            AlbumId::try_from(FIRST_ALBUM)
                .map(ShareTarget::Album)
                .into_iter()
                .collect::<Vec<_>>()
        );
        assert_eq!(notice(cx, &opened).as_deref(), Some(LINK_COPIED));
    }

    #[gpui::test]
    fn shared_links_are_listed_in_the_library_settings(cx: &mut TestAppContext) {
        let opened = open(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };
        share_album(cx, &opened);

        cx.update(|cx| {
            opened.shell.update(cx, |shell, cx| {
                shell.open_settings(SettingsSection::Library, cx);
            });
        });
        cx.run_until_parked();
        let listed = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(shared_link_id(0)).is_some()
        });

        assert_eq!(listed.ok(), Some(true));
    }

    #[gpui::test]
    fn a_server_without_sharing_does_not_offer_it(cx: &mut TestAppContext) {
        let opened = open(cx, FakeLibrary::without_sharing());
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, ALBUM_MORE_ID).is_some());
        let offered = cx.read(|cx| {
            opened.shell.read(cx).action_menu().is_some_and(|menu| {
                let menu = menu.read(cx);
                menu.target().is_some_and(|target| {
                    MenuCommand::available(target, menu.sharing).contains(&MenuCommand::Share)
                })
            })
        });
        share_album(cx, &opened);

        assert!(!offered, "the menu has no share action");
        assert_eq!(opened.connector.library.extras.shared(), Vec::new());
    }
}
