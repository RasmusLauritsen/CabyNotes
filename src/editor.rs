use crate::{
    files::{MAX_FILE_BYTES, SavedFile, TOO_LARGE},
    find_dialog::{FindAction, FindDialog},
    pages::Page,
    theme::{Appearance, DesktopTheme},
};
use cabynotes::{
    document::Document,
    search::{Direction, Search},
    timestamp,
};
use eframe::egui::{
    self, Align, Align2, Context, Event, Frame, Id, Key, Layout, Margin, Modifiers, RichText,
    TextBuffer, TextEdit, TextStyle, Ui, ViewportCommand,
    text::{CCursor, CCursorRange, LayoutJob},
    text_selection::visuals::paint_text_selection,
    util::undoer::{Settings, Undoer},
};
use std::ops::Range;

const TEXT: &str = "document";
const SCROLL: &str = "document-scroll";

#[derive(Clone, Copy)]
enum Action {
    New,
    Open,
    Save,
    SaveAs,
    Close,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Timestamp,
    Find,
    Replace,
    Next,
    Previous,
    About,
}

const SHORTCUTS: &[(Action, Modifiers, Key)] = &[
    (Action::New, Modifiers::COMMAND, Key::N),
    (Action::Open, Modifiers::COMMAND, Key::O),
    (Action::Save, Modifiers::COMMAND, Key::S),
    (
        Action::SaveAs,
        Modifiers::COMMAND.plus(Modifiers::SHIFT),
        Key::S,
    ),
    (Action::Close, Modifiers::COMMAND, Key::W),
    (Action::Close, Modifiers::COMMAND, Key::Q),
    (Action::Find, Modifiers::COMMAND, Key::F),
    (Action::Replace, Modifiers::COMMAND, Key::H),
    (Action::Next, Modifiers::NONE, Key::F3),
    (Action::Previous, Modifiers::SHIFT, Key::F3),
    (Action::Timestamp, Modifiers::NONE, Key::F5),
    (Action::About, Modifiers::NONE, Key::F1),
];

#[derive(Clone)]
struct Snapshot {
    text: String,
    cursor: CCursorRange,
}

impl PartialEq for Snapshot {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

pub struct Editor {
    document: Document,
    file: Option<SavedFile>,
    saved_text: String,
    cursor: CCursorRange,
    page: Page,
    history: Undoer<Snapshot>,
    position: (usize, usize),
    theme: DesktopTheme,
    find: FindDialog,
    word_wrap: bool,
    line_numbers: bool,
    status: bool,
    focus_text: bool,
    reset_scroll: bool,
    reveal_cursor: bool,
    allow_close: bool,
    confirm: Option<Action>,
    error: Option<(&'static str, String)>,
    about: bool,
    title: String,
}

impl Editor {
    pub fn new(ctx: &Context) -> Self {
        Self {
            document: Document::default(),
            file: None,
            saved_text: String::new(),
            cursor: CCursorRange::default(),
            page: Page::default(),
            history: Undoer::default(),
            position: (1, 1),
            theme: DesktopTheme::new(ctx),
            find: FindDialog::default(),
            word_wrap: false,
            line_numbers: false,
            status: true,
            focus_text: true,
            reset_scroll: false,
            reveal_cursor: false,
            allow_close: false,
            confirm: None,
            error: None,
            about: false,
            title: String::new(),
        }
    }

    pub fn open(&mut self, file: &gio::File) {
        match SavedFile::load(file) {
            Ok((document, file)) => self.set_document(document, Some(file)),
            Err(error) => self.error = Some(("Could not open the file", error)),
        }
    }

    fn set_document(&mut self, document: Document, file: Option<SavedFile>) {
        self.saved_text.clone_from(&document.text);
        self.document = document;
        self.file = file;
        self.cursor = CCursorRange::default();
        self.page.reset(&self.document.text);
        self.history = Undoer::with_settings(Settings {
            max_undos: (48 * 1024 * 1024 / self.document.text.len().max(1)).clamp(2, 100),
            ..Default::default()
        });
        self.position = (1, 1);
        self.focus_text = true;
        self.reset_scroll = true;
    }

    fn dirty(&self) -> bool {
        self.document.text != self.saved_text
    }

    fn name(&self) -> String {
        self.file
            .as_ref()
            .and_then(SavedFile::name)
            .unwrap_or_else(|| "Untitled".into())
    }

