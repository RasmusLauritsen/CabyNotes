use crate::find_dialog::FindDialog;
use cabynotes::{
    document::{Document, Format},
    search::{Direction, Search},
    timestamp,
};
use gtk::{gio, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

struct SavedFile {
    file: gio::File,
    etag: Option<glib::GString>,
}

#[derive(Default)]
struct State {
    file: Option<SavedFile>,
    saved_text: String,
    format: Format,
}

pub struct Editor {
    window: glib::WeakRef<gtk::ApplicationWindow>,
    view: gtk::TextView,
    status: gtk::Box,
    position: gtk::Label,
    line_ending: gtk::Label,
    encoding: gtk::Label,
    state: RefCell<State>,
    dirty: Cell<bool>,
    pub search: FindDialog,
}

pub fn set_accelerators(app: &gtk::Application) {
    for (action, keys) in [
        ("new", &["<Primary>n"][..]),
        ("open", &["<Primary>o"]),
        ("save", &["<Primary>s"]),
        ("save-as", &["<Primary><Shift>s"]),
        ("close", &["<Primary>w", "<Primary>q"]),
        ("timestamp", &["F5"]),
        ("find", &["<Primary>f"]),
        ("find-next", &["F3"]),
        ("find-previous", &["<Shift>F3"]),
        ("replace", &["<Primary>h"]),
        ("about", &["F1"]),
    ] {
        app.set_accels_for_action(&format!("win.{action}"), keys);
    }

    // These are also native TextView shortcuts. Routing the menu to the view
    // preserves GTK's clipboard, keyboard and input-method behavior.
    for (action, key) in [
        ("undo", "<Primary>z"),
        ("redo", "<Primary><Shift>z"),
        ("cut", "<Primary>x"),
        ("copy", "<Primary>c"),
        ("paste", "<Primary>v"),
        ("select-all", "<Primary>a"),
    ] {
        app.set_accels_for_action(&format!("win.{action}"), &[key]);
    }
}

impl Editor {
    pub fn open_window(app: &gtk::Application, file: Option<&gio::File>) -> Rc<Self> {
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("CabyNotes")
            .icon_name(crate::APP_ID)
            .default_width(850)
            .default_height(530)
            .build();

        // A compact, compositor-native Linux window around a single editor.
        let menu = gtk::PopoverMenuBar::from_model(Some(&menu_model()));
        menu.add_css_class("caby-menubar");
        let view = gtk::TextView::builder()
            .monospace(true)
            .top_margin(8)
            .bottom_margin(8)
            .left_margin(10)
            .right_margin(10)
            .build();
        view.add_css_class("caby-editor");
        view.buffer().set_enable_undo(true);
        view.buffer().set_max_undo_levels(1000);

        let scroll = gtk::ScrolledWindow::builder()
            .hexpand(true)
            .vexpand(true)
            .child(&view)
            .build();
        let line_numbers = crate::line_numbers::attach(&view, &scroll);
        window.add_action(&gio::PropertyAction::new(
            "line-numbers",
            &line_numbers,
            "visible",
        ));
        let status = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        status.add_css_class("caby-status");
        status.set_accessible_role(gtk::AccessibleRole::Status);
        let position = gtk::Label::new(None);
        let line_ending = gtk::Label::new(None);
        let encoding = gtk::Label::new(None);
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        status.append(&spacer);
        for label in [&position, &line_ending, &encoding] {
            status.append(&gtk::Separator::new(gtk::Orientation::Vertical));
            status.append(label);
        }

        let layout = gtk::Box::new(gtk::Orientation::Vertical, 0);
        layout.append(&menu);
        layout.append(&scroll);
        layout.append(&status);
        window.set_child(Some(&layout));

        let editor = Rc::new(Self {
            window: window.downgrade(),
            view,
            status,
            position,
            line_ending,
            encoding,
            state: RefCell::default(),
            dirty: Cell::new(false),
            search: FindDialog::new(&window),
        });
        editor.install_actions(&window);
        editor.search.connect(&editor);
        editor.update_status();
        editor.update_position();

        let weak = Rc::downgrade(&editor);
        editor.buffer().connect_changed(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.update_dirty();
            }
        });
        let weak = Rc::downgrade(&editor);
        editor.buffer().connect_cursor_position_notify(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.update_position();
            }
        });
        let weak = Rc::downgrade(&editor);
        window.connect_close_request(move |_| {
            let Some(editor) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if !editor.dirty.get() {
                return glib::Propagation::Proceed;
            }
            editor.confirm_discard(|editor| editor.window().destroy());
            glib::Propagation::Stop
        });

        if let Some(file) = file {
            editor.load(file);
        }
        window.present();
        editor.view.grab_focus();
        editor
    }

    pub fn window(&self) -> gtk::ApplicationWindow {
        self.window.upgrade().expect("editor window is alive")
    }

    pub fn focus_text(&self) {
        self.view.grab_focus();
    }

    fn buffer(&self) -> gtk::TextBuffer {
        self.view.buffer()
    }

    pub fn text(&self) -> glib::GString {
        let buffer = self.buffer();
        buffer.text(&buffer.start_iter(), &buffer.end_iter(), true)
    }

    pub fn selection(&self) -> std::ops::Range<usize> {
        let buffer = self.buffer();
        let (start, end) = buffer.selection_bounds().unwrap_or_else(|| {
            let cursor = buffer.iter_at_mark(&buffer.get_insert());
            (cursor, cursor)
        });
        // Convert GTK's character positions to the byte offsets returned by Regex.
        let origin = buffer.start_iter();
        let start_byte = buffer.text(&origin, &start, true).len();
        let end_byte = start_byte + buffer.text(&start, &end, true).len();
        start_byte..end_byte
    }

    pub fn select(&self, text: &str, range: std::ops::Range<usize>) {
        let buffer = self.buffer();
        let start = text[..range.start].chars().count() as i32;
        let end = start + text[range].chars().count() as i32;
        buffer.select_range(&buffer.iter_at_offset(end), &buffer.iter_at_offset(start));
        self.view.scroll_mark_onscreen(&buffer.get_insert());
    }

    pub fn insert(&self, text: &str) {
        let buffer = self.buffer();
        buffer.begin_user_action();
        buffer.delete_selection(false, true);
        buffer.insert_at_cursor(text);
        buffer.end_user_action();
        self.view.scroll_mark_onscreen(&buffer.get_insert());
    }

    pub fn replace_all(&self, search: &Search, replacement: &str) -> usize {
        let text = self.text();
        let (new_text, count) = search.replace_all(text.as_str(), replacement);
        if count > 0 && new_text != text.as_str() {
            let buffer = self.buffer();
            let cursor = buffer.cursor_position();
            buffer.begin_user_action();
            buffer.delete(&mut buffer.start_iter(), &mut buffer.end_iter());
            buffer.insert_at_cursor(&new_text);
            buffer.place_cursor(&buffer.iter_at_offset(cursor.min(buffer.char_count())));
            buffer.end_user_action();
        }
        count
    }

    fn install_actions(self: &Rc<Self>, window: &gtk::ApplicationWindow) {
        type Activate = fn(&Rc<Editor>);
        let actions: &[(&str, Activate)] = &[
            ("new", |e| {
                e.confirm_discard(|e| e.set_document(Document::default(), None))
            }),
            ("open", |e| e.confirm_discard(|e| e.choose_open())),
            ("save", |e| e.save(false, |_| {})),
            ("save-as", |e| e.save(true, |_| {})),
            ("close", |e| e.window().close()),
            ("undo", |e| e.buffer().undo()),
            ("redo", |e| e.buffer().redo()),
            ("cut", |e| e.view.emit_cut_clipboard()),
            ("copy", |e| e.view.emit_copy_clipboard()),
            ("paste", |e| e.view.emit_paste_clipboard()),
            ("select-all", |e| {
                let b = e.buffer();
                b.select_range(&b.end_iter(), &b.start_iter());
            }),
            ("find", |e| e.search.show(e, false)),
            ("find-next", |e| e.search.repeat(e, Direction::Forward)),
            ("find-previous", |e| e.search.repeat(e, Direction::Backward)),
            ("replace", |e| e.search.show(e, true)),
            ("timestamp", |e| match timestamp::now() {
                Ok(timestamp) => e.insert(&timestamp),
                Err(error) => e.error("Could not insert the timestamp", &error.to_string()),
            }),
            ("about", |e| {
                gtk::AboutDialog::builder()
                    .transient_for(&e.window())
                    .modal(true)
                    .program_name("CabyNotes")
                    .version(env!("CARGO_PKG_VERSION"))
                    .comments("A small plain-text editor for Linux.")
                    .website("https://github.com/RasmusLauritsen/CabyNotes")
                    .build()
                    .present();
            }),
        ];
        for &(name, activate) in actions {
            let action = gio::SimpleAction::new(name, None);
            let editor = self.clone();
            action.connect_activate(move |_, _| activate(&editor));
            window.add_action(&action);
        }

        for (name, initial) in [("wrap", false), ("status", true)] {
            let action = gio::SimpleAction::new_stateful(name, None, &initial.to_variant());
            let editor = self.clone();
            action.connect_change_state(move |action, value| {
                let Some(enabled) = value.and_then(|value| value.get::<bool>()) else {
                    return;
                };
                if name == "wrap" {
                    editor.view.set_wrap_mode(if enabled {
                        gtk::WrapMode::WordChar
                    } else {
                        gtk::WrapMode::None
                    });
                } else {
                    editor.status.set_visible(enabled);
                }
                action.set_state(&enabled.to_variant());
            });
            window.add_action(&action);
        }
    }

    fn update_position(&self) {
        let buffer = self.buffer();
        let cursor = buffer.iter_at_mark(&buffer.get_insert());
        self.position.set_label(&format!(
            "Ln {}, Col {}",
            cursor.line() + 1,
            cursor.line_offset() + 1
        ));
    }

    fn update_status(&self) {
        let format = self.state.borrow().format;
        self.line_ending.set_label(format.line_ending.label());
        self.encoding.set_label(format.encoding());
        self.update_title();
    }

    fn update_title(&self) {
        if let Some(window) = self.window.upgrade() {
            let prefix = if self.dirty.get() { "*" } else { "" };
            window.set_title(Some(&format!("{prefix}{} – CabyNotes", self.name())));
        }
    }

    fn update_dirty(&self) {
        let state = self.state.borrow();
        let dirty = self.buffer().char_count() != 0 || !state.saved_text.is_empty();
        let dirty = dirty && self.text().as_str() != state.saved_text;
        drop(state);
        if self.dirty.replace(dirty) != dirty {
            self.update_title();
        }
    }

    fn name(&self) -> String {
        self.state
            .borrow()
            .file
            .as_ref()
            .and_then(|saved| saved.file.basename())
            .map_or_else(
                || "Untitled".to_owned(),
                |path| path.to_string_lossy().into_owned(),
            )
    }

    fn set_document(&self, document: Document, file: Option<SavedFile>) {
        self.state.replace(State {
            file,
            saved_text: document.text.clone(),
            format: document.format,
        });
        let buffer = self.buffer();
        buffer.set_text(&document.text);
        let mut start = buffer.start_iter();
        buffer.place_cursor(&start);
        if self.view.is_mapped() {
            self.view.scroll_to_iter(&mut start, 0.0, true, 0.0, 0.0);
        }
        self.dirty.set(false);
        self.update_status();
        self.update_position();
        self.focus_text();
    }

    fn load(&self, file: &gio::File) {
        let result = file.load_contents(gio::Cancellable::NONE);
        match result {
            Ok((bytes, etag)) => match Document::decode(&bytes) {
                Ok(document) => self.set_document(
                    document,
                    Some(SavedFile {
                        file: file.clone(),
                        etag,
                    }),
                ),
                Err(detail) => self.error("Could not open the file", detail),
            },
            Err(error) => self.error("Could not open the file", &error.to_string()),
        }
    }

    fn file_dialog(&self, title: &str) -> gtk::FileDialog {
        let dialog = gtk::FileDialog::builder().title(title).modal(true).build();
        if let Some(saved) = &self.state.borrow().file {
            dialog.set_initial_folder(saved.file.parent().as_ref());
        }
        dialog
    }

    fn choose_open(self: &Rc<Self>) {
        let editor = self.clone();
        self.file_dialog("Open").open(
            Some(&self.window()),
            gio::Cancellable::NONE,
            move |result| match result {
                Ok(file) => editor.load(&file),
                Err(error) => editor.file_dialog_error(&error),
            },
        );
    }

    fn save(self: &Rc<Self>, save_as: bool, on_saved: impl FnOnce(&Rc<Self>) + 'static) {
        let existing = self
            .state
            .borrow()
            .file
            .as_ref()
            .map(|saved| (saved.file.clone(), saved.etag.clone()));
        if !save_as && let Some((file, etag)) = &existing {
            if self.write(file, etag.as_deref()) {
                on_saved(self);
            }
            return;
        }
        let dialog = self.file_dialog("Save As");
        let name = existing
            .as_ref()
            .map(|_| self.name())
            .unwrap_or_else(|| "Untitled.txt".to_owned());
        dialog.set_initial_name(Some(&name));
        let editor = self.clone();
        dialog.save(
            Some(&self.window()),
            gio::Cancellable::NONE,
            move |result| match result {
                Ok(file) => {
                    let etag = existing.as_ref().and_then(|(previous, etag)| {
                        previous.equal(&file).then_some(etag.as_deref()).flatten()
                    });
                    if editor.write(&file, etag) {
                        on_saved(&editor);
                    }
                }
                Err(error) => editor.file_dialog_error(&error),
            },
        );
    }

    fn write(&self, file: &gio::File, etag: Option<&str>) -> bool {
        let text = self.text();
        let bytes = Document::encode(text.as_str(), self.state.borrow().format);
        match file.replace_contents(
            &bytes,
            etag,
            false,
            gio::FileCreateFlags::NONE,
            gio::Cancellable::NONE,
        ) {
            Ok(etag) => {
                let mut state = self.state.borrow_mut();
                state.file = Some(SavedFile {
                    file: file.clone(),
                    etag,
                });
                state.saved_text = text.to_string();
                drop(state);
                self.dirty.set(false);
                self.update_status();
                true
            }
            Err(error) => {
                let detail = if error.matches(gio::IOErrorEnum::WrongEtag) {
                    "This file changed on disk. Use Save As to save your edits to another file."
                        .to_owned()
                } else {
                    error.to_string()
                };
                self.error("Could not save the file", &detail);
                false
            }
        }
    }

    fn confirm_discard(self: &Rc<Self>, next: impl FnOnce(&Rc<Self>) + 'static) {
        if !self.dirty.get() {
            next(self);
            return;
        }
        let dialog = gtk::AlertDialog::builder()
            .message(format!("Save changes to {}?", self.name()))
            .detail("Unsaved edits will be lost if you continue without saving.")
            .buttons(["Cancel", "Don’t Save", "Save"])
            .cancel_button(0)
            .default_button(2)
            .modal(true)
            .build();
        let editor = self.clone();
        dialog.choose(
            Some(&self.window()),
            gio::Cancellable::NONE,
            move |choice| match choice {
                Ok(1) => next(&editor),
                Ok(2) => editor.save(false, next),
                _ => {}
            },
        );
    }

    pub fn error(&self, message: &str, detail: &str) {
        gtk::AlertDialog::builder()
            .message(message)
            .detail(detail)
            .modal(true)
            .build()
            .show(Some(&self.window()));
    }

    fn file_dialog_error(&self, error: &glib::Error) {
        if !error.matches(gtk::DialogError::Dismissed)
            && !error.matches(gtk::DialogError::Cancelled)
        {
            self.error("Could not show the file chooser", &error.to_string());
        }
    }
}

