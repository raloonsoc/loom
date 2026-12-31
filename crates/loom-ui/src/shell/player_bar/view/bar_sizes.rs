use super::ControlSizes;

const NARROW_AREA: f32 = 780.0;
const CONTROL_SIZE: f32 = 15.0;
const TOGGLE_SIZE: f32 = 34.0;
const TOGGLE_ICON_SIZE: f32 = 13.0;
const USUAL: BarSizes = BarSizes::new(20.0, 200.0, 15.0);
const NARROW: BarSizes = BarSizes::new(12.0, 140.0, 10.0);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct BarSizes {
    pub(super) gap: f32,
    pub(super) track: f32,
    pub(super) controls: ControlSizes,
}

impl BarSizes {
    const fn new(gap: f32, track: f32, control_gap: f32) -> Self {
        Self {
            gap,
            track,
            controls: ControlSizes {
                gap: control_gap,
                icon: CONTROL_SIZE,
                toggle: TOGGLE_SIZE,
                toggle_icon: TOGGLE_ICON_SIZE,
            },
        }
    }

    pub(super) const fn for_area(width: f32) -> Self {
        if width < NARROW_AREA { NARROW } else { USUAL }
    }
}
