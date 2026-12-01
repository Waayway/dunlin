/// `20·log10|H(e^{jw})|` of one normalised section at `frequency_hz`, in dB.
///
/// `H(z) = (b0 + b1 z⁻¹ + b2 z⁻²) / (1 + a1 z⁻¹ + a2 z⁻²)` evaluated on the unit circle,
/// which is cheaper and more honest than pushing a sine through the filter and waiting
/// for it to settle — and it is what lets a response curve be drawn, or a curve's
/// headroom be known, before a sample is touched. Kind-agnostic: every kind in this
/// crate designs the same normalised five-coefficient form, so one evaluation serves
/// all of them.
pub fn magnitude_db(coefficients: &[f64; 5], frequency_hz: f64, sample_rate: f64) -> f64 {
    let [b0, b1, b2, a1, a2] = *coefficients;
    let w = std::f64::consts::TAU * frequency_hz / sample_rate;
    let (sin_w, cos_w) = w.sin_cos();
    let (sin_2w, cos_2w) = (2.0 * w).sin_cos();
    let numerator = (b0 + b1 * cos_w + b2 * cos_2w).hypot(-(b1 * sin_w + b2 * sin_2w));
    let denominator = (1.0 + a1 * cos_w + a2 * cos_2w).hypot(-(a1 * sin_w + a2 * sin_2w));
    if denominator == 0.0 {
        return 0.0;
    }
    20.0 * (numerator / denominator).log10()
}