    fn refresh_title(&mut self, ctx: &Context) {
        let marker = if self.dirty() { "*" } else { "" };
        let title = format!("{marker}{} – CabyNotes", self.name());
        if self.title != title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn file_dialog(&self, frame: &eframe::Frame, title: &str) -> rfd::FileDialog {
        let dialog = rfd::FileDialog::new().set_title(title).set_parent(frame);
        match self.file.as_ref().and_then(SavedFile::directory) {
            Some(directory) => dialog.set_directory(directory),
            None => dialog,
        }
    }

    fn save(&mut self, frame: &eframe::Frame, save_as: bool) -> bool {
        let destination = if save_as || self.file.is_none() {
            let name = if self.file.is_some() {
                self.name()
            } else {
                "Untitled.txt".into()
            };
            let Some(path) = self
                .file_dialog(frame, "Save As")
                .set_file_name(name)
                .save_file()
            else {
                return false;
            };
            Some(gio::File::for_path(path))
        } else {
            None
        };
        match SavedFile::save(self.file.as_ref(), destination, &self.document) {
            Ok(file) => {
                self.file = Some(file);
                self.saved_text.clone_from(&self.document.text);
                true
            }
            Err(error) => {
                self.error = Some(("Could not save the file", error));
                false
            }
        }
    }

    fn proceed(&mut self, ctx: &Context, frame: &eframe::Frame, action: Action) {
        self.focus_text = true;
        match action {
            Action::New => self.set_document(Document::default(), None),
            Action::Open => {
                if let Some(path) = self.file_dialog(frame, "Open").pick_file() {
                    self.open(&gio::File::for_path(path));
                }
            }
            Action::Close => {
                self.allow_close = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            _ => unreachable!("only document transitions require confirmation"),
        }
    }

    fn invoke(&mut self, ctx: &Context, frame: &eframe::Frame, action: Action) {
        match action {
            Action::New | Action::Open | Action::Close if self.dirty() => {
                self.confirm = Some(action)
            }
            Action::New | Action::Open | Action::Close => self.proceed(ctx, frame, action),
            Action::Save | Action::SaveAs => {
                self.save(frame, matches!(action, Action::SaveAs));
                self.focus_text = !self.find.open;
            }
            Action::Find | Action::Replace => {
                self.show_find(ctx, matches!(action, Action::Replace))
            }
            Action::Next | Action::Previous => {
                if self.find.needle.is_empty() {
                    self.show_find(ctx, false);
                } else {
                    self.find_match(if matches!(action, Action::Next) {
                        Direction::Forward
                    } else {
                        Direction::Backward
                    });
                }
            }
            Action::Timestamp => match timestamp::now() {
                Ok(timestamp) => {
                    let range = self.selection();
                    let index = self.document.text[..range.start].chars().count()
                        + timestamp.chars().count();
                    self.edit(ctx, range, &timestamp, index);
                    self.focus_text = true;
                }
                Err(error) => {
                    self.error = Some(("Could not insert the timestamp", error.to_string()))
                }
            },
            Action::About => self.about = true,
            Action::Undo | Action::Redo => self.restore_history(matches!(action, Action::Redo)),
            Action::Cut | Action::Copy => {
                let range = self.selection();
                if !range.is_empty() {
                    ctx.copy_text(self.document.text[range.clone()].to_owned());
                    if matches!(action, Action::Cut) {
                        let index = self.cursor.sorted_cursors()[0].index.0;
                        self.edit(ctx, range, "", index);
                    }
                }
                self.focus_text = true;
            }
            Action::Paste => {
                match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text()) {
                    Ok(text) => self.paste(ctx, &text),
                    Err(arboard::Error::ContentNotAvailable) => {}
                    Err(error) => self.error = Some(("Could not paste text", error.to_string())),
                }
            }
            Action::SelectAll => {
                self.cursor = CCursorRange::select_all_str(&self.document.text);
                self.focus_text = true;
                self.reveal_cursor = true;
                self.update_position();
            }
        }
    }

    fn paste(&mut self, ctx: &Context, text: &str) {
        if text.is_empty() {
            return;
        }
        let text = text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\0', "");
        let start = self.cursor.sorted_cursors()[0].index.0;
        self.edit(ctx, self.selection(), &text, start + text.chars().count());
        self.focus_text = true;
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.document.text.clone(),
            cursor: self.cursor,
        }
    }

    fn restore_history(&mut self, redo: bool) {
        let current = self.snapshot();
        let state = if redo {
            self.history.redo(&current)
        } else {
            self.history.undo(&current)
        };
        if let Some(state) = state {
            self.document.text.clone_from(&state.text);
            self.cursor = state.cursor;
            self.page.reset(&self.document.text);
            self.reveal_selection();
        }
        self.focus_text = true;
    }

