use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::error::SettingsError;
use crate::queue_snapshot::QueueSnapshot;
use crate::settings::Settings;
use crate::store::SettingsStore;

/// The one place the current `Settings` live at runtime, plus the watch-style fan-out
/// that lets the UI, the theme and the player each react to a change without the
/// settings page knowing any of them exists.
///
/// Same shape as `playback::StateHub` (a `Mutex` plus a list of `Sender`s, dead ones
/// dropped on the next broadcast) deliberately: the app already has one
/// state-with-subscribers mechanism and a second one with different semantics would be
/// a trap. `std::sync::mpsc` rather than a `tokio::sync::watch` because `app-ui` must
/// not depend on an async runtime — exactly the reason `Player::subscribe` uses it.
pub struct SettingsHub {
    store: Box<dyn SettingsStore>,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    current: Settings,
    subscribers: Vec<Sender<Settings>>,
}

impl SettingsHub {
    /// Loads whatever `store` holds (defaults if it holds nothing, or if what it holds
    /// is unreadable — see `SettingsStore::load`) and takes it as the current state.
    pub fn load(store: Box<dyn SettingsStore>) -> Self {
        let current = store.load().sanitized();
        Self {
            store,
            inner: Mutex::new(Inner {
                current,
                subscribers: Vec::new(),
            }),
        }
    }

    pub fn current(&self) -> Settings {
        self.lock().current.clone()
    }

    /// A channel that receives the whole `Settings` after every change. The receiver
    /// going away is not an error: the next broadcast drops the sender.
    pub fn subscribe(&self) -> Receiver<Settings> {
        let (sender, receiver) = channel();
        self.lock().subscribers.push(sender);
        receiver
    }

    /// Applies `edit`, sanitizes the result, broadcasts it and returns it.
    ///
    /// Does **not** write to disk: persisting is the caller's call, because the UI
    /// debounces it (a slider drag is one save, not forty). Call [`Self::persist`] once
    /// the dust settles. An edit that changes nothing still broadcasts, which keeps
    /// "clicked the radio that was already on" from needing a special case anywhere.
    pub fn update(&self, edit: impl FnOnce(&mut Settings)) -> Settings {
        let mut inner = self.lock();
        let mut next = inner.current.clone();
        edit(&mut next);
        inner.current = next.sanitized();
        let snapshot = inner.current.clone();
        inner
            .subscribers
            .retain(|sender| sender.send(snapshot.clone()).is_ok());
        snapshot
    }

    /// Writes the current settings through the store.
    pub fn persist(&self) -> Result<(), SettingsError> {
        let settings = self.current();
        self.store.save(&settings)
    }

    /// The queue saved by the last run, if the user wants it back. Returns `None` when
    /// `restore_queue` is off, so no caller has to remember to check the flag.
    pub fn saved_queue(&self) -> Option<QueueSnapshot> {
        if !self.current().restore_queue {
            return None;
        }
        self.store.load_queue()
    }

    pub fn save_queue(&self, snapshot: &QueueSnapshot) -> Result<(), SettingsError> {
        self.store.save_queue(snapshot)
    }

