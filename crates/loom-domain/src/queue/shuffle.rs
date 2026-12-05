const SPLITMIX_INCREMENT: u64 = 0x9E37_79B9_7F4A_7C15;
const SPLITMIX_FIRST_MULTIPLIER: u64 = 0xBF58_476D_1CE4_E5B9;
const SPLITMIX_SECOND_MULTIPLIER: u64 = 0x94D0_49BB_1331_11EB;
const SPLITMIX_FIRST_SHIFT: u32 = 30;
const SPLITMIX_SECOND_SHIFT: u32 = 27;
const SPLITMIX_FINAL_SHIFT: u32 = 31;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShuffleSeed(pub u64);

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: ShuffleSeed) -> Self {
        Self { state: seed.0 }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(SPLITMIX_INCREMENT);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> SPLITMIX_FIRST_SHIFT)).wrapping_mul(SPLITMIX_FIRST_MULTIPLIER);
        mixed = (mixed ^ (mixed >> SPLITMIX_SECOND_SHIFT)).wrapping_mul(SPLITMIX_SECOND_MULTIPLIER);
        mixed ^ (mixed >> SPLITMIX_FINAL_SHIFT)
    }

    fn index_below(&mut self, bound: usize) -> usize {
        let wide_bound = u128::from(u64::try_from(bound).unwrap_or(u64::MAX));
        let scaled = (u128::from(self.next_u64()) * wide_bound) >> u64::BITS;
        usize::try_from(scaled).unwrap_or_default()
    }
}

pub(super) fn shuffle<T>(items: &mut [T], seed: ShuffleSeed) {
    let mut random = SplitMix64::new(seed);
    for last in (1..items.len()).rev() {
        let swap_with = random.index_below(last + 1);
        items.swap(last, swap_with);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEM_COUNT: usize = 50;

    fn shuffled(seed: ShuffleSeed) -> Vec<usize> {
        let mut items: Vec<usize> = (0..ITEM_COUNT).collect();
        shuffle(&mut items, seed);
        items
    }

    #[test]
    fn shuffle_produces_a_permutation_containing_every_item_exactly_once() {
        let mut items = shuffled(ShuffleSeed(7));
        items.sort_unstable();

        assert_eq!(items, (0..ITEM_COUNT).collect::<Vec<_>>());
    }

    #[test]
    fn same_seed_produces_the_same_order() {
        assert_eq!(shuffled(ShuffleSeed(7)), shuffled(ShuffleSeed(7)));
    }

    #[test]
    fn different_seeds_produce_different_orders() {
        assert_ne!(shuffled(ShuffleSeed(7)), shuffled(ShuffleSeed(8)));
    }

    #[test]
    fn index_below_stays_within_bound() {
        let mut random = SplitMix64::new(ShuffleSeed(0));

        assert!((0..1_000).all(|_| random.index_below(ITEM_COUNT) < ITEM_COUNT));
    }
}
