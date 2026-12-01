/// One direct-form-I biquad section, `y = b0·x + b1·x₁ + b2·x₂ − a1·y₁ − a2·y₂`.
///
/// The crate's one filter section: the loudness meter's K-weighting pair
/// ([`crate::loudness`]) and the equalizer's ten peaking bands
/// ([`crate::equalizer`]) are both built out of it, so there is one place where a
/// coefficient convention (normalised by `a0`, feedback subtracted) is written down.
///
/// `f64` throughout: the K-weighting high-pass has poles close to the unit circle at
/// 44.1 kHz and up (`a2 ≈ 0.99`), where `f32` state rings audibly in the accumulated
/// mean square over a whole track — and a loudness measurement is only worth storing if
/// it is reproducible to a fraction of a dB. The equalizer's 31.5 Hz band is in the same
/// position for the same reason, one octave lower still.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl Biquad {
    /// Coefficients already normalised by `a0`.
    pub(crate) fn new(b0: f64, b1: f64, b2: f64, a1: f64, a2: f64) -> Self {
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    /// `[b0, b1, b2, a1, a2]`, for the tests that compare a derived filter against a
    /// published coefficient table.
    #[cfg(test)]
    pub(crate) fn coefficients(&self) -> [f64; 5] {
        [self.b0, self.b1, self.b2, self.a1, self.a2]
    }

    /// Takes `new`'s coefficients, keeps this section's own history (`x1, x2, y1, y2`).
    /// What lets a live coefficient change carry on from the signal it was already
    /// filtering instead of restarting at silence — see [`super::equalizer`]'s
    /// `Equalizer::retune`.
    pub(crate) fn retune(&mut self, new: Self) {
        self.b0 = new.b0;
        self.b1 = new.b1;
        self.b2 = new.b2;
        self.a1 = new.a1;
        self.a2 = new.a2;
    }

    pub(crate) fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pass_through_section_returns_its_input() {
        let mut biquad = Biquad::new(1.0, 0.0, 0.0, 0.0, 0.0);
        for x in [0.0, 0.5, -1.0, 0.25] {
            assert_eq!(biquad.process(x), x);
        }
    }

    /// A one-sample delay line, the simplest way to see the input history shift in the
    /// right direction.
    #[test]
    fn the_input_history_shifts_by_one_sample() {
        let mut biquad = Biquad::new(0.0, 1.0, 0.0, 0.0, 0.0);
        assert_eq!(biquad.process(1.0), 0.0);
        assert_eq!(biquad.process(0.0), 1.0);
        assert_eq!(biquad.process(0.0), 0.0);
    }

    /// `a1` is subtracted, not added: a leaky integrator with `a1 = -0.5` has to grow
    /// towards 2, not oscillate.
    #[test]
    fn the_feedback_coefficients_are_subtracted() {
        let mut biquad = Biquad::new(1.0, 0.0, 0.0, -0.5, 0.0);
        assert_eq!(biquad.process(1.0), 1.0);
        assert_eq!(biquad.process(1.0), 1.5);
        assert_eq!(biquad.process(1.0), 1.75);
    }

    /// The whole point of `retune`: the old input/output history survives, so the next
    /// sample is computed from where the signal actually was, not from silence.
    #[test]
    fn retuning_keeps_the_history_and_only_changes_the_coefficients() {
        let mut biquad = Biquad::new(1.0, 0.0, 0.0, 0.0, 0.0);
        biquad.process(2.0);
        biquad.process(3.0);
        // A one-sample delay line: `process` would now return `x1`, i.e. 3.0.
        biquad.retune(Biquad::new(0.0, 1.0, 0.0, 0.0, 0.0));
        assert_eq!(
            biquad.process(99.0),
            3.0,
            "the pre-retune input history has to survive"
        );
    }
}