fn menu_model() -> gio::Menu {
    let menu = gio::Menu::new();
    for (label, sections) in [
        (
            "_File",
            &[
                &[
                    ("_New", "new"),
                    ("_Open…", "open"),
                    ("_Save", "save"),
                    ("Save _As…", "save-as"),
                ][..],
                &[("_Close", "close")],
            ][..],
        ),
        (
            "_Edit",
            &[
                &[("_Undo", "undo"), ("_Redo", "redo")],
                &[("Cu_t", "cut"), ("_Copy", "copy"), ("_Paste", "paste")],
                &[
                    ("_Find…", "find"),
                    ("Find _Next", "find-next"),
                    ("Find Pre_vious", "find-previous"),
                    ("_Replace…", "replace"),
                ],
                &[("Select _All", "select-all"), ("Time/_Date", "timestamp")],
            ],
        ),
        ("F_ormat", &[&[("_Word Wrap", "wrap")]]),
        (
            "_View",
            &[&[("_Status Bar", "status"), ("_Line Numbers", "line-numbers")]],
        ),
        ("_Help", &[&[("_About CabyNotes", "about")]]),
    ] {
        let submenu = gio::Menu::new();
        for section in sections {
            let items = gio::Menu::new();
            for (name, action) in *section {
                items.append(Some(name), Some(&format!("win.{action}")));
            }
            submenu.append_section(None, &items);
        }
        menu.append_submenu(Some(label), &submenu);
    }
    menu
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn window_actions_edit_search_and_save_a_real_document() {
        gtk::init().unwrap();
        let app = gtk::Application::builder()
            .application_id(crate::APP_ID)
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        app.register(gio::Cancellable::NONE).unwrap();
        set_accelerators(&app);
        let folder = std::env::temp_dir().join(format!(
            "cabynotes-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&folder).unwrap();
        let path = folder.join("Example.txt");
        let file = gio::File::for_path(&path);
        let original = "\u{feff}Écho echo\r\nAnother line\r\n";
        fs::write(&path, original).unwrap();

        let editor = Editor::open_window(&app, Some(&file));
        let window = editor.window();
        assert_eq!(editor.text(), "Écho echo\nAnother line\n");
        assert!(!editor.buffer().can_undo());
        assert_eq!(editor.position.label(), "Ln 1, Col 1");
        assert_eq!(editor.line_ending.label(), "Windows (CRLF)");
        assert_eq!(editor.encoding.label(), "UTF-8 with BOM");

        let numbers = window.lookup_action("line-numbers").unwrap();
        assert_eq!(numbers.state(), Some(false.to_variant()));
        numbers.activate(None);
        assert_eq!(numbers.state(), Some(true.to_variant()));
        assert_eq!(editor.text(), "Écho echo\nAnother line\n");
        assert!(!editor.dirty.get());
        numbers.activate(None);
        assert_eq!(numbers.state(), Some(false.to_variant()));

        assert_eq!(app.accels_for_action("win.timestamp"), ["F5"]);
        window.lookup_action("timestamp").unwrap().activate(None);
        assert!(editor.text().ends_with("Écho echo\nAnother line\n"));
        assert!(editor.dirty.get());
        assert!(window.title().unwrap().starts_with('*'));
        window.lookup_action("undo").unwrap().activate(None);
        assert!(!editor.dirty.get());

        window.lookup_action("replace").unwrap().activate(None);
        editor.search.exercise(&editor);
        assert_eq!(editor.text(), "Écho voilà\nAnother line\n");
        assert!(editor.dirty.get());
        window.lookup_action("undo").unwrap().activate(None);
        assert!(!editor.dirty.get());
        assert_eq!(editor.text(), "Écho echo\nAnother line\n");
        window.lookup_action("redo").unwrap().activate(None);
        window.lookup_action("save").unwrap().activate(None);
        assert!(!editor.dirty.get());
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "\u{feff}Écho voilà\r\nAnother line\r\n"
        );

        editor.insert("local edit");
        let etag = editor.state.borrow().file.as_ref().unwrap().etag.clone();
        let external = b"External editor saved different contents.";
        let other_path = folder.join("external.txt");
        fs::write(&other_path, external).unwrap();
        let other = fs::File::open(&other_path).unwrap();
        other
            .set_times(fs::FileTimes::new().set_modified(UNIX_EPOCH))
            .unwrap();
        fs::rename(&other_path, &path).unwrap();
        assert!(!editor.write(&file, etag.as_deref()));
        assert!(editor.dirty.get());
        assert_eq!(fs::read(&path).unwrap(), external);

        window.destroy();
        fs::remove_dir_all(folder).unwrap();
    }
}
