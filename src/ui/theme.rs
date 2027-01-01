use crate::settings::ThemeChoice;
use eframe::egui::{self, Color32, FontFamily, FontId, Stroke, TextStyle};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeColors {
    pub background: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub today: Color32,
    pub selected: Color32,
    pub notice: Color32,
    pub danger: Color32,
}

impl ThemeColors {
    pub const fn light() -> Self {
        Self {
            background: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            line: Color32::from_rgb(0xCC, 0xCC, 0xCC),
            text: Color32::from_rgb(0x1A, 0x1A, 0x1A),
            muted: Color32::from_rgb(0x66, 0x66, 0x66),
            today: Color32::from_rgb(0x0B, 0x5F, 0xD0),
            selected: Color32::from_rgb(0x8A, 0x4B, 0x00),
            notice: Color32::from_rgb(0x6B, 0x59, 0x00),
            danger: Color32::from_rgb(0xB0, 0x00, 0x20),
        }
    }

    pub const fn dark() -> Self {
        Self {
            background: Color32::from_rgb(0x12, 0x12, 0x12),
            line: Color32::from_rgb(0x33, 0x33, 0x33),
            text: Color32::from_rgb(0xE0, 0xE0, 0xE0),
            muted: Color32::from_rgb(0x99, 0x99, 0x99),
            today: Color32::from_rgb(0x6E, 0xA8, 0xFE),
            selected: Color32::from_rgb(0xE5, 0xC0, 0x7B),
            notice: Color32::from_rgb(0xD7, 0xBA, 0x7D),
            danger: Color32::from_rgb(0xF9, 0x70, 0x66),
        }
    }

    pub fn default_for(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }

    pub fn is_dark(self) -> bool {
        let background = self.background;
        u32::from(background.r()) + u32::from(background.g()) + u32::from(background.b()) < 384
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeBase {
    Light,
    Dark,
}

impl ThemeBase {
    pub fn label(self) -> &'static str {
        match self {
            ThemeBase::Light => "Light",
            ThemeBase::Dark => "Dark",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ThemeBase::Light => "light",
            ThemeBase::Dark => "dark",
        }
    }

    pub fn colors(self) -> ThemeColors {
        match self {
            ThemeBase::Light => ThemeColors::light(),
            ThemeBase::Dark => ThemeColors::dark(),
        }
    }
}

pub struct LoadedTheme {
    pub colors: ThemeColors,
    pub error: Option<String>,
}

pub fn parse_hex_color(raw: &str) -> Result<Color32, String> {
    let bytes = raw.as_bytes();
    if bytes.len() != 7 || bytes[0] != b'#' {
        return Err(format!("invalid color {raw:?}, expected #RRGGBB"));
    }
    let parse = |slice: &[u8]| -> Result<u8, String> {
        std::str::from_utf8(slice)
            .map_err(|_| format!("invalid color {raw:?}"))
            .and_then(|value| {
                u8::from_str_radix(value, 16).map_err(|_| format!("invalid color {raw:?}"))
            })
    };
    Ok(Color32::from_rgb(
        parse(&bytes[1..3])?,
        parse(&bytes[3..5])?,
        parse(&bytes[5..7])?,
    ))
}

pub fn parse_custom_theme(text: &str) -> Result<ThemeColors, String> {
    let table: toml::Table = toml::from_str(text).map_err(|error| format!("bad TOML: {error}"))?;
    let base = table
        .get("base")
        .and_then(toml::Value::as_str)
        .ok_or_else(|| "missing base (\"light\" or \"dark\")".to_owned())?;
    let mut colors = match base {
        "light" => ThemeColors::light(),
        "dark" => ThemeColors::dark(),
        other => return Err(format!("unknown base {other:?}")),
    };
    if let Some(colors_value) = table.get("colors") {
        let colors_table = colors_value
            .as_table()
            .ok_or_else(|| "[colors] must be a table".to_owned())?;
        let known: [(&str, &mut Color32); 8] = [
            ("background", &mut colors.background),
            ("line", &mut colors.line),
            ("text", &mut colors.text),
            ("muted", &mut colors.muted),
            ("today", &mut colors.today),
            ("selected", &mut colors.selected),
            ("notice", &mut colors.notice),
            ("danger", &mut colors.danger),
        ];
        for (key, slot) in known {
            if let Some(entry) = colors_table.get(key) {
                let raw = entry
                    .as_str()
                    .ok_or_else(|| format!("color {key} must be a #RRGGBB string"))?;
                *slot = parse_hex_color(raw)?;
            }
        }
    }
    Ok(colors)
}

pub fn load_theme_file(path: &Path) -> Result<ThemeColors, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    parse_custom_theme(&text)
}

