use std::collections::HashSet;

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use loom_domain::{Album, ServerId};
use rune::{Cursor, El, Spring, Tx, col, icon, row, text};

use super::super::super::album_tile::{TileShape, render_cover};
use super::Home;
use super::render::cover_scope;
use crate::shell::Shell;
use crate::shell::library::PageId;
use crate::theme::{FOCUS_RING_WIDTH, gpui_scaled_text_style, gpui_text_style};
use crate::visual::{button_press, surface_press};
use crate::{ActiveTheme, CoverCache, IconName};

pub(super) const FEATURED_ID: &str = "home-featured";
pub(super) const FEATURED_PLAY_ID: &str = "home-featured-play";
pub(super) const FEATURED_SHUFFLE_ID: &str = "home-featured-shuffle";
const FORGOTTEN_DAYS: i64 = 30;
const HOURS_PER_DAY: i64 = 24;
const FORGOTTEN_AFTER: SignedDuration = SignedDuration::from_hours(FORGOTTEN_DAYS * HOURS_PER_DAY);
const EYEBROW: &str = "FEATURED TODAY";
const PLAY_LABEL: &str = "Play";
const SHUFFLE_LABEL: &str = "Shuffle";
const SUBTITLE_SEPARATOR: &str = " · ";
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const EPOCH_DAY_DIVISOR: i64 = 24;

const HERO_GAP: f32 = 28.0;
const COVER_SIZE: f32 = 200.0;
const TEXT_GAP: f32 = 6.0;
const EYEBROW_SIZE: f32 = 11.0;
const TITLE_SIZE: f32 = 28.0;
const SUBTITLE_SIZE: f32 = 14.0;
const ACTIONS_TOP: f32 = 12.0;
const ACTIONS_GAP: f32 = 8.0;
const SEMIBOLD: f32 = 600.0;
const BOLD: f32 = 700.0;
const REGULAR: f32 = 400.0;
const ZERO_MIN_WIDTH: f32 = 0.0;
const GROW: f32 = 1.0;

const BUTTON_HEIGHT: f32 = 32.0;
const BUTTON_PADDING_X: f32 = 10.0;
const BUTTON_RADIUS: f32 = 6.0;
const BUTTON_GAP: f32 = 8.0;
const BUTTON_BORDER: f32 = 1.0;
const OUTLINE_HOVER_ALPHA: f32 = 0.5;
const OUTLINE_ACTIVE_ALPHA: f32 = 0.7;
const BUTTON_ICON_SIZE: f32 = 16.0;
const BUTTON_FONT_SIZE: f32 = 14.0;
const BUTTON_LINE_FACTOR: f32 = 1.25;

pub(super) struct FeaturedDay<'a> {
    pub(super) today: Date,
    pub(super) now: Timestamp,
    pub(super) server: &'a ServerId,
}

impl FeaturedDay<'_> {
    pub(super) fn seed(&self) -> u64 {
        let mut hash = FNV_OFFSET;
        for byte in self.server.as_ref().as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        let epoch = jiff::civil::date(1970, 1, 1);
        let days = self.today.duration_since(epoch).as_hours() / EPOCH_DAY_DIVISOR;
        let days = u64::try_from(days).unwrap_or_default();
        hash.wrapping_add(days)
    }

    pub(super) fn forgotten(&self, album: &Album) -> bool {
        album
            .last_played
            .is_none_or(|played| self.now.duration_since(played) >= FORGOTTEN_AFTER)
    }
}

pub(super) fn forgotten_favorites<'a>(
    favorites: impl IntoIterator<Item = &'a Album>,
    day: &FeaturedDay<'_>,
) -> Vec<Album> {
    let mut forgotten: Vec<Album> = favorites
        .into_iter()
        .filter(|album| day.forgotten(album))
        .cloned()
        .collect();
    forgotten.sort_by_key(|album| album.id.clone());
    forgotten.dedup_by(|left, right| left.id == right.id);
    forgotten
}

pub(super) fn featured_album(
    favorites: &[Album],
    fallback: &[Album],
    day: &FeaturedDay<'_>,
) -> Option<Album> {
    let source = if favorites.is_empty() {
        fallback
    } else {
        favorites
    };
    let mut candidates: Vec<Album> = source.to_vec();
    candidates.sort_by(|left, right| left.id.cmp(&right.id));
    candidates.dedup_by(|left, right| left.id == right.id);
    if candidates.is_empty() {
        return None;
    }
    let seed = day.seed();
    let count = u64::try_from(candidates.len())
        .ok()
        .filter(|&count| count > 0)?;
    let index = usize::try_from(seed % count).ok()?;
    candidates.into_iter().nth(index)
}

