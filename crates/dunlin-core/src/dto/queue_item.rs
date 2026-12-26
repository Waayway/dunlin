use super::{QueueOrigin, Track};

/// A track in one of the two queues.
///
/// `entry_id` identifies the *slot*, not the track: the same track may sit in a queue
/// twice and a shell has to be able to tell the two rows apart. It encodes which queue
/// and which index (`"u:2"` = user queue, `"c:7"` = context queue), which means an
/// entry id is only meaningful against the snapshot it came from — exactly like the
/// index-based `app_core::Player` methods it is translated into. A shell always holds
/// the latest snapshot, so that is the only lifetime it needs.
#[derive(Debug, Clone, PartialEq)]
pub struct QueueItem {
    pub entry_id: String,
    pub track: Track,
    /// Where this entry came from (phase 25/D18) — `Autoplay` from the first entry on
    /// marks the queue page's "Recommended" sub-heading (F-17).
    pub origin: QueueOrigin,
}

/// The slot an `entry_id` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueSlot {
    User(usize),
    Context(usize),
}

impl QueueSlot {
    pub(crate) fn entry_id(self) -> String {
        match self {
            Self::User(index) => format!("u:{index}"),
            Self::Context(index) => format!("c:{index}"),
        }
    }

    /// Parses an `entry_id` back into a slot. `None` for anything this module did not
    /// write, which the caller turns into [`FacadeError::NoQueueEntry`].
    ///
    /// [`FacadeError::NoQueueEntry`]: crate::FacadeError::NoQueueEntry
    pub(crate) fn parse(entry_id: &str) -> Option<Self> {
        let (kind, index) = entry_id.split_once(':')?;
        let index = index.parse().ok()?;
        match kind {
            "u" => Some(Self::User(index)),
            "c" => Some(Self::Context(index)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_id_round_trips_through_its_slot() {
        for slot in [QueueSlot::User(0), QueueSlot::Context(41)] {
            assert_eq!(QueueSlot::parse(&slot.entry_id()), Some(slot));
        }
    }

    #[test]
    fn anything_else_is_not_a_slot() {
        for bad in ["", "u", "u:", "x:1", "c:-1", "c:one", "7"] {
            assert_eq!(QueueSlot::parse(bad), None, "{bad}");
        }
    }
}
