use std::f32::consts::FRAC_1_SQRT_2;

use symphonia::core::audio::{Channels, Position};

const UNITY: f32 = 1.0;
const SILENCE: f32 = 0.0;
const MINUS_3_DB: f32 = FRAC_1_SQRT_2;
const MONO: usize = 1;
const STEREO: usize = 2;

const QUAD: Position = Position::FRONT_LEFT
    .union(Position::FRONT_RIGHT)
    .union(Position::REAR_LEFT)
    .union(Position::REAR_RIGHT);
const SURROUND_5_1: Position = QUAD.union(Position::FRONT_CENTER).union(Position::LFE1);
const STANDARD_LAYOUTS: [Position; 8] = [
    Position::FRONT_CENTER,
    Position::FRONT_LEFT.union(Position::FRONT_RIGHT),
    Position::FRONT_LEFT
        .union(Position::FRONT_RIGHT)
        .union(Position::FRONT_CENTER),
    QUAD,
    QUAD.union(Position::FRONT_CENTER),
    SURROUND_5_1,
    Position::FRONT_LEFT
        .union(Position::FRONT_RIGHT)
        .union(Position::FRONT_CENTER)
        .union(Position::LFE1)
        .union(Position::REAR_CENTER)
        .union(Position::SIDE_LEFT)
        .union(Position::SIDE_RIGHT),
    SURROUND_5_1
        .union(Position::SIDE_LEFT)
        .union(Position::SIDE_RIGHT),
];
const SURROUND_TWINS: [(Position, Position); 4] = [
    (Position::SIDE_LEFT, Position::REAR_LEFT),
    (Position::SIDE_RIGHT, Position::REAR_RIGHT),
    (Position::REAR_LEFT, Position::SIDE_LEFT),
    (Position::REAR_RIGHT, Position::SIDE_RIGHT),
];
const FRONT_LEFTS: Position = Position::FRONT_LEFT
    .union(Position::FRONT_LEFT_CENTER)
    .union(Position::FRONT_LEFT_WIDE);
const FRONT_RIGHTS: Position = Position::FRONT_RIGHT
    .union(Position::FRONT_RIGHT_CENTER)
    .union(Position::FRONT_RIGHT_WIDE);
const SURROUND_LEFTS: Position = Position::REAR_LEFT
    .union(Position::SIDE_LEFT)
    .union(Position::TOP_FRONT_LEFT)
    .union(Position::TOP_REAR_LEFT)
    .union(Position::TOP_SIDE_LEFT)
    .union(Position::BOTTOM_FRONT_LEFT);
const SURROUND_RIGHTS: Position = Position::REAR_RIGHT
    .union(Position::SIDE_RIGHT)
    .union(Position::TOP_FRONT_RIGHT)
    .union(Position::TOP_REAR_RIGHT)
    .union(Position::TOP_SIDE_RIGHT)
    .union(Position::BOTTOM_FRONT_RIGHT);
const LOW_FREQUENCY: Position = Position::LFE1.union(Position::LFE2);

pub(crate) enum Remix {
    Direct,
    Matrix {
        sources: usize,
        coefficients: Vec<f32>,
    },
}

impl Remix {
    pub(crate) fn new(layout: Position, sources: usize, targets: usize) -> Self {
        let target_layout = default_layout(targets);
        if sources == targets && (sources <= STEREO || layout == target_layout) {
            return Self::Direct;
        }
        let rows = match (sources, targets) {
            (MONO, _) => vec![vec![UNITY]; targets],
            (STEREO, MONO) => average(&identity(STEREO, STEREO)),
            (STEREO, _) => identity(sources, targets),
            _ if layout.is_empty() => identity(sources, targets),
            (_, MONO) => average(&normalized(stereo_downmix(layout))),
            (_, STEREO) => normalized(stereo_downmix(layout)),
            _ if target_layout.is_empty() => identity(sources, targets),
            _ => normalized(positional(layout, target_layout)),
        };
        Self::Matrix {
            sources,
            coefficients: rows.concat(),
        }
    }

    pub(crate) fn apply(&self, input: &[f32], output: &mut Vec<f32>) {
        let Self::Matrix {
            sources,
            coefficients,
        } = self
        else {
            output.extend_from_slice(input);
            return;
        };
        for frame in input.chunks_exact(*sources) {
            output.extend(coefficients.chunks_exact(*sources).map(|row| {
                row.iter()
                    .zip(frame)
                    .map(|(coefficient, sample)| coefficient * sample)
                    .sum::<f32>()
            }));
        }
    }
}

pub(crate) fn source_layout(channels: &Channels, count: usize) -> Position {
    match channels {
        Channels::Positioned(positions) if positions.iter().count() == count => *positions,
        _ => default_layout(count),
    }
}

