use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use loom_domain::CoverArtId;
use rune::{El, Image, ImageCache, el};

use super::Shell;
use super::library::{LibraryContent, PageId, ShownPage};
use super::screen::{Page, Screen};
use crate::background::{Background, Change, Task};
use crate::cover_cache::CoverPixels;
use crate::page_picture::{Bitmap, Framing, Look, PICTURE_HEIGHT, prepare};
use crate::theme::Beneath;
use crate::visual::entrance::passing_entrance;
use crate::{ActiveTheme, CoverCache, CoverTint};

pub(in crate::shell) const PICTURE_KEY: &str = "page-picture";
pub(in crate::shell) const PREPARE_TASK: &str = "loom-page-picture";
pub(in crate::shell) const RESIZE_REST: Duration = Duration::from_millis(150);
const APPEARANCE_TIME: Duration = Duration::from_millis(180);
const APPEARANCE_RISE: f32 = 0.0;

#[derive(Debug, Clone, PartialEq)]
struct Wanted {
    cover: CoverArtId,
    size: Option<[u32; 2]>,
    framing: Framing,
    look: Look,
}

impl Wanted {
    fn only_resized(&self, next: &Self) -> bool {
        self.framing != next.framing
            && self.framing.focus.to_bits() == next.framing.focus.to_bits()
            && *next
                == Self {
                    framing: next.framing,
                    ..self.clone()
                }
    }
}

#[derive(Default)]
struct State {
    wanted: Option<Wanted>,
    shown: Option<Image>,
    task: Option<Task>,
}

pub(in crate::shell) struct PagePicture {
    owner: PageId,
    page: PageId,
    background: Background<Shell>,
    state: RefCell<State>,
}

impl PagePicture {
    pub(in crate::shell) fn new(
        owner: PageId,
        page: PageId,
        background: Background<Shell>,
    ) -> Self {
        Self {
            owner,
            page,
            background,
            state: RefCell::default(),
        }
    }

    pub(in crate::shell) fn follow(
        &self,
        covers: &CoverCache<Shell>,
        cover: Option<&CoverArtId>,
        framing: Framing,
        theme: &ActiveTheme,
    ) {
        let mut state = self.state.borrow_mut();
        let Some(cover) = cover else {
            *state = State::default();
            return;
        };
        if state
            .wanted
            .as_ref()
            .is_some_and(|wanted| &wanted.cover != cover)
        {
            *state = State::default();
        }
        let Some(image) = covers.sharpest(cover) else {
            return;
        };
        if matches!(covers.tint(cover), CoverTint::Pending) {
            return;
        }
        let wanted = Wanted {
            cover: cover.clone(),
            size: image.size(),
            framing,
            look: Look {
                appearance: theme.appearance,
                page: theme.palette.page_ground(),
                text: theme.palette.text,
                small_text: theme.palette.muted_text,
                glass: theme
                    .chrome_glass(Beneath::ShadedPicture)
                    .hardest_to_read_on(),
                control: theme.quiet_button_colors().base,
            },
        };
        if state.wanted.as_ref() == Some(&wanted) {
            return;
        }
        let delay = if state
            .wanted
            .as_ref()
            .is_some_and(|before| before.only_resized(&wanted))
        {
            RESIZE_REST
        } else {
            Duration::ZERO
        };
        state.task = covers
            .sharpest_pixels(cover)
            .and_then(|pixels| self.prepare(pixels, Arc::clone(&covers.images), &wanted, delay));
        state.wanted = Some(wanted);
    }

    fn prepare(
        &self,
        cover: CoverPixels,
        images: Arc<ImageCache>,
        wanted: &Wanted,
        delay: Duration,
    ) -> Option<Task> {
        let (owner, page) = (self.owner, self.page);
        let (framing, look) = (wanted.framing, wanted.look);
        let scheduled = self.background.run_after(
            PREPARE_TASK,
            delay,
            move || finished(&cover, &images, framing, &look),
            move |shell, picture, tx| {
                if !shell.motion_reduced() {
                    tx.animated();
                }
                let Some(shown) = shell.page_picture(owner, page) else {
                    return Change::Silent;
                };
                shown.show(picture);
                Change::Visible
            },
        );
        match scheduled {
            Ok(task) => Some(task),
            Err(error) => {
                tracing::warn!(%error, "could not schedule preparing the picture of the page");
                None
            }
        }
    }

    fn show(&self, picture: Option<Image>) {
        let mut state = self.state.borrow_mut();
        state.task = None;
        state.shown = picture;
    }

    pub(in crate::shell) fn render(&self) -> Option<El> {
        let state = self.state.borrow();
        let image = state.shown.as_ref()?;
        let picture = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), None)
            .w_full()
            .h(PICTURE_HEIGHT)
            .pixels(image.pixels());
        Some(passing_entrance(
            PICTURE_KEY,
            picture,
            APPEARANCE_TIME,
            APPEARANCE_RISE,
        ))
    }

    fn is_shown(&self) -> bool {
        self.state.borrow().shown.is_some()
    }

    #[cfg(test)]
    pub(in crate::shell) fn image(&self) -> Option<Image> {
        self.state.borrow().shown.clone()
    }
}

fn finished(
    cover: &CoverPixels,
    images: &ImageCache,
    framing: Framing,
    look: &Look,
) -> Option<Image> {
    let frame = cover.read()?;
    let cover = Bitmap {
        width: u16::try_from(frame.width).ok()?,
        height: u16::try_from(frame.height).ok()?,
        rgba: frame.rgba,
    };
    let picture = prepare(&cover, framing, look)?;
    let image = images.rgba(picture.width.into(), picture.height.into(), picture.rgba);
    match image.wait() {
        Ok(_) => Some(image),
        Err(error) => {
            tracing::warn!(%error, "could not finish the picture of the page");
            None
        }
    }
}

impl Shell {
    pub(in crate::shell) fn shows_picture(&self) -> bool {
        let Screen::Library {
            page: Page::Library(view),
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return false;
        };
        let picture = match browser.shown(*view) {
            Some(ShownPage::Album(_)) => browser.album.as_ref().map(|page| &page.picture),
            Some(ShownPage::Artist(_)) => browser.artist.as_ref().map(|page| &page.picture),
            _ => None,
        };
        picture.is_some_and(PagePicture::is_shown)
    }

    fn page_picture(&self, owner: PageId, page: PageId) -> Option<&PagePicture> {
        let browser = self.browser_owned(owner)?;
        let album = browser.album.as_ref().map(|album| &album.picture);
        let artist = browser.artist.as_ref().map(|artist| &artist.picture);
        album
            .into_iter()
            .chain(artist)
            .find(|picture| picture.page == page)
    }

    #[cfg(test)]
    pub(in crate::shell) fn window_pictures(&self) -> Vec<Image> {
        let drawn = self.browser().into_iter().flat_map(|browser| {
            let album = browser.album.as_ref().map(|album| &album.picture);
            let artist = browser.artist.as_ref().map(|artist| &artist.picture);
            album
                .into_iter()
                .chain(artist)
                .filter_map(PagePicture::image)
                .chain(browser.home.card_colors())
                .chain(browser.covers.ready())
        });
        drawn.chain(self.ambience.pictures()).collect()
    }
}

pub(in crate::shell) fn pictured<'a>(
    theme: &ActiveTheme,
    cover: Option<&'a CoverArtId>,
) -> Option<&'a CoverArtId> {
    cover.filter(|_| !theme.palette.contrast.is_increased())
}

#[cfg(test)]
mod tests;
