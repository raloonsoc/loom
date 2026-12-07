use std::cmp::Reverse;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, Entity, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, div, px,
};
use jiff::{Timestamp, ZonedDateTime};
use loom_domain::Album;

use super::HomePage;
use crate::app_shell::album_grid::OpenAlbum;
use crate::app_shell::album_tile::{TileShape, render_cover};
use crate::app_shell::cover_cache::CoverCache;
use crate::assets::IconName;
use crate::theme::palette;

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
const ARTIST_SIZE: f32 = 13.0;
const TIME_SIZE: f32 = 11.0;
const ARTIST_WIDTH: f32 = 200.0;
const TIME_WIDTH: f32 = 96.0;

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

pub(super) fn played_labels(now: &ZonedDateTime, albums: &[Album]) -> Vec<Option<SharedString>> {
    albums
        .iter()
        .map(|album| {
            album
                .last_played
                .map(|played| relative_time(now, played).into())
        })
        .collect()
}

pub(super) fn render_recently_played(
    albums: &[Album],
    labels: &[Option<SharedString>],
    covers: &Entity<CoverCache>,
    cx: &mut Context<HomePage>,
) -> AnyElement {
    let rows = albums
        .iter()
        .zip(labels.iter().cloned().chain(std::iter::repeat(None)))
        .take(VISIBLE_ROWS)
        .enumerate()
        .map(|(position, (album, label))| {
            let cover = album
                .cover_art
                .as_ref()
                .and_then(|id| covers.update(cx, |covers, cx| covers.cover(id, cx)));
            let id = album.id.clone();
            div()
                .id((ROW_PREFIX, position))
                .test_support()
                .h(px(ROW_HEIGHT))
                .px(px(ROW_PADDING_X))
                .flex()
                .items_center()
                .gap(px(ROW_GAP))
                .rounded(px(ROW_RADIUS))
                .cursor_pointer()
                .hover(|row| row.bg(palette(cx).hover_background))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenAlbum(id.clone()))))
                .child(render_cover(
                    cover,
                    IconName::Album,
                    px(COVER_SIZE),
                    TileShape::Square,
                    cx,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(TITLE_SIZE))
                        .truncate()
                        .child(album.name.clone()),
                )
                .child(
                    div()
                        .w(px(ARTIST_WIDTH))
                        .flex_none()
                        .text_size(px(ARTIST_SIZE))
                        .text_color(palette(cx).muted_text)
                        .truncate()
                        .child(album.artists.display.clone().unwrap_or_default()),
                )
                .when_some(label, |row, label| {
                    row.child(
                        div()
                            .w(px(TIME_WIDTH))
                            .flex_none()
                            .flex()
                            .justify_end()
                            .text_size(px(TIME_SIZE))
                            .text_color(palette(cx).muted_text)
                            .child(label),
                    )
                })
        })
        .collect::<Vec<_>>();
    div().flex().flex_col().children(rows).into_any_element()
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
