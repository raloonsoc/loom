use std::cell::RefCell;

use loom_domain::{CoverArtId, Track};
use rune::{El, Image, ImageId};

use super::Shell;
use super::immersive::Immersion;
use super::library::{Browser, LibraryContent, ShownPage};
use super::player_bar::Player;
use super::screen::{Page, Screen};
use super::sidebar::LibraryView;
use crate::background::{Background, Change, Task};
use crate::theme::Tint;
use crate::{ActiveTheme, CoverTint, CoverTones, Rgba, extract_colors};

mod canvas;
#[cfg(test)]
mod tests;

use canvas::Canvas;

const PHOTO_COLORS_TASK: &str = "loom-photo-colors";

pub(super) enum PageCover<'a> {
    Arriving,
    Without,
    Art(&'a CoverArtId),
    Photo(&'a Image),
}

impl<'a> From<Option<&'a CoverArtId>> for PageCover<'a> {
    fn from(cover: Option<&'a CoverArtId>) -> Self {
        cover.map_or(Self::Without, Self::Art)
    }
}

#[derive(Clone)]
enum Found {
    Waiting,
    Nothing,
    Tones(CoverTones),
}

impl From<CoverTint> for Found {
    fn from(tint: CoverTint) -> Self {
        match tint {
            CoverTint::Pending => Self::Waiting,
            CoverTint::Missing => Self::Nothing,
            CoverTint::Ready(colors) => Self::Tones(colors.tones()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    Page,
    Around,
}

#[derive(Debug, Clone, PartialEq)]
struct Source {
    tones: CoverTones,
    tint: Tint,
    origin: Origin,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Themes {
    pub(super) window: ActiveTheme,
    pub(super) page: ActiveTheme,
}

struct Dressed {
    plain: ActiveTheme,
    source: Option<Source>,
    themes: Themes,
}

struct Photo {
    image: ImageId,
    found: Found,
    _task: Option<Task>,
}

#[derive(Default)]
struct State {
    song: Option<CoverTones>,
    photo: Option<Photo>,
    dressed: Option<Dressed>,
}

pub(super) struct Ambience {
    background: Background<Shell>,
    canvas: Canvas,
    state: RefCell<State>,
}

impl Ambience {
    pub(super) fn new(background: Background<Shell>) -> Self {
        Self {
            canvas: Canvas::new(background.clone()),
            background,
            state: RefCell::default(),
        }
    }

    pub(super) fn dress(&self, shell: &Shell, plain: &ActiveTheme, still: bool) -> Themes {
        let source = if plain.palette.contrast.is_increased() {
            None
        } else {
            self.source(shell)
        };
        let known = self
            .state
            .borrow()
            .dressed
            .as_ref()
            .filter(|dressed| dressed.plain == *plain && dressed.source == source)
            .map(|dressed| dressed.themes);
        if let Some(themes) = known {
            return themes;
        }
        let themes = themes(plain, source.as_ref());
        self.state.borrow_mut().dressed = Some(Dressed {
            plain: *plain,
            source: source.clone(),
            themes,
        });
        let glowing = source.filter(|source| source.tint == Tint::Glowing);
        if let (Some(source), Some(browser)) = (glowing, shell.browser()) {
            self.canvas.wash(
                &themes.window,
                source.tones.all,
                &browser.covers.images,
                still,
            );
        } else {
            self.canvas.flat(&themes.window, still);
        }
        themes
    }

    pub(super) fn ground(&self, theme: &ActiveTheme) -> Rgba {
        self.canvas.ground(theme)
    }

    pub(super) fn layers(
        &self,
        theme: &ActiveTheme,
        immersion: Immersion,
        window: (f32, f32),
    ) -> Vec<El> {
        self.canvas.layers(theme, immersion, window)
    }

    fn source(&self, shell: &Shell) -> Option<Source> {
        let Screen::Library {
            page,
            content: LibraryContent::Ready(browser),
            ..
        } = &shell.screen
        else {
            self.state.borrow_mut().song = None;
            return None;
        };
        self.follow_song(browser);
        if let Page::Library(view) = *page
            && let Some((cover, tint)) = page_cover(shell, browser, browser.shown(view))
        {
            match self.colors_of(&cover, browser) {
                Found::Waiting => {}
                Found::Nothing => return None,
                Found::Tones(tones) => {
                    return Some(Source {
                        tones,
                        tint,
                        origin: Origin::Page,
                    });
                }
            }
        }
        let tones = match current_song(browser) {
            Some(_) => self.state.borrow().song.clone()?,
            None => featured_tones(*page, browser)?,
        };
        Some(Source {
            tones,
            tint: Tint::Glowing,
            origin: Origin::Around,
        })
    }

    fn colors_of(&self, cover: &PageCover<'_>, browser: &Browser) -> Found {
        match cover {
            PageCover::Arriving => Found::Waiting,
            PageCover::Without => Found::Nothing,
            PageCover::Art(cover) => browser.covers.tint(cover).into(),
            PageCover::Photo(photo) => self.colors_of_photo(photo),
        }
    }

    fn follow_song(&self, browser: &Browser) {
        let cover = current_song(browser).and_then(|track| track.cover_art.as_ref());
        let found = cover.map_or(Found::Nothing, |cover| browser.covers.tint(cover).into());
        let mut state = self.state.borrow_mut();
        match found {
            Found::Waiting => {}
            Found::Nothing => state.song = None,
            Found::Tones(tones) => state.song = Some(tones),
        }
    }

    fn colors_of_photo(&self, photo: &Image) -> Found {
        let id = photo.id();
        let mut state = self.state.borrow_mut();
        if let Some(known) = state.photo.as_ref().filter(|known| known.image == id) {
            return known.found.clone();
        }
        let image = photo.clone();
        let scheduled = self.background.run(
            PHOTO_COLORS_TASK,
            move || extract_colors(&image),
            move |shell, colors, _| {
                let mut state = shell.ambience.state.borrow_mut();
                let Some(photo) = state.photo.as_mut().filter(|photo| photo.image == id) else {
                    return Change::Silent;
                };
                photo.found = colors.map_or(Found::Nothing, |colors| Found::Tones(colors.tones()));
                Change::Visible
            },
        );
        let (task, found) = match scheduled {
            Ok(task) => (Some(task), Found::Waiting),
            Err(error) => {
                tracing::warn!(%error, "could not schedule reading the colors of the photo");
                (None, Found::Nothing)
            }
        };
        state.photo = Some(Photo {
            image: id,
            found: found.clone(),
            _task: task,
        });
        found
    }

    #[cfg(test)]
    pub(super) fn pictures(&self) -> Vec<Image> {
        self.canvas.pictures()
    }

    #[cfg(test)]
    pub(super) fn themes(&self) -> Option<Themes> {
        self.state
            .borrow()
            .dressed
            .as_ref()
            .map(|dressed| dressed.themes)
    }
}

fn themes(plain: &ActiveTheme, source: Option<&Source>) -> Themes {
    let window = source.map_or(*plain, |source| {
        plain.tinted(source.tones.page(plain.appearance).as_slice(), source.tint)
    });
    let page = source
        .filter(|source| source.origin == Origin::Page)
        .map_or(window, |source| window.with_cover_accent(&source.tones.all));
    Themes { window, page }
}

fn current_song(browser: &Browser) -> Option<&Track> {
    browser.player.as_ref().and_then(Player::current)
}

fn featured_tones(page: Page, browser: &Browser) -> Option<CoverTones> {
    if !matches!(page, Page::Library(LibraryView::Home)) {
        return None;
    }
    match browser.covers.tint(browser.home.featured_cover()?) {
        CoverTint::Ready(colors) => Some(colors.tones()),
        CoverTint::Pending | CoverTint::Missing => None,
    }
}

fn page_cover<'a>(
    shell: &'a Shell,
    browser: &'a Browser,
    shown: Option<ShownPage>,
) -> Option<(PageCover<'a>, Tint)> {
    match shown? {
        ShownPage::Album(_) => Some((browser.album.as_ref()?.page_cover(), Tint::Even)),
        ShownPage::Artist(_) => Some((
            browser.artist.as_ref()?.page_cover(&browser.covers),
            Tint::Even,
        )),
        ShownPage::Playlist(_) => {
            Some((browser.playlist.as_ref()?.page_cover(shell), Tint::Glowing))
        }
        ShownPage::Filtered(_) | ShownPage::View(..) => None,
    }
}
