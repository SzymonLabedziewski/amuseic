use crate::instance::{PlayerRepeatMode, PlayerShuffleMode};
use crate::media_item::MediaItem;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct QueueManager {
    pub items: Vec<MediaItem>,
    pub unshuffled_items: Vec<MediaItem>,
    pub history: Vec<MediaItem>,
    pub current_index: Option<usize>,
    pub shuffle_mode: PlayerShuffleMode,
    pub repeat_mode: PlayerRepeatMode,
    pub autoplay_enabled: bool,
    pub continuous_station_id: Option<String>,
    pub context_container_id: Option<String>,
    pub context_title: Option<String>,
}

impl Default for QueueManager {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            unshuffled_items: Vec::new(),
            history: Vec::new(),
            current_index: None,
            shuffle_mode: PlayerShuffleMode::Off,
            repeat_mode: PlayerRepeatMode::Off,
            autoplay_enabled: true,
            continuous_station_id: None,
            context_container_id: None,
            context_title: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvanceOutcome {
    MoveTo(usize),
    RepeatCurrent,
    NeedAutoplay,
    QueueEnded,
}

impl QueueManager {
    pub fn current_item(&self) -> Option<&MediaItem> {
        self.current_index.and_then(|idx| self.items.get(idx))
    }

    pub fn current_item_mut(&mut self) -> Option<&mut MediaItem> {
        self.current_index.and_then(|idx| self.items.get_mut(idx))
    }

    pub fn up_next_items(&self) -> &[MediaItem] {
        match self.current_index {
            Some(idx) if idx + 1 < self.items.len() => &self.items[idx + 1..],
            _ => &[],
        }
    }

    pub fn replace_queue(
        &mut self,
        new_items: Vec<MediaItem>,
        start_with: usize,
        shuffle: Option<PlayerShuffleMode>,
        repeat: Option<PlayerRepeatMode>,
        container_id: Option<String>,
    ) -> Option<MediaItem> {
        self.record_current_in_history();
        self.unshuffled_items = new_items.clone();
        self.continuous_station_id = None;
        self.context_container_id = container_id;
        self.context_title = None;
        if let Some(r) = repeat {
            self.repeat_mode = r;
        }
        if let Some(s) = shuffle {
            self.shuffle_mode = s;
        }

        if new_items.is_empty() {
            self.items.clear();
            self.current_index = None;
            return None;
        }

        let start = start_with.min(new_items.len() - 1);
        if self.shuffle_mode == PlayerShuffleMode::On {
            let mut arranged = new_items;
            arranged.swap(0, start);
            fisher_yates_shuffle(&mut arranged[1..]);
            self.items = arranged;
            self.current_index = Some(0);
        } else {
            self.items = new_items;
            self.current_index = Some(start);
        }
        self.current_item().cloned()
    }

    pub fn set_context_title(&mut self, title: Option<String>) {
        self.context_title = title.and_then(|t| {
            let trimmed = t.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        });
    }

    pub fn play_next(&mut self, mut new_items: Vec<MediaItem>, clear: bool) {
        if new_items.is_empty() {
            return;
        }
        if clear || self.items.is_empty() || self.current_index.is_none() {
            self.replace_queue(new_items, 0, None, None, None);
            return;
        }
        let insert_pos = self.current_index.unwrap() + 1;
        let unshuffled_pos = self
            .current_item()
            .and_then(|cur| self.unshuffled_items.iter().position(|x| x.id == cur.id))
            .map(|p| p + 1)
            .unwrap_or(self.unshuffled_items.len());
        for (offset, item) in new_items.drain(..).enumerate() {
            self.items.insert(insert_pos + offset, item.clone());
            self.unshuffled_items.insert(
                (unshuffled_pos + offset).min(self.unshuffled_items.len()),
                item,
            );
        }
    }

    pub fn play_later(&mut self, new_items: Vec<MediaItem>) {
        if new_items.is_empty() {
            return;
        }
        if self.items.is_empty() || self.current_index.is_none() {
            self.replace_queue(new_items, 0, None, None, None);
            return;
        }
        self.items.extend(new_items.iter().cloned());
        self.unshuffled_items.extend(new_items);
    }

