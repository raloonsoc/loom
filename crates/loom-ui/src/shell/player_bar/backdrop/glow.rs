use super::picture::FIELD_SIZE;

const WINDOW: [f32; 2] = [1440.0, 900.0];
const SPREAD: f32 = 40.0;
const SIGMA: f32 = 260.0;
const SIGMAS_TO_NOTHING: f32 = 3.0;
const HALF: f32 = 0.5;
const SIDE: u16 = 64;
const CORE: [f32; 2] = [
    WINDOW[0] * FIELD_SIZE * HALF + SPREAD,
    WINDOW[1] * FIELD_SIZE * HALF + SPREAD,
];
const REACH: [f32; 2] = [
    CORE[0] + SIGMAS_TO_NOTHING * SIGMA,
    CORE[1] + SIGMAS_TO_NOTHING * SIGMA,
];

pub(super) struct Glow {
    cells: Vec<f32>,
}

impl Glow {
    pub(super) fn new() -> Self {
        let [across, down] = REACH.map(centers);
        let rows: Vec<Vec<f32>> = down
            .iter()
            .map(|y| {
                let core: Vec<f32> = across.iter().map(|x| core(*x, *y)).collect();
                soften(&across, &core)
            })
            .collect();
        let columns: Vec<Vec<f32>> = (0..across.len())
            .map(|column| {
                let cells: Vec<f32> = rows.iter().map(|row| row[column]).collect();
                soften(&down, &cells)
            })
            .collect();
        let cells = (0..down.len())
            .flat_map(|row| columns.iter().map(move |column| column[row]))
            .collect();
        Self { cells }
    }

    pub(super) fn strength(&self, from_center: [f32; 2]) -> f32 {
        let [column, row] = std::array::from_fn(|axis| {
            let along = from_center[axis] * WINDOW[axis] / REACH[axis];
            (along + 1.0) * HALF * f32::from(SIDE) - HALF
        });
        let (left, top) = (column.floor(), row.floor());
        let (right_share, bottom_share) = (column - left, row - top);
        let upper = between(
            self.cell(left, top),
            self.cell(left + 1.0, top),
            right_share,
        );
        let lower = between(
            self.cell(left, top + 1.0),
            self.cell(left + 1.0, top + 1.0),
            right_share,
        );
        between(upper, lower, bottom_share)
    }

    fn cell(&self, column: f32, row: f32) -> f32 {
        let inside = 0.0..f32::from(SIDE);
        if !inside.contains(&column) || !inside.contains(&row) {
            return 0.0;
        }
        self.cells
            .get(index(row) * usize::from(SIDE) + index(column))
            .copied()
            .unwrap_or_default()
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the caller keeps the place inside the grid"
)]
fn index(place: f32) -> usize {
    place as usize
}

fn between(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

fn centers(reach: f32) -> Vec<f32> {
    let step = 2.0 * reach / f32::from(SIDE);
    (0..SIDE)
        .map(|index| (f32::from(index) + HALF) * step - reach)
        .collect()
}

fn soften(places: &[f32], values: &[f32]) -> Vec<f32> {
    let whole: f32 = places.iter().map(|place| bell(*place)).sum();
    places
        .iter()
        .map(|here| {
            let sum: f32 = places
                .iter()
                .zip(values)
                .filter(|(_, value)| **value > 0.0)
                .map(|(there, value)| bell(here - there) * value)
                .sum();
            sum / whole
        })
        .collect()
}

fn bell(distance: f32) -> f32 {
    (-(distance / SIGMA).powi(2) * HALF).exp()
}

fn core(x: f32, y: f32) -> f32 {
    let radius = CORE[1];
    let past_the_middle = (x.abs() - (CORE[0] - radius)).max(0.0);
    if past_the_middle.hypot(y) <= radius {
        1.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNSEEN: f32 = 0.5 / 255.0;

    #[test]
    fn a_glow_fades_to_nothing_before_it_ends() {
        let glow = Glow::new();
        let [across, down] = [REACH[0] / WINDOW[0], REACH[1] / WINDOW[1]];

        for step in -10_i8..=10 {
            let along = f32::from(step) / 10.0;
            for edge in [
                [across, along * down],
                [-across, along * down],
                [along * across, down],
                [along * across, -down],
            ] {
                assert!(glow.strength(edge) < UNSEEN, "{edge:?} shows an edge");
            }
        }
        assert!(glow.strength([across * 2.0, 0.0]).abs() < f32::EPSILON);
    }

    #[test]
    fn a_glow_only_falls_from_its_middle() {
        let glow = Glow::new();
        assert!(glow.strength([0.0, 0.0]) > 0.6);

        for step in 0_u8..90 {
            let [near, far] = [step, step + 1].map(|step| f32::from(step) / 100.0);
            assert!(glow.strength([near, 0.0]) >= glow.strength([far, 0.0]));
            assert!(glow.strength([0.0, near]) >= glow.strength([0.0, far]));
        }
    }

    #[test]
    fn a_glow_is_the_same_on_every_side() {
        let glow = Glow::new();

        for (x, y) in [(0.1, 0.2), (0.4, 0.1), (0.3, 0.7)] {
            let here = glow.strength([x, y]);
            for mirrored in [[-x, y], [x, -y], [-x, -y]] {
                assert!((glow.strength(mirrored) - here).abs() < 0.001);
            }
        }
    }
}
