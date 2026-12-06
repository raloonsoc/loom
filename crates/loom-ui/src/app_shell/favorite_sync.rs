use std::sync::Arc;

use gpui_kit::{AppContext, Context, EventEmitter};
use loom_domain::Favorite;
use loom_subsonic::StarTarget;

use crate::music_library::MusicLibrary;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FavoriteChanged {
    pub(super) target: StarTarget,
    pub(super) favorite: Favorite,
}

pub(super) struct FavoriteSync {
    library: Arc<dyn MusicLibrary>,
}

impl EventEmitter<FavoriteChanged> for FavoriteSync {}

impl FavoriteSync {
    pub(super) fn new(library: Arc<dyn MusicLibrary>) -> Self {
        Self { library }
    }

    pub(super) fn set(&self, target: StarTarget, favorite: Favorite, cx: &mut Context<Self>) {
        cx.emit(FavoriteChanged {
            target: target.clone(),
            favorite,
        });
        let library = Arc::clone(&self.library);
        cx.spawn(async move |sync, cx| {
            let sent = target.clone();
            let result = cx
                .background_spawn(async move { library.set_favorite(&sent, favorite) })
                .await;
            let Err(error) = result else {
                return;
            };
            tracing::warn!(%error, "the server did not record the favorite");
            let restored = FavoriteChanged {
                target,
                favorite: !favorite,
            };
            if sync.update(cx, |_, cx| cx.emit(restored)).is_err() {
                tracing::debug!("the library closed before the favorite was restored");
            }
        })
        .detach();
    }
}
