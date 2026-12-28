use crate::editor::Editor;
use cabynotes::search::{Direction, Search};
use gtk::{glib, prelude::*};
use std::rc::Rc;

pub struct FindDialog {
    window: gtk::Window,
    needle: gtk::Entry,
    replacement: gtk::Entry,
    match_case: gtk::CheckButton,
    wrap: gtk::CheckButton,
    up: gtk::CheckButton,
    feedback: gtk::Label,
    replacement_label: gtk::Label,
    replace: gtk::Button,
    replace_all: gtk::Button,
    next: gtk::Button,
    cancel: gtk::Button,
}

impl FindDialog {
    pub fn new(parent: &gtk::ApplicationWindow) -> Self {
        let window = gtk::Window::builder()
            .title("Find")
            .transient_for(parent)
            .destroy_with_parent(true)
            .hide_on_close(true)
            .resizable(false)
            .default_width(425)
            .build();
        window.add_css_class("caby-search");

        let needle = gtk::Entry::builder()
            .hexpand(true)
            .activates_default(true)
            .build();
        let replacement = gtk::Entry::builder()
            .hexpand(true)
            .activates_default(true)
            .build();
        let match_case = gtk::CheckButton::with_mnemonic("Match _case");
        let wrap = gtk::CheckButton::with_mnemonic("_Wrap around");
        wrap.set_active(true);
        let up = gtk::CheckButton::with_mnemonic("_Up");
        let down = gtk::CheckButton::with_mnemonic("_Down");
        down.set_group(Some(&up));
        down.set_active(true);

        let next = gtk::Button::with_mnemonic("Find _Next");
        let replace = gtk::Button::with_mnemonic("_Replace");
        let replace_all = gtk::Button::with_mnemonic("Replace _All");
        let cancel = gtk::Button::with_mnemonic("Cancel");
        let needle_label = field_label("_Find what", &needle);
        let replacement_label = field_label("Re_place with", &replacement);
        let feedback = gtk::Label::builder().xalign(0.0).wrap(true).build();
        feedback.add_css_class("feedback");
        feedback.set_accessible_role(gtk::AccessibleRole::Status);

        let fields = gtk::Grid::builder()
            .row_spacing(8)
            .column_spacing(10)
            .build();
        fields.attach(&needle_label, 0, 0, 1, 1);
        fields.attach(&needle, 1, 0, 1, 1);
        fields.attach(&replacement_label, 0, 1, 1, 1);
        fields.attach(&replacement, 1, 1, 1, 1);

        let options = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        options.append(&match_case);
        options.append(&wrap);
        let direction = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        direction.append(&gtk::Label::new(Some("Direction")));
        direction.append(&up);
        direction.append(&down);

        let buttons = gtk::Box::new(gtk::Orientation::Vertical, 6);
        for button in [&next, &replace, &replace_all, &cancel] {
            buttons.append(button);
        }

        let layout = gtk::Grid::builder()
            .row_spacing(8)
            .column_spacing(16)
            .margin_start(16)
            .margin_end(16)
            .margin_top(16)
            .margin_bottom(12)
            .build();
        layout.attach(&fields, 0, 0, 1, 1);
        layout.attach(&options, 0, 1, 1, 1);
        layout.attach(&direction, 0, 2, 1, 1);
        layout.attach(&buttons, 1, 0, 1, 4);
        layout.attach(&feedback, 0, 3, 1, 1);
        window.set_child(Some(&layout));
        window.set_default_widget(Some(&next));

        Self {
            window,
            needle,
            replacement,
            match_case,
            wrap,
            up,
            feedback,
            replacement_label,
            replace,
            replace_all,
            next,
            cancel,
        }
    }

