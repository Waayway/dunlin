/// After how many tracks back a track counts half as much towards the seed. Five is
/// about one side of an album: what the user put on a moment ago steers the station,
/// what they played twenty tracks ago only tints it.
pub const RECENCY_HALF_LIFE: f32 = 5.0;

/// One weight per track, for a list **in play order** (oldest first, most recently
/// played last): the last entry weighs 1.0 and each step back halves every
/// [`RECENCY_HALF_LIFE`] tracks.
///
/// Exponential rather than linear so a long queue still has a usable seed — a linear
/// ramp over 300 tracks would leave the first two hundred of them weighing almost
/// nothing each yet dominating in total.
pub fn recency_weights(len: usize) -> Vec<f32> {
    if len == 0 {
        return Vec::new();
    }
    let last = (len - 1) as f32;
    (0..len)
        .map(|at| {
            let behind = last - at as f32;
            0.5_f32.powf(behind / RECENCY_HALF_LIFE)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_list_has_no_weights() {
        assert!(recency_weights(0).is_empty());
    }

    #[test]
    fn the_most_recent_track_weighs_one() {
        let weights = recency_weights(4);
        assert_eq!(weights.len(), 4);
        assert_eq!(weights[3], 1.0);
    }

    #[test]
    fn weights_rise_towards_the_end_of_the_queue() {
        let weights = recency_weights(10);
        for pair in weights.windows(2) {
            assert!(pair[0] < pair[1], "{pair:?} should be increasing");
        }
    }

    #[test]
    fn a_track_one_half_life_back_weighs_half() {
        let weights = recency_weights(RECENCY_HALF_LIFE as usize + 1);
        assert!((weights[0] - 0.5).abs() < 1e-6, "{:?}", weights[0]);
    }
}
