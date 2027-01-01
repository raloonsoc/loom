const MEDIAN: usize = 50;
const NEARLY_ALL: usize = 95;
const WHOLE: usize = 100;
const STEADY_SPREAD: f64 = 0.1;

#[derive(Debug, Default)]
pub(in crate::shell) struct Samples {
    rounds: Vec<Vec<f64>>,
}

impl Samples {
    pub(in crate::shell) fn begin_round(&mut self) {
        self.rounds.push(Vec::new());
    }

    pub(in crate::shell) fn push(&mut self, milliseconds: f64) {
        if self.rounds.is_empty() {
            self.begin_round();
        }
        if let Some(round) = self.rounds.last_mut() {
            round.push(milliseconds);
        }
    }

    pub(in crate::shell) fn push_timed(&mut self, milliseconds: Option<f64>) {
        if let Some(milliseconds) = milliseconds {
            self.push(milliseconds);
        }
    }

    pub(in crate::shell) fn frames_in_last_round(&self) -> usize {
        self.rounds.last().map_or(0, Vec::len)
    }

    pub(in crate::shell) fn median(&self) -> f64 {
        percentile(self.rounds.concat(), MEDIAN)
    }

    pub(in crate::shell) fn nearly_all(&self) -> f64 {
        percentile(self.rounds.concat(), NEARLY_ALL)
    }

    pub(in crate::shell) fn is_steady(&self) -> bool {
        self.spread() <= STEADY_SPREAD
    }

    pub(in crate::shell) fn spread(&self) -> f64 {
        let medians = self
            .rounds
            .iter()
            .map(|round| percentile(round.clone(), MEDIAN));
        let slowest = medians.clone().fold(0.0, f64::max);
        let fastest = medians.fold(f64::INFINITY, f64::min);
        if fastest > 0.0 && fastest.is_finite() {
            slowest / fastest - 1.0
        } else {
            0.0
        }
    }
}

fn percentile(mut samples: Vec<f64>, percent: usize) -> f64 {
    samples.sort_unstable_by(f64::total_cmp);
    let rank = (samples.len() * percent).div_ceil(WHOLE).saturating_sub(1);
    samples.get(rank).copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::Samples;

    const TOLERANCE: f64 = 1e-9;

    fn samples(rounds: &[&[f64]]) -> Samples {
        let mut samples = Samples::default();
        for round in rounds {
            samples.begin_round();
            for value in *round {
                samples.push(*value);
            }
        }
        samples
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < TOLERANCE,
            "{actual} is not {expected}"
        );
    }

    #[test]
    fn one_slow_frame_does_not_change_the_median() {
        let samples = samples(&[&[1.0, 1.0, 90.0], &[1.0, 1.0]]);
        assert_close(samples.median(), 1.0);
        assert_close(samples.nearly_all(), 90.0);
    }

    #[test]
    fn a_frame_without_a_time_is_left_out() {
        let mut samples = Samples::default();
        for time in [None, Some(2.0), None] {
            samples.push_timed(time);
        }
        assert_close(samples.median(), 2.0);
        assert_eq!(samples.frames_in_last_round(), 1);
    }

    #[test]
    fn the_spread_compares_the_slowest_round_with_the_fastest() {
        let samples = samples(&[&[2.0, 2.0, 2.0], &[2.5, 2.5, 9.0], &[2.2, 2.2, 2.2]]);
        assert_close(samples.spread(), 0.25);
    }

    #[test]
    fn rounds_more_than_a_tenth_apart_are_not_steady() {
        assert!(samples(&[&[2.0], &[2.1]]).is_steady());
        assert!(!samples(&[&[2.0], &[2.3]]).is_steady());
    }

    #[test]
    fn nothing_measured_costs_nothing() {
        let samples = Samples::default();
        assert_close(samples.median(), 0.0);
        assert_close(samples.spread(), 0.0);
    }
}
