use crate::split_mix::SplitMix64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShuffleSeed(pub u64);

impl ShuffleSeed {
    pub fn shuffle<T>(self, items: &mut [T]) {
        let mut random = SplitMix64::new(self.0);
        for last in (1..items.len()).rev() {
            let swap_with = random.index_below(last + 1);
            items.swap(last, swap_with);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEM_COUNT: usize = 50;

    fn shuffled(seed: ShuffleSeed) -> Vec<usize> {
        let mut items: Vec<usize> = (0..ITEM_COUNT).collect();
        seed.shuffle(&mut items);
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
}
