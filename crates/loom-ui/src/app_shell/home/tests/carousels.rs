use super::*;

const HORIZONTAL_SCROLL: f32 = 240.0;
const VERTICAL_SCROLL: f32 = 180.0;

#[test]
fn every_listen_now_row_keeps_its_own_scroll_position() {
    const SCROLLED: f32 = -120.0;
    let scrolls = crate::app_shell::home::RowScrolls::new();
    let rows: Vec<HomeRow> = HomeRow::all().collect();
    assert_eq!(rows.len(), HomeRow::COUNT, "every row is listed once");

    for row in &rows {
        scrolls.get(*row).set_offset(point(px(SCROLLED), px(0.0)));
        for other in rows.iter().filter(|other| *other != row) {
            assert_eq!(
                scrolls.get(*other).offset().x,
                px(0.0),
                "scrolling {row:?} moved {other:?}"
            );
        }
        scrolls.get(*row).set_offset(point(px(0.0), px(0.0)));
    }
}

#[gpui::test]
fn a_carousel_keeps_its_horizontal_offset_after_a_rerender(cx: &mut TestAppContext) {
    let opened = open_home(cx, FakeLibrary::with_albums(CAROUSEL_ALBUMS));
    assert!(opened.is_some(), "the home page opens");
    let Some((window, shell)) = opened else {
        return;
    };
    let home = home_page(cx, &shell);
    assert!(home.is_some(), "the home page shows");
    let Some(home) = home else {
        return;
    };

    let row = HomeRow::Shelf(DiscoveryShelf::RecentlyAdded);
    let tile = (DiscoveryShelf::RecentlyAdded.tile_prefix(), 0_usize);
    scroll_into_view(cx, window, tile);
    let page_before = cx.read(|cx| home.read(cx).scroll.offset().y);

    let scrolled = cx.update_window(window, |_, window, cx| {
        window.scroll(
            tile,
            ScrollDelta::Pixels(point(px(-HORIZONTAL_SCROLL), px(0.0))),
            cx,
        );
    });
    assert!(scrolled.is_ok(), "the window is open");

    let offset = cx.read(|cx| home.read(cx).row_scrolls.get(row).offset());
    assert_eq!(offset.x, px(-HORIZONTAL_SCROLL), "the carousel scrolls");
    assert_eq!(offset.y, px(0.0), "the carousel only scrolls sideways");
    assert_eq!(
        cx.read(|cx| home.read(cx).scroll.offset().y),
        page_before,
        "scrolling a carousel sideways leaves the page alone"
    );

    home.update(cx, |_, cx| cx.notify());
    let rendered = cx.update_window(window, |_, window, cx| window.render_frame(cx));
    assert!(rendered.is_ok(), "the window is open");

    assert_eq!(
        cx.read(|cx| home.read(cx).row_scrolls.get(row).offset().x),
        px(-HORIZONTAL_SCROLL),
        "the carousel keeps its offset while the page re-renders"
    );
}

#[gpui::test]
fn scrolling_vertically_over_a_carousel_scrolls_the_page(cx: &mut TestAppContext) {
    let opened = open_home(cx, FakeLibrary::with_albums(CAROUSEL_ALBUMS));
    assert!(opened.is_some(), "the home page opens");
    let Some((window, shell)) = opened else {
        return;
    };
    let home = home_page(cx, &shell);
    assert!(home.is_some(), "the home page shows");
    let Some(home) = home else {
        return;
    };

    let row = HomeRow::Shelf(DiscoveryShelf::MostPlayed);
    let tile = (DiscoveryShelf::MostPlayed.tile_prefix(), 0_usize);
    scroll_into_view(cx, window, tile);
    let page_before = cx.read(|cx| home.read(cx).scroll.offset().y);
    let row_before = cx.read(|cx| home.read(cx).row_scrolls.get(row).offset().x);

    let scrolled = cx.update_window(window, |_, window, cx| {
        window.scroll(
            tile,
            ScrollDelta::Pixels(point(px(0.0), px(-VERTICAL_SCROLL))),
            cx,
        );
    });
    assert!(scrolled.is_ok(), "the window is open");

    assert!(
        cx.read(|cx| home.read(cx).scroll.offset().y) < page_before,
        "a vertical wheel over a carousel scrolls the page"
    );
    assert_eq!(
        cx.read(|cx| home.read(cx).row_scrolls.get(row).offset().x),
        row_before,
        "a vertical wheel over a carousel does not scroll it sideways"
    );
}
