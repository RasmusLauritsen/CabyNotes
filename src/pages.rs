use std::ops::Range;

// epaint retains shaped glyphs and meshes for every row in a TextEdit.
const TARGET_BYTES: usize = 64 * 1024;
const MAX_LAYOUT_BYTES: usize = 2 * TARGET_BYTES;

#[derive(Default)]
pub struct Page {
    pub bytes: Range<usize>,
    pub first_char: usize,
}

impl Page {
    pub fn reset(&mut self, text: &str) {
        self.set_start(text, 0);
    }

    pub fn ensure_visible(&mut self, text: &str, cursor: usize) -> bool {
        if self.bytes.len() <= MAX_LAYOUT_BYTES
            && (self.bytes.contains(&cursor) || cursor == self.bytes.end && cursor == text.len())
        {
            return false;
        }
        let start = if text.len() <= MAX_LAYOUT_BYTES {
            0
        } else {
            // Keep some context before a match or a cursor restored by Undo.
            let around = text.floor_char_boundary(cursor.saturating_sub(TARGET_BYTES / 3));
            nearby_line_start(text, around)
        };
        self.set_start(text, start);
        true
    }

    pub fn set_start(&mut self, text: &str, start: usize) {
        let end = if start == 0 && text.len() <= MAX_LAYOUT_BYTES {
            text.len()
        } else {
            let target = text.floor_char_boundary((start + TARGET_BYTES).min(text.len()));
            let end = nearby_line_start(text, target);
            if end > start { end } else { target }
        };
        self.bytes = start..end;
        self.first_char = text[..start].chars().count();
    }

    pub fn previous_start(&self, text: &str) -> usize {
        let target = text.floor_char_boundary(self.bytes.start.saturating_sub(TARGET_BYTES));
        nearby_line_start(text, target)
    }

    pub fn needs_layout_limit(&self) -> bool {
        self.bytes.len() > MAX_LAYOUT_BYTES
    }

    pub fn is_partial(&self, text: &str) -> bool {
        self.bytes.start != 0 || self.bytes.end < text.len()
    }
}

fn nearby_line_start(text: &str, offset: usize) -> usize {
    if offset == 0 || offset == text.len() {
        return offset;
    }
    let lower = text.ceil_char_boundary(offset.saturating_sub(1024));
    text[lower..offset]
        .rfind('\n')
        .map_or(offset, |index| lower + index + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traverses_large_utf8_documents_without_skipping_bytes() {
        let text = "écho\n".repeat(90_000);
        let mut page = Page::default();
        page.reset(&text);
        let mut bytes = 0;
        while page.bytes.end < text.len() {
            assert_eq!(page.bytes.start, bytes);
            assert!(text[page.bytes.clone()].ends_with('\n'));
            bytes = page.bytes.end;
            page.set_start(&text, bytes);
        }
        assert_eq!(page.bytes.start, bytes);
        assert!(page.ensure_visible(&text, 0));
        assert_eq!(page.bytes.start, 0);
    }
}