    fn byte_at(&self, cursor: CCursor) -> usize {
        let text = &self.document.text;
        if text.is_ascii() {
            return cursor.index.0.min(text.len());
        }
        let visible = &text[self.page.bytes.clone()];
        if let Some(local) = cursor.index.0.checked_sub(self.page.first_char)
            && local <= visible.chars().count()
        {
            return self.page.bytes.start + visible.byte_index_from_char_index(local.into()).0;
        }
        text.byte_index_from_char_index(cursor.index).0
    }

    fn selection(&self) -> Range<usize> {
        let [start, end] = self.cursor.sorted_cursors();
        self.byte_at(start)..self.byte_at(end)
    }

    fn select(&mut self, range: Range<usize>) {
        let start = self.document.text[..range.start].chars().count();
        let end = start + self.document.text[range].chars().count();
        self.cursor = CCursorRange::two(CCursor::new(start), CCursor::new(end));
        self.reveal_selection();
    }

    fn reveal_selection(&mut self) {
        let byte = self.byte_at(self.cursor.primary);
        self.reset_scroll |= self.page.ensure_visible(&self.document.text, byte);
        self.reveal_cursor = true;
        self.update_position();
    }

    fn change_page(&mut self, start: usize) {
        self.page.set_start(&self.document.text, start);
        self.cursor = CCursorRange::one(CCursor::new(self.page.first_char));
        self.update_position();
        self.focus_text = true;
        self.reset_scroll = true;
    }

