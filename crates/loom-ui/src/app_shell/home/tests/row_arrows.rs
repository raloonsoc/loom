use gpui_kit::Pixels;

use super::*;
use crate::app_shell::home::row_arrows::Direction;

const ROW: HomeRow = HomeRow::Shelf(DiscoveryShelf::RandomPicks);

fn random_picks(cx: &mut TestAppContext) -> Option<(AnyWindowHandle, Entity<HomePage>)> {
    let (window, shell) = open_home(cx, FakeLibrary::with_albums(CAROUSEL_ALBUMS))?;
    let home = home_page(cx, &shell)?;
    scroll_into_view(
        cx,
        window,
        (DiscoveryShelf::RandomPicks.tile_prefix(), 0_usize),
    );
    Some((window, home))
}

fn row_offset(cx: &TestAppContext, home: &Entity<HomePage>) -> Pixels {
    cx.read(|cx| home.read(cx).row_scrolls.get(ROW).offset().x)
}

#[gpui::test]
fn next_pages_a_carousel_forward_and_previous_brings_it_back(cx: &mut TestAppContext) {
    let opened = random_picks(cx);
    assert!(opened.is_some(), "Listen Now opens with random picks");
    let Some((window, home)) = opened else { return };

    assert!(click(cx, window, Direction::Next.arrow_id(ROW)).is_some());
    assert!(
        row_offset(cx, &home) < px(0.0),
        "next moves the carousel forward"
    );

    assert!(click(cx, window, Direction::Previous.arrow_id(ROW)).is_some());
    assert_eq!(
        row_offset(cx, &home),
        px(0.0),
        "previous brings it back to the start"
    );
}
