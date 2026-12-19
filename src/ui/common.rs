use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use std::sync::atomic::{AtomicBool, Ordering};

/// Colors used across the UI. Variants are provided so the app reads well on
/// dark, light and monochrome terminals; the active one is picked at startup.
#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub accent: Color,
    pub accent_alt: Color,
    pub edit_accent: Color,
    pub grid_line: Color,
    pub hdr_bg: Color,
    pub sel_row_bg: Color,
    pub pass_fg: Color,
    pub fail_fg: Color,
    pub absent_fg: Color,
    pub muted: Color,
    pub fg: Color,
}

const DARK: Palette = Palette {
    accent: Color::Rgb(175, 160, 250),
    accent_alt: Color::Rgb(235, 195, 110),
    edit_accent: Color::Rgb(240, 180, 90),
    grid_line: Color::Rgb(72, 76, 94),
    hdr_bg: Color::Rgb(34, 36, 45),
    sel_row_bg: Color::Rgb(44, 46, 60),
    pass_fg: Color::Rgb(125, 215, 150),
    fail_fg: Color::Rgb(245, 115, 130),
    absent_fg: Color::Rgb(235, 190, 100),
    muted: Color::Rgb(120, 124, 142),
    fg: Color::Reset,
};

const LIGHT: Palette = Palette {
    accent: Color::Rgb(95, 70, 185),
    accent_alt: Color::Rgb(150, 100, 0),
    edit_accent: Color::Rgb(160, 100, 0),
    grid_line: Color::Rgb(185, 187, 197),
    hdr_bg: Color::Rgb(232, 232, 238),
    sel_row_bg: Color::Rgb(226, 224, 244),
    pass_fg: Color::Rgb(20, 120, 55),
    fail_fg: Color::Rgb(185, 30, 45),
    absent_fg: Color::Rgb(150, 95, 0),
    muted: Color::Rgb(100, 102, 118),
    fg: Color::Reset,
};

/// NO_COLOR: no colors at all, structure is carried by modifiers.
const MONO: Palette = Palette {
    accent: Color::Reset,
    accent_alt: Color::Reset,
    edit_accent: Color::Reset,
    grid_line: Color::Reset,
    hdr_bg: Color::Reset,
    sel_row_bg: Color::Reset,
    pass_fg: Color::Reset,
    fail_fg: Color::Reset,
    absent_fg: Color::Reset,
    muted: Color::Reset,
    fg: Color::Reset,
};

static LIGHT_MODE: AtomicBool = AtomicBool::new(false);
static MONO_MODE: AtomicBool = AtomicBool::new(false);
static ASCII_MODE: AtomicBool = AtomicBool::new(false);

/// The active palette (dark unless the terminal was detected as light).
pub(super) fn pal() -> Palette {
    if MONO_MODE.load(Ordering::Relaxed) {
        MONO
    } else if LIGHT_MODE.load(Ordering::Relaxed) {
        LIGHT
    } else {
        DARK
    }
}

pub(super) fn mono() -> bool {
    MONO_MODE.load(Ordering::Relaxed)
}

pub fn is_light() -> bool {
    LIGHT_MODE.load(Ordering::Relaxed)
}

pub fn set_light(light: bool) {
    LIGHT_MODE.store(light, Ordering::Relaxed);
}

/// Black or white, whichever reads better on top of `bg`.
pub(super) fn on(bg: Color) -> Color {
    match bg {
        Color::Rgb(r, g, b) => {
            let lum = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
            if lum > 120.0 {
                Color::Black
            } else {
                Color::White
            }
        }
        _ => Color::Reset,
    }
}

/// Style for the selected row of a table.
pub(super) fn sel_row() -> Style {
    if mono() {
        Style::new().add_modifier(Modifier::REVERSED)
    } else {
        Style::new().bg(pal().sel_row_bg)
    }
}

/// Strong highlight used for the focused chip/cell.
pub(super) fn hl() -> Style {
    hl_on(pal().accent)
}

/// Strong highlight on top of `bg`.
pub(super) fn hl_on(bg: Color) -> Style {
    if mono() {
        Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
    } else {
        Style::new().fg(on(bg)).bg(bg).bold()
    }
}

/// Picks a glyph depending on whether the terminal can render emoji.
pub(super) fn icon(rich: &'static str, plain: &'static str) -> &'static str {
    if ASCII_MODE.load(Ordering::Relaxed) {
        plain
    } else {
        rich
    }
}

/// Filled / empty cells of the progress bar.
pub(super) fn bar_filled() -> &'static str {
    icon("▓", "#")
}

pub(super) fn bar_empty() -> &'static str {
    icon("░", "-")
}

/// Sets up colors and glyphs: honors NO_COLOR / MARKS_THEME / MARKS_ASCII,
/// detects the terminal theme, and applies a previously saved theme choice.
pub fn init_ui(saved_theme: Option<&str>) {
    MONO_MODE.store(no_color(), Ordering::Relaxed);
    ASCII_MODE.store(!rich_unicode(), Ordering::Relaxed);
    let light = match saved_theme {
        Some("light") => true,
        Some("dark") => false,
        _ => detect_light(),
    };
    LIGHT_MODE.store(light, Ordering::Relaxed);
}

fn no_color() -> bool {
    std::env::var("NO_COLOR").map(|v| !v.is_empty()).unwrap_or(false)
}