    fn update_position(&mut self) {
        let before = &self.document.text[..self.byte_at(self.cursor.primary)];
        let line = memchr::memchr_iter(b'\n', before.as_bytes()).count() + 1;
        let column = before
            .rsplit('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .count()
            + 1;
        self.position = (line, column);
    }

    fn edit(&mut self, ctx: &Context, range: Range<usize>, text: &str, index: usize) {
        if self.document.text.len() - range.len() + text.len() > MAX_FILE_BYTES {
            self.error = Some(("Could not edit the document", TOO_LARGE.into()));
            return;
        }
        if self.document.text[range.clone()] != *text {
            self.history.add_undo(&self.snapshot());
            self.document.text.replace_range(range, text);
            let index = index.min(self.document.text.chars().count());
            self.cursor = CCursorRange::one(CCursor::new(index));
            let current = self.snapshot();
            // Feeding a changed state discards any redo branch before adding the undo point.
            self.history
                .feed_state(ctx.input(|input| input.time), &current);
            self.history.add_undo(&current);
            self.page.reset(&self.document.text);
            self.reveal_selection();
        }
    }

    fn show_find(&mut self, ctx: &Context, replace: bool) {
        let selected = &self.document.text[self.selection()];
        self.find.open(replace, selected);
        ctx.memory_mut(|mem| mem.surrender_focus(Id::unique(TEXT)));
        self.focus_text = false;
    }

    fn find_match(&mut self, direction: Direction) {
        let Some(search) = Search::new(&self.find.needle, self.find.match_case) else {
            return;
        };
        if let Some(range) = search.find(
            &self.document.text,
            self.selection(),
            direction,
            self.find.wrap,
        ) {
            self.select(range);
            self.find.feedback.clear();
            self.focus_text = !self.find.open;
        } else if self.find.open {
            self.find.feedback = "Text not found.".into();
        } else {
            self.error = Some(("Text not found", self.find.needle.clone()));
        }
    }

    fn find_action(&mut self, ctx: &Context, action: FindAction) {
        let Some(search) = Search::new(&self.find.needle, self.find.match_case) else {
            return;
        };
        match action {
            FindAction::Next => self.find_match(self.find.direction()),
            FindAction::Replace => {
                let range = self.selection();
                if search.matches_selection(&self.document.text[range.clone()]) {
                    let start = self.document.text[..range.start].chars().count();
                    let text = self.find.replacement.clone();
                    let end = if self.find.up {
                        start
                    } else {
                        start + text.chars().count()
                    };
                    self.edit(ctx, range, &text, end);
                }
                self.find_match(self.find.direction());
            }
            FindAction::ReplaceAll => {
                let Some((replacement, count)) = search.replace_all_with_limit(
                    &self.document.text,
                    &self.find.replacement,
                    MAX_FILE_BYTES,
                ) else {
                    self.find.feedback = TOO_LARGE.into();
                    return;
                };
                self.edit(
                    ctx,
                    0..self.document.text.len(),
                    &replacement,
                    self.cursor.primary.index.0,
                );
                self.find.feedback = match count {
                    0 => "Text not found.".into(),
                    1 => "Replaced 1 occurrence.".into(),
                    _ => format!("Replaced {count} occurrences."),
                };
            }
        }
    }

    fn menu(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut action = None;
        egui::MenuBar::new().ui(ui, |ui| {
            menu_button(ui, "File", Key::F, |ui| {
                menu_action(ui, &mut action, Action::New, "New", "Ctrl+N");
                menu_action(ui, &mut action, Action::Open, "Open…", "Ctrl+O");
                menu_action(ui, &mut action, Action::Save, "Save", "Ctrl+S");
                menu_action(ui, &mut action, Action::SaveAs, "Save as…", "Ctrl+Shift+S");
                ui.separator();
                menu_action(ui, &mut action, Action::Close, "Close", "Ctrl+W");
            });
            menu_button(ui, "Edit", Key::E, |ui| {
                menu_action(ui, &mut action, Action::Undo, "Undo", "Ctrl+Z");
                menu_action(ui, &mut action, Action::Redo, "Redo", "Ctrl+Shift+Z");
                ui.separator();
                menu_action(ui, &mut action, Action::Cut, "Cut", "Ctrl+X");
                menu_action(ui, &mut action, Action::Copy, "Copy", "Ctrl+C");
                menu_action(ui, &mut action, Action::Paste, "Paste", "Ctrl+V");
                ui.separator();
                menu_action(ui, &mut action, Action::Find, "Find…", "Ctrl+F");
                menu_action(ui, &mut action, Action::Next, "Find next", "F3");
                menu_action(
                    ui,
                    &mut action,
                    Action::Previous,
                    "Find previous",
                    "Shift+F3",
                );
                menu_action(ui, &mut action, Action::Replace, "Replace…", "Ctrl+H");
                ui.separator();
                menu_action(ui, &mut action, Action::SelectAll, "Select all", "Ctrl+A");
                menu_action(ui, &mut action, Action::Timestamp, "Time/date", "F5");
            });
            menu_button(ui, "Format", Key::O, |ui| {
                ui.checkbox(&mut self.word_wrap, "Word wrap");
            });
            menu_button(ui, "View", Key::V, |ui| {
                ui.checkbox(&mut self.status, "Status bar");
                ui.checkbox(&mut self.line_numbers, "Line numbers");
                ui.separator();
                ui.menu_button("Appearance", |ui| {
                    for mode in [Appearance::System, Appearance::Light, Appearance::Dark] {
                        if ui
                            .radio(self.theme.appearance == mode, mode.label())
                            .clicked()
                        {
                            if let Err(error) = self.theme.select(ui.ctx(), mode) {
                                self.error = Some(("Could not save appearance", error));
                            }
                            ui.close();
                        }
                    }
                });
            });
            menu_button(ui, "Help", Key::H, |ui| {
                menu_action(ui, &mut action, Action::About, "About CabyNotes", "F1");
            });
        });
        action
    }

    fn text_area(&mut self, ui: &mut Ui, modal_open: bool) {
        let id = Id::unique(TEXT);
        let mut scroll = egui::ScrollArea::new([!self.word_wrap, true])
            .auto_shrink([false, false])
            .id_salt(SCROLL);
        if modal_open {
            ui.memory_mut(|mem| mem.surrender_focus(id));
        } else if std::mem::take(&mut self.focus_text) {
            ui.memory_mut(|mem| mem.request_focus(id));
        }
        let focused = ui.memory(|mem| mem.has_focus(id));
        if focused && !modal_open {
            self.editor_keys(ui.ctx());
        }
        if std::mem::take(&mut self.reset_scroll) {
            TextEdit::store_state(ui.ctx(), id, Default::default());
            scroll = scroll.scroll_offset(egui::Vec2::ZERO);
        }
        let page_start = self.page.first_char;
        let page_bytes = self.page.bytes.clone();
        let mut text = self.document.text[page_bytes.clone()].to_owned();
        let page_len = text.chars().count();
        let to_page = |mut cursor: CCursor| {
            cursor.index = cursor
                .index
                .0
                .saturating_sub(page_start)
                .min(page_len)
                .into();
            cursor
        };
        let local = CCursorRange {
            primary: to_page(self.cursor.primary),
            secondary: to_page(self.cursor.secondary),
            h_pos: self.cursor.h_pos,
        };
        if focused {
            let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            state.cursor.set_char_range(Some(local));
            state.store(ui.ctx(), id);
        }

        let font = TextStyle::Monospace.resolve(ui.style());
        let color = ui.visuals().text_color();
        let weak = ui.visuals().weak_text_color();
        let border = ui.visuals().window_stroke.color;
        let gutter_width = if self.line_numbers {
            let line_count = memchr::memchr_iter(b'\n', self.document.text.as_bytes()).count() + 1;
            let digits = line_count.ilog10().max(1) + 1;
            ui.fonts_mut(|fonts| fonts.glyph_width(&font, '0')) * digits as f32 + 16.0
        } else {
            0.0
        };

        // The gutter stays fixed while the document scrolls horizontally.
        let bounds = ui.available_rect_before_wrap();
        let viewport_top = bounds.top();
        let viewport_bottom = bounds.bottom();
        let text_ui = ui
            .scope_builder(
                egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(
                    bounds.min + egui::vec2(gutter_width, 0.0),
                    bounds.max,
                )),
                |ui| {
                    scroll
                        .show(ui, |ui| {
                            let background_selection =
                                (!focused && !local.is_empty()).then_some(local);
                            let mut layouter = |ui: &Ui, buffer: &dyn TextBuffer, width: f32| {
                                let width = if self.word_wrap {
                                    width.max(1.0)
                                } else {
                                    f32::INFINITY
                                };
                                let mut job = LayoutJob::simple(
                                    buffer.as_str().to_owned(),
                                    font.clone(),
                                    color,
                                    width,
                                );
                                job.keep_trailing_whitespace = true;
                                let mut galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                                if let Some(selection) = background_selection {
                                    paint_text_selection(
                                        &mut galley,
                                        ui.visuals(),
                                        &selection,
                                        None,
                                    );
                                }
                                galley
                            };

                            let mut size = ui.available_size();
                            size.x = bounds.width() - gutter_width;
                            let output = TextEdit::multiline(&mut text)
                                .id(id)
                                .font(font.clone())
                                .frame(Frame::new().inner_margin(Margin::symmetric(10, 7)))
                                .desired_width(f32::INFINITY)
                                .min_size(size)
                                .lock_focus(true)
                                .interactive(!modal_open)
                                .layouter(&mut layouter)
                                .show(ui);
                            if output.response.changed()
                                && text != self.document.text[page_bytes.clone()]
                            {
                                let length =
                                    self.document.text.len() - page_bytes.len() + text.len();
                                if length > MAX_FILE_BYTES {
                                    self.error =
                                        Some(("Could not edit the document", TOO_LARGE.into()));
                                    ui.ctx().request_repaint();
                                    return output;
                                }
                                let current = self.snapshot();
                                self.history
                                    .feed_state(ui.input(|input| input.time), &current);
                                self.document.text.replace_range(page_bytes.clone(), &text);
                                self.page.bytes.end = page_bytes.start + text.len();
                            }
                            if output.response.has_focus()
                                || output.response.is_pointer_button_down_on()
                            {
                                let actual = output.state.cursor.char_range().unwrap_or_default();
                                if actual != local
                                    || output.response.changed()
                                    || output.response.clicked()
                                {
                                    let to_document = |mut cursor: CCursor| {
                                        cursor.index = (cursor.index.0 + page_start).into();
                                        cursor
                                    };
                                    self.cursor = CCursorRange {
                                        primary: to_document(actual.primary),
                                        secondary: to_document(actual.secondary),
                                        h_pos: actual.h_pos,
                                    };
                                    self.update_position();
                                    ui.ctx().request_repaint();
                                }
                                if output.response.changed() {
                                    let current = self.snapshot();
                                    self.history
                                        .feed_state(ui.input(|input| input.time), &current);
                                    let byte = self.byte_at(self.cursor.primary);
                                    if self.page.needs_layout_limit()
                                        && self.page.ensure_visible(&self.document.text, byte)
                                    {
                                        self.reset_scroll = true;
                                        self.reveal_cursor = true;
                                        ui.ctx().request_repaint();
                                    }
                                }
                            }
                            if std::mem::take(&mut self.reveal_cursor) {
                                let rect = output
                                    .galley
                                    .pos_from_cursor(to_page(self.cursor.primary))
                                    .translate(output.galley_pos.to_vec2());
                                ui.scroll_to_rect(rect.expand(6.0), None);
                            }
                            output
                        })
                        .inner
                },
            )
            .inner;
        if gutter_width > 0.0 {
            let gutter = egui::Rect::from_min_max(
                bounds.min,
                egui::pos2(bounds.min.x + gutter_width, viewport_bottom),
            );
            let painter = ui.painter().with_clip_rect(gutter);
            let mut line =
                memchr::memchr_iter(b'\n', &self.document.text.as_bytes()[..page_bytes.start])
                    .count()
                    + 1;
            let mut first_row = true;
            for row in &text_ui.galley.rows {
                let y = text_ui.galley_pos.y + row.pos.y;
                if y >= viewport_bottom {
                    break;
                }
                if first_row && y + row.size.y > viewport_top {
                    painter.text(
                        egui::pos2(gutter.right() - 8.0, y),
                        Align2::RIGHT_TOP,
                        line.to_string(),
                        font.clone(),
                        weak,
                    );
                }
                first_row = row.ends_with_newline;
                line += usize::from(first_row);
            }
            painter.vline(
                gutter.right() - 0.5,
                gutter.y_range(),
                egui::Stroke::new(1.0, border),
            );
        }
    }

