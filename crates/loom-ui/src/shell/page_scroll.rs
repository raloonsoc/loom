use std::cell::Cell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::Hash;
use std::rc::Rc;

use rune::{El, ScrollPos, Tx};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Rows {
    pub(super) columns: usize,
    pub(super) height: f32,
}

impl Rows {
    fn moved<T: Eq + Hash>(self, offset: f32, before: &[T], after: &[T]) -> Option<f32> {
        let columns = self.columns.max(1);
        let hidden = (1..=u16::MAX)
            .take_while(|rows| f32::from(*rows) * self.height <= offset)
            .count();
        let places: HashMap<&T, usize> = after.iter().zip(0..).collect();
        let (old, new) = before
            .iter()
            .enumerate()
            .skip(hidden * columns)
            .find_map(|(old, item)| Some((old / columns, places.get(item)? / columns)))?;
        let rows = f32::from(u16::try_from(new.abs_diff(old)).ok()?);
        match new.cmp(&old) {
            Ordering::Less => Some(-rows * self.height),
            Ordering::Equal => None,
            Ordering::Greater => Some(rows * self.height),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PageScroll {
    key: String,
    offset: Rc<Cell<f32>>,
}

impl PageScroll {
    #[must_use]
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            offset: Rc::new(Cell::new(0.0)),
        }
    }

    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    pub(super) fn keep_place<T: Eq + Hash>(
        &self,
        rows: Option<Rows>,
        before: &[T],
        after: &[T],
        tx: &mut Tx,
    ) {
        let offset = self.offset.get();
        let Some(rows) = rows.filter(|_| offset > 0.0) else {
            return;
        };
        let Some(moved) = rows.moved(offset, before, after) else {
            return;
        };
        let kept = (offset + moved).max(0.0);
        self.offset.set(kept);
        tx.scroll_to_instant(self.key.clone(), 0.0, kept);
    }

    pub(super) fn reset(&self, tx: &mut Tx) {
        self.offset.set(0.0);
        tx.scroll_to_instant(self.key.clone(), 0.0, 0.0);
    }

    #[must_use]
    pub fn attach(&self, viewport: El) -> El {
        let current = Rc::clone(&self.offset);
        self.restoring(viewport.on_scroll_offset(move |pos| current.set(pos.offset[1])))
    }

    #[must_use]
    pub fn attach_watching<S: 'static>(
        &self,
        viewport: El,
        watch: impl Fn(&mut S, f32, &mut Tx) + 'static,
    ) -> El {
        let current = Rc::clone(&self.offset);
        self.restoring(viewport.on_scroll_offset_state::<S>(
            move |state: &mut S, pos: ScrollPos, tx: &mut Tx| {
                current.set(pos.offset[1]);
                watch(state, pos.offset[1], tx);
            },
        ))
    }

