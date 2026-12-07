use std::sync::Arc;

use gpui_kit::component::Icon;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::{
    AnyElement, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, TestSupportExt, div, px,
};
use jiff::civil::{Date, date};
use jiff::{SignedDuration, Timestamp};
use loom_domain::{Album, ServerId};

use super::HomePage;
use crate::app_shell::album_grid::OpenAlbum;
use crate::app_shell::album_tile::{TileShape, render_cover};
use crate::app_shell::cover_cache::CoverCache;
use crate::assets::IconName;
use crate::theme::palette;

pub(super) const FORGOTTEN_AFTER: SignedDuration = SignedDuration::from_hours(30 * 24);
pub(super) const FEATURED_ID: &str = "home-featured";
pub(super) const FEATURED_PLAY_ID: &str = "home-featured-play";
pub(super) const FEATURED_SHUFFLE_ID: &str = "home-featured-shuffle";
const EPOCH: Date = date(1970, 1, 1);
const HOURS_PER_DAY: i64 = 24;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const EYEBROW: &str = "FEATURED TODAY";
const PLAY_LABEL: &str = "Play";
const SHUFFLE_LABEL: &str = "Shuffle";
const SUBTITLE_SEPARATOR: &str = " · ";

const COVER_SIZE: f32 = 200.0;
const HERO_GAP: f32 = 28.0;
const TEXT_GAP: f32 = 6.0;
const EYEBROW_SIZE: f32 = 11.0;
const TITLE_SIZE: f32 = 28.0;
const SUBTITLE_SIZE: f32 = 14.0;
const ACTIONS_TOP: f32 = 12.0;
const ACTIONS_GAP: f32 = 8.0;

#[derive(Debug, Clone, Copy)]
pub(super) struct FeaturedDay<'a> {
    pub(super) today: Date,
    pub(super) now: Timestamp,
    pub(super) server: &'a ServerId,
}

impl FeaturedDay<'_> {
    fn seed(&self) -> u64 {
        let days = self.today.duration_since(EPOCH).as_hours() / HOURS_PER_DAY;
        let server = self.server.as_ref().bytes().fold(FNV_OFFSET, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
        });
        server.wrapping_add(days.cast_unsigned())
    }

    fn forgotten(&self, album: &Album) -> bool {
        album
            .last_played
            .is_none_or(|played| self.now.duration_since(played) >= FORGOTTEN_AFTER)
    }
}

pub(super) fn forgotten_favorites<'a>(
    favorites: impl IntoIterator<Item = &'a Album>,
    day: &FeaturedDay<'_>,
) -> Vec<&'a Album> {
    by_id(favorites.into_iter().filter(|album| day.forgotten(album)))
}

fn by_id<'a>(albums: impl IntoIterator<Item = &'a Album>) -> Vec<&'a Album> {
    let mut albums = albums.into_iter().collect::<Vec<_>>();
    albums.sort_by(|left, right| left.id.cmp(&right.id));
    albums.dedup_by(|left, right| left.id == right.id);
    albums
}

pub(super) fn featured_album<'a>(
    favorites: &[&'a Album],
    fallback: &'a [Album],
    day: &FeaturedDay<'_>,
) -> Option<&'a Album> {
    let candidates = if favorites.is_empty() {
        by_id(fallback)
    } else {
        favorites.to_vec()
    };
    let count = u64::try_from(candidates.len())
        .ok()
        .filter(|&count| count > 0)?;
    let index = usize::try_from(day.seed() % count).ok()?;
    candidates.get(index).copied()
}

pub(super) fn render_featured(
    album: &Album,
    covers: &Entity<CoverCache>,
    cx: &mut Context<HomePage>,
) -> AnyElement {
    let cover = album
        .cover_art
        .as_ref()
        .and_then(|id| covers.update(cx, |covers, cx| covers.cover(id, cx)));
    let subtitle = album
        .artists
        .display
        .iter()
        .cloned()
        .chain(album.year.map(|year| year.to_string()))
        .collect::<Vec<_>>()
        .join(SUBTITLE_SEPARATOR);
    let id = album.id.clone();
    div()
        .id(FEATURED_ID)
        .test_support()
        .flex()
        .items_end()
        .gap(px(HERO_GAP))
        .child(
            div()
                .id((FEATURED_ID, 0_usize))
                .cursor_pointer()
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenAlbum(id.clone()))))
                .child(render_cover(
                    cover,
                    IconName::Album,
                    px(COVER_SIZE),
                    TileShape::Square,
                    cx,
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(TEXT_GAP))
                .child(
                    div()
                        .text_size(px(EYEBROW_SIZE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette(cx).muted_text)
                        .child(EYEBROW),
                )
                .child(
                    div()
                        .text_size(px(TITLE_SIZE))
                        .font_weight(FontWeight::BOLD)
                        .truncate()
                        .child(album.name.clone()),
                )
                .child(
                    div()
                        .text_size(px(SUBTITLE_SIZE))
                        .text_color(palette(cx).muted_text)
                        .truncate()
                        .child(subtitle),
                )
                .child(
                    div()
                        .pt(px(ACTIONS_TOP))
                        .flex()
                        .gap(px(ACTIONS_GAP))
                        .child(
                            Button::new(FEATURED_PLAY_ID)
                                .primary()
                                .icon(Icon::empty().path(IconName::Play.path()))
                                .label(PLAY_LABEL)
                                .on_click(cx.listener(|home, _, _, cx| {
                                    home.play_featured(false, cx);
                                })),
                        )
                        .child(
                            Button::new(FEATURED_SHUFFLE_ID)
                                .outline()
                                .icon(Icon::empty().path(IconName::Shuffle.path()))
                                .label(SHUFFLE_LABEL)
                                .on_click(cx.listener(|home, _, _, cx| {
                                    home.play_featured(true, cx);
                                })),
                        ),
                ),
        )
        .into_any_element()
}

