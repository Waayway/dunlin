use std::time::Duration;

/// How a DASH representation addresses its media segments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DashSegments {
    /// Already-expanded URLs, in play order.
    Urls(Vec<String>),
    /// A `$Number$` template, walked from `start_number` for `count` segments
    /// (what TIDAL's hi-res manifests use).
    Template {
        template: String,
        start_number: u32,
        count: u32,
    },
}

impl DashSegments {
    pub fn count(&self) -> usize {
        match self {
            Self::Urls(urls) => urls.len(),
            Self::Template { count, .. } => *count as usize,
        }
    }

    /// Expands every media segment URL, in play order.
    pub fn urls(&self) -> Vec<String> {
        match self {
            Self::Urls(urls) => urls.clone(),
            Self::Template {
                template,
                start_number,
                count,
            } => (0..*count)
                .map(|offset| template.replace("$Number$", &(start_number + offset).to_string()))
                .collect(),
        }
    }
}

/// Everything needed to fetch and time-address one DASH representation: the
/// init segment, the media segments, and how long each of them lasts.
///
/// `app_core::DashStream` is the same description at the service boundary
/// (this crate depends on nothing in `app-core`); `playback`'s
/// `source_factory` is the one place that maps one to the other, exactly as it
/// already does for ReplayGain tags.
#[derive(Debug, Clone, PartialEq)]
pub struct DashStream {
    pub init_url: String,
    pub segments: DashSegments,
    /// One entry per media segment, in play order. Empty means the timeline
    /// was not in the manifest: the stream still plays start to finish, but
    /// it cannot be time-seeked.
    pub segment_durations: Vec<Duration>,
    pub total_duration: Option<Duration>,
    pub sample_rate: Option<u32>,
}

impl DashStream {
    /// Which segment contains `target`, and the time that segment itself
    /// starts at. `None` when there is no timeline to search; a `target` past
    /// the end lands on the last segment.
    pub fn segment_at(&self, target: Duration) -> Option<(usize, Duration)> {
        if self.segment_durations.is_empty() {
            return None;
        }
        let mut start = Duration::ZERO;
        for (index, duration) in self.segment_durations.iter().enumerate() {
            let end = start + *duration;
            if target < end {
                return Some((index, start));
            }
            start = end;
        }
        let last = self.segment_durations.len() - 1;
        Some((last, start - self.segment_durations[last]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(durations: &[u64]) -> DashStream {
        DashStream {
            init_url: "http://host/init.mp4".to_string(),
            segments: DashSegments::Template {
                template: "http://host/seg-$Number$.m4s".to_string(),
                start_number: 1,
                count: durations.len() as u32,
            },
            segment_durations: durations
                .iter()
                .map(|ms| Duration::from_millis(*ms))
                .collect(),
            total_duration: Some(Duration::from_millis(durations.iter().sum())),
            sample_rate: Some(44_100),
        }
    }

    #[test]
    fn template_expands_number_from_the_start_number() {
        let segments = DashSegments::Template {
            template: "http://host/seg-$Number$.m4s".to_string(),
            start_number: 3,
            count: 2,
        };
        assert_eq!(
            segments.urls(),
            vec![
                "http://host/seg-3.m4s".to_string(),
                "http://host/seg-4.m4s".to_string()
            ]
        );
        assert_eq!(segments.count(), 2);
    }

    #[test]
    fn explicit_urls_are_used_as_given() {
        let segments = DashSegments::Urls(vec!["http://host/a".to_string()]);
        assert_eq!(segments.urls(), vec!["http://host/a".to_string()]);
    }

    #[test]
    fn segment_at_finds_the_containing_segment_and_its_start() {
        let stream = stream(&[500, 500, 500, 400]);
        assert_eq!(stream.segment_at(Duration::ZERO), Some((0, Duration::ZERO)));
        assert_eq!(
            stream.segment_at(Duration::from_millis(1_200)),
            Some((2, Duration::from_millis(1_000)))
        );
        // Exactly on a boundary belongs to the later segment.
        assert_eq!(
            stream.segment_at(Duration::from_millis(500)),
            Some((1, Duration::from_millis(500)))
        );
    }

    #[test]
    fn a_target_past_the_end_lands_on_the_last_segment() {
        let stream = stream(&[500, 500]);
        assert_eq!(
            stream.segment_at(Duration::from_secs(30)),
            Some((1, Duration::from_millis(500)))
        );
    }

    #[test]
    fn no_timeline_means_no_time_seeking() {
        let mut stream = stream(&[500]);
        stream.segment_durations.clear();
        assert_eq!(stream.segment_at(Duration::ZERO), None);
    }
}