    fn restoring(&self, viewport: El) -> El {
        let restore = Rc::clone(&self.offset);
        let key = self.key.clone();
        viewport
            .key(self.key.clone())
            .on_mount_any(move |tx: &mut Tx| {
                let y = restore.get();
                if y > 0.0 {
                    tx.scroll_to_instant(key.clone(), 0.0, y);
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use rune::{Cx, El, Env, GrowthSpec, Runtime, ScrollSpec, Transition, col, text};

    use super::PageScroll;

    const SIZE: (f32, f32) = (300.0, 200.0);
    const COUNT: usize = 100;
    const ROW_HEIGHT: f32 = 30.0;
    const ROW_KEY: &str = "rows";
    const WHEEL_DELTA: f32 = -150.0;
    const WIDE: f32 = 300.0;
    const TALL: f32 = 2_000.0;
    const FRAME: f64 = 1.0 / 60.0;

    struct State {
        scroll: PageScroll,
        shown: bool,
        renders: Rc<Cell<usize>>,
    }

    fn view(state: &State, _: &mut Cx<State>) -> El {
        state.renders.set(state.renders.get() + 1);
        if !state.shown {
            return col()
                .size(SIZE.0, SIZE.1)
                .transition(Transition::none())
                .mount_whole()
                .child(text("away").key("away"));
        }
        let rows = col()
            .key(ROW_KEY)
            .w_full()
            .growth(GrowthSpec::default())
            .virtual_rows(
                COUNT,
                ROW_HEIGHT,
                |_: &State, index| format!("row-{index}").into(),
                |_: &State, index| text(format!("Row {index}")).h(ROW_HEIGHT),
            );
        let viewport = col()
            .w_full()
            .h_full()
            .scroll(ScrollSpec::default())
            .child(rows);
        col()
            .size(SIZE.0, SIZE.1)
            .transition(Transition::none())
            .mount_whole()
            .child(
                col()
                    .size(SIZE.0, SIZE.1)
                    .transition(Transition::none())
                    .mount_whole()
                    .child(state.scroll.attach(viewport)),
            )
    }

    fn runtime() -> Runtime<State> {
        let renders = Rc::new(Cell::new(0));
        Runtime::new(
            State {
                scroll: PageScroll::new("scroll"),
                shown: true,
                renders,
            },
            view,
            SIZE,
            Env::new(true, 1.0),
        )
    }

    fn offset(runtime: &Runtime<State>) -> f64 {
        runtime.scroll_offset_f64("scroll").map_or(0.0, |(_, y)| y)
    }

    #[test]
    fn scrolling_does_not_rebuild_the_view() {
        let mut rt = runtime();
        rt.frame(0.0);
        let renders = Rc::clone(&rt.state.renders);
        renders.set(0);
        rt.wheel(150.0, 100.0, WHEEL_DELTA);
        rt.frame(FRAME);
        rt.frame(FRAME);
        assert!(offset(&rt) > 0.0, "the wheel scrolls the list");
        assert_eq!(renders.get(), 0, "scrolling must not run the view");
    }

    #[test]
    fn remounting_restores_the_scroll_on_the_first_frame() {
        let mut rt = runtime();
        rt.frame(0.0);
        rt.wheel(150.0, 100.0, WHEEL_DELTA);
        rt.frame(FRAME);
        let saved = offset(&rt);
        rt.frame(0.5);
        assert!(saved > 0.0, "the list scrolled");

        rt.update(|state, _| state.shown = false);
        rt.frame(0.0);
        assert!(rt.presented("scroll").is_none());

        rt.update(|state, _| state.shown = true);
        rt.frame(0.0);
        assert_eq!(offset(&rt), saved, "restored on the first shown frame");
        assert_eq!(
            rt.presented("scroll").map(|(_, opacity)| opacity),
            Some(1.0)
        );
        assert!(!rt.animating(), "the restore is immediate, not a glide");
    }

    #[test]
    fn plain_scroll_views_restore_too() {
        struct Plain {
            scroll: PageScroll,
            shown: bool,
        }

        fn plain_view(state: &Plain, _: &mut Cx<Plain>) -> El {
            if !state.shown {
                return col()
                    .size(SIZE.0, SIZE.1)
                    .transition(Transition::none())
                    .mount_whole();
            }
            let viewport = col()
                .w_full()
                .h_full()
                .scroll(ScrollSpec::default())
                .child(rune::el().size(WIDE, TALL));
            col()
                .size(SIZE.0, SIZE.1)
                .transition(Transition::none())
                .mount_whole()
                .child(state.scroll.attach(viewport))
        }

        let mut rt = Runtime::new(
            Plain {
                scroll: PageScroll::new("plain"),
                shown: true,
            },
            plain_view,
            SIZE,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.wheel(150.0, 100.0, WHEEL_DELTA);
        rt.frame(FRAME);
        let saved = rt.scroll_offset_f64("plain").map_or(0.0, |(_, y)| y);
        assert!(saved > 0.0);

        rt.update(|state, _| state.shown = false);
        rt.settle_all();
        rt.frame(0.0);
        assert!(rt.presented("plain").is_none());
        rt.update(|state, _| state.shown = true);
        rt.frame(0.0);
        assert_eq!(rt.scroll_offset_f64("plain").map_or(0.0, |(_, y)| y), saved);
    }
}