    pub fn play_at(&mut self, index: usize, mut new_items: Vec<MediaItem>) {
        if new_items.is_empty() {
            return;
        }
        if self.items.is_empty() {
            self.replace_queue(new_items, 0, None, None, None);
            return;
        }
        let pos = index.min(self.items.len());
        if let Some(cur) = self.current_index
            && pos <= cur
        {
            self.current_index = Some(cur + new_items.len());
        }
        let unshuffled_pos = if pos == 0 {
            0
        } else {
            self.items
                .get(pos - 1)
                .and_then(|prev| self.unshuffled_items.iter().position(|x| x.id == prev.id))
                .map(|p| p + 1)
                .unwrap_or(self.unshuffled_items.len())
        };
        for (off, it) in new_items.drain(..).enumerate() {
            self.items.insert(pos + off, it.clone());
            self.unshuffled_items
                .insert((unshuffled_pos + off).min(self.unshuffled_items.len()), it);
        }
    }

    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        if from >= self.items.len() || to >= self.items.len() || from == to {
            return false;
        }
        let mut item = self.items.remove(from);
        let target_is_autoplay_zone = to < self.items.len()
            && self.items[to].is_autoplay
            && (to == 0 || self.items[to - 1].is_autoplay);
        if item.is_autoplay && !target_is_autoplay_zone {
            item.is_autoplay = false;
        }
        self.items.insert(to, item);
        if self.shuffle_mode == PlayerShuffleMode::Off {
            self.unshuffled_items = self.items.clone();
        } else {
            let moved_id = self.items[to].id.clone();
            if let Some(u_from) = self.unshuffled_items.iter().position(|x| x.id == moved_id) {
                let u_item = self.unshuffled_items.remove(u_from);
                let u_to = if to == 0 {
                    0
                } else {
                    self.items
                        .get(to - 1)
                        .and_then(|prev| self.unshuffled_items.iter().position(|x| x.id == prev.id))
                        .map(|p| p + 1)
                        .unwrap_or(self.unshuffled_items.len())
                };
                self.unshuffled_items
                    .insert(u_to.min(self.unshuffled_items.len()), u_item);
            }
        }
        if let Some(cur) = self.current_index {
            self.current_index = Some(if cur == from {
                to
            } else if from < cur && to >= cur {
                cur - 1
            } else if from > cur && to <= cur {
                cur + 1
            } else {
                cur
            });
        }
        true
    }

    /// Moves the items at `indices` together so the block starts at `slot`, a boundary
    /// in the original item order. Dropping the block inside itself is a no-op.
    pub fn move_items(&mut self, indices: &[usize], slot: usize) -> bool {
        let mut sorted: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|&i| i < self.items.len())
            .collect();
        sorted.sort_unstable();
        sorted.dedup();
        if sorted.is_empty() || slot > self.items.len() {
            return false;
        }
        let first = sorted[0];
        let last = sorted[sorted.len() - 1];
        if slot > first && slot <= last {
            return false;
        }
        if self.current_index.is_some_and(|cur| sorted.contains(&cur)) {
            return false;
        }

        let moved: Vec<MediaItem> = sorted.iter().map(|&i| self.items[i].clone()).collect();
        let moved_ids: Vec<String> = moved.iter().map(|i| i.id.clone()).collect();
        for &i in sorted.iter().rev() {
            self.items.remove(i);
        }

        let insert_at = slot - sorted.iter().filter(|&&i| i < slot).count();
        let lands_in_autoplay_zone = insert_at < self.items.len()
            && self.items[insert_at].is_autoplay
            && (insert_at == 0 || self.items[insert_at - 1].is_autoplay);
        for (offset, mut item) in moved.into_iter().enumerate() {
            if item.is_autoplay && !lands_in_autoplay_zone {
                item.is_autoplay = false;
            }
            self.items.insert(insert_at + offset, item);
        }

        if let Some(cur) = self.current_index {
            let shifted = cur - sorted.iter().filter(|&&i| i < cur).count();
            self.current_index = Some(if insert_at <= shifted {
                shifted + sorted.len()
            } else {
                shifted
            });
        }

