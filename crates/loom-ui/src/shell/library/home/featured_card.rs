use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Arc;

use loom_domain::{Album, CoverArtId};
use rune::{Cursor, El, Image, ImageCache, Spring, SurfaceFit, Tx, col, el, row, text};

use super::Home;
use super::featured::FEATURED_ID;
use super::render::cover_scope;
use super::shelves::RowContext;
use crate::background::{Background, Change, Task};
use crate::page_picture::wash_picture;
use crate::shell::Shell;
use crate::shell::album_tile::{TileShape, render_cover};
use crate::shell::library::PageId;
use crate::theme::{CoverCard, Wash, gpui_scaled_text_style};
use crate::visual::{PillKind, pill_button, round_button, surface_press, truncated_text};
use crate::{ActiveTheme, CoverCache, CoverTint, IconName};

pub(super) const FEATURED_PLAY_ID: &str = "home-featured-play";
pub(super) const FEATURED_SHUFFLE_ID: &str = "home-featured-shuffle";
pub(super) const CARD_HEIGHT: f32 = COVER_SIZE + 2.0 * PADDING;
const CARD_KEY: &str = "home-featured-card";
const COLORS_KEY: &str = "home-featured-colors";
const COLORS_TASK: &str = "loom-featured-colors";
const EYEBROW: &str = "Featured today";
const PLAY_LABEL: &str = "Play";
const SHUFFLE_LABEL: &str = "Shuffle";
const SUBTITLE_SEPARATOR: &str = " · ";
const PADDING: f32 = 18.0;
const CARD_RADIUS: f32 = 26.0;
const COVER_SIZE: f32 = 204.0;
const COVER_RADIUS: f32 = 16.0;
const COVER_GAP: f32 = 22.0;
const TEXT_BOTTOM: f32 = 4.0;
const EYEBROW_SIZE: f32 = 13.0;
const EYEBROW_WEIGHT: f32 = 600.0;
const EYEBROW_BOTTOM: f32 = 6.0;
const TITLE_SIZE: f32 = 32.0;
const TITLE_WEIGHT: f32 = 700.0;
const TITLE_LINE: f32 = 1.1;
const TITLE_TRACKING: f32 = -0.03;
const TITLE_LINES: usize = 2;
const SUBTITLE_SIZE: f32 = 15.0;
const SUBTITLE_WEIGHT: f32 = 400.0;
const SUBTITLE_TOP: f32 = 5.0;
const TEXT_LINE: f32 = 1.4;
const ACTIONS_TOP: f32 = 18.0;
const ACTIONS_GAP: f32 = 8.0;
const BUTTON_SIZE: f32 = 40.0;

#[derive(Default)]
struct State {
    cover: Option<CoverArtId>,
    look: Option<CoverCard>,
    painted: Option<Image>,
    task: Option<Task>,
}

pub(super) struct FeaturedCard {
    owner: PageId,
    background: Background<Shell>,
    state: RefCell<State>,
}

impl FeaturedCard {
    pub(super) fn new(owner: PageId, background: Background<Shell>) -> Self {
        Self {
            owner,
            background,
            state: RefCell::default(),
        }
    }

    fn follow(
        &self,
        covers: &CoverCache<Shell>,
        cover: Option<&CoverArtId>,
        theme: &ActiveTheme,
    ) -> Option<CoverCard> {
        let look = cover.and_then(|cover| match covers.tint(cover) {
            CoverTint::Ready(colors) => theme.cover_card(&colors.tones().all),
            CoverTint::Pending | CoverTint::Missing => None,
        });
        let mut state = self.state.borrow_mut();
        if state.cover.as_ref() == cover
            && state.look.map(|look| look.wash) == look.map(|look| look.wash)
        {
            state.look = look;
            return look;
        }
        *state = State {
            cover: cover.cloned(),
            look,
            painted: None,
            task: look.and_then(|look| self.paint(look.wash, Arc::clone(&covers.images))),
        };
        look
    }

    fn paint(&self, wash: Wash, images: Arc<ImageCache>) -> Option<Task> {
        let owner = self.owner;
        let scheduled = self.background.run(
            COLORS_TASK,
            move || painted(&wash, &images),
            move |shell: &mut Shell, image, _| {
                let Some(browser) = shell.browser_owned_mut(owner) else {
                    return Change::Silent;
                };
                browser.home.card.finish(&wash, image)
            },
        );
        match scheduled {
            Ok(task) => Some(task),
            Err(error) => {
                tracing::warn!(%error, "could not schedule the colors of the featured album");
                None
            }
        }
    }

    fn finish(&self, wash: &Wash, image: Option<Image>) -> Change {
        let mut state = self.state.borrow_mut();
        if state.look.map(|look| look.wash) != Some(*wash) {
            return Change::Silent;
        }
        state.task = None;
        state.painted = image;
        Change::Visible
    }

