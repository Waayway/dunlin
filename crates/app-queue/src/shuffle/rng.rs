/// An xorshift64\* generator. Deliberately tiny and local: a shuffle only needs a
/// decent spread, and taking the seed from the caller instead of a global source is what
/// makes every order in this module reproducible in a test.
pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn new(seed: u64) -> Self {
        // An all-zero state would make xorshift produce nothing but zeroes.
        Self(seed | 1)
    }

    pub(super) fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// A number in `0..limit` (`0` for an empty range, which no caller asks for).
    pub(super) fn below(&mut self, limit: usize) -> usize {
        if limit == 0 {
            return 0;
        }
        (self.next() % limit as u64) as usize
    }

    /// A float in `[0, 1)`, the unit the spread's offset and jitter are drawn from.
    /// Taking the top 53 bits is the usual way to turn a `u64` into an `f64` without the
    /// low bits (which xorshift mixes least) biasing the result.
    pub(super) fn unit_interval(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Shuffles `items` in place with a seeded Fisher-Yates — the within-group randomness
/// the spread builds its groups out of before spreading them.
pub(super) fn shuffle<T>(items: &mut [T], rng: &mut Rng) {
    for i in (1..items.len()).rev() {
        items.swap(i, rng.below(i + 1));
    }
}

/// The seed to run the next shuffle cycle on, derived from this one's — so a queue that
/// wraps round under `RepeatMode::All` gets a *different* order every cycle without
/// having to reach for a clock (which would make it untestable).
pub fn next_seed(seed: u64) -> u64 {
    Rng::new(seed).next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn below_stays_inside_the_range() {
        let mut rng = Rng::new(42);
        for limit in 1..20usize {
            for _ in 0..50 {
                assert!(rng.below(limit) < limit);
            }
        }
        assert_eq!(rng.below(0), 0, "an empty range has nothing to return");
    }

    #[test]
    fn the_same_seed_produces_the_same_numbers() {
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        for _ in 0..10 {
            assert_eq!(a.next(), b.next());
        }
    }

    #[test]
    fn a_zero_seed_still_produces_numbers() {
        let mut rng = Rng::new(0);
        assert_ne!(rng.next(), 0);
    }

    #[test]
    fn every_cycle_gets_a_fresh_seed() {
        let first = next_seed(1);
        let second = next_seed(first);
        assert_ne!(first, 1);
        assert_ne!(second, first);
        assert_eq!(next_seed(1), first, "deriving a seed must be reproducible");
    }

    #[test]
    fn unit_interval_stays_inside_zero_one() {
        let mut rng = Rng::new(99);
        for _ in 0..200 {
            let value = rng.unit_interval();
            assert!((0.0..1.0).contains(&value), "{value} out of range");
        }
    }

    #[test]
    fn shuffle_keeps_every_element_and_can_move_them() {
        let mut items: Vec<u32> = (0..10).collect();
        let original = items.clone();
        let mut rng = Rng::new(3);
        shuffle(&mut items, &mut rng);
        let mut sorted = items.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, original, "shuffle must not lose or duplicate items");
        assert_ne!(
            items, original,
            "a shuffle of ten items should not land on the identity"
        );
    }
}