    fn editor_keys(&mut self, ctx: &Context) {
        let pressed = |mods, key| consume_key(ctx, mods, key);
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
            || pressed(Modifiers::COMMAND, Key::Y)
        {
            self.restore_history(true);
        } else if pressed(Modifiers::COMMAND, Key::Z) {
            self.restore_history(false);
        } else if pressed(Modifiers::COMMAND, Key::A) {
            self.cursor = CCursorRange::select_all_str(&self.document.text);
            self.reveal_selection();
        } else if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Home) {
            self.cursor.primary = CCursor::default();
            self.reveal_selection();
        } else if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::End) {
            self.cursor.primary = CCursor::end_of_str(&self.document.text);
            self.reveal_selection();
        } else if pressed(Modifiers::COMMAND, Key::Home) {
            self.select(0..0);
        } else if pressed(Modifiers::COMMAND, Key::End) {
            let end = self.document.text.len();
            self.select(end..end);
        }
        let selection = self.selection();
        if self.page.is_partial(&self.document.text)
            && (selection.start < self.page.bytes.start || selection.end > self.page.bytes.end)
        {
            let input = ctx.input_mut(|input| {
                let index = input.events.iter().position(|event| {
                    matches!(
                        event,
                        Event::Text(_)
                            | Event::Ime(egui::ImeEvent::Commit(_))
                            | Event::Key {
                                key: Key::Backspace | Key::Delete | Key::Enter | Key::Tab,
                                pressed: true,
                                ..
                            }
                    )
                })?;
                Some(input.events.remove(index))
            });
            if let Some(event) = input {
                match event {
                    Event::Text(text) | Event::Ime(egui::ImeEvent::Commit(text)) => {
                        self.paste(ctx, &text)
                    }
                    Event::Key { key, .. } => {
                        let text = match key {
                            Key::Enter => "\n",
                            Key::Tab => "\t",
                            _ => "",
                        };
                        let index = self.cursor.sorted_cursors()[0].index.0 + text.len();
                        self.edit(ctx, selection, text, index);
                    }
                    _ => {}
                }
            }
        }
        let clipboard = ctx.input_mut(|input| {
            let index = input
                .events
                .iter()
                .position(|event| matches!(event, Event::Cut | Event::Copy | Event::Paste(_)))?;
            Some(input.events.remove(index))
        });
        match clipboard {
            Some(Event::Paste(text)) => self.paste(ctx, &text),
            Some(event @ (Event::Cut | Event::Copy)) => {
                let range = self.selection();
                if !range.is_empty() {
                    ctx.copy_text(self.document.text[range.clone()].to_owned());
                    if event == Event::Cut {
                        self.edit(ctx, range, "", self.cursor.sorted_cursors()[0].index.0);
                    }
                }
            }
            _ => {}
        }
    }

