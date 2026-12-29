use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Theme};
use gio::prelude::*;
use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    fn from_label(label: &str) -> Self {
        match label {
            "Light" => Self::Light,
            "Dark" => Self::Dark,
            _ => Self::System,
        }
    }
}

pub struct DesktopTheme {
    pub appearance: Appearance,
    settings: PathBuf,
    palette: Option<Palette>,
    system: Option<Theme>,
    updates: mpsc::Receiver<(Option<Palette>, Option<Theme>)>,
}

impl DesktopTheme {
    pub fn new(ctx: &egui::Context) -> Self {
        let settings = glib::user_config_dir()
            .join(crate::APP_ID)
            .join("appearance");
        let appearance =
            Appearance::from_label(fs::read_to_string(&settings).unwrap_or_default().trim());
        let path = omarchy_palette();
        let palette = path.as_deref().and_then(read_palette);
        let (send, updates) = mpsc::channel();
        let theme = Self {
            appearance,
            settings,
            palette,
            system: None,
            updates,
        };
        let repaint = ctx.clone();
        thread::spawn(move || {
            let session = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok();
            let mut last = (palette, None);
            loop {
                let next = (
                    path.as_deref().and_then(read_palette),
                    session.as_ref().and_then(portal_appearance),
                );
                if next != last {
                    if send.send(next).is_err() {
                        return;
                    }
                    last = next;
                    repaint.request_repaint();
                }
                thread::sleep(Duration::from_secs(1));
            }
        });
        theme.apply(ctx);
        theme
    }

    pub fn refresh(&mut self, ctx: &egui::Context) {
        if let Some((palette, system)) = self.updates.try_iter().last() {
            self.palette = palette;
            self.system = system;
            self.apply(ctx);
        }
    }

