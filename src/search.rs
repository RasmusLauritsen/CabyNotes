use regex::{NoExpand, Regex, RegexBuilder};
use std::ops::Range;

#[derive(Clone, Copy)]
pub enum Direction {
    Forward,
    Backward,
}

pub struct Search(Regex);

impl Search {
    pub fn new(needle: &str, match_case: bool) -> Option<Self> {
        if needle.is_empty() {
            return None;
        }
        RegexBuilder::new(&regex::escape(needle))
            .case_insensitive(!match_case)
            .build()
            .ok()
            .map(Self)
    }

    pub fn find(
        &self,
        text: &str,
        selection: Range<usize>,
        direction: Direction,
        wrap: bool,
    ) -> Option<Range<usize>> {
        match direction {
            Direction::Forward => self
                .0
                .find_at(text, selection.end)
                .or_else(|| if wrap { self.0.find(text) } else { None }),
            Direction::Backward => {
                self.0
                    .find_iter(&text[..selection.start])
                    .last()
                    .or_else(|| {
                        if wrap {
                            self.0.find_iter(text).last()
                        } else {
                            None
                        }
                    })
            }
        }
        .map(|found| found.range())
    }

    pub fn matches_selection(&self, selected: &str) -> bool {
        self.0
            .find(selected)
            .is_some_and(|found| found.range() == (0..selected.len()))
    }

    pub fn replace_all_with_limit(
        &self,
        text: &str,
        replacement: &str,
        limit: usize,
    ) -> Option<(String, usize)> {
        let (count, removed) = self
            .0
            .find_iter(text)
            .fold((0_usize, 0), |(count, removed), found| {
                (count + 1, removed + found.len())
            });
        let length = count
            .checked_mul(replacement.len())?
            .checked_add(text.len() - removed)?;
        if length > limit {
            return None;
        }
        let result = self.0.replace_all(text, NoExpand(replacement));
        Some((result.into_owned(), count))
    }

    pub fn replace_all(&self, text: &str, replacement: &str) -> (String, usize) {
        self.replace_all_with_limit(text, replacement, usize::MAX)
            .expect("replacement length fits in a usize")
    }
}