    fn page_navigation(&mut self, ui: &mut Ui) {
        let can_go_back = self.page.bytes.start > 0;
        let can_go_forward = self.page.bytes.end < self.document.text.len();
        if ui
            .add_enabled(can_go_back, egui::Button::new("Previous section"))
            .clicked()
        {
            self.change_page(self.page.previous_start(&self.document.text));
        }
        if ui
            .add_enabled(can_go_forward, egui::Button::new("Next section"))
            .clicked()
        {
            self.change_page(self.page.bytes.end);
        }
    }

    fn modal(&mut self, ctx: &Context, frame: &eframe::Frame) {
        if let Some((title, detail)) = &self.error {
            let response = egui::Modal::new(Id::unique("error")).show(ctx, |ui| {
                ui.set_max_width(360.0);
                ui.heading(*title);
                ui.label(detail);
                ui.button("OK").clicked()
            });
            if response.inner || response.should_close() {
                self.error = None;
                self.focus_text = !self.find.open;
            }
        } else if let Some(action) = self.confirm {
            let response = egui::Modal::new(Id::unique("confirm")).show(ctx, |ui| {
                ui.set_max_width(360.0);
                ui.heading(format!("Save changes to {}?", self.name()));
                ui.label("Unsaved edits will be lost if you continue without saving.");
                ui.horizontal_wrapped(|ui| {
                    let cancel = ui.button("Cancel").clicked();
                    let discard = ui.button("Don’t save").clicked();
                    let save = ui.button("Save").clicked();
                    (cancel, discard, save)
                })
                .inner
            });
            let (cancel, discard, save) = response.inner;
            if cancel || discard || save || response.should_close() {
                self.confirm = None;
                self.focus_text = !self.find.open;
                if discard || (save && self.save(frame, false)) {
                    self.proceed(ctx, frame, action);
                }
            }
        } else if self.about {
            let response = egui::Modal::new(Id::unique("about")).show(ctx, |ui| {
                ui.heading(concat!("CabyNotes ", env!("CARGO_PKG_VERSION")));
                ui.label("A small plain-text editor for Linux.");
                ui.hyperlink_to(
                    "CabyNotes on GitHub",
                    "https://github.com/RasmusLauritsen/CabyNotes",
                );
                ui.button("Close").clicked()
            });
            if response.inner || response.should_close() {
                self.about = false;
                self.focus_text = !self.find.open;
            }
        }
    }
}