    pub fn clear_queue(&self) -> Result<(), SettingsError> {
        self.store.clear_queue()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

#[cfg(test)]
mod tests {
    use app_core::{PlayContext, QualityPreference, ReplayGainMode, TrackDuration};

    use super::*;
    use crate::memory_store::MemoryStore;

    fn hub() -> SettingsHub {
        SettingsHub::load(Box::new(MemoryStore::new()))
    }

    #[test]
    fn starts_from_what_the_store_holds() {
        let store = MemoryStore::with_settings(Settings {
            quality: QualityPreference::Low,
            ..Settings::default()
        });
        let hub = SettingsHub::load(Box::new(store));
        assert_eq!(hub.current().quality, QualityPreference::Low);
    }

    #[test]
    fn a_subscriber_sees_every_change() {
        let hub = hub();
        let changes = hub.subscribe();

        hub.update(|settings| settings.quality = QualityPreference::High);
        hub.update(|settings| settings.replay_gain = ReplayGainMode::Album);

        let first = changes.try_recv().unwrap();
        assert_eq!(first.quality, QualityPreference::High);
        let second = changes.try_recv().unwrap();
        assert_eq!(second.replay_gain, ReplayGainMode::Album);
        // Still the preference set by the first edit: each broadcast is the whole state.
        assert_eq!(second.quality, QualityPreference::High);
        assert!(changes.try_recv().is_err());
    }

    #[test]
    fn several_subscribers_all_get_it_and_a_dropped_one_is_forgotten() {
        let hub = hub();
        let first = hub.subscribe();
        let second = hub.subscribe();
        hub.update(|settings| settings.restore_queue = false);
        assert!(!first.recv().unwrap().restore_queue);
        assert!(!second.recv().unwrap().restore_queue);

        drop(second);
        // The dead subscriber must not keep the live one from being served.
        hub.update(|settings| settings.image_cache_mb = 1_000);
        assert_eq!(first.recv().unwrap().image_cache_mb, 1_000);
    }

    #[test]
    fn an_update_is_sanitized_before_anyone_sees_it() {
        let hub = hub();
        let changes = hub.subscribe();
        let returned = hub.update(|settings| settings.replay_gain_pre_amp_db = 99.0);
        assert_eq!(returned.replay_gain_pre_amp_db, app_core::PRE_AMP_MAX_DB);
        assert_eq!(
            changes.recv().unwrap().replay_gain_pre_amp_db,
            app_core::PRE_AMP_MAX_DB
        );
        assert_eq!(
            hub.current().replay_gain_pre_amp_db,
            app_core::PRE_AMP_MAX_DB
        );
    }

    #[test]
    fn updating_does_not_write_until_persist_is_called() {
        let store = Box::new(MemoryStore::new());
        // Keeping a second handle to the store is what lets the test see the writes.
        let hub = SettingsHub::load(store);
        hub.update(|settings| settings.quality = QualityPreference::Low);
        hub.update(|settings| settings.quality = QualityPreference::High);
        // Nothing observable from here but the current state; the debounce test below
        // uses a store it still owns.
        assert_eq!(hub.current().quality, QualityPreference::High);
        hub.persist().unwrap();
    }

    #[test]
    fn a_debounced_caller_writes_once_for_many_edits() {
        // The pattern the settings page follows: edit freely, persist once.
        let store = std::sync::Arc::new(MemoryStore::new());
        struct Shared(std::sync::Arc<MemoryStore>);
        impl SettingsStore for Shared {
            fn load(&self) -> Settings {
                self.0.load()
            }
            fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
                self.0.save(settings)
            }
            fn load_queue(&self) -> Option<QueueSnapshot> {
                self.0.load_queue()
            }
            fn save_queue(&self, snapshot: &QueueSnapshot) -> Result<(), SettingsError> {
                self.0.save_queue(snapshot)
            }
            fn clear_queue(&self) -> Result<(), SettingsError> {
                self.0.clear_queue()
            }
        }

        let hub = SettingsHub::load(Box::new(Shared(store.clone())));
        for mb in [100, 250, 500, 1_000] {
            hub.update(|settings| settings.image_cache_mb = mb);
        }
        assert_eq!(store.save_count(), 0, "edits alone must not write");
        hub.persist().unwrap();
        assert_eq!(store.save_count(), 1);
        assert_eq!(store.load().image_cache_mb, 1_000);
    }

    #[test]
    fn the_saved_queue_is_hidden_while_restore_is_off() {
        let hub = hub();
        let snapshot = QueueSnapshot {
            version: 1,
            tracks: vec![crate::queue_snapshot::SnapshotTrack {
                id: "t1".to_string(),
                title: "T".to_string(),
                artist_id: "a".to_string(),
                artist_name: "A".to_string(),
                album_id: "al".to_string(),
                album_title: "Al".to_string(),
                track_number: 1,
                disc_number: 1,
                duration_secs: 60,
                explicit: false,
                ai: false,
                cover: None,
            }],
            index: 0,
            position_secs: 5,
            context: "none".to_string(),
            context_id: None,
            context_title: None,
            user_queue: Vec::new(),
            extra: serde_json::Map::new(),
        };
        hub.save_queue(&snapshot).unwrap();
        assert_eq!(hub.saved_queue(), Some(snapshot));

        hub.update(|settings| settings.restore_queue = false);
        assert!(hub.saved_queue().is_none());

        hub.update(|settings| settings.restore_queue = true);
        assert!(hub.saved_queue().is_some());
        hub.clear_queue().unwrap();
        assert!(hub.saved_queue().is_none());
    }

    #[test]
    fn a_captured_queue_survives_the_hub_round_trip() {
        let hub = hub();
        let tracks = vec![app_core::Track {
            meta: Default::default(),
            id: app_core::TrackId::new("t1"),
            title: "Title".to_string(),
            artist_id: app_core::ArtistId::new("a1"),
            artist_name: "Artist".to_string(),
            album_id: app_core::AlbumId::new("al1"),
            album_title: "Album".to_string(),
            track_number: 1,
            disc_number: 1,
            duration: TrackDuration::from_secs(180),
            quality: app_core::Quality::Lossless,
            explicit: false,
            ai: false,
            cover: None,
        }];
        let snapshot = QueueSnapshot::capture(
            &tracks,
            Some(0),
            TrackDuration::from_secs(30),
            &PlayContext::Album(app_core::AlbumId::new("al1")),
            Some("Album"),
            &[],
        )
        .unwrap();
        hub.save_queue(&snapshot).unwrap();

        let restored = hub.saved_queue().unwrap();
        assert_eq!(restored.to_tracks()[0].id, app_core::TrackId::new("t1"));
        assert_eq!(restored.position(), TrackDuration::from_secs(30));
    }
}
