use std::time::Duration;

use rune::{El, el};

use super::entrance::passing_entrance;

const PAGE_ID: &str = "page";
const PAGE_ENTRANCE: Duration = Duration::from_millis(260);
const PAGE_RISE: f32 = 10.0;

#[must_use]
pub fn page_transition(key: impl Into<String>, page: El) -> El {
    passing_entrance(
        key,
        el().w_full()
            .h_full()
            .child(el().key(PAGE_ID).w_full().h_full().child(page)),
        PAGE_ENTRANCE,
        PAGE_RISE,
    )
}
