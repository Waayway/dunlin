/// How far ahead of the speaker the engine keeps the current and next track fetched
/// (D17/phase 22a). `Standard` is exactly the behaviour before this setting existed: the
/// in-memory read-ahead `HttpSource`/`DashSource` already do, nothing spooled to disk.
/// `Long` additionally spools the current and next track to a temporary file as fast as
/// the network gives them, bounded only by the track's own size rather than a small
/// in-memory window, so a signal dip longer than that window no longer stalls playback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BufferAhead {
    Standard,
    #[default]
    Long,
}