pub fn resolve_theme(choice: &ThemeChoice, themes_dir: &Path, system_dark: bool) -> LoadedTheme {
    match choice {
        ThemeChoice::Default => LoadedTheme {
            colors: ThemeColors::default_for(system_dark),
            error: None,
        },
        ThemeChoice::DefaultLight => LoadedTheme {
            colors: ThemeColors::light(),
            error: None,
        },
        ThemeChoice::DefaultDark => LoadedTheme {
            colors: ThemeColors::dark(),
            error: None,
        },
        ThemeChoice::Custom(file_name) => {
            let path = themes_dir.join(file_name);
            match load_theme_file(&path) {
                Ok(colors) => LoadedTheme {
                    colors,
                    error: None,
                },
                Err(error) => LoadedTheme {
                    colors: ThemeColors::default_for(system_dark),
                    error: Some(format!("theme {file_name}: {error}")),
                },
            }
        }
    }
}

pub fn hex_color(color: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b())
}

pub fn theme_file_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Give your theme a name first.".to_owned());
    }
    let stem = trimmed.strip_suffix(".toml").unwrap_or(trimmed);
    let mut slug = String::new();
    let mut pending_dash = false;
    for ch in stem.chars() {
        if ch.is_alphanumeric() {
            if pending_dash && !slug.is_empty() {
                slug.push('-');
            }
            pending_dash = false;
            slug.extend(ch.to_lowercase());
        } else {
            pending_dash = true;
        }
    }
    if slug.is_empty() {
        return Err("Theme name needs at least one letter or number.".to_owned());
    }
    const MAX_CHARS: usize = 48;
    if slug.chars().count() > MAX_CHARS {
        slug = slug.chars().take(MAX_CHARS).collect();
        while slug.ends_with('-') {
            slug.pop();
        }
    }
    Ok(format!("{slug}.toml"))
}

pub fn serialize_custom_theme(base: ThemeBase, colors: &ThemeColors) -> String {
    format!(
        "base = \"{}\"\n\n[colors]\nbackground = \"{}\"\nline = \"{}\"\ntext = \"{}\"\nmuted = \"{}\"\ntoday = \"{}\"\nselected = \"{}\"\nnotice = \"{}\"\ndanger = \"{}\"\n",
        base.as_str(),
        hex_color(colors.background),
        hex_color(colors.line),
        hex_color(colors.text),
        hex_color(colors.muted),
        hex_color(colors.today),
        hex_color(colors.selected),
        hex_color(colors.notice),
        hex_color(colors.danger),
    )
}

pub fn save_theme_file(
    themes_dir: &Path,
    file_name: &str,
    base: ThemeBase,
    colors: &ThemeColors,
) -> std::io::Result<()> {
    fs::create_dir_all(themes_dir)?;
    fs::write(
        themes_dir.join(file_name),
        serialize_custom_theme(base, colors),
    )
}

pub fn ensure_example_theme(themes_dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(themes_dir)?;
    let path = themes_dir.join("example.toml");
    if !path.exists() {
        fs::write(
            path,
            r##"# Custom theme example. Copy or edit this file.
base = "dark" # "light" or "dark": supplies any missing color

[colors]
text = "#FFB000"
muted = "#8A6200"
today = "#FFD866"
"##,
        )?;
    }
    Ok(())
}