    fn colors(&self) -> Option<El> {
        let state = self.state.borrow();
        let image = state.painted.as_ref()?;
        let colors = el()
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .radius(CARD_RADIUS)
            .motion(Spring::NONE)
            .pixels_fit(image.pixels(), SurfaceFit::Fill);
        Some(colors.key(COLORS_KEY))
    }

    #[cfg(test)]
    pub(super) fn image(&self) -> Option<Image> {
        self.state.borrow().painted.clone()
    }
}

fn painted(wash: &Wash, images: &ImageCache) -> Option<Image> {
    let picture = wash_picture(wash);
    let image = images.rgba(picture.width.into(), picture.height.into(), picture.rgba);
    match image.wait() {
        Ok(_) => Some(image),
        Err(error) => {
            tracing::warn!(%error, "could not paint the colors of the featured album");
            None
        }
    }
}

pub(super) fn render_featured(
    home: &Home,
    covers: &CoverCache<Shell>,
    ctx: &RowContext<'_>,
) -> Option<El> {
    let album = home.featured.as_ref()?;
    let look = home
        .card
        .follow(covers, album.cover_art.as_ref(), ctx.theme);
    let theme = look.map_or(*ctx.theme, |look| look.theme);
    let card = row()
        .key(CARD_KEY)
        .w_full()
        .h(CARD_HEIGHT)
        .padding(PADDING)
        .items_end()
        .gap(COVER_GAP)
        .radius(CARD_RADIUS)
        .motion(Spring::NONE);
    let ground = theme.palette.icon_surface;
    let card = match look {
        Some(_) => match home.card.colors() {
            Some(colors) => card.child(colors),
            None => card.fill(ground.into()),
        },
        None => card
            .fill(ground.into())
            .border_layout()
            .border(theme.quiet_edge_width(), theme.quiet_edge().into()),
    };
    let ids: HashSet<_> = album.cover_art.iter().cloned().collect();
    Some(cover_scope(
        FEATURED_ID,
        home.cover_revision(FEATURED_ID),
        ctx.owner,
        ids,
        card.child(cover(album, covers, &theme))
            .child(details(album, &theme, ctx.scale)),
    ))
}

fn cover(album: &Album, covers: &CoverCache<Shell>, theme: &ActiveTheme) -> El {
    let id = album.id.clone();
    let image = album.cover_art.as_ref().and_then(|art| covers.image(art));
    let cover = render_cover(
        image,
        IconName::Album,
        COVER_SIZE,
        TileShape::Square,
        &theme.palette,
    )
    .radius(COVER_RADIUS);
    surface_press(
        col()
            .key(format!("{FEATURED_ID}-0"))
            .shrink_by(0.0)
            .cursor(Cursor::Pointer)
            .motion(Spring::NONE)
            .focusable(false)
            .on_press(move |shell: &mut Shell, _: &mut Tx| shell.open_album(id.clone()))
            .child(cover),
    )
}

fn details(album: &Album, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let subtitle = album
        .artists
        .display
        .clone()
        .into_iter()
        .chain(album.year.map(|year| year.to_string()))
        .collect::<Vec<_>>()
        .join(SUBTITLE_SEPARATOR);
    let title_style = gpui_scaled_text_style(TITLE_SIZE, TITLE_WEIGHT, TITLE_LINE, scale)
        .tracking(TITLE_SIZE * TITLE_TRACKING);
    col()
        .grow(1.0)
        .min_w(0.0)
        .pb(TEXT_BOTTOM)
        .child(
            text(EYEBROW)
                .font(gpui_scaled_text_style(
                    EYEBROW_SIZE,
                    EYEBROW_WEIGHT,
                    TEXT_LINE,
                    scale,
                ))
                .color(palette.muted_text.into())
                .mb(EYEBROW_BOTTOM),
        )
        .child(
            text(album.name.clone())
                .w_full()
                .wrap()
                .max_lines(TITLE_LINES)
                .motion(Spring::NONE)
                .font(title_style)
                .color(palette.text.into()),
        )
        .child(
            truncated_text(&subtitle)
                .w_full()
                .motion(Spring::NONE)
                .font(gpui_scaled_text_style(
                    SUBTITLE_SIZE,
                    SUBTITLE_WEIGHT,
                    TEXT_LINE,
                    scale,
                ))
                .color(palette.muted_text.into())
                .mt(SUBTITLE_TOP),
        )
        .child(
            row()
                .pt(ACTIONS_TOP)
                .gap(ACTIONS_GAP)
                .child(
                    pill_button(
                        FEATURED_PLAY_ID,
                        IconName::Play,
                        PLAY_LABEL,
                        PillKind::Primary,
                        theme,
                        scale,
                    )
                    .on_press(|shell: &mut Shell| shell.play_featured(false)),
                )
                .child(
                    round_button(
                        FEATURED_SHUFFLE_ID,
                        BUTTON_SIZE,
                        IconName::Shuffle,
                        palette.text,
                        SHUFFLE_LABEL,
                        theme,
                    )
                    .on_press(|shell: &mut Shell| shell.play_featured(true)),
                ),
        )
}