fn default_layout(count: usize) -> Position {
    count
        .checked_sub(1)
        .and_then(|index| STANDARD_LAYOUTS.get(index))
        .copied()
        .unwrap_or_else(Position::empty)
}

fn identity(sources: usize, targets: usize) -> Vec<Vec<f32>> {
    (0..targets)
        .map(|target| {
            (0..sources)
                .map(|source| if source == target { UNITY } else { SILENCE })
                .collect()
        })
        .collect()
}

fn stereo_downmix(layout: Position) -> Vec<Vec<f32>> {
    let (left, right) = layout.iter().map(stereo_gains).unzip();
    vec![left, right]
}

fn stereo_gains(position: Position) -> (f32, f32) {
    if FRONT_LEFTS.contains(position) {
        (UNITY, SILENCE)
    } else if FRONT_RIGHTS.contains(position) {
        (SILENCE, UNITY)
    } else if SURROUND_LEFTS.contains(position) {
        (MINUS_3_DB, SILENCE)
    } else if SURROUND_RIGHTS.contains(position) {
        (SILENCE, MINUS_3_DB)
    } else if LOW_FREQUENCY.contains(position) {
        (SILENCE, SILENCE)
    } else {
        (MINUS_3_DB, MINUS_3_DB)
    }
}

fn positional(source: Position, target: Position) -> Vec<Vec<f32>> {
    let columns: Vec<Vec<f32>> = source
        .iter()
        .map(|position| speaker_gains(position, target))
        .collect();
    (0..target.iter().count())
        .map(|row| {
            columns
                .iter()
                .map(|column| column.get(row).copied().unwrap_or(SILENCE))
                .collect()
        })
        .collect()
}

fn speaker_gains(position: Position, target: Position) -> Vec<f32> {
    let twin = SURROUND_TWINS
        .iter()
        .find(|(from, to)| *from == position && target.contains(*to))
        .map(|(_, to)| *to);
    if let Some(speaker) = target.contains(position).then_some(position).or(twin) {
        return target
            .iter()
            .map(|other| if other == speaker { UNITY } else { SILENCE })
            .collect();
    }
    let (left, right) = stereo_gains(position);
    let surrounds = target.intersects(SURROUND_LEFTS) && position == Position::REAR_CENTER;
    let (lefts, rights) = if surrounds {
        (SURROUND_LEFTS, SURROUND_RIGHTS)
    } else {
        (Position::FRONT_LEFT, Position::FRONT_RIGHT)
    };
    target
        .iter()
        .map(|speaker| {
            if lefts.contains(speaker) {
                left
            } else if rights.contains(speaker) {
                right
            } else {
                SILENCE
            }
        })
        .collect()
}

fn normalized(mut rows: Vec<Vec<f32>>) -> Vec<Vec<f32>> {
    let loudest = rows
        .iter()
        .map(|row| row.iter().sum::<f32>())
        .fold(UNITY, f32::max);
    for coefficient in rows.iter_mut().flatten() {
        *coefficient /= loudest;
    }
    rows
}

fn average(rows: &[Vec<f32>]) -> Vec<Vec<f32>> {
    let sources = rows.first().map_or(0, Vec::len);
    let count = rows.iter().map(|_| UNITY).sum::<f32>();
    vec![
        (0..sources)
            .map(|source| rows.iter().filter_map(|row| row.get(source)).sum::<f32>() / count)
            .collect(),
    ]
}

#[cfg(test)]
mod tests {
    use symphonia::core::audio::{Channels, Position};

    use super::{Remix, default_layout, source_layout};

    const TOLERANCE: f32 = 1.0e-4;
    const FRONT: f32 = 0.414_213_57;
    const FOLDED: f32 = 0.292_893_22;

    fn remixed(input: &[f32], from: Position, to: u16) -> Vec<f32> {
        let sources = from.bits().count_ones() as usize;
        let mut output = Vec::new();
        Remix::new(from, sources, usize::from(to)).apply(input, &mut output);
        output
    }

    fn standard(channels: usize) -> Position {
        default_layout(channels)
    }