pub fn list_theme_files(themes_dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(themes_dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".toml") {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    names.sort();
    names
}

pub fn apply_style(ctx: &egui::Context, colors: ThemeColors) {
    let dark = colors.is_dark();
    let mut style = (*ctx.global_style()).clone();
    style.animation_time = 0.0;
    style.override_font_id = Some(FontId::new(14.0, FontFamily::Monospace));
    let mut text_styles = BTreeMap::new();
    for text_style in [
        TextStyle::Small,
        TextStyle::Body,
        TextStyle::Monospace,
        TextStyle::Button,
        TextStyle::Heading,
    ] {
        text_styles.insert(text_style, FontId::new(14.0, FontFamily::Monospace));
    }
    style.text_styles = text_styles;
    style.spacing.window_margin = egui::Margin::same(8);
    style.spacing.item_spacing = egui::vec2(4.0, 4.0);
    style.spacing.button_padding = egui::vec2(2.0, 1.0);

    let visuals = &mut style.visuals;
    visuals.dark_mode = dark;
    visuals.panel_fill = colors.background;
    visuals.window_fill = colors.background;
    visuals.extreme_bg_color = colors.background;
    visuals.text_edit_bg_color = Some(colors.background);
    visuals.faint_bg_color = colors.background;
    visuals.code_bg_color = colors.background;
    visuals.override_text_color = Some(colors.text);
    visuals.window_stroke = Stroke::new(1.0, colors.line);
    visuals.window_corner_radius = egui::CornerRadius::ZERO;
    visuals.menu_corner_radius = egui::CornerRadius::ZERO;
    visuals.window_shadow = egui::epaint::Shadow::NONE;
    visuals.popup_shadow = egui::epaint::Shadow::NONE;
    visuals.selection.bg_fill = colors.background;
    visuals.selection.stroke = Stroke::new(1.0, colors.selected);
    visuals.hyperlink_color = colors.today;
    visuals.warn_fg_color = colors.notice;
    visuals.error_fg_color = colors.danger;
    visuals.button_frame = false;
    visuals.collapsing_header_frame = false;
    visuals.striped = false;
    visuals.slider_trailing_fill = false;
    visuals.text_cursor.stroke = Stroke::new(1.5, colors.selected);
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.bg_fill = colors.background;
        widget.weak_bg_fill = colors.background;
        widget.bg_stroke = Stroke::NONE;
        widget.fg_stroke = Stroke::new(1.0, colors.text);
        widget.corner_radius = egui::CornerRadius::ZERO;
        widget.expansion = 0.0;
    }
    ctx.set_global_style(style);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_themes_match_visual_spec() {
        let light = ThemeColors::light();
        assert_eq!(light.background, Color32::from_rgb(255, 255, 255));
        assert_eq!(light.text, Color32::from_rgb(0x1A, 0x1A, 0x1A));
        assert_eq!(light.today, Color32::from_rgb(0x0B, 0x5F, 0xD0));
        let dark = ThemeColors::dark();
        assert_eq!(dark.background, Color32::from_rgb(0x12, 0x12, 0x12));
        assert_eq!(dark.muted, Color32::from_rgb(0x99, 0x99, 0x99));
    }

    #[test]
    fn parses_custom_theme_with_base_and_partial_colors() {
        let colors = parse_custom_theme(
            r##"
base = "dark"
[colors]
text = "#FFB000"
muted = "#8A6200"
today = "#FFD866"
unknown = "ignored"
"##,
        )
        .unwrap();
        assert_eq!(colors.text, Color32::from_rgb(0xFF, 0xB0, 0x00));
        assert_eq!(colors.background, ThemeColors::dark().background);
    }

    #[test]
    fn creates_safe_theme_file_names() {
        assert_eq!(theme_file_name("Ocean Blue").unwrap(), "ocean-blue.toml");
        assert_eq!(theme_file_name("  My_Theme! ").unwrap(), "my-theme.toml");
        assert_eq!(theme_file_name("ocean.toml").unwrap(), "ocean.toml");
        assert_eq!(theme_file_name("../evil").unwrap(), "evil.toml");
        assert_eq!(theme_file_name("a---b").unwrap(), "a-b.toml");
        assert!(theme_file_name("   ").is_err());
        assert!(theme_file_name("!!!").is_err());
    }

    #[test]
    fn serializes_custom_themes_that_parse_back() {
        let colors = ThemeColors {
            background: Color32::from_rgb(1, 2, 3),
            line: Color32::from_rgb(4, 5, 6),
            text: Color32::from_rgb(7, 8, 9),
            muted: Color32::from_rgb(10, 11, 12),
            today: Color32::from_rgb(13, 14, 15),
            selected: Color32::from_rgb(16, 17, 18),
            notice: Color32::from_rgb(19, 20, 21),
            danger: Color32::from_rgb(22, 23, 24),
        };
        let text = serialize_custom_theme(ThemeBase::Dark, &colors);
        assert_eq!(parse_custom_theme(&text).unwrap(), colors);
    }

    #[test]
    fn rejects_bad_colors_and_base() {
        assert!(parse_custom_theme("base = \"dark\"\n[colors]\ntext = \"red\"\n").is_err());
        assert!(parse_custom_theme("base = \"sepia\"\n").is_err());
        assert!(parse_custom_theme("not toml = =").is_err());
        assert!(parse_hex_color("#GG0000").is_err());
        assert!(parse_hex_color("#12345").is_err());
    }
}
