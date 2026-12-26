use std::cmp::Reverse;
use std::collections::HashSet;

use jiff::{Timestamp, ZonedDateTime};
use loom_domain::{Album, CoverArtId, HomeShelf};
use rune::{Cursor, El, Spring, Tx, col, row, text};

use super::Home;
use super::render::cover_scope;
use crate::shell::Shell;
use crate::shell::album_tile::{TileShape, render_cover};
use crate::shell::library::PageId;
use crate::theme::gpui_text_style;
use crate::visual::page_section;
use crate::{ActiveTheme, CoverCache, IconName};

pub(super) const HEADING: &str = "Jump back in";
pub(super) const ROW_PREFIX: &str = "home-recent";
const VISIBLE_ROWS: usize = 7;

const SECONDS_PER_MINUTE: i64 = 60;
const SECONDS_PER_HOUR: i64 = 3_600;
const HOURS_PER_DAY: i64 = 24;
const LAST_WEEKDAY: i64 = 6;
const JUST_NOW: &str = "NOW";
const YESTERDAY: &str = "YESTERDAY";
const WEEKDAY_FORMAT: &str = "%a";
const SHORT_DATE_FORMAT: &str = "%b %-d";
const DATED_FORMAT: &str = "%b %-d %Y";

const ROW_HEIGHT: f32 = 56.0;
const ROW_PADDING_X: f32 = 12.0;
const ROW_GAP: f32 = 12.0;
const ROW_RADIUS: f32 = 8.0;
const COVER_SIZE: f32 = 40.0;
const TITLE_SIZE: f32 = 14.0;
const TEXT_WEIGHT: f32 = 400.0;
const ARTIST_SIZE: f32 = 13.0;
const TIME_SIZE: f32 = 11.0;
const ARTIST_WIDTH: f32 = 200.0;
const TIME_WIDTH: f32 = 96.0;
const ZERO_MIN_WIDTH: f32 = 0.0;
const GROW: f32 = 1.0;

pub(super) fn relative_time(now: &ZonedDateTime, played: Timestamp) -> String {
    let played = played.to_zoned_datetime(now.time_zone().clone());
    let days = now.date().duration_since(played.date()).as_hours() / HOURS_PER_DAY;
    let format = match days {
        ..=0 => return elapsed(now.timestamp().duration_since(played.timestamp()).as_secs()),
        1 => return YESTERDAY.to_owned(),
        2..=LAST_WEEKDAY => WEEKDAY_FORMAT,
        _ if played.year() == now.year() => SHORT_DATE_FORMAT,
        _ => DATED_FORMAT,
    };
    played.date().strftime(format).to_string().to_uppercase()
}

fn elapsed(seconds: i64) -> String {
    match seconds {
        ..SECONDS_PER_MINUTE => JUST_NOW.to_owned(),
        SECONDS_PER_MINUTE..SECONDS_PER_HOUR => format!("{}M AGO", seconds / SECONDS_PER_MINUTE),
        _ => format!("{}H AGO", seconds / SECONDS_PER_HOUR),
    }
}

pub(super) fn most_recent_first(albums: &mut [Album]) {
    albums.sort_by_key(|album| Reverse(album.last_played));
}

pub(super) fn played_labels(now: &ZonedDateTime, albums: &[Album]) -> Vec<Option<String>> {
    albums
        .iter()
        .map(|album| album.last_played.map(|played| relative_time(now, played)))
        .collect()
}

pub(super) fn render_recently_played(
    home: &Home,
    covers: &CoverCache<Shell>,
    owner: PageId,
    theme: &ActiveTheme,
    scale: f32,
) -> Option<El> {
    let albums = home.shelves.get(&HomeShelf::RecentlyPlayed)?;
    if albums.is_empty() {
        return None;
    }
    let palette = &theme.palette;
    let rows = albums
        .iter()
        .zip(
            home.played_labels
                .iter()
                .map(Option::as_deref)
                .chain(std::iter::repeat(None)),
        )
        .take(VISIBLE_ROWS)
        .enumerate()
        .map(|(position, (album, label))| {
            render_row(position, album, label, covers, palette, scale)
        })
        .collect::<Vec<_>>();
    let ids: HashSet<CoverArtId> = albums
        .iter()
        .take(VISIBLE_ROWS)
        .filter_map(|album| album.cover_art.clone())
        .collect();
    let scoped = cover_scope(
        ROW_PREFIX,
        home.cover_revision(ROW_PREFIX),
        owner,
        ids,
        col().w_full().children(rows),
    );
    Some(page_section(HEADING, scoped, palette, scale))
}

