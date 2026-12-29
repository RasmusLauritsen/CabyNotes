use cabynotes::search::Direction;
use eframe::egui::{self, Id, Key, TextEdit, Ui, text::CCursorRange};

#[derive(Clone, Copy)]
pub enum FindAction {
    Next,
    Replace,
    ReplaceAll,
}

pub struct FindDialog {
    pub needle: String,
    pub replacement: String,
    pub match_case: bool,
    pub wrap: bool,
    pub up: bool,
    pub feedback: String,
    pub open: bool,
    replace: bool,
    focus: bool,
}

impl Default for FindDialog {
    fn default() -> Self {
        Self {
            needle: String::new(),
            replacement: String::new(),
            match_case: false,
            wrap: true,
            up: false,
            feedback: String::new(),
            open: false,
            replace: false,
            focus: false,
        }
    }
}

impl FindDialog {
    pub fn open(&mut self, replace: bool, selected: &str) {
        if !self.open && !selected.is_empty() && !selected.contains('\n') {
            selected.clone_into(&mut self.needle);
        }
        self.open = true;
        self.replace = replace;
        self.focus = true;
        self.feedback.clear();
    }

    pub fn direction(&self) -> Direction {
        if self.up {
            Direction::Backward
        } else {
            Direction::Forward
        }
    }

    pub fn show(&mut self, ui: &mut Ui) -> Option<FindAction> {
        let ctx = ui.ctx();
        let mut open = self.open;
        let mut action = None;
        let width = (ctx.content_rect().width() - 24.0).clamp(210.0, 345.0);
        egui::Window::new(if self.replace { "Replace" } else { "Find" })
            .id(Id::unique("find-and-replace"))
            .default_width(width)
            .max_width(width)
            .default_pos(ctx.content_rect().center() - egui::vec2(width / 2.0, 90.0))
            .resizable(false)
            .collapsible(false)
            .open(&mut open)
            .show(ctx, |ui| {
                let focus = !ui.is_sizing_pass() && std::mem::take(&mut self.focus);
                let submit = field(ui, "Find what", &mut self.needle, focus, &mut self.feedback);
                let submit = (self.replace
                    && field(
                        ui,
                        "Replace with",
                        &mut self.replacement,
                        false,
                        &mut self.feedback,
                    ))
                    || submit;
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut self.match_case, "Match case");
                    ui.checkbox(&mut self.wrap, "Wrap around");
                    ui.radio_value(&mut self.up, true, "Up");
                    ui.radio_value(&mut self.up, false, "Down");
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled_ui(!self.needle.is_empty(), |ui| {
                        if ui.button("Find next").clicked() || submit {
                            action = Some(FindAction::Next);
                        }
                        if self.replace {
                            if ui.button("Replace").clicked() {
                                action = Some(FindAction::Replace);
                            }
                            if ui.button("Replace all").clicked() {
                                action = Some(FindAction::ReplaceAll);
                            }
                        }
                    });
                    if ui.button("Close").clicked() {
                        ui.close();
                    }
                });
                if !self.feedback.is_empty() {
                    ui.label(&self.feedback);
                }
            });
        self.open = open;
        action
    }
}

fn field(ui: &mut Ui, label: &str, value: &mut String, focus: bool, feedback: &mut String) -> bool {
    let label = ui.label(label);
    let id = label.id.with("field");
    if focus {
        ui.ctx().request_repaint();
        ui.memory_mut(|mem| mem.request_focus(id));
        let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::select_all_str(value)));
        state.store(ui.ctx(), id);
    }
    let response = ui
        .add(
            TextEdit::singleline(value)
                .id(id)
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label.id);
    if response.changed() {
        feedback.clear();
    }
    let submit = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    if submit {
        response.request_focus();
    }
    submit
}
