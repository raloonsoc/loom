use std::sync::Arc;

use gpui_kit::{AppContext, Context, EventEmitter};
use loom_domain::{Favorite, Rating};
use loom_subsonic::StarTarget;

use crate::assets::IconName;
use crate::music_library::MusicLibrary;

pub(super) const fn heart_icon(favorite: Favorite) -> IconName {
    match favorite {
        Favorite::Starred => IconName::HeartFilled,
        Favorite::Unstarred => IconName::Heart,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FavoriteChanged {
    pub(super) target: StarTarget,
    pub(super) favorite: Favorite,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RatingChanged {
    pub(super) target: StarTarget,
    pub(super) rating: Rating,
}

pub(super) struct AnnotationSync {
    library: Arc<dyn MusicLibrary>,
}

impl EventEmitter<FavoriteChanged> for AnnotationSync {}

impl EventEmitter<RatingChanged> for AnnotationSync {}

impl AnnotationSync {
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

    pub(super) fn rate(
        &self,
        target: StarTarget,
        rating: Rating,
        previous: Rating,
        cx: &mut Context<Self>,
    ) {
        cx.emit(RatingChanged {
            target: target.clone(),
            rating,
        });
        let library = Arc::clone(&self.library);
        cx.spawn(async move |sync, cx| {
            let sent = target.clone();
            let result = cx
                .background_spawn(async move { library.set_rating(&sent, rating) })
                .await;
            let Err(error) = result else {
                return;
            };
            tracing::warn!(%error, "the server did not record the rating");
            let restored = RatingChanged {
                target,
                rating: previous,
            };
            if sync.update(cx, |_, cx| cx.emit(restored)).is_err() {
                tracing::debug!("the library closed before the rating was restored");
            }
        })
        .detach();
    }
}
