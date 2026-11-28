/// An xorshift64\* generator. Deliberately tiny and local: the queue only needs a
/// decent permutation, and taking the seed from the caller (`EnginePlayer`'s clock)
/// instead of a global source is what makes `Queue::set_shuffle` testable.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        // An all-zero state would make xorshift produce nothing but zeroes.
        Self(seed | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
}

/// Fisher-Yates over `items`: every element ends up exactly once, so a shuffled queue
/// plays every track before any repeat.
pub(super) fn shuffle<T>(items: &mut [T], seed: u64) {
    let mut rng = Rng::new(seed);
    for i in (1..items.len()).rev() {
        let j = (rng.next() % (i as u64 + 1)) as usize;
        items.swap(i, j);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shuffle_is_a_permutation_with_no_repeats_or_losses() {
        let mut items: Vec<u32> = (0..50).collect();
        shuffle(&mut items, 0x1234_5678);

        let mut sorted = items.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..50).collect::<Vec<_>>());
        items.dedup();
        assert_eq!(items.len(), 50, "no element may appear twice");
    }

    #[test]
    fn the_same_seed_shuffles_the_same_way() {
        let mut a: Vec<u32> = (0..20).collect();
        let mut b: Vec<u32> = (0..20).collect();
        shuffle(&mut a, 7);
        shuffle(&mut b, 7);
        assert_eq!(a, b);
    }

    #[test]
    fn different_seeds_shuffle_differently() {
        let mut a: Vec<u32> = (0..40).collect();
        let mut b: Vec<u32> = (0..40).collect();
        shuffle(&mut a, 1);
        shuffle(&mut b, 2);
        assert_ne!(a, b);
    }

    #[test]
    fn a_zero_seed_still_shuffles() {
        let mut items: Vec<u32> = (0..40).collect();
        shuffle(&mut items, 0);
        assert_ne!(items, (0..40).collect::<Vec<_>>());
    }

    #[test]
    fn shuffling_nothing_or_one_item_is_a_no_op() {
        let mut empty: Vec<u32> = Vec::new();
        shuffle(&mut empty, 5);
        assert!(empty.is_empty());

        let mut one = vec![9u32];
        shuffle(&mut one, 5);
        assert_eq!(one, vec![9]);
    }
}
