use std::collections::VecDeque;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::scrobble::listen::Listen;

/// A listen waiting to be sent, with how many attempts it has survived.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedListen {
    pub listen: Listen,
    #[serde(default)]
    pub attempts: u32,
}

#[derive(Debug, Error)]
pub enum QueueError {
    #[error("could not use the queue file: {0}")]
    Io(#[from] std::io::Error),
    #[error("no application data directory on this platform")]
    NoAppDataDir,
}

/// Listens that have not reached the service yet, kept as JSON lines on disk so that a
/// restart (or a week offline) loses nothing.
///
/// Writes are atomic — a temporary file in the same directory, then a rename — so a crash
/// mid-write cannot leave a half-written queue. The file is bounded: past `capacity` the
/// oldest listen is dropped, because a scrobble from last month matters less than the one
/// from a minute ago.
#[derive(Debug)]
pub struct ListenQueue {
    path: PathBuf,
    capacity: usize,
    items: VecDeque<QueuedListen>,
}

impl ListenQueue {
    /// Opens (and loads) the queue at an explicit path. A line that does not parse is
    /// skipped with a warning rather than failing the whole queue.
    pub fn at(path: PathBuf, capacity: usize) -> Result<Self, QueueError> {
        let items = match fs::read_to_string(&path) {
            Ok(text) => parse(&text),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => VecDeque::new(),
            Err(err) => return Err(err.into()),
        };
        Ok(Self {
            path,
            capacity: capacity.max(1),
            items,
        })
    }

    /// `<app data dir>/scrobbles-<service>.jsonl`, creating the directory if needed.
    pub fn in_app_data_dir(service: &str, capacity: usize) -> Result<Self, QueueError> {
        let dirs = ProjectDirs::from("com", "dunlin", "dunlin").ok_or(QueueError::NoAppDataDir)?;
        let dir = dirs.data_dir();
        fs::create_dir_all(dir)?;
        Self::at(dir.join(format!("scrobbles-{service}.jsonl")), capacity)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Adds a listen, dropping the oldest if the queue is full.
    pub fn push(&mut self, listen: Listen) -> Result<(), QueueError> {
        while self.items.len() >= self.capacity {
            if let Some(dropped) = self.items.pop_front() {
                tracing::warn!(
                    title = %dropped.listen.info.title,
                    "dropping the oldest queued listen: the queue is full"
                );
            }
        }
        self.items.push_back(QueuedListen {
            listen,
            attempts: 0,
        });
        self.save()
    }

    /// The oldest listens, up to `max`: what to try next.
    pub fn front_batch(&self, max: usize) -> Vec<Listen> {
        self.items
            .iter()
            .take(max)
            .map(|queued| queued.listen.clone())
            .collect()
    }

    /// The service took them: forget them.
    pub fn accepted(&mut self, count: usize) -> Result<(), QueueError> {
        self.drop_front(count);
        self.save()
    }

    /// The service will never take them: forget them too, but say so.
    pub fn rejected(&mut self, count: usize, reason: &str) -> Result<(), QueueError> {
        for queued in self.items.iter().take(count) {
            tracing::warn!(title = %queued.listen.info.title, %reason, "dropping a rejected listen");
        }
        self.drop_front(count);
        self.save()
    }

    /// The attempt failed for a reason worth retrying. Listens that have failed
    /// `max_attempts` times are dropped so that one poisonous listen cannot block the
    /// queue behind it forever.
    pub fn failed(&mut self, count: usize, max_attempts: u32) -> Result<(), QueueError> {
        for queued in self.items.iter_mut().take(count) {
            queued.attempts = queued.attempts.saturating_add(1);
        }
        self.items.retain(|queued| {
            let keep = queued.attempts < max_attempts;
            if !keep {
                tracing::warn!(
                    title = %queued.listen.info.title,
                    attempts = queued.attempts,
                    "dropping a listen that kept failing"
                );
            }
            keep
        });
        self.save()
    }

    fn drop_front(&mut self, count: usize) {
        for _ in 0..count.min(self.items.len()) {
            self.items.pop_front();
        }
    }

    /// Writes the whole queue atomically: temporary file in the same directory, rename
    /// over the old one.
    fn save(&self) -> Result<(), QueueError> {
        let mut body = String::new();
        for queued in &self.items {
            match serde_json::to_string(queued) {
                Ok(line) => {
                    body.push_str(&line);
                    body.push('\n');
                }
                Err(err) => tracing::warn!(%err, "skipping a listen that would not serialize"),
            }
        }
        let temporary = self.path.with_extension("jsonl.tmp");
        {
            let mut file = fs::File::create(&temporary)?;
            file.write_all(body.as_bytes())?;
            file.sync_all()?;
        }
        fs::rename(&temporary, &self.path)?;
        Ok(())
    }
}

fn parse(text: &str) -> VecDeque<QueuedListen> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| match serde_json::from_str::<QueuedListen>(line) {
            Ok(queued) => Some(queued),
            Err(err) => {
                tracing::warn!(%err, "skipping an unreadable line in the scrobble queue");
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scrobble::listen::ListenInfo;

    fn listen(started_at: u64) -> Listen {
        let mut info = ListenInfo::from_track(&app_fakes::build_tracks().swap_remove(0));
        info.title = format!("Track {started_at}");
        Listen::new(info, started_at)
    }

    fn queue(dir: &tempfile::TempDir, capacity: usize) -> ListenQueue {
        ListenQueue::at(dir.path().join("scrobbles.jsonl"), capacity).unwrap()
    }

    #[test]
    fn an_absent_file_is_an_empty_queue() {
        let dir = tempfile::tempdir().unwrap();
        let queue = queue(&dir, 10);
        assert!(queue.is_empty());
        assert!(!queue.path().exists());
    }

    #[test]
    fn listens_survive_a_restart_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = queue(&dir, 10);
        queue.push(listen(1)).unwrap();
        queue.push(listen(2)).unwrap();

        let reopened = ListenQueue::at(queue.path().to_path_buf(), 10).unwrap();
        assert_eq!(reopened.len(), 2);
        assert_eq!(
            reopened
                .front_batch(10)
                .iter()
                .map(|listen| listen.started_at)
                .collect::<Vec<_>>(),
            vec![1, 2]
        );
    }

    #[test]
    fn the_file_is_json_lines() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = queue(&dir, 10);
        queue.push(listen(1)).unwrap();
        queue.push(listen(2)).unwrap();
        let text = fs::read_to_string(queue.path()).unwrap();
        assert_eq!(text.lines().count(), 2);
        for line in text.lines() {
            serde_json::from_str::<QueuedListen>(line).unwrap();
        }
    }