impl HomePage {
    fn play_featured(&mut self, shuffled: bool, cx: &mut Context<Self>) {
        let (Some(album), Some(player)) = (&self.featured, &self.services.player) else {
            return;
        };
        let (library, id) = (Arc::clone(&self.services.library), album.id.clone());
        let player = player.downgrade();
        self.playing = Some(cx.spawn(async move |_, cx| {
            let tracks = match cx.background_spawn(async move { library.album(&id) }).await {
                Ok(detail) => detail.tracks,
                Err(error) => {
                    tracing::warn!(%error, "could not load the featured album's tracks");
                    return;
                }
            };
            let outcome = player.update(cx, |player, cx| {
                if shuffled {
                    player.play_shuffled(tracks, cx);
                } else {
                    player.play(tracks, 0);
                }
            });
            if outcome.is_err() {
                tracing::debug!("the player closed before the featured album loaded");
            }
        }));
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use jiff::civil::date;
    use jiff::{SignedDuration, Timestamp};
    use loom_domain::{Album, AlbumId, AlbumMetadata, ArtistCredits, Favorite, Rating, ServerId};

    use super::{FeaturedDay, featured_album, forgotten_favorites};

    const NOW: &str = "2026-12-04T12:00:00Z";
    const DAY: SignedDuration = SignedDuration::from_hours(24);

    fn album(id: &str, last_played: Option<Timestamp>) -> Result<Album, Box<dyn Error>> {
        Ok(Album {
            id: AlbumId::try_from(id)?,
            name: id.to_owned(),
            artists: ArtistCredits::default(),
            year: None,
            genres: Vec::new(),
            track_count: None,
            duration: None,
            cover_art: None,
            rating: Rating::Unrated,
            favorite: Favorite::Starred,
            last_played,
            metadata: AlbumMetadata::default(),
        })
    }

    fn favorites() -> Result<Vec<Album>, Box<dyn Error>> {
        ["blue", "funeral", "hounds", "ok-computer", "rumours"]
            .into_iter()
            .map(|id| album(id, None))
            .collect()
    }

    fn pick(
        favorites: &[Album],
        fallback: &[Album],
        day: i8,
        server: &ServerId,
    ) -> Result<Option<AlbumId>, Box<dyn Error>> {
        let featured_day = FeaturedDay {
            today: date(2026, 12, day),
            now: NOW.parse()?,
            server,
        };
        let forgotten = forgotten_favorites(favorites, &featured_day);
        Ok(featured_album(&forgotten, fallback, &featured_day).map(|album| album.id.clone()))
    }

    #[test]
    fn the_same_candidates_and_day_pick_the_same_album() -> Result<(), Box<dyn Error>> {
        let server = ServerId::try_from("server-1")?;
        let favorites = favorites()?;
        let mut shuffled = favorites.clone();
        shuffled.reverse();

        let first = pick(&favorites, &[], 4, &server)?;

        assert!(first.is_some());
        assert_eq!(pick(&favorites, &[], 4, &server)?, first);
        assert_eq!(pick(&shuffled, &[], 4, &server)?, first);

        Ok(())
    }

    #[test]
    fn consecutive_days_pick_different_albums() -> Result<(), Box<dyn Error>> {
        let server = ServerId::try_from("server-1")?;
        let favorites = favorites()?;

        for day in 1..30 {
            assert_ne!(
                pick(&favorites, &[], day, &server)?,
                pick(&favorites, &[], day + 1, &server)?,
                "December {day} and the next day feature different albums"
            );
        }

        Ok(())
    }

    #[test]
    fn prefers_a_forgotten_favorite_over_one_played_yesterday() -> Result<(), Box<dyn Error>> {
        let server = ServerId::try_from("server-1")?;
        let now = NOW.parse::<Timestamp>()?;
        let favorites = vec![
            album("played-yesterday", Some(now.checked_sub(DAY)?))?,
            album("forgotten", Some(now.checked_sub(DAY * 90)?))?,
        ];

        for day in 1..=31 {
            assert_eq!(
                pick(&favorites, &[], day, &server)?,
                Some(AlbumId::try_from("forgotten")?)
            );
        }

        Ok(())
    }

    #[test]
    fn falls_back_to_random_albums_without_forgotten_favorites() -> Result<(), Box<dyn Error>> {
        let server = ServerId::try_from("server-1")?;
        let now = NOW.parse::<Timestamp>()?;
        let favorites = vec![album("played-today", Some(now))?];
        let fallback = vec![album("random", None)?];

        assert_eq!(
            pick(&favorites, &fallback, 4, &server)?,
            Some(AlbumId::try_from("random")?)
        );
        assert_eq!(pick(&[], &[], 4, &server)?, None);

        Ok(())
    }
}
