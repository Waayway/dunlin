/// A user-facing edit from the queue page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueAction {
    Remove(usize),
    MoveUp(usize),
    MoveDown(usize),
    ClearAfterCurrent,
    Jump(usize),
}

/// What that edit asks `Player` to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueIntent {
    Remove(usize),
    Move { from: usize, to: usize },
    ClearAfterCurrent,
    Jump(usize),
}

/// Pure queue-page reducer: an action plus where the queue currently stands -> the
/// `Player` call to make, or `None` when the action cannot go anywhere. Keeping the
/// edges here (a row at the top of "up next" must not be moved above the track that is
/// playing, the last row cannot move down, a stale index from a queue that changed
/// under the click must not be acted on) means the page itself needs no conditions
/// around which buttons do something.
pub fn reduce(action: QueueAction, current: Option<usize>, len: usize) -> Option<QueueIntent> {
    match action {
        QueueAction::Remove(index) => (index < len).then_some(QueueIntent::Remove(index)),
        QueueAction::Jump(index) => (index < len).then_some(QueueIntent::Jump(index)),
        QueueAction::ClearAfterCurrent => Some(QueueIntent::ClearAfterCurrent),
        QueueAction::MoveUp(index) => {
            // The first entry after the current track is already at the top of "up
            // next"; moving it further would put it behind the playhead.
            let top = current.map_or(0, |current| current + 1);
            // `then`, not `then_some`: the `index - 1` in the value would be computed
            // even when the condition is false, and underflow at index 0.
            (index > top && index < len).then(|| QueueIntent::Move {
                from: index,
                to: index - 1,
            })
        }
        QueueAction::MoveDown(index) => (index + 1 < len).then_some(QueueIntent::Move {
            from: index,
            to: index + 1,
        }),
    }
}

/// A user-facing edit from the "Next in queue" (user queue) section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserQueueAction {
    Remove(usize),
    MoveUp(usize),
    MoveDown(usize),
    Clear,
    Jump(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserQueueIntent {
    Remove(usize),
    Move { from: usize, to: usize },
    Clear,
    Jump(usize),
}

/// Pure reducer for the user queue: simpler edges than the context queue, since it is a
/// plain FIFO with no playhead inside it — every row can move all the way to the front
/// or the back.
pub fn reduce_user_queue(action: UserQueueAction, len: usize) -> Option<UserQueueIntent> {
    match action {
        UserQueueAction::Remove(index) => (index < len).then_some(UserQueueIntent::Remove(index)),
        UserQueueAction::Jump(index) => (index < len).then_some(UserQueueIntent::Jump(index)),
        UserQueueAction::Clear => Some(UserQueueIntent::Clear),
        UserQueueAction::MoveUp(index) => {
            (index > 0 && index < len).then(|| UserQueueIntent::Move {
                from: index,
                to: index - 1,
            })
        }
        UserQueueAction::MoveDown(index) => (index + 1 < len).then_some(UserQueueIntent::Move {
            from: index,
            to: index + 1,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_and_jump_need_an_index_the_queue_still_has() {
        assert_eq!(
            reduce(QueueAction::Remove(2), Some(0), 5),
            Some(QueueIntent::Remove(2))
        );
        assert_eq!(reduce(QueueAction::Remove(5), Some(0), 5), None);
        assert_eq!(
            reduce(QueueAction::Jump(4), Some(0), 5),
            Some(QueueIntent::Jump(4))
        );
        assert_eq!(reduce(QueueAction::Jump(9), Some(0), 5), None);
    }

    #[test]
    fn move_up_stops_at_the_top_of_up_next() {
        assert_eq!(
            reduce(QueueAction::MoveUp(3), Some(1), 5),
            Some(QueueIntent::Move { from: 3, to: 2 })
        );
        assert_eq!(
            reduce(QueueAction::MoveUp(2), Some(1), 5),
            None,
            "the first up-next row must not move above the playing track"
        );
    }

    #[test]
    fn move_up_with_nothing_playing_stops_at_the_first_row() {
        assert_eq!(
            reduce(QueueAction::MoveUp(1), None, 3),
            Some(QueueIntent::Move { from: 1, to: 0 })
        );
        assert_eq!(reduce(QueueAction::MoveUp(0), None, 3), None);
    }

    #[test]
    fn move_down_stops_at_the_last_row() {
        assert_eq!(
            reduce(QueueAction::MoveDown(1), Some(0), 3),
            Some(QueueIntent::Move { from: 1, to: 2 })
        );
        assert_eq!(reduce(QueueAction::MoveDown(2), Some(0), 3), None);
    }

    #[test]
    fn nothing_can_be_moved_or_removed_in_an_empty_queue() {
        for action in [
            QueueAction::Remove(0),
            QueueAction::Jump(0),
            QueueAction::MoveUp(0),
            QueueAction::MoveDown(0),
        ] {
            assert_eq!(reduce(action, None, 0), None, "{action:?}");
        }
    }

    #[test]
    fn clearing_up_next_is_always_allowed() {
        assert_eq!(
            reduce(QueueAction::ClearAfterCurrent, None, 0),
            Some(QueueIntent::ClearAfterCurrent)
        );
    }

    #[test]
    fn user_queue_rows_can_move_all_the_way_to_either_end() {
        assert_eq!(
            reduce_user_queue(UserQueueAction::MoveUp(1), 3),
            Some(UserQueueIntent::Move { from: 1, to: 0 }),
            "unlike the context queue, there is no playhead to stay below"
        );
        assert_eq!(reduce_user_queue(UserQueueAction::MoveUp(0), 3), None);
        assert_eq!(
            reduce_user_queue(UserQueueAction::MoveDown(1), 3),
            Some(UserQueueIntent::Move { from: 1, to: 2 })
        );
        assert_eq!(reduce_user_queue(UserQueueAction::MoveDown(2), 3), None);
    }

    #[test]
    fn user_queue_remove_and_jump_need_an_index_it_still_has() {
        assert_eq!(
            reduce_user_queue(UserQueueAction::Remove(1), 2),
            Some(UserQueueIntent::Remove(1))
        );
        assert_eq!(reduce_user_queue(UserQueueAction::Remove(2), 2), None);
        assert_eq!(
            reduce_user_queue(UserQueueAction::Jump(1), 2),
            Some(UserQueueIntent::Jump(1))
        );
        assert_eq!(reduce_user_queue(UserQueueAction::Jump(2), 2), None);
    }

    #[test]
    fn clearing_the_user_queue_is_always_allowed() {
        assert_eq!(
            reduce_user_queue(UserQueueAction::Clear, 0),
            Some(UserQueueIntent::Clear)
        );
    }
}