    pub fn connect(&self, editor: &Rc<Editor>) {
        for (button, action) in [
            (&self.next, Self::find_next as fn(&Self, &Editor)),
            (&self.replace, Self::replace_one),
            (&self.replace_all, Self::replace_every),
        ] {
            let weak = Rc::downgrade(editor);
            button.connect_clicked(move |_| {
                if let Some(editor) = weak.upgrade() {
                    action(&editor.search, &editor);
                }
            });
        }
        let weak = Rc::downgrade(editor);
        self.needle.connect_changed(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.search.update_buttons();
            }
        });
        self.update_buttons();

        let weak = Rc::downgrade(editor);
        self.window.connect_close_request(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.search.window.set_visible(false);
                editor.window().present();
                editor.focus_text();
            }
            glib::Propagation::Stop
        });
        let window = self.window.downgrade();
        self.cancel.connect_clicked(move |_| {
            if let Some(window) = window.upgrade() {
                window.close();
            }
        });
        let keys = gtk::EventControllerKey::new();
        let weak = Rc::downgrade(editor);
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            let Some(editor) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            match key {
                gtk::gdk::Key::Escape => editor.search.window.close(),
                gtk::gdk::Key::F3 => {
                    let direction = if modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK) {
                        Direction::Backward
                    } else {
                        Direction::Forward
                    };
                    editor.search.find(&editor, direction);
                }
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        self.window.add_controller(keys);
    }

    fn update_buttons(&self) {
        let enabled = !self.needle.text().is_empty();
        self.next.set_sensitive(enabled);
        self.replace.set_sensitive(enabled);
        self.replace_all.set_sensitive(enabled);
        self.feedback.set_label("");
    }

    pub fn show(&self, editor: &Editor, replace: bool) {
        if !self.window.is_visible() {
            let text = editor.text();
            let selected = &text[editor.selection()];
            if !selected.is_empty() && !selected.contains(['\n', '\r']) {
                self.needle.set_text(selected);
            }
        }
        self.window
            .set_title(Some(if replace { "Replace" } else { "Find" }));
        self.replacement.set_visible(replace);
        self.replacement_label.set_visible(replace);
        self.replace.set_visible(replace);
        self.replace_all.set_visible(replace);
        self.feedback.set_label("");
        self.window.present();
        self.needle.grab_focus();
        self.needle.select_region(0, -1);
    }

    pub fn repeat(&self, editor: &Editor, direction: Direction) {
        if self.needle.text().is_empty() {
            self.show(editor, false);
        } else {
            self.find(editor, direction);
        }
    }

    fn search(&self) -> Option<Search> {
        Search::new(self.needle.text().as_str(), self.match_case.is_active())
    }

    fn direction(&self) -> Direction {
        if self.up.is_active() {
            Direction::Backward
        } else {
            Direction::Forward
        }
    }

    fn find_next(&self, editor: &Editor) {
        self.find(editor, self.direction());
    }

    fn find(&self, editor: &Editor, direction: Direction) {
        if let Some(search) = self.search() {
            let text = editor.text();
            if let Some(range) =
                search.find(&text, editor.selection(), direction, self.wrap.is_active())
            {
                editor.select(&text, range);
                self.feedback.set_label("");
            } else if self.window.is_visible() {
                self.feedback.set_label("Text not found.");
            } else {
                editor.error("Text not found", self.needle.text().as_str());
            }
        }
    }

    fn replace_one(&self, editor: &Editor) {
        if let Some(search) = self.search() {
            let text = editor.text();
            let selection = editor.selection();
            if search.matches_selection(&text[selection.clone()]) {
                editor.insert(self.replacement.text().as_str());
                if matches!(self.direction(), Direction::Backward) {
                    let updated = editor.text();
                    editor.select(&updated, selection.start..selection.start);
                }
            }
            self.find_next(editor);
        }
    }

    fn replace_every(&self, editor: &Editor) {
        if let Some(search) = self.search() {
            let count = editor.replace_all(&search, self.replacement.text().as_str());
            let message = match count {
                0 => "Text not found.".to_owned(),
                1 => "Replaced 1 occurrence.".to_owned(),
                _ => format!("Replaced {count} occurrences."),
            };
            self.feedback.set_label(&message);
        }
    }
}

fn field_label(text: &str, entry: &gtk::Entry) -> gtk::Label {
    let label = gtk::Label::with_mnemonic(text);
    label.set_xalign(0.0);
    label.set_mnemonic_widget(Some(entry));
    label
}

#[cfg(test)]
impl FindDialog {
    pub fn exercise(&self, editor: &Editor) {
        assert!(self.window.is_visible());
        self.needle.set_text("ECHO");
        self.replacement.set_text("voilà");
        self.next.emit_clicked();
        assert_eq!(&editor.text()[editor.selection()], "echo");
        self.replace_all.emit_clicked();
        assert_eq!(self.feedback.label(), "Replaced 1 occurrence.");
        self.window.close();
        assert!(!self.window.is_visible());
    }
}