        if self.shuffle_mode == PlayerShuffleMode::Off {
            self.unshuffled_items = self.items.clone();
        } else {
            let mut unshuffled_moved = Vec::with_capacity(moved_ids.len());
            for id in &moved_ids {
                if let Some(pos) = self.unshuffled_items.iter().position(|x| &x.id == id) {
                    unshuffled_moved.push(self.unshuffled_items.remove(pos));
                }
            }
            let insert_after = if insert_at == 0 {
                0
            } else {
                self.items
                    .get(insert_at - 1)
                    .and_then(|prev| self.unshuffled_items.iter().position(|x| x.id == prev.id))
                    .map(|p| p + 1)
                    .unwrap_or(self.unshuffled_items.len())
            };
            for (offset, item) in unshuffled_moved.into_iter().enumerate() {
                let at = (insert_after + offset).min(self.unshuffled_items.len());
                self.unshuffled_items.insert(at, item);
            }
        }
        true
    }

    pub fn remove_item(&mut self, index: usize) -> bool {
        if index >= self.items.len() {
            return false;
        }
        let removed = self.items.remove(index);
        if let Some(u_pos) = self
            .unshuffled_items
            .iter()
            .position(|x| x.id == removed.id)
        {
            self.unshuffled_items.remove(u_pos);
        }
        if self.items.is_empty() {
            self.current_index = None;
            return true;
        }
        if let Some(cur) = self.current_index {
            if index < cur {
                self.current_index = Some(cur - 1);
            } else if index == cur {
                self.current_index = Some(cur.min(self.items.len() - 1));
            }
        }
        true
    }

    pub fn clear_upcoming(&mut self) {
        if let Some(cur) = self.current_index {
            if cur + 1 < self.items.len() {
                let has_non_autoplay = self.items[cur + 1..].iter().any(|i| !i.is_autoplay);
                let mut removed_ids: Vec<String> = Vec::new();
                if has_non_autoplay {
                    let mut idx = cur + 1;
                    while idx < self.items.len() {
                        if !self.items[idx].is_autoplay {
                            removed_ids.push(self.items.remove(idx).id);
                        } else {
                            idx += 1;
                        }
                    }
                } else {
                    removed_ids = self.items.drain(cur + 1..).map(|i| i.id).collect();
                    self.continuous_station_id = None;
                }
                self.unshuffled_items
                    .retain(|i| !removed_ids.iter().any(|id| id == &i.id));
            }
        } else {
            self.items.clear();
            self.unshuffled_items.clear();
            self.continuous_station_id = None;
        }
    }

    pub fn clear_autoplay_upcoming(&mut self) {
        let start = self.current_index.map(|c| c + 1).unwrap_or(0);
        if start < self.items.len() {
            let mut removed_ids: Vec<String> = Vec::new();
            let mut idx = start;
            while idx < self.items.len() {
                if self.items[idx].is_autoplay {
                    removed_ids.push(self.items.remove(idx).id);
                } else {
                    idx += 1;
                }
            }
            if !removed_ids.is_empty() {
                self.unshuffled_items
                    .retain(|i| !removed_ids.iter().any(|id| id == &i.id));
            }
        }
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    pub fn clear_all(&mut self) {
        self.items.clear();
        self.unshuffled_items.clear();
        self.current_index = None;
        self.continuous_station_id = None;
        self.context_container_id = None;
        self.context_title = None;
    }

    pub fn set_shuffle_mode(&mut self, mode: PlayerShuffleMode) {
        if self.shuffle_mode == mode {
            return;
        }
        self.shuffle_mode = mode;
        let current_id = self.current_item().map(|i| i.id.clone());
        match mode {
            PlayerShuffleMode::On => {
                if self.items.len() > 1
                    && let Some(cur) = self.current_index
                {
                    self.items.swap(0, cur);
                    self.current_index = Some(0);
                    fisher_yates_shuffle(&mut self.items[1..]);
                }
            }
            PlayerShuffleMode::Off | PlayerShuffleMode::Unknown => {
                if !self.unshuffled_items.is_empty() {
                    self.items = self.unshuffled_items.clone();
                    if let Some(cid) = current_id {
                        self.current_index = self.items.iter().position(|i| i.id == cid);
                    }
                }
            }
        }
    }

    pub fn set_repeat_mode(&mut self, mode: PlayerRepeatMode) {
        self.repeat_mode = mode;
    }

    pub fn record_current_in_history(&mut self) {
        if let Some(cur) = self.current_item().cloned()
            && self.history.last().map(|h| &h.id) != Some(&cur.id)
        {
            self.history.push(cur);
            if self.history.len() > 100 {
                self.history.remove(0);
            }
        }
    }

    pub fn advance(&mut self) -> AdvanceOutcome {
        let Some(cur) = self.current_index else {
            return AdvanceOutcome::QueueEnded;
        };
        self.record_current_in_history();
        if cur + 1 < self.items.len() {
            self.current_index = Some(cur + 1);
            return AdvanceOutcome::MoveTo(cur + 1);
        }
        if self.repeat_mode == PlayerRepeatMode::All && !self.items.is_empty() {
            self.current_index = Some(0);
            return AdvanceOutcome::MoveTo(0);
        }
        if self.autoplay_enabled {
            return AdvanceOutcome::NeedAutoplay;
        }
        AdvanceOutcome::QueueEnded
    }

    pub fn advance_on_end(&mut self) -> AdvanceOutcome {
        if self.repeat_mode == PlayerRepeatMode::One && self.current_index.is_some() {
            return AdvanceOutcome::RepeatCurrent;
        }
        self.advance()
    }

    pub fn peek_next_item(&self) -> Option<&MediaItem> {
        if self.repeat_mode == PlayerRepeatMode::One {
            return None;
        }
        let cur = self.current_index?;
        if cur + 1 < self.items.len() {
            return self.items.get(cur + 1);
        }
        if self.repeat_mode == PlayerRepeatMode::All && !self.items.is_empty() {
            return self.items.first();
        }
        None
    }

    pub fn previous(&mut self) -> Option<usize> {
        let cur = self.current_index?;
        if cur > 0 {
            self.current_index = Some(cur - 1);
            return Some(cur - 1);
        }
        if self.repeat_mode == PlayerRepeatMode::All && !self.items.is_empty() {
            let last = self.items.len() - 1;
            self.current_index = Some(last);
            return Some(last);
        }
        Some(0)
    }

    pub fn seedable_autoplay_items(&self) -> Vec<(String, String, Option<String>)> {
        self.items
            .iter()
            .filter(|it| {
                it.kind.ends_with("songs")
                    || it.kind.ends_with("artists")
                    || it.kind == "song"
                    || it.kind == "artist"
            })
            .take(5)
            .map(|it| {
                (
                    it.id.clone(),
                    it.kind.clone(),
                    it.container_id
                        .clone()
                        .or_else(|| self.context_container_id.clone()),
                )
            })
            .collect()
    }

    pub fn append_autoplay_tracks(
        &mut self,
        mut new_items: Vec<MediaItem>,
        station_id: Option<String>,
    ) {
        if let Some(sid) = station_id {
            self.continuous_station_id = Some(sid);
        }
        if new_items.is_empty() {
            return;
        }
        for item in &mut new_items {
            item.is_autoplay = true;
        }
        let start = self.items.len();
        self.items.extend(new_items.iter().cloned());
        self.unshuffled_items.extend(new_items);
        if self.current_index.is_none() && start < self.items.len() {
            self.current_index = Some(start);
        }
        const MAX_PLAYED_PREFIX: usize = 100;
        if let Some(cur) = self.current_index
            && cur > MAX_PLAYED_PREFIX
        {
            let trim = cur - MAX_PLAYED_PREFIX;
            self.items.drain(0..trim);
            if self.unshuffled_items.len() > trim {
                self.unshuffled_items.drain(0..trim);
            }
            self.current_index = Some(cur - trim);
        }
    }
}