    fn assert_samples(actual: &[f32], expected: &[f32]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?}");
        for (actual_sample, expected_sample) in actual.iter().zip(expected) {
            assert!(
                (actual_sample - expected_sample).abs() < TOLERANCE,
                "{actual:?} != {expected:?}"
            );
        }
    }

    #[test]
    fn duplicates_mono_into_both_stereo_channels() {
        assert_samples(
            &remixed(&[0.25, -0.5], standard(1), 2),
            &[0.25, 0.25, -0.5, -0.5],
        );
    }

    #[test]
    fn copies_frames_when_the_layouts_match() {
        assert_samples(
            &remixed(&[0.1, 0.2, 0.3, 0.4], standard(2), 2),
            &[0.1, 0.2, 0.3, 0.4],
        );
    }

    #[test]
    fn averages_stereo_into_a_mono_output() {
        assert_samples(
            &remixed(&[0.5, -0.25, 1.0, 0.0], standard(2), 1),
            &[0.125, 0.5],
        );
    }

    #[test]
    fn silences_the_extra_channels_of_a_stereo_source() {
        assert_samples(&remixed(&[0.1, 0.2], standard(2), 4), &[0.1, 0.2, 0.0, 0.0]);
    }

    #[test]
    fn a_center_only_surround_frame_reaches_both_stereo_channels_equally() {
        assert_samples(
            &remixed(&[0.0, 0.0, 1.0, 0.0, 0.0, 0.0], standard(6), 2),
            &[FOLDED, FOLDED],
        );
    }

    #[test]
    fn fronts_and_surrounds_stay_on_their_side() {
        assert_samples(
            &remixed(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0], standard(6), 2),
            &[FRONT, 0.0],
        );
        assert_samples(
            &remixed(&[0.0, 0.0, 0.0, 0.0, 0.0, 1.0], standard(6), 2),
            &[0.0, FOLDED],
        );
    }

    #[test]
    fn omits_the_low_frequency_channel() {
        assert_samples(
            &remixed(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0], standard(6), 2),
            &[0.0, 0.0],
        );
    }

    #[test]
    fn full_scale_in_every_channel_never_clips() {
        for channels in 3..=8 {
            for outputs in 1..=8 {
                let loud = vec![1.0; channels];
                let mixed = remixed(&loud, standard(channels), outputs);

                assert!(
                    mixed.iter().all(|sample| sample.abs() <= 1.0 + TOLERANCE),
                    "{channels} to {outputs}: {mixed:?}"
                );
            }
        }
    }

    #[test]
    fn a_surround_source_reaches_a_mono_output_as_the_stereo_downmix() {
        assert_samples(
            &remixed(&[1.0, 0.0, 1.0, 0.0, 0.0, 0.0], standard(6), 1),
            &[(FRONT + FOLDED + FOLDED) / 2.0],
        );
    }

    #[test]
    fn maps_side_surrounds_onto_the_rear_speakers_of_a_surround_output() {
        let side = Position::FRONT_LEFT
            | Position::FRONT_RIGHT
            | Position::FRONT_CENTER
            | Position::LFE1
            | Position::SIDE_LEFT
            | Position::SIDE_RIGHT;
        let frame = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6];

        assert_samples(&remixed(&frame, side, 6), &frame);
        assert_samples(
            &remixed(&frame, side, 8),
            &[0.1, 0.2, 0.3, 0.4, 0.0, 0.0, 0.5, 0.6],
        );
    }

    #[test]
    fn reads_the_layout_from_the_reported_positions() {
        let rear_center = Position::FRONT_LEFT | Position::FRONT_RIGHT | Position::REAR_CENTER;

        assert_eq!(
            source_layout(&Channels::Positioned(rear_center), 3),
            rear_center
        );
        assert_samples(
            &remixed(&[0.0, 0.0, 1.0], rear_center, 2),
            &[0.414_213_57, 0.414_213_57],
        );
    }

    #[test]
    fn falls_back_to_the_standard_layout_without_positions() {
        let quad = Position::FRONT_LEFT
            | Position::FRONT_RIGHT
            | Position::REAR_LEFT
            | Position::REAR_RIGHT;
        let surround = quad | Position::FRONT_CENTER | Position::LFE1;

        assert_eq!(source_layout(&Channels::Discrete(4), 4), quad);
        assert_eq!(source_layout(&Channels::Discrete(6), 6), surround);
        assert_eq!(
            source_layout(&Channels::Discrete(3), 3),
            Position::FRONT_LEFT | Position::FRONT_RIGHT | Position::FRONT_CENTER
        );
        assert_eq!(
            source_layout(&Channels::Discrete(5), 5),
            quad | Position::FRONT_CENTER
        );
        assert_eq!(
            source_layout(&Channels::Discrete(7), 7),
            Position::FRONT_LEFT
                | Position::FRONT_RIGHT
                | Position::FRONT_CENTER
                | Position::LFE1
                | Position::REAR_CENTER
                | Position::SIDE_LEFT
                | Position::SIDE_RIGHT
        );
        assert_eq!(
            source_layout(&Channels::Discrete(8), 8),
            surround | Position::SIDE_LEFT | Position::SIDE_RIGHT
        );
    }

    #[test]
    fn keeps_the_leading_channels_of_a_layout_it_does_not_know() {
        let mut output = Vec::new();
        let frame = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0];
        Remix::new(standard(10), 10, 2).apply(&frame, &mut output);

        assert_samples(&output, &[0.1, 0.2]);
    }
}
