use std::time::SystemTime;

use app_core::{IntegrationHealth, IntegrationReport};

/// How loudly a status line should read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    /// Something is working.
    Normal,
    /// Off, or waiting for the user. Not a problem.
    Muted,
    /// It should have worked and did not.
    Bad,
}

/// The status sentence for one integration, and how to colour it.
///
/// Pure, so every state the rows can show is unit-testable without a window — which is
/// the only way to check the "not configured is calm, failed is not" rule that the whole
/// section is built on.
pub(crate) fn status_line(report: &IntegrationReport) -> (String, Tone) {
    let tone = match report.health {
        IntegrationHealth::Running => Tone::Normal,
        IntegrationHealth::Disabled | IntegrationHealth::NotConfigured => Tone::Muted,
        IntegrationHealth::Failed => Tone::Bad,
    };
    let mut text = report.detail.clone();
    if text.is_empty() {
        text = match report.health {
            IntegrationHealth::Running => "Running".to_string(),
            IntegrationHealth::Disabled => "Off".to_string(),
            IntegrationHealth::NotConfigured => "Not set up yet".to_string(),
            IntegrationHealth::Failed => "Could not start".to_string(),
        };
    }
    if let Some(account) = &report.account {
        text = format!("{text} — signed in as {account}");
    }
    (text, tone)
}

/// "2 listens waiting · last submitted 5 minutes ago", for a scrobbling service.
/// `None` when there is nothing to say, so the row stays short in the common case.
pub(crate) fn queue_line(report: &IntegrationReport, now: SystemTime) -> Option<String> {
    let mut parts = Vec::new();
    match report.queued {
        0 => {}
        1 => parts.push("1 listen waiting".to_string()),
        many => parts.push(format!("{many} listens waiting")),
    }
    if let Some(at) = report.last_submitted {
        parts.push(format!("last submitted {}", relative_time(at, now)));
    } else if report.connected && report.is_running() {
        parts.push("nothing submitted yet".to_string());
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// A coarse "how long ago", because a scrobble's exact second is never what the user is
/// asking. Counts backwards only: a clock that moved reads as "just now" rather than as a
/// negative age.
pub(crate) fn relative_time(then: SystemTime, now: SystemTime) -> String {
    let seconds = now
        .duration_since(then)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    match seconds {
        0..=59 => "just now".to_string(),
        60..=3_599 => plural(seconds / 60, "minute"),
        3_600..=86_399 => plural(seconds / 3_600, "hour"),
        _ => plural(seconds / 86_400, "day"),
    }
}

fn plural(count: u64, unit: &str) -> String {
    if count == 1 {
        format!("1 {unit} ago")
    } else {
        format!("{count} {unit}s ago")
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use app_core::IntegrationKind;

    use super::*;

    fn report(health: IntegrationHealth) -> IntegrationReport {
        IntegrationReport::new(IntegrationKind::ListenBrainz, health)
    }

    #[test]
    fn a_failure_is_the_only_loud_state() {
        assert_eq!(
            status_line(&report(IntegrationHealth::Running)).1,
            Tone::Normal
        );
        assert_eq!(
            status_line(&report(IntegrationHealth::Disabled)).1,
            Tone::Muted
        );
        assert_eq!(
            status_line(&report(IntegrationHealth::NotConfigured)).1,
            Tone::Muted
        );
        assert_eq!(status_line(&report(IntegrationHealth::Failed)).1, Tone::Bad);
    }

    #[test]
    fn a_report_without_a_detail_still_says_something() {
        for health in [
            IntegrationHealth::Running,
            IntegrationHealth::Disabled,
            IntegrationHealth::NotConfigured,
            IntegrationHealth::Failed,
        ] {
            assert!(!status_line(&report(health)).0.is_empty(), "{health:?}");
        }
    }

    #[test]
    fn an_account_is_appended_to_the_status() {
        let report = report(IntegrationHealth::Running)
            .with_detail("Running")
            .with_account(Some("someone".to_string()));
        assert_eq!(status_line(&report).0, "Running — signed in as someone");
    }

    #[test]
    fn the_queue_line_counts_and_dates_what_there_is() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000);
        let mut report = report(IntegrationHealth::Running);
        assert_eq!(queue_line(&report, now), None);

        report.queued = 1;
        assert_eq!(
            queue_line(&report, now).as_deref(),
            Some("1 listen waiting")
        );

        report.queued = 3;
        report.last_submitted = Some(now - Duration::from_secs(600));
        assert_eq!(
            queue_line(&report, now).as_deref(),
            Some("3 listens waiting · last submitted 10 minutes ago")
        );
    }

    #[test]
    fn a_connected_service_that_has_sent_nothing_says_so() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000);
        let mut report = report(IntegrationHealth::Running);
        report.connected = true;
        assert_eq!(
            queue_line(&report, now).as_deref(),
            Some("nothing submitted yet")
        );
    }

    #[test]
    fn relative_time_is_coarse_and_never_negative() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10 * 86_400);
        assert_eq!(relative_time(now, now), "just now");
        assert_eq!(
            relative_time(now - Duration::from_secs(30), now),
            "just now"
        );
        assert_eq!(
            relative_time(now - Duration::from_secs(60), now),
            "1 minute ago"
        );
        assert_eq!(
            relative_time(now - Duration::from_secs(3_599), now),
            "59 minutes ago"
        );
        assert_eq!(
            relative_time(now - Duration::from_secs(3_600), now),
            "1 hour ago"
        );
        assert_eq!(
            relative_time(now - Duration::from_secs(90_000), now),
            "1 day ago"
        );
        // A clock that went backwards must not render "18446744073709551615 days ago".
        assert_eq!(
            relative_time(now + Duration::from_secs(600), now),
            "just now"
        );
    }
}
