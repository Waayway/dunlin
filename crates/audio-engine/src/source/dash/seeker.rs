use super::config::DashSourceConfig;
use super::stream::DashStream;
use super::{AudioSource, DashSource};
use crate::error::AudioError;
use crate::source::stall::StallCounters;
use crate::source::{TimeSeekRestart, TimeSeekSource};
use std::sync::Arc;
use std::time::Duration;

/// The time-seek half of a [`DashSource`]: it holds the stream description, so
/// it can hand out a brand-new source starting at any segment.
///
/// Restarting rather than rewinding the live fetch thread is deliberate: the
/// old source (and its thread, and its buffered segments) is dropped with the
/// decoder that owned it, so there is no half-consumed fragment for symphonia
/// to trip over and no shared mutable fetch state to get wrong.
pub(super) struct DashSeeker {
    stream: DashStream,
    config: DashSourceConfig,
    stall: Option<Arc<StallCounters>>,
}

impl DashSeeker {
    pub(super) fn new(
        stream: DashStream,
        config: DashSourceConfig,
        stall: Option<Arc<StallCounters>>,
    ) -> Self {
        Self {
            stream,
            config,
            stall,
        }
    }

    pub(super) fn stream(&self) -> &DashStream {
        &self.stream
    }

    pub(super) fn config(&self) -> DashSourceConfig {
        self.config
    }

    pub(super) fn stall(&self) -> Option<Arc<StallCounters>> {
        self.stall.clone()
    }
}

impl TimeSeekSource for DashSeeker {
    fn restart_at(&self, target: Duration) -> Result<TimeSeekRestart, AudioError> {
        let (index, start) = self.stream.segment_at(target).ok_or_else(|| {
            AudioError::Seek("this dash stream has no segment timeline to seek with".to_string())
        })?;
        let seeker = Arc::new(Self::new(self.stream.clone(), self.config, self.stall()));
        let source = DashSource::open_from(seeker, index)?;
        Ok(TimeSeekRestart {
            source: Box::new(source) as Box<dyn AudioSource>,
            start,
        })
    }
}
