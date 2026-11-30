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
}
