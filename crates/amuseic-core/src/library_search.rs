//! Fuzzy, typo-tolerant matching for searches over the user's local library.

use crate::models::{LockupItem, TrackItem};
use nucleo_matcher::chars::{normalize, to_lower_case};
use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

/// One local library search: each query word must match an item fuzzily
/// (fzf-style, skipped letters allowed) or, failing that, as a typo of one of
/// the item's words. Typo matches score zero, so they rank below fuzzy ones.
pub struct LibraryQuery {
    pattern: Pattern,
    words: Vec<String>,
    matcher: Matcher,
    indices: Vec<u32>,
}

/// A fuzzy match may spread over at most this many times the query word's
/// length. In long titles the letters of almost any word turn up scattered
/// in order, and nucleo's word-start bonuses score those as high as real
/// matches; "dfpnk" over "Daft Punk" spreads 1.8 times.
const MAX_MATCH_SPREAD: usize = 2;

impl LibraryQuery {
    pub fn new(term: &str) -> Self {
        let pattern = Pattern::new(
            term,
            CaseMatching::Ignore,
            Normalization::Smart,
            AtomKind::Fuzzy,
        );
        let words = pattern
            .atoms
            .iter()
            .map(|atom| fold(atom.needle_text().chars()))
            .collect();
        Self {
            pattern,
            words,
            matcher: Matcher::new(Config::DEFAULT),
            indices: Vec::new(),
        }
    }

    /// True for a blank query, which matches nothing.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Keeps the matching items, best match first; equal scores keep library order.
    pub fn rank<T: Clone>(&mut self, items: &[T], haystack: fn(&T) -> String) -> Vec<T> {
        let mut buf = Vec::new();
        let mut scored: Vec<(u32, &T)> = items
            .iter()
            .filter_map(|item| Some((self.score(&haystack(item), &mut buf)?, item)))
            .collect();
        scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        scored.into_iter().map(|(_, item)| item.clone()).collect()
    }

    fn score(&mut self, text: &str, buf: &mut Vec<char>) -> Option<u32> {
        let haystack = Utf32Str::new(text, buf);
        let mut folded: Option<String> = None;
        let mut total = 0;
        for (atom, word) in self.pattern.atoms.iter().zip(&self.words) {
            self.indices.clear();
            let fuzzy = atom.indices(haystack, &mut self.matcher, &mut self.indices);
            let max_span = MAX_MATCH_SPREAD * atom.needle_text().len();
            if let Some(score) = fuzzy.filter(|_| match_span(&self.indices) <= max_span) {
                total += u32::from(score);
                continue;
            }
            let folded = folded.get_or_insert_with(|| fold(text.chars()));
            let mut item_words = folded
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty());
            if !item_words.any(|item_word| is_typo_of(word, item_word)) {
                return None;
            }
        }
        Some(total)
    }
}

/// Characters from the first matched character to the last, inclusive.
fn match_span(indices: &[u32]) -> usize {
    match (indices.iter().min(), indices.iter().max()) {
        (Some(first), Some(last)) => (last - first + 1) as usize,
        _ => 0,
    }
}

/// Lowercases and strips accents so "Déjà" compares equal to "deja".
fn fold(chars: impl Iterator<Item = char>) -> String {
    chars.map(|c| to_lower_case(normalize(c))).collect()
}

/// True when `query` is within a few edits of `word` or of the start of
/// `word` (for half-typed words). Short words get no tolerance: one edit
/// away from a three-letter word matches far too much.
fn is_typo_of(query: &str, word: &str) -> bool {
    let len = query.chars().count();
    let max_edits = match len {
        0..=3 => return false,
        4..=7 => 1,
        _ => 2,
    };
    // Every library word reaches this check, so lengths that can't be within
    // `max_edits` skip the distance calculation.
    let word_len = word.chars().count();
    if word_len + max_edits < len {
        return false;
    }
    let prefix = word
        .char_indices()
        .nth(len)
        .map_or(word, |(end, _)| &word[..end]);
    strsim::osa_distance(query, prefix) <= max_edits
        || (word_len > len
            && word_len <= len + max_edits
            && strsim::osa_distance(query, word) <= max_edits)
}

/// Text a library song is searched by: title, artist and album.
pub fn track_search_text(track: &TrackItem) -> String {
    format!("{} {} {}", track.title, track.artist_name, track.album_name)
}

/// Text a library album, artist, playlist or video is searched by.
pub fn lockup_search_text(item: &LockupItem) -> String {
    format!("{} {}", item.title, item.subtitle)
}