    #[test]
    fn a_full_queue_drops_the_oldest() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = queue(&dir, 3);
        for started_at in 1..=5 {
            queue.push(listen(started_at)).unwrap();
        }
        assert_eq!(queue.len(), 3);
        assert_eq!(
            queue
                .front_batch(10)
                .iter()
                .map(|listen| listen.started_at)
                .collect::<Vec<_>>(),
            vec![3, 4, 5]
        );
    }

    #[test]
    fn accepted_listens_leave_the_queue_and_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = queue(&dir, 10);
        queue.push(listen(1)).unwrap();
        queue.push(listen(2)).unwrap();
        queue.accepted(1).unwrap();

        assert_eq!(queue.len(), 1);
        let reopened = ListenQueue::at(queue.path().to_path_buf(), 10).unwrap();
        assert_eq!(reopened.front_batch(10)[0].started_at, 2);
    }

    #[test]
    fn accepting_more_than_the_queue_holds_is_harmless() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = queue(&dir, 10);
        queue.push(listen(1)).unwrap();
        queue.accepted(9).unwrap();
        assert!(queue.is_empty());
    }

    #[test]
    fn rejected_listens_are_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = queue(&dir, 10);
        queue.push(listen(1)).unwrap();
        queue.rejected(1, "malformed").unwrap();
        assert!(queue.is_empty());
    }

    #[test]
    fn a_failure_counts_an_attempt_and_keeps_the_listen() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = queue(&dir, 10);
        queue.push(listen(1)).unwrap();
        queue.failed(1, 3).unwrap();
        assert_eq!(queue.len(), 1);

        let reopened = ListenQueue::at(queue.path().to_path_buf(), 10).unwrap();
        assert_eq!(reopened.items.front().unwrap().attempts, 1);
    }

    #[test]
    fn a_listen_that_keeps_failing_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = queue(&dir, 10);
        queue.push(listen(1)).unwrap();
        for _ in 0..3 {
            queue.failed(1, 3).unwrap();
        }
        assert!(queue.is_empty());
    }

    #[test]
    fn a_failure_only_counts_against_the_batch_that_was_tried() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = queue(&dir, 10);
        queue.push(listen(1)).unwrap();
        queue.push(listen(2)).unwrap();
        queue.failed(1, 5).unwrap();

        let attempts: Vec<u32> = queue.items.iter().map(|queued| queued.attempts).collect();
        assert_eq!(attempts, vec![1, 0]);
    }

    #[test]
    fn an_unreadable_line_is_skipped_and_the_rest_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scrobbles.jsonl");
        let mut queue = ListenQueue::at(path.clone(), 10).unwrap();
        queue.push(listen(1)).unwrap();
        let good = fs::read_to_string(&path).unwrap();
        fs::write(&path, format!("{{ not json\n\n{good}")).unwrap();

        let reopened = ListenQueue::at(path, 10).unwrap();
        assert_eq!(reopened.len(), 1);
        assert_eq!(reopened.front_batch(10)[0].started_at, 1);
    }

    #[test]
    fn saving_leaves_no_temporary_file_behind() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = queue(&dir, 10);
        queue.push(listen(1)).unwrap();
        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[test]
    fn a_batch_is_capped_at_the_requested_size() {
        let dir = tempfile::tempdir().unwrap();
        let mut queue = queue(&dir, 10);
        for started_at in 1..=5 {
            queue.push(listen(started_at)).unwrap();
        }
        assert_eq!(queue.front_batch(2).len(), 2);
        assert_eq!(queue.front_batch(50).len(), 5);
    }
}
