use std::f32::consts::TAU;

use rune::Pixels;

use super::glow::Glow;
use crate::theme::{ActiveTheme, Rgba, mix};
use crate::{CoverColors, MOST_COLORS};

pub(super) const FIELD_SIZE: f32 = 0.7;
const FIELD_CENTER: f32 = FIELD_SIZE * 0.5;
const FIELD_ANCHORS: [[f32; 2]; MOST_COLORS] = [[-0.2, -0.25], [0.5, -0.1], [0.15, 0.5]];
const FIELD_LAPS: [[f32; 2]; MOST_COLORS] = [[1.0, 2.0], [2.0, 1.0], [1.0, 1.0]];
const FIELD_PHASES: [f32; MOST_COLORS] = [0.0, 1.0 / 3.0, 2.0 / 3.0];
const DRIFT_REACH: f32 = 0.24;
const COLUMNS: u16 = 64;
const ROWS: u16 = 40;
const HALF_A_CELL: f32 = 0.5;
const FULL: f32 = 255.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Tones {
    ground: Rgba,
    fields: [Rgba; MOST_COLORS],
}

impl Tones {
    pub(super) fn of(colors: &CoverColors, theme: &ActiveTheme) -> Self {
        let ground = theme.backdrop_tone(colors.primary());
        let mut fields = [ground; MOST_COLORS];
        for (field, color) in fields.iter_mut().zip(colors.iter().cycle()) {
            *field = theme.backdrop_tone(color);
        }
        Self { ground, fields }
    }
}

#[derive(Default)]
pub(super) struct Picture {
    pub(super) pixels: Pixels,
    painted: Option<(Tones, Option<f32>)>,
}

impl Picture {
    pub(super) fn show(&mut self, glow: &Glow, tones: Tones, turn: Option<f32>) {
        if self.painted == Some((tones, turn)) {
            return;
        }
        self.painted = Some((tones, turn));
        self.pixels.set(
            u32::from(COLUMNS),
            u32::from(ROWS),
            paint(glow, tones, turn),
        );
    }

    pub(super) fn drift(&mut self, glow: &Glow, turn: f32) {
        if let Some((tones, Some(_))) = self.painted {
            self.show(glow, tones, Some(turn));
        }
    }
}

fn paint(glow: &Glow, tones: Tones, turn: Option<f32>) -> Vec<u8> {
    let centers = centers(turn);
    let place = |index: u16, count: u16| (f32::from(index) + HALF_A_CELL) / f32::from(count);
    (0..ROWS)
        .flat_map(|row| (0..COLUMNS).map(move |column| [place(column, COLUMNS), place(row, ROWS)]))
        .flat_map(|[x, y]| {
            let color =
                centers
                    .iter()
                    .zip(tones.fields)
                    .fold(tones.ground, |beneath, (center, field)| {
                        mix(
                            beneath,
                            field,
                            glow.strength([x - center[0], y - center[1]]),
                        )
                    });
            [level(color.r), level(color.g), level(color.b), u8::MAX]
        })
        .collect()
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a share between 0 and 1 always fits in a byte"
)]
fn level(share: f32) -> u8 {
    (share.clamp(0.0, 1.0) * FULL).round() as u8
}

fn centers(turn: Option<f32>) -> [[f32; 2]; MOST_COLORS] {
    let offsets = turn.map_or([[0.0; 2]; MOST_COLORS], offsets);
    std::array::from_fn(|index| {
        std::array::from_fn(|axis| FIELD_ANCHORS[index][axis] + FIELD_CENTER + offsets[index][axis])
    })
}

fn offsets(turn: f32) -> [[f32; 2]; MOST_COLORS] {
    std::array::from_fn(|index| {
        let [across, down] =
            FIELD_LAPS[index].map(|laps| (turn * laps + FIELD_PHASES[index]) * TAU);
        [DRIFT_REACH * across.sin(), DRIFT_REACH * down.cos()]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba = Rgba {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    const BLUE: Rgba = Rgba {
        r: 0.0,
        g: 0.0,
        b: 1.0,
        a: 1.0,
    };

    #[test]
    fn every_field_travels_a_fifth_of_the_window_in_each_direction() {
        let steps: Vec<_> = (0_u8..100)
            .map(|step| offsets(f32::from(step) / 100.0))
            .collect();

        for index in 0..MOST_COLORS {
            for axis in 0..2 {
                let along = steps.iter().map(|fields| fields[index][axis]);
                let (least, most) = along.fold((0.0_f32, 0.0_f32), |(least, most), offset| {
                    (least.min(offset), most.max(offset))
                });

                assert!(most >= 0.2, "field {index} axis {axis}: {most}");
                assert!(least <= -0.2, "field {index} axis {axis}: {least}");
            }
        }
    }

    #[test]
    fn the_drift_starts_over_without_a_jump() {
        for (start, end) in offsets(0.0)
            .into_iter()
            .flatten()
            .zip(offsets(1.0).into_iter().flatten())
        {
            assert!((start - end).abs() < 0.001, "{start} then {end}");
        }
    }

    #[test]
    fn one_color_paints_an_even_backdrop() {
        let tones = Tones {
            ground: RED,
            fields: [RED; MOST_COLORS],
        };

        let bytes = paint(&Glow::new(), tones, None);

        assert_eq!(bytes.len(), usize::from(COLUMNS) * usize::from(ROWS) * 4);
        assert!(bytes.chunks(4).all(|cell| cell == [255, 0, 0, 255]));
    }

    #[test]
    fn neighbouring_cells_never_show_a_step() {
        let tones = Tones {
            ground: RED,
            fields: [BLUE, RED, BLUE],
        };

        let bytes = paint(&Glow::new(), tones, Some(0.3));

        let row = usize::from(COLUMNS) * 4;
        for (index, cell) in bytes.iter().enumerate() {
            for neighbour in [index + 4, index + row] {
                let same_row = neighbour % row > index % row || neighbour == index + row;
                if let Some(next) = bytes.get(neighbour).filter(|_| same_row) {
                    assert!(cell.abs_diff(*next) < 16, "{cell} beside {next}");
                }
            }
        }
    }
}
