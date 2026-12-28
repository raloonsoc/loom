const SPLITMIX_INCREMENT: u64 = 0x9E37_79B9_7F4A_7C15;
const SPLITMIX_FIRST_MULTIPLIER: u64 = 0xBF58_476D_1CE4_E5B9;
const SPLITMIX_SECOND_MULTIPLIER: u64 = 0x94D0_49BB_1331_11EB;
const SPLITMIX_FIRST_SHIFT: u32 = 30;
const SPLITMIX_SECOND_SHIFT: u32 = 27;
const SPLITMIX_FINAL_SHIFT: u32 = 31;
const UNIT_SHIFT: u32 = 32;
const UNIT_RANGE: f64 = 4_294_967_296.0;

pub(crate) struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub(crate) const fn new(state: u64) -> Self {
        Self { state }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(SPLITMIX_INCREMENT);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> SPLITMIX_FIRST_SHIFT)).wrapping_mul(SPLITMIX_FIRST_MULTIPLIER);
        mixed = (mixed ^ (mixed >> SPLITMIX_SECOND_SHIFT)).wrapping_mul(SPLITMIX_SECOND_MULTIPLIER);
        mixed ^ (mixed >> SPLITMIX_FINAL_SHIFT)
    }

    pub(crate) fn index_below(&mut self, bound: usize) -> usize {
        let wide_bound = u128::from(u64::try_from(bound).unwrap_or(u64::MAX));
        let scaled = (u128::from(self.next_u64()) * wide_bound) >> u64::BITS;
        usize::try_from(scaled).unwrap_or_default()
    }

    pub(crate) fn unit(&mut self) -> f64 {
        f64::from(u32::try_from(self.next_u64() >> UNIT_SHIFT).unwrap_or(u32::MAX)) / UNIT_RANGE
    }
}

#[cfg(test)]
mod tests {
    use super::SplitMix64;

    const BOUND: usize = 50;
    const DRAWS: usize = 1_000;

    #[test]
    fn index_below_stays_within_bound() {
        let mut random = SplitMix64::new(0);

        assert!((0..DRAWS).all(|_| random.index_below(BOUND) < BOUND));
    }

    #[test]
    fn unit_stays_between_zero_and_one() {
        let mut random = SplitMix64::new(0);

        assert!((0..DRAWS).all(|_| (0.0..1.0).contains(&random.unit())));
    }
}
