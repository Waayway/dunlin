#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Quality {
    Normal,
    High,
    Lossless,
    HiRes,
}

impl Quality {
    pub fn badge_label(&self) -> &'static str {
        match self {
            Quality::Normal => "AAC",
            Quality::High => "AAC+",
            Quality::Lossless => "FLAC",
            Quality::HiRes => "HI-RES",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_labels_are_distinct() {
        let labels = [
            Quality::Normal.badge_label(),
            Quality::High.badge_label(),
            Quality::Lossless.badge_label(),
            Quality::HiRes.badge_label(),
        ];
        for (i, a) in labels.iter().enumerate() {
            for (j, b) in labels.iter().enumerate() {
                assert!(i == j || a != b);
            }
        }
    }
}
