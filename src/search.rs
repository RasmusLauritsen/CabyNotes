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

    pub fn replace_all(&self, text: &str, replacement: &str) -> (String, usize) {
        let count = self.0.find_iter(text).count();
        let result = self.0.replace_all(text, NoExpand(replacement));
        (result.into_owned(), count)
    }
}
