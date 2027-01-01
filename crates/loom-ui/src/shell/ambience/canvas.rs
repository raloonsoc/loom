use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use rune::{Beat, El, Image, ImageCache, SurfaceFit, el};

use crate::background::{Background, Change, Task};
use crate::page_picture::glow_parts;
use crate::shell::immersive::Immersion;
use crate::shell::{Shell, window_material};
use crate::visual::entrance::{entrance, rise};
use crate::{ActiveTheme, Rgba};

pub(super) const WASH_TASK: &str = "loom-window-wash";
pub(super) const COLOR_CHANGE: Duration = Duration::from_millis(180);
pub(super) const LAYER_PREFIX: &str = "window-color";
const REST_TASK: &str = "loom-window-color-rest";
const SEAM: f32 = 1.0;
const COLOR_BEATS: [Beat; 2] = rise(COLOR_CHANGE, 0.0);

struct Glow {
    from: [f32; 2],
    to: [f32; 2],
    image: Image,
}

type Glows = Arc<[Glow]>;
type Tones = Arc<[Rgba]>;

#[derive(Clone)]
enum Paint {
    Flat,
    Washed(Glows),
}

struct Layer {
    theme: ActiveTheme,
    paint: Paint,
    serial: u64,
}

struct Baked {
    theme: ActiveTheme,
    tones: Tones,
    glows: Glows,
}

#[derive(Default)]
struct State {
    baked: Option<Baked>,
    baking: Option<Task>,
    under: Option<Layer>,
    shown: Option<Layer>,
    resting: Option<Task>,
    changes: u64,
}

pub(super) struct Canvas {
    background: Background<Shell>,
    state: RefCell<State>,
}

impl Canvas {
    pub(super) fn new(background: Background<Shell>) -> Self {
        Self {
            background,
            state: RefCell::default(),
        }
    }

    pub(super) fn flat(&self, theme: &ActiveTheme, still: bool) {
        self.state.borrow_mut().baking = None;
        self.show(theme, Paint::Flat, still);
    }