impl eframe::App for Editor {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.theme.refresh(&ctx);
        if ctx.input(|input| input.viewport().close_requested())
            && !self.allow_close
            && self.dirty()
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.confirm = Some(Action::Close);
        }
        let mut pending = None;
        if self.confirm.is_none() && self.error.is_none() && !self.about {
            for &(action, modifiers, key) in SHORTCUTS {
                if consume_key(&ctx, modifiers, key) {
                    if matches!(
                        action,
                        Action::Save | Action::SaveAs | Action::New | Action::Open | Action::Close
                    ) {
                        pending = Some(action);
                    } else {
                        self.invoke(&ctx, frame, action);
                    }
                    break;
                }
            }
            if self.find.open
                && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
            {
                self.find.open = false;
                self.focus_text = true;
            }
        }
        let modal_open = self.confirm.is_some() || self.error.is_some() || self.about;
        let menu_frame = Frame::new()
            .fill(ui.visuals().window_fill)
            .inner_margin(Margin::symmetric(5, 2));
        if let Some(action) = egui::Panel::top("menu")
            .frame(menu_frame)
            .show(ui, |ui| {
                ui.add_enabled_ui(!modal_open, |ui| self.menu(ui)).inner
            })
            .inner
        {
            self.invoke(&ctx, frame, action);
        }

        if self.status {
            let status_frame = Frame::new()
                .fill(ui.visuals().window_fill)
                .inner_margin(Margin::symmetric(8, 3));
            egui::Panel::bottom("status")
                .frame(status_frame)
                .show(ui, |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(self.document.format.encoding()).small());
                        ui.separator();
                        ui.label(RichText::new(self.document.format.line_ending.label()).small());
                        ui.separator();
                        ui.label(
                            RichText::new(format!(
                                "Ln {}, Col {}",
                                self.position.0, self.position.1
                            ))
                            .small(),
                        );
                    });
                });
        }
        if self.page.is_partial(&self.document.text) {
            egui::Panel::bottom("section-nav")
                .frame(menu_frame)
                .show(ui, |ui| {
                    ui.add_enabled_ui(!modal_open, |ui| {
                        ui.horizontal(|ui| self.page_navigation(ui))
                    })
                });
        }
        let editor_frame = Frame::new().fill(ui.visuals().text_edit_bg_color());
        egui::CentralPanel::default()
            .frame(editor_frame)
            .show(ui, |ui| {
                self.text_area(
                    ui,
                    self.confirm.is_some() || self.error.is_some() || self.about,
                );
            });

        if self.find.open && !modal_open {
            if let Some(action) = self.find.show(ui) {
                self.find_action(&ctx, action);
                ctx.request_repaint();
            }
            if !self.find.open {
                self.focus_text = true;
                ctx.request_repaint();
            }
        }
        if let Some(action) = pending {
            self.invoke(&ctx, frame, action);
        }
        self.modal(&ctx, frame);
        self.refresh_title(&ctx);
    }
}

fn menu_button(ui: &mut Ui, label: &str, mnemonic: Key, content: impl FnOnce(&mut Ui)) {
    let (button, _) = egui::containers::menu::MenuButton::new(label).ui(ui, content);
    if ui.is_enabled() && consume_key(ui.ctx(), Modifiers::ALT, mnemonic) {
        let popup = egui::Popup::default_response_id(&button);
        egui::Popup::toggle_id(ui.ctx(), popup);
        button.request_focus();
        ui.ctx().request_repaint();
    }
}

