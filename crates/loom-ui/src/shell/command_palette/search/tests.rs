use std::sync::Arc;
use std::time::Duration;

use loom_domain::{SearchQuery, Settings};
use loom_subsonic::{ErrorCode, SubsonicError};
use rune::Runtime;

use super::*;
use crate::MusicLibrary;
use crate::fixtures::FakeLibrary;
use crate::shell::test_support::open_library;

fn opened() -> Runtime<Shell> {
    let Some((mut runtime, _executor, _connector)) =
        open_library(FakeLibrary::default(), Settings::default())
    else {
        unreachable!("the test setup is available");
    };
    runtime.update(|shell, tx| {
        let _ = shell.open_command_palette(tx);
    });
    runtime.frame(0.0);
    runtime
}

fn search_inputs(
    runtime: &Runtime<Shell>,
) -> (PageId, u64, Arc<dyn MusicLibrary>, Arc<dyn LyricsIndex>) {
    let Some(browser) = runtime.state.browser() else {
        unreachable!("the library is open");
    };
    (
        browser.id,
        browser.palette.generation,
        Arc::clone(&browser.library),
        Arc::clone(&browser.lyrics),
    )
}

fn failure() -> Searched {
    Searched {
        result: Err(SubsonicError::Server {
            code: ErrorCode::Generic,
            message: None,
        }),
        lyrics: Vec::new(),
        latency: Duration::ZERO,
    }
}

#[test]
fn searching_only_redraws_when_the_status_changes() {
    let mut runtime = opened();
    let (owner, generation, library, lyrics) = search_inputs(&runtime);
    let Ok(query) = SearchQuery::try_from("joni") else {
        unreachable!("the query is valid");
    };
    let Ok(pages) = search_pages() else {
        unreachable!("the pages are valid");
    };
    assert_eq!(
        runtime.state.begin_palette_search(
            owner,
            generation,
            query.clone(),
            Arc::clone(&library),
            Arc::clone(&lyrics),
            pages,
        ),
        Change::Visible
    );

    let Ok(pages) = search_pages() else {
        unreachable!("the pages are valid");
    };
    assert_eq!(
        runtime.state.begin_palette_search(
            owner,
            generation,
            query.clone(),
            Arc::clone(&library),
            Arc::clone(&lyrics),
            pages,
        ),
        Change::Silent,
        "an already searching palette needs no redraw"
    );

    let Ok(items) = FakeLibrary::search_results() else {
        unreachable!("the fixture results are valid");
    };
    assert_eq!(
        runtime.state.finish_palette_search(
            owner,
            generation,
            query.clone(),
            Searched {
                result: Ok(items),
                lyrics: Vec::new(),
                latency: Duration::ZERO,
            },
        ),
        Change::Visible
    );

    let Ok(pages) = search_pages() else {
        unreachable!("the pages are valid");
    };
    assert_eq!(
        runtime
            .state
            .begin_palette_search(owner, generation, query, library, lyrics, pages,),
        Change::Silent,
        "keeping ready results while searching again needs no redraw"
    );
}

#[test]
fn a_failed_refresh_keeps_ready_results_without_a_redraw() {
    let mut runtime = opened();
    let (owner, generation, library, lyrics) = search_inputs(&runtime);
    let Ok(query) = SearchQuery::try_from("joni") else {
        unreachable!("the query is valid");
    };
    let Ok(items) = FakeLibrary::search_results() else {
        unreachable!("the fixture results are valid");
    };
    let _ = runtime.state.finish_palette_search(
        owner,
        generation,
        query.clone(),
        Searched {
            result: Ok(items),
            lyrics: Vec::new(),
            latency: Duration::ZERO,
        },
    );

    assert_eq!(
        runtime
            .state
            .finish_palette_search(owner, generation, query, failure(),),
        Change::Silent,
        "a failed refresh over shown results needs no redraw"
    );
    assert!(matches!(
        runtime
            .state
            .browser()
            .map(|browser| &browser.palette.results),
        Some(Results::Ready { .. })
    ));

    let Ok(query) = SearchQuery::try_from("other") else {
        unreachable!("the query is valid");
    };
    let Ok(pages) = search_pages() else {
        unreachable!("the pages are valid");
    };
    let _ = runtime
        .state
        .begin_palette_search(owner, generation, query, library, lyrics, pages);
}

#[test]
fn a_failed_search_only_redraws_when_it_first_fails() {
    let mut runtime = opened();
    let (owner, generation, library, lyrics) = search_inputs(&runtime);
    let Ok(query) = SearchQuery::try_from("joni") else {
        unreachable!("the query is valid");
    };
    let Ok(pages) = search_pages() else {
        unreachable!("the pages are valid");
    };
    let _ = runtime.state.begin_palette_search(
        owner,
        generation,
        query.clone(),
        library,
        lyrics,
        pages,
    );

    assert_eq!(
        runtime
            .state
            .finish_palette_search(owner, generation, query.clone(), failure()),
        Change::Visible
    );
    assert_eq!(
        runtime
            .state
            .finish_palette_search(owner, generation, query, failure()),
        Change::Silent,
        "staying failed needs no redraw"
    );
}

#[test]
fn track_count_only_redraws_when_the_footer_changes() {
    let mut runtime = opened();
    let Some(owner) = runtime.state.browser().map(|browser| browser.id) else {
        unreachable!("the library is open");
    };
    let Ok(Some(count)) = FakeLibrary::default().track_count() else {
        unreachable!("the fixture reports a track count");
    };
    assert_eq!(
        runtime
            .state
            .finish_palette_track_count(owner, Ok(Some(count))),
        Change::Visible
    );
    assert_eq!(
        runtime
            .state
            .finish_palette_track_count(owner, Ok(Some(count))),
        Change::Silent,
        "an unchanged track count needs no redraw"
    );
    runtime.state.close_command_palette();
    assert_eq!(
        runtime.state.finish_palette_track_count(owner, Ok(None)),
        Change::Silent,
        "the closed palette does not redraw for a track count"
    );
}
