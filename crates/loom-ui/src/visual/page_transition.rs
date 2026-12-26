use std::time::Duration;

use rune::{Beat, El, el};

use super::entrance::{entrance, rise};

const PAGE_ID: &str = "page";
const PAGE_ENTRANCE: Duration = Duration::from_millis(260);
const PAGE_RISE: f32 = 10.0;
const PAGE_BEATS: [Beat; 2] = rise(PAGE_ENTRANCE, PAGE_RISE);

#[must_use]
pub fn page_transition(key: impl Into<String>, page: El) -> El {
    entrance(
        key,
        el().w_full()
            .h_full()
            .child(el().key(PAGE_ID).w_full().h_full().child(page)),
        &PAGE_BEATS,
    )
}