fn menu_action(
    ui: &mut Ui,
    next: &mut Option<Action>,
    action: Action,
    label: &str,
    shortcut: &str,
) {
    if ui
        .add(egui::Button::new(label).shortcut_text(shortcut))
        .clicked()
    {
        *next = Some(action);
        ui.close();
    }
}

fn consume_key(ctx: &Context, modifiers: Modifiers, key: Key) -> bool {
    ctx.input_mut(|input| {
        let Some(index) = input.events.iter().position(|event| {
            matches!(event,
                Event::Key { key: pressed, pressed: true, modifiers: held, .. }
                    if *pressed == key && held.matches_exact(modifiers)
            )
        }) else {
            return false;
        };
        input.events.remove(index);
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn frame(editor: &mut Editor, ctx: &Context, events: Vec<Event>) {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(540.0, 360.0),
                )),
                events,
                ..Default::default()
            },
            |ui| editor.text_area(ui, false),
        );
        output.textures_delta.clear();
    }

    fn key(key: Key, mods: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: mods,
        }
    }

    #[test]
    fn editor_actions_preserve_unicode_selection_format_and_saved_state() {
        let ctx = Context::default();
        let mut editor = Editor::new(&ctx);
        let folder = std::env::temp_dir().join(format!(
            "cabynotes-egui-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
        ));
        fs::create_dir(&folder).unwrap();
        let path = folder.join("Example.txt");
        let original = "\u{feff}Écho echo\r\nAnother line\r\n";
        fs::write(&path, original).unwrap();
        editor.open(&gio::File::for_path(&path));
        frame(&mut editor, &ctx, vec![]);
        assert!(!editor.dirty());
        assert_eq!(editor.position, (1, 1));
        assert_eq!(editor.document.format.line_ending.label(), "Windows (CRLF)");
        assert_eq!(editor.document.format.encoding(), "UTF-8 with BOM");

        frame(&mut editor, &ctx, vec![Event::Text("note ".into())]);
        assert!(editor.document.text.starts_with("note Écho"));
        assert!(editor.dirty());
        frame(&mut editor, &ctx, vec![key(Key::Z, Modifiers::COMMAND)]);
        assert!(!editor.dirty());

        editor.cursor = CCursorRange::one(CCursor::new(1_usize));
        editor.find.needle = "ECHO".to_owned();
        editor.find.replacement = "voilà".to_owned();
        editor.find_match(Direction::Forward);
        assert_eq!(&editor.document.text[editor.selection()], "echo");
        editor.find_action(&ctx, FindAction::ReplaceAll);
        assert_eq!(editor.document.text, "Écho voilà\nAnother line\n");
        assert!(editor.dirty());
        frame(&mut editor, &ctx, vec![key(Key::Z, Modifiers::COMMAND)]);
        assert!(!editor.dirty());
        frame(
            &mut editor,
            &ctx,
            vec![key(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT)],
        );
        assert_eq!(editor.document.text, "Écho voilà\nAnother line\n");

        editor.file = Some(SavedFile::save(editor.file.as_ref(), None, &editor.document).unwrap());
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "\u{feff}Écho voilà\r\nAnother line\r\n"
        );
        let external = b"External editor saved different contents.";
        let other_path = folder.join("external.txt");
        fs::write(&other_path, external).unwrap();
        fs::File::open(&other_path)
            .unwrap()
            .set_times(fs::FileTimes::new().set_modified(UNIX_EPOCH))
            .unwrap();
        fs::rename(&other_path, &path).unwrap();
        assert!(SavedFile::save(editor.file.as_ref(), None, &editor.document).is_err());
        assert_eq!(fs::read(&path).unwrap(), external);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn changes_and_undo_apply_across_large_document_sections() {
        let ctx = Context::default();
        let mut editor = Editor::new(&ctx);
        let mut text = "écho test\n".repeat(30_000);
        text.push_str("Last line");
        editor.set_document(
            Document {
                text,
                ..Default::default()
            },
            None,
        );
        frame(&mut editor, &ctx, vec![]);
        assert!(editor.page.is_partial(&editor.document.text));

        frame(&mut editor, &ctx, vec![key(Key::End, Modifiers::COMMAND)]);
        assert!(editor.page.bytes.start > 0);
        frame(&mut editor, &ctx, vec![Event::Text("!".into())]);
        assert!(editor.document.text.ends_with("Last line!"));

        frame(
            &mut editor,
            &ctx,
            vec![
                key(Key::A, Modifiers::COMMAND),
                Event::Text("New text".into()),
            ],
        );
        assert_eq!(editor.document.text, "New text");
        frame(&mut editor, &ctx, vec![key(Key::Z, Modifiers::COMMAND)]);
        assert!(editor.document.text.ends_with("Last line!"));
    }
}