fn fisher_yates_shuffle<T>(slice: &mut [T]) {
    if slice.len() <= 1 {
        return;
    }
    let mut state = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
        ^ 0x9e37_79b9_7f4a_7c15;
    for i in (1..slice.len()).rev() {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        let j = (z as usize) % (i + 1);
        slice.swap(i, j);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media_item::{MediaItem, PlayParams};

    fn make_item(id: &str) -> MediaItem {
        MediaItem {
            id: id.to_owned(),
            kind: "songs".to_owned(),
            title: id.to_owned(),
            play_params: PlayParams {
                id: id.to_owned(),
                kind: "song".to_owned(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn ids(q: &QueueManager) -> Vec<&str> {
        q.items.iter().map(|i| i.id.as_str()).collect()
    }

    #[test]
    fn unshuffled_items_stay_in_sync_across_mutations() {
        let mut q = QueueManager::default();
        q.replace_queue(
            vec![make_item("a"), make_item("b"), make_item("c")],
            0,
            None,
            None,
            None,
        );

        q.play_next(vec![make_item("x")], false);
        assert_eq!(ids(&q), vec!["a", "x", "b", "c"]);
        q.set_shuffle_mode(PlayerShuffleMode::On);
        q.set_shuffle_mode(PlayerShuffleMode::Off);
        assert_eq!(
            ids(&q),
            vec!["a", "x", "b", "c"],
            "play_next order lost on unshuffle"
        );

        assert!(q.remove_item(2));
        assert_eq!(ids(&q), vec!["a", "x", "c"]);
        q.set_shuffle_mode(PlayerShuffleMode::On);
        q.set_shuffle_mode(PlayerShuffleMode::Off);
        assert_eq!(
            ids(&q),
            vec!["a", "x", "c"],
            "removed item resurrected on unshuffle"
        );

        assert!(q.move_item(2, 1));
        assert_eq!(ids(&q), vec!["a", "c", "x"]);
        q.set_shuffle_mode(PlayerShuffleMode::On);
        q.set_shuffle_mode(PlayerShuffleMode::Off);
        assert_eq!(
            ids(&q),
            vec!["a", "c", "x"],
            "moved item reverted on unshuffle"
        );

        q.clear_upcoming();
        assert_eq!(ids(&q), vec!["a"]);
        q.set_shuffle_mode(PlayerShuffleMode::On);
        q.set_shuffle_mode(PlayerShuffleMode::Off);
        assert_eq!(
            ids(&q),
            vec!["a"],
            "cleared upcoming resurrected on unshuffle"
        );
    }

    #[test]
    fn move_items_moves_a_block_and_keeps_unshuffle_order() {
        let mut q = QueueManager::default();
        q.replace_queue(
            vec![
                make_item("a"),
                make_item("b"),
                make_item("c"),
                make_item("d"),
                make_item("e"),
            ],
            0,
            None,
            None,
            None,
        );

        assert!(q.move_items(&[1, 2], 5));
        assert_eq!(ids(&q), vec!["a", "d", "e", "b", "c"]);
        assert_eq!(q.current_index, Some(0));

        assert!(q.move_items(&[3, 4], 1));
        assert_eq!(ids(&q), vec!["a", "b", "c", "d", "e"]);

        q.set_shuffle_mode(PlayerShuffleMode::On);
        q.set_shuffle_mode(PlayerShuffleMode::Off);
        assert_eq!(ids(&q), vec!["a", "b", "c", "d", "e"]);
    }

    #[test]
    fn move_items_into_itself_is_a_noop() {
        let mut q = QueueManager::default();
        q.replace_queue(
            vec![make_item("a"), make_item("b"), make_item("c")],
            0,
            None,
            None,
            None,
        );

        assert!(!q.move_items(&[0, 1], 2));
        assert_eq!(ids(&q), vec!["a", "b", "c"]);
    }

    #[test]
    fn play_at_inserts_after_current_without_moving_it() {
        let mut q = QueueManager::default();
        q.replace_queue(
            vec![
                make_item("a"),
                make_item("b"),
                make_item("c"),
                make_item("d"),
            ],
            1,
            None,
            None,
            None,
        );

        q.play_at(3, vec![make_item("x"), make_item("y")]);
        assert_eq!(ids(&q), vec!["a", "b", "c", "x", "y", "d"]);
        assert_eq!(q.current_index, Some(1));
    }

    #[test]
    fn play_at_after_current_keeps_current_index() {
        let mut q = QueueManager::default();
        q.replace_queue(
            vec![
                make_item("a"),
                make_item("b"),
                make_item("c"),
                make_item("d"),
            ],
            1,
            None,
            None,
            None,
        );

        q.play_at(2, vec![make_item("x")]);
        assert_eq!(ids(&q), vec!["a", "b", "x", "c", "d"]);
        assert_eq!(q.current_index, Some(1));
    }

    #[test]
    fn play_at_on_empty_queue_starts_at_first_item() {
        let mut q = QueueManager::default();

        q.play_at(0, vec![make_item("x"), make_item("y")]);
        assert_eq!(ids(&q), vec!["x", "y"]);
        assert_eq!(q.current_index, Some(0));
    }

    #[test]
    fn play_at_past_the_end_appends() {
        let mut q = QueueManager::default();
        q.replace_queue(
            vec![
                make_item("a"),
                make_item("b"),
                make_item("c"),
                make_item("d"),
            ],
            1,
            None,
            None,
            None,
        );

        q.play_at(10, vec![make_item("x")]);
        assert_eq!(ids(&q), vec!["a", "b", "c", "d", "x"]);
        assert_eq!(q.current_index, Some(1));
    }

    #[test]
    fn move_items_follows_the_current_index() {
        let mut q = QueueManager::default();
        q.replace_queue(
            vec![
                make_item("a"),
                make_item("b"),
                make_item("c"),
                make_item("d"),
                make_item("e"),
            ],
            3,
            None,
            None,
            None,
        );

        assert!(q.move_items(&[0, 1], 5));
        assert_eq!(ids(&q), vec!["c", "d", "e", "a", "b"]);
        assert_eq!(q.current_index, Some(1));
        assert!(!q.move_items(&[1], 4));
        assert_eq!(q.current_index, Some(1));
    }
}