    pub fn select(&mut self, ctx: &egui::Context, appearance: Appearance) -> Result<(), String> {
        if self.appearance == appearance {
            return Ok(());
        }
        self.appearance = appearance;
        self.apply(ctx);
        if let Some(directory) = self.settings.parent() {
            fs::create_dir_all(directory).map_err(|error| error.to_string())?;
        }
        gio::File::for_path(&self.settings)
            .replace_contents(
                appearance.label().as_bytes(),
                None,
                false,
                gio::FileCreateFlags::PRIVATE,
                gio::Cancellable::NONE,
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    fn apply(&self, ctx: &egui::Context) {
        let desktop = self
            .palette
            .filter(|_| self.appearance == Appearance::System);
        let preference = match self.appearance {
            Appearance::Light => egui::ThemePreference::Light,
            Appearance::Dark => egui::ThemePreference::Dark,
            Appearance::System => match desktop.map(|palette| palette.mode).or(self.system) {
                Some(Theme::Light) => egui::ThemePreference::Light,
                Some(Theme::Dark) => egui::ThemePreference::Dark,
                None => egui::ThemePreference::System,
            },
        };
        ctx.set_theme(preference);
        ctx.all_styles_mut(|style| {
            let mode = if style.visuals.dark_mode {
                Theme::Dark
            } else {
                Theme::Light
            };
            let palette = desktop
                .filter(|palette| palette.mode == mode)
                .unwrap_or_else(|| Palette::fallback(mode));
            palette.apply(style);
        });
        ctx.request_repaint();
    }
}

// Winit's Linux backends can omit a system preference. The desktop portal
// publishes the GNOME preference independently of the compositor.
fn portal_appearance(session: &gio::DBusConnection) -> Option<Theme> {
    let reply = session
        .call_sync(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
            "Read",
            Some(&("org.freedesktop.appearance", "color-scheme").to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            500,
            gio::Cancellable::NONE,
        )
        .ok()?;
    let mut scheme = reply.try_child_value(0)?;
    while scheme.is_type(glib::VariantTy::VARIANT) {
        scheme = scheme.as_variant()?;
    }
    match scheme.get::<u32>()? {
        1 => Some(Theme::Dark),
        2 => Some(Theme::Light),
        _ => None,
    }
}

fn omarchy_palette() -> Option<PathBuf> {
    let hyprland = env::var("XDG_CURRENT_DESKTOP")
        .ok()?
        .split(':')
        .any(|desktop| desktop.eq_ignore_ascii_case("hyprland"));
    let installation = env::var_os("OMARCHY_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| glib::home_dir().join(".local/share/omarchy"));
    if !hyprland || !installation.join("bin/omarchy-theme-set").is_file() {
        return None;
    }
    let state = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| glib::home_dir().join(".local/state"));
    Some(state.join("omarchy/current/theme/colors.toml"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Palette {
    mode: Theme,
    panel: Color32,
    surface: Color32,
    editor: Color32,
    border: Color32,
    button: Color32,
    hover: Color32,
    pressed: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
    selection: Color32,
}

impl Palette {
    fn fallback(mode: Theme) -> Self {
        let [
            panel,
            surface,
            editor,
            border,
            button,
            hover,
            pressed,
            text,
            muted,
            accent,
        ] = match mode {
            Theme::Dark => [
                0x151e1c, 0x1d2926, 0x121b19, 0x354641, 0x2a3a35, 0x344a43, 0x3e544c, 0xe9f1ed,
                0xaabdb5, 0x1c634f,
            ],
            Theme::Light => [
                0xecf1ee, 0xffffff, 0xf3f7f5, 0xc5d5ce, 0xe6efeb, 0xd7e9e1, 0xc5dfd3, 0x21342c,
                0x4c655b, 0x286b56,
            ],
        }
        .map(rgb);
        let selection = contrast_color(text, accent, editor, 4.5);
        Self {
            mode,
            panel,
            surface,
            editor,
            border,
            button,
            hover,
            pressed,
            text,
            muted,
            accent,
            selection,
        }
    }

    fn apply(self, style: &mut egui::Style) {
        style.spacing.item_spacing = egui::vec2(8.0, 5.0);
        style.spacing.button_padding = egui::vec2(8.0, 3.0);
        style.spacing.interact_size.y = 23.0;
        for (role, size, family) in [
            (TextStyle::Small, 12.0, FontFamily::Proportional),
            (TextStyle::Body, 14.0, FontFamily::Proportional),
            (TextStyle::Button, 14.0, FontFamily::Proportional),
            (TextStyle::Monospace, 15.0, FontFamily::Monospace),
        ] {
            style.text_styles.insert(role, FontId::new(size, family));
        }

        let visuals = &mut style.visuals;
        visuals.panel_fill = self.panel;
        visuals.window_fill = self.surface;
        visuals.extreme_bg_color = self.editor;
        visuals.faint_bg_color = self.editor;
        visuals.text_edit_bg_color = Some(self.editor);
        visuals.window_stroke = Stroke::new(1.0, self.border);
        visuals.override_text_color = Some(self.text);
        visuals.weak_text_color = Some(self.muted);
        visuals.selection.bg_fill = self.selection;
        visuals.selection.stroke = Stroke::new(1.5, self.text);
        visuals.widgets.noninteractive.bg_fill = self.surface;
        visuals.widgets.noninteractive.bg_stroke = visuals.window_stroke;
        visuals.widgets.noninteractive.fg_stroke.color = self.text;
        for (widget, fill, border) in [
            (&mut visuals.widgets.inactive, self.button, self.border),
            (&mut visuals.widgets.hovered, self.hover, self.accent),
            (&mut visuals.widgets.active, self.pressed, self.accent),
            (&mut visuals.widgets.open, self.hover, self.accent),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.0, border);
            widget.fg_stroke.color = self.text;
            widget.corner_radius = CornerRadius::same(5);
            widget.expansion = 0.0;
        }
    }
}

fn read_palette(path: &Path) -> Option<Palette> {
    // Limit config input before parsing and re-open the active symlink each time.
    use std::io::Read;
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(16_385)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() <= 16_384)
        .then(|| parse_palette(&text))
        .flatten()
}

fn parse_palette(text: &str) -> Option<Palette> {
    let value = |key| {
        text.lines().find_map(|line| {
            let (name, raw) = line.split_once('=')?;
            (name.trim() == key).then(|| {
                let raw = raw.trim().trim_start_matches(['\'', '"']);
                raw.strip_prefix('#')
                    .unwrap_or(raw)
                    .split(|c: char| c.is_whitespace() || ['\'', '"', '#'].contains(&c))
                    .next()
                    .unwrap_or_default()
            })
        })
    };
    let color = |key| {
        let hex = value(key)?;
        (hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| u32::from_str_radix(hex, 16).ok().map(rgb))
            .flatten()
    };
    let editor = color("background")?;
    let text = color("foreground")?;
    if contrast(editor, text) < 4.5 {
        return None;
    }
    let mode = match value("mode") {
        Some("light") => Theme::Light,
        Some("dark") => Theme::Dark,
        _ if luminance(editor) > 0.179 => Theme::Light,
        _ => Theme::Dark,
    };
    let tint = |amount| mix(editor, text, amount);
    let surface = contrast_color(
        text,
        color("lighter_background").unwrap_or_else(|| tint(0.06)),
        editor,
        4.5,
    );
    let accent = contrast_color(
        surface,
        color("accent").or_else(|| color("color4")).unwrap_or(text),
        text,
        3.0,
    );
    Some(Palette {
        mode,
        editor,
        text,
        surface,
        accent,
        panel: contrast_color(
            text,
            color("dark_background").unwrap_or(surface),
            editor,
            4.5,
        ),
        border: color("border").unwrap_or_else(|| tint(0.24)),
        button: contrast_color(text, tint(0.09), editor, 4.5),
        hover: contrast_color(text, tint(0.14), editor, 4.5),
        pressed: contrast_color(text, tint(0.19), editor, 4.5),
        muted: contrast_color(
            editor,
            color("muted").unwrap_or_else(|| tint(0.75)),
            text,
            4.5,
        ),
        selection: contrast_color(
            text,
            color("selection").unwrap_or_else(|| mix(editor, accent, 0.34)),
            editor,
            4.5,
        ),
    })
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn mix(from: Color32, to: Color32, amount: f32) -> Color32 {
    let channel =
        |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round() as u8;
    Color32::from_rgb(
        channel(from.r(), to.r()),
        channel(from.g(), to.g()),
        channel(from.b(), to.b()),
    )
}

fn contrast_color(reference: Color32, candidate: Color32, target: Color32, ratio: f32) -> Color32 {
    (0..=10)
        .map(|step| mix(candidate, target, step as f32 / 10.0))
        .find(|color| contrast(reference, *color) >= ratio)
        .unwrap_or(target)
}

fn luminance(color: Color32) -> f32 {
    let linear = |channel: u8| {
        let value = f32::from(channel) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_omarchy_colors_and_keeps_selection_legible() {
        let dark = parse_palette("background = \"#142620\" # comment\nforeground = #dfede5 # comment\naccent = '8bcbb1'\nselection = \"#ffffff\"").unwrap();
        assert_eq!(dark.mode, Theme::Dark);
        assert_eq!(dark.editor, rgb(0x142620));
        assert_eq!(dark.accent, rgb(0x8bcbb1));
        assert!(contrast(dark.selection, dark.text) >= 4.5);
        assert!(parse_palette("background = invalid\nforeground = #ffffff").is_none());
        let light = parse_palette("background = fff8eb\nforeground = '#221b16'\n").unwrap();
        assert_eq!(light.mode, Theme::Light);
    }
}