fn render_row(
    position: usize,
    album: &Album,
    label: Option<&str>,
    covers: &CoverCache<Shell>,
    palette: &crate::Palette,
    scale: f32,
) -> El {
    let id = album.id.clone();
    let mut row_el = row()
        .key(format!("{ROW_PREFIX}-{position}"))
        .w_full()
        .h(ROW_HEIGHT)
        .px(ROW_PADDING_X)
        .items_center()
        .gap(ROW_GAP)
        .radius(ROW_RADIUS)
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .hover_fill(palette.hover_background.into())
        .on_press(move |shell: &mut Shell, _: &mut Tx| shell.open_album(id.clone()))
        .focusable(false)
        .child(render_cover(
            album.cover_art.as_ref().and_then(|art| covers.image(art)),
            IconName::Album,
            COVER_SIZE,
            TileShape::Square,
            palette,
        ))
        .child(
            text(album.name.clone())
                .grow(GROW)
                .min_w(ZERO_MIN_WIDTH)
                .truncate()
                .motion(Spring::NONE)
                .font(gpui_text_style(TITLE_SIZE, TEXT_WEIGHT, scale))
                .color(palette.text.into()),
        )
        .child(
            text(album.artists.display.clone().unwrap_or_default())
                .w(ARTIST_WIDTH)
                .shrink_by(ZERO_MIN_WIDTH)
                .truncate()
                .motion(Spring::NONE)
                .font(gpui_text_style(ARTIST_SIZE, TEXT_WEIGHT, scale))
                .color(palette.muted_text.into()),
        );
    if let Some(label) = label {
        row_el = row_el.child(
            row()
                .w(TIME_WIDTH)
                .shrink_by(ZERO_MIN_WIDTH)
                .justify_end()
                .child(
                    text(label.to_owned())
                        .font(gpui_text_style(TIME_SIZE, TEXT_WEIGHT, scale))
                        .color(palette.muted_text.into()),
                ),
        );
    }
    row_el
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use jiff::{Timestamp, ZonedDateTime};

    use super::relative_time;

    const ZONE: &str = "Europe/Madrid";

    fn at(local: &str) -> Result<ZonedDateTime, Box<dyn Error>> {
        Ok(format!("{local}[{ZONE}]").parse()?)
    }

    fn played(local: &str) -> Result<Timestamp, Box<dyn Error>> {
        Ok(at(local)?.timestamp())
    }

    #[test]
    fn labels_a_play_from_earlier_today_in_hours_or_minutes() -> Result<(), Box<dyn Error>> {
        let now = at("2026-12-04T15:00:00")?;

        assert_eq!(
            relative_time(&now, played("2026-12-04T12:00:00")?),
            "3H AGO"
        );
        assert_eq!(
            relative_time(&now, played("2026-12-04T14:35:00")?),
            "25M AGO"
        );
        assert_eq!(relative_time(&now, played("2026-12-04T14:59:30")?), "NOW");

        Ok(())
    }

    #[test]
    fn labels_a_play_from_the_day_before_as_yesterday() -> Result<(), Box<dyn Error>> {
        let now = at("2026-12-04T01:00:00")?;

        assert_eq!(
            relative_time(&now, played("2026-12-03T22:00:00")?),
            "YESTERDAY"
        );

        Ok(())
    }

    #[test]
    fn labels_a_play_from_this_week_with_its_weekday() -> Result<(), Box<dyn Error>> {
        let now = at("2026-12-04T15:00:00")?;

        assert_eq!(relative_time(&now, played("2026-11-30T09:00:00")?), "MON");
        assert_eq!(relative_time(&now, played("2026-11-28T20:00:00")?), "SAT");

        Ok(())
    }

    #[test]
    fn labels_a_play_older_than_a_week_with_a_short_date() -> Result<(), Box<dyn Error>> {
        let now = at("2026-12-04T15:00:00")?;

        assert_eq!(
            relative_time(&now, played("2026-11-27T15:00:00")?),
            "NOV 27"
        );
        assert_eq!(
            relative_time(&now, played("2025-12-24T10:00:00")?),
            "DEC 24 2025"
        );

        Ok(())
    }

    #[test]
    fn uses_the_local_day_rather_than_utc() -> Result<(), Box<dyn Error>> {
        let now = at("2026-12-04T01:30:00")?;
        let before_utc_midnight = "2026-12-03T23:45:00Z".parse::<Timestamp>()?;

        assert_eq!(relative_time(&now, before_utc_midnight), "45M AGO");

        Ok(())
    }
}