pub(super) fn render_featured(
    home: &Home,
    covers: &CoverCache<Shell>,
    owner: PageId,
    theme: &ActiveTheme,
    scale: f32,
) -> Option<El> {
    let album = home.featured.as_ref()?;
    let palette = &theme.palette;
    let id = album.id.clone();
    let cover = album.cover_art.as_ref().and_then(|art| covers.image(art));
    let cover_button = col()
        .key(format!("{FEATURED_ID}-0"))
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .focusable(false)
        .on_press(move |shell: &mut Shell, _: &mut Tx| shell.open_album(id.clone()))
        .child(render_cover(
            cover,
            IconName::Album,
            COVER_SIZE,
            TileShape::Square,
            palette,
        ));
    let mut subtitle_parts: Vec<String> = album.artists.display.clone().into_iter().collect();
    if let Some(year) = album.year {
        subtitle_parts.push(year.to_string());
    }
    let subtitle = subtitle_parts.join(SUBTITLE_SEPARATOR);
    let details = col()
        .grow(GROW)
        .min_w(ZERO_MIN_WIDTH)
        .gap(TEXT_GAP)
        .child(
            text(EYEBROW)
                .font(gpui_text_style(EYEBROW_SIZE, SEMIBOLD, scale))
                .color(palette.muted_text.into()),
        )
        .child(
            text(album.name.clone())
                .w_full()
                .truncate()
                .motion(Spring::NONE)
                .font(gpui_text_style(TITLE_SIZE, BOLD, scale))
                .color(palette.text.into()),
        )
        .child(
            text(subtitle)
                .w_full()
                .truncate()
                .motion(Spring::NONE)
                .font(gpui_text_style(SUBTITLE_SIZE, REGULAR, scale))
                .color(palette.muted_text.into()),
        )
        .child(
            row()
                .pt(ACTIONS_TOP)
                .gap(ACTIONS_GAP)
                .child(action_button(true, theme, scale))
                .child(action_button(false, theme, scale)),
        );
    let hero = row()
        .w_full()
        .items_end()
        .gap(HERO_GAP)
        .child(surface_press(cover_button))
        .child(details);
    let ids: HashSet<_> = album.cover_art.iter().cloned().collect();
    Some(cover_scope(
        FEATURED_ID,
        home.cover_revision(FEATURED_ID),
        owner,
        ids,
        hero,
    ))
}

fn action_button(primary: bool, theme: &ActiveTheme, scale: f32) -> El {
    let colors = theme.button_colors();
    let (key, label, glyph) = if primary {
        (FEATURED_PLAY_ID, PLAY_LABEL, IconName::Play)
    } else {
        (FEATURED_SHUFFLE_ID, SHUFFLE_LABEL, IconName::Shuffle)
    };
    let base = row()
        .key(key)
        .h(BUTTON_HEIGHT)
        .px(BUTTON_PADDING_X)
        .shrink_by(0.0)
        .items_center()
        .gap(BUTTON_GAP)
        .radius(BUTTON_RADIUS)
        .cursor(Cursor::Default)
        .focusable(true)
        .keyboard_focus_only()
        .preserve_focus_on_press(true)
        .tab_always(true)
        .press_on_return()
        .role("button")
        .label(label)
        .focus_ring(FOCUS_RING_WIDTH, 0.0, theme.focus_ring().into())
        .motion(Spring::NONE);
    let button = if primary {
        base.fill(colors.base.into())
            .hover_fill(colors.hover.into())
            .press_fill(colors.active.into())
            .on_press(|shell: &mut Shell, _: &mut Tx| shell.play_featured(false))
    } else {
        let input = theme.input_colors();
        let hover = crate::Rgba {
            a: input.border.a * OUTLINE_HOVER_ALPHA,
            ..input.border
        };
        let active = crate::Rgba {
            a: input.border.a * OUTLINE_ACTIVE_ALPHA,
            ..input.border
        };
        base.border_layout()
            .border(BUTTON_BORDER, input.border.into())
            .fill(input.background.into())
            .hover_fill(hover.into())
            .press_fill(active.into())
            .color(input.foreground.into())
            .on_press(|shell: &mut Shell, _: &mut Tx| shell.play_featured(true))
    };
    let tint = if primary {
        colors.label
    } else {
        theme.input_colors().foreground
    };
    button_press(button)
        .child(icon(glyph.icon(), BUTTON_ICON_SIZE).color(tint.into()))
        .child(
            text(label)
                .font(gpui_scaled_text_style(
                    BUTTON_FONT_SIZE,
                    REGULAR,
                    BUTTON_LINE_FACTOR,
                    scale,
                ))
                .color(tint.into()),
        )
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
    fn fallback_order_and_duplicates_do_not_change_the_featured_pick() -> Result<(), Box<dyn Error>>
    {
        let server = ServerId::try_from("server-1")?;
        let fallback = favorites()?;
        let mut reversed = fallback.clone();
        reversed.reverse();
        let duplicated = [&fallback[..], &fallback[..2]].concat();

        for day in 1..=28 {
            let expected = pick(&[], &fallback, day, &server)?;
            assert!(expected.is_some());
            assert_eq!(pick(&[], &reversed, day, &server)?, expected);
            assert_eq!(pick(&[], &duplicated, day, &server)?, expected);
        }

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
