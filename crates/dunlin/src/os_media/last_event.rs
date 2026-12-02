use std::sync::Mutex;
use std::time::Instant;

use super::OsMediaEvent;

/// What the Integrations settings row says about OS media keys beyond "registered":
/// *when* one last arrived, so the owner can tell "nothing has reached this app yet" from
/// "it worked five seconds ago" without a terminal. `Arc`-shared between
/// [`super::runtime`]'s event pump (the only writer) and `AppIntegrationsControl` (the
/// reader); always constructed, even where nothing ever calls [`Self::record`] (every OS
/// but macOS today), so the settings row has one thing to ask regardless of platform.
#[derive(Default)]
pub struct LastEventTracker(Mutex<Option<(OsMediaEvent, Instant)>>);

impl LastEventTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn record_at(&self, event: OsMediaEvent, at: Instant) {
        *self.lock() = Some((event, at));
    }

    pub(crate) fn record(&self, event: OsMediaEvent) {
        self.record_at(event, Instant::now());
    }

    /// `None` until the first event arrives.
    pub(crate) fn describe_at(&self, now: Instant) -> Option<String> {
        let (event, at) = (*self.lock())?;
        let secs = now.saturating_duration_since(at).as_secs();
        Some(format!(
            "last OS media key received: {event:?}, {secs} s ago"
        ))
    }

    pub fn describe(&self) -> Option<String> {
        self.describe_at(Instant::now())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<(OsMediaEvent, Instant)>> {
        match self.0.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_received_yet_describes_as_nothing() {
        assert_eq!(LastEventTracker::new().describe_at(Instant::now()), None);
    }

    #[test]
    fn a_received_event_names_itself_and_its_age_in_whole_seconds() {
        let tracker = LastEventTracker::new();
        let at = Instant::now();
        tracker.record_at(OsMediaEvent::Toggle, at);
        let description = tracker
            .describe_at(at + std::time::Duration::from_secs(3))
            .unwrap();
        assert_eq!(description, "last OS media key received: Toggle, 3 s ago");
    }

    #[test]
    fn a_later_event_replaces_the_earlier_one() {
        let tracker = LastEventTracker::new();
        let at = Instant::now();
        tracker.record_at(OsMediaEvent::Play, at);
        tracker.record_at(OsMediaEvent::Pause, at + std::time::Duration::from_secs(1));
        let description = tracker
            .describe_at(at + std::time::Duration::from_secs(1))
            .unwrap();
        assert_eq!(description, "last OS media key received: Pause, 0 s ago");
    }
}
