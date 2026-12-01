use crate::BandKind;

/// Everything [`crate::design`] needs to design one band's biquad: which shape, where,
/// how far, and how wide. The same four numbers whatever the kind — `gain_db` is simply
/// ignored by a kind whose [`BandKind::uses_gain`] is false.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandSpec {
    pub kind: BandKind,
    pub frequency_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}