fn env_flag(name: &str) -> Option<bool> {
    let v = std::env::var(name).ok()?;
    let v = v.trim().to_ascii_lowercase();
    Some(!matches!(v.as_str(), "0" | "false" | "no" | "off" | ""))
}

fn rich_unicode() -> bool {
    if let Some(ascii) = env_flag("MARKS_ASCII") {
        return !ascii;
    }
    if let Some(emoji) = env_flag("MARKS_EMOJI") {
        return emoji;
    }
    if std::env::var("TERM").is_ok_and(|t| t == "dumb") {
        return false;
    }
    #[cfg(not(windows))]
    {
        // Avoid emoji when the locale is not UTF-8.
        for var in ["LC_ALL", "LC_CTYPE", "LANG"] {
            if let Ok(v) = std::env::var(var) {
                let v = v.to_ascii_lowercase();
                return v.contains("utf-8") || v.contains("utf8");
            }
        }
    }
    true
}

fn detect_light() -> bool {
    if let Ok(v) = std::env::var("MARKS_THEME") {
        match v.trim().to_ascii_lowercase().as_str() {
            "light" => return true,
            "dark" => return false,
            _ => {}
        }
    }
    if let Some(light) = colorfgbg_is_light() {
        return light;
    }
    match query_terminal_bg() {
        Some(bg) => bg_is_light(bg),
        None => false,
    }
}

// COLORFGBG is "fg;bg" (or "fg;default;bg") and is set by some terminals.
fn colorfgbg_is_light() -> Option<bool> {
    let v = std::env::var("COLORFGBG").ok()?;
    let bg = v.rsplit(';').next()?.trim().parse::<u8>().ok()?;
    Some(matches!(bg, 7 | 9..=15))
}

fn bg_is_light((r, g, b): (u8, u8, u8)) -> bool {
    0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32 > 128.0
}

// Asks the terminal for its background color (OSC 11) and reads the reply.
// Terminals that don't support the query simply time out and we stay dark.
fn query_terminal_bg() -> Option<(u8, u8, u8)> {
    use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
    use std::io::Write;
    use std::time::{Duration, Instant};

    let mut out = std::io::stdout();
    out.write_all(b"\x1b]11;?\x1b\\").ok()?;
    out.flush().ok()?;

    let deadline = Instant::now() + Duration::from_millis(150);
    let mut buf = String::new();
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        if !event::poll(left).ok()? {
            break;
        }
        if let Event::Key(key) = event::read().ok()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match key.code {
                KeyCode::Char(c) => buf.push(c),
                KeyCode::Esc => buf.push('\x1b'),
                _ => {}
            }
        }
        if let Some(rgb) = parse_osc_rgb(&buf) {
            return Some(rgb);
        }
    }
    None
}

// Parses "rgb:RRRR/GGGG/BBBB" (1-4 hex digits per component) from a reply.
fn parse_osc_rgb(s: &str) -> Option<(u8, u8, u8)> {
    let (start, prefix) = if let Some(i) = s.find("rgb:") {
        (i, "rgb:")
    } else {
        (s.find("rgba:")?, "rgba:")
    };
    let mut parts = s[start + prefix.len()..].split('/');
    let r = parse_hex(parts.next()?)?;
    let g = parse_hex(parts.next()?)?;
    let b = parse_hex(parts.next()?)?;
    Some((r, g, b))
}

fn parse_hex(s: &str) -> Option<u8> {
    let hex: String = s.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    if hex.is_empty() || hex.len() > 4 {
        return None;
    }
    let v = u32::from_str_radix(&hex, 16).ok()?;
    let max = (1u32 << (4 * hex.len())) - 1;
    Some(((v * 255 + max / 2) / max) as u8)
}

pub(super) fn help_lines(
    items: &[(&str, &str)],
    max_width: usize,
    max_lines: usize,
) -> Vec<Line<'static>> {
    let max_width = max_width.max(20);
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut used = 0usize;
    let mut omitted = false;
    for (key, label) in items {
        let part_len = key.chars().count() + 1 + label.chars().count();
        let sep_len = if spans.is_empty() { 0 } else { 3 };
        if !spans.is_empty() && used + sep_len + part_len > max_width {
            if lines.len() + 1 >= max_lines {
                omitted = true;
                break;
            }
            lines.push(Line::from(std::mem::take(&mut spans)));
            used = 0;
        }
        if !spans.is_empty() {
            spans.push(Span::styled("   ", Style::new().fg(pal().muted)));
            used += 3;
        }
        spans.push(Span::styled((*key).to_string(), Style::new().fg(pal().accent).bold()));
        spans.push(Span::styled(format!(" {label}"), Style::new().fg(pal().muted)));
        used += part_len;
    }
    if !spans.is_empty() {
        if omitted && used + 2 <= max_width {
            spans.push(Span::styled(" …", Style::new().fg(pal().muted)));
        }
        lines.push(Line::from(spans));
    }
    if lines.is_empty() {
        lines.push(Line::raw(""));
    }
    lines
}

pub(super) fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let [r] = Layout::horizontal([Constraint::Length(w.min(area.width))]).flex(Flex::Center).areas(area);
    let [r] = Layout::vertical([Constraint::Length(h.min(area.height))]).flex(Flex::Center).areas(r);
    r
}


pub(super) fn fit_text(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars || max_chars == 0 {
        return s.to_string();
    }
    if max_chars == 1 {
        return "…".to_string();
    }
    let mut out: String = s.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}