    pub(super) fn wash(
        &self,
        theme: &ActiveTheme,
        tones: Tones,
        images: &Arc<ImageCache>,
        still: bool,
    ) {
        let baked = self
            .state
            .borrow()
            .baked
            .as_ref()
            .filter(|baked| baked.theme == *theme && baked.tones == tones)
            .map(|baked| Arc::clone(&baked.glows));
        if let Some(glows) = baked {
            self.state.borrow_mut().baking = None;
            self.show(theme, Paint::Washed(glows), still);
            return;
        }
        let images = Arc::clone(images);
        let wanted = Arc::clone(&tones);
        let look = *theme;
        let scheduled = self.background.run(
            WASH_TASK,
            move || bake(&look, &wanted, &images),
            move |shell, glows, _| {
                let still = shell.motion_reduced();
                shell.ambience.canvas.finish(&look, tones, glows, still);
                Change::Visible
            },
        );
        match scheduled {
            Ok(task) => {
                self.state.borrow_mut().baking = Some(task);
                if !self.shows_the_look_of(theme) {
                    self.show(theme, Paint::Flat, true);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule the glows of the window");
                self.flat(theme, still);
            }
        }
    }

    fn finish(&self, theme: &ActiveTheme, tones: Tones, glows: Option<Glows>, still: bool) {
        let Some(glows) = glows else {
            self.flat(theme, still);
            return;
        };
        {
            let mut state = self.state.borrow_mut();
            state.baking = None;
            state.baked = Some(Baked {
                theme: *theme,
                tones,
                glows: Arc::clone(&glows),
            });
        }
        self.show(theme, Paint::Washed(glows), still);
    }

    fn shows_the_look_of(&self, theme: &ActiveTheme) -> bool {
        self.state
            .borrow()
            .shown
            .as_ref()
            .is_some_and(|shown| same_look(&shown.theme, theme))
    }

    fn show(&self, theme: &ActiveTheme, paint: Paint, still: bool) {
        let mut state = self.state.borrow_mut();
        if let Some(shown) = state
            .shown
            .as_mut()
            .filter(|shown| shown.paints_the_same(theme, &paint))
        {
            shown.theme = *theme;
            return;
        }
        state.changes += 1;
        let serial = state.changes;
        let before = state.shown.replace(Layer {
            theme: *theme,
            paint,
            serial,
        });
        state.resting = None;
        state.under = before.filter(|before| {
            !still && !theme.material.is_translucent() && same_look(&before.theme, theme)
        });
        if state.under.is_none() {
            return;
        }
        match self
            .background
            .after(REST_TASK, COLOR_CHANGE, move |shell: &mut Shell, _| {
                shell.ambience.canvas.rest(serial)
            }) {
            Ok(task) => state.resting = Some(task),
            Err(error) => {
                tracing::warn!(%error, "could not schedule the end of the color change");
                state.under = None;
            }
        }
    }

    fn rest(&self, serial: u64) -> Change {
        let mut state = self.state.borrow_mut();
        if state.shown.as_ref().map(|shown| shown.serial) != Some(serial) {
            return Change::Silent;
        }
        state.resting = None;
        state.under = None;
        Change::Visible
    }

    pub(super) fn ground(&self, theme: &ActiveTheme) -> Rgba {
        let state = self.state.borrow();
        let seen = state.under.as_ref().or(state.shown.as_ref());
        seen.map_or(theme, |layer| &layer.theme).kit_background()
    }

    pub(super) fn layers(
        &self,
        theme: &ActiveTheme,
        immersion: Immersion,
        window: (f32, f32),
    ) -> Vec<El> {
        let state = self.state.borrow();
        let covered = immersion.level() >= 1.0;
        let Some(shown) = state.shown.as_ref().filter(|_| !covered) else {
            return tint(theme).into_iter().collect();
        };
        let Some(under) = &state.under else {
            let layer = match &shown.paint {
                Paint::Flat => tint(&shown.theme),
                Paint::Washed(glows) => Some(washed(glows, window).key(shown.key())),
            };
            return layer.into_iter().collect();
        };
        let under = match &under.paint {
            Paint::Flat => None,
            Paint::Washed(glows) => Some(washed(glows, window).key(under.key())),
        };
        let over = match &shown.paint {
            Paint::Flat => whole_window().fill(shown.theme.palette.page_background.into()),
            Paint::Washed(glows) => {
                washed(glows, window).fill(shown.theme.palette.page_background.into())
            }
        };
        under
            .into_iter()
            .chain([entrance(shown.key(), over, &COLOR_BEATS)])
            .collect()
    }

    #[cfg(test)]
    pub(super) fn washed(&self) -> bool {
        self.state
            .borrow()
            .shown
            .as_ref()
            .is_some_and(|shown| matches!(shown.paint, Paint::Washed(_)))
    }

    #[cfg(test)]
    pub(super) fn pictures(&self) -> Vec<Image> {
        match self.state.borrow().shown.as_ref().map(|shown| &shown.paint) {
            Some(Paint::Washed(glows)) => glows.iter().map(|glow| glow.image.clone()).collect(),
            _ => Vec::new(),
        }
    }

    #[cfg(test)]
    pub(super) fn changing(&self) -> bool {
        self.state.borrow().under.is_some()
    }
}

impl Layer {
    fn key(&self) -> String {
        format!("{LAYER_PREFIX}-{}", self.serial)
    }

    fn paints_the_same(&self, theme: &ActiveTheme, paint: &Paint) -> bool {
        match (&self.paint, paint) {
            (Paint::Flat, Paint::Flat) => {
                self.theme.material == theme.material
                    && self.theme.palette.page_background == theme.palette.page_background
            }
            (Paint::Washed(shown), Paint::Washed(next)) => Arc::ptr_eq(shown, next),
            _ => false,
        }
    }
}

fn same_look(one: &ActiveTheme, other: &ActiveTheme) -> bool {
    one.appearance == other.appearance
        && one.material == other.material
        && one.palette.contrast == other.palette.contrast
}

fn tint(theme: &ActiveTheme) -> Option<El> {
    window_material::tint(theme.material, theme.palette.page_background)
}

fn whole_window() -> El {
    el().absolute(0.0, 0.0).w_full().h_full()
}

fn washed(glows: &[Glow], (width, height): (f32, f32)) -> El {
    whole_window().children(glows.iter().map(|glow| {
        let [left, right] = [glow.from[0], glow.to[0]].map(|share| (share * width).round());
        let [top, bottom] = [glow.from[1], glow.to[1]].map(|share| (share * height).round());
        el().absolute(left, top)
            .size(right - left, bottom - top + SEAM)
            .pixels_fit(glow.image.pixels(), SurfaceFit::Fill)
    }))
}

fn bake(theme: &ActiveTheme, tones: &[Rgba], images: &ImageCache) -> Option<Glows> {
    glow_parts(&theme.wash(tones)?)
        .into_iter()
        .map(|part| {
            let picture = part.picture;
            let image = images.rgba(picture.width.into(), picture.height.into(), picture.rgba);
            match image.wait() {
                Ok(_) => Some(Glow {
                    from: part.from,
                    to: part.to,
                    image,
                }),
                Err(error) => {
                    tracing::warn!(%error, "could not finish the glows of the window");
                    None
                }
            }
        })
        .collect()
}
