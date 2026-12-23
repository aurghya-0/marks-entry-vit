use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear};
use ratatui::Frame;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// Color themes selectable from the UI, CLI and `MARKS_THEME`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Theme {
    Dark,
    Light,
    Ocean,
    Violet,
    Paper,
    Matrix,
}

impl Theme {
    pub const ALL: [Theme; 6] = [
        Theme::Dark,
        Theme::Light,
        Theme::Ocean,
        Theme::Violet,
        Theme::Paper,
        Theme::Matrix,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
            Theme::Ocean => "ocean",
            Theme::Violet => "violet",
            Theme::Paper => "paper",
            Theme::Matrix => "matrix",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Theme::Dark => "VIT Blue & White",
            Theme::Light => "VIT Light",
            Theme::Ocean => "Ocean",
            Theme::Violet => "Violet",
            Theme::Paper => "Paper",
            Theme::Matrix => "Matrix Green",
        }
    }

    /// Parses a theme name; `vit` / `vit-light` are friendly aliases for the pair.
    pub fn parse(raw: &str) -> Option<Theme> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "dark" | "vit" => Some(Theme::Dark),
            "light" | "vit-light" => Some(Theme::Light),
            "ocean" | "teal" => Some(Theme::Ocean),
            "violet" => Some(Theme::Violet),
            "paper" | "sepia" => Some(Theme::Paper),
            "matrix" | "green" => Some(Theme::Matrix),
            _ => None,
        }
    }

    pub fn next(self) -> Theme {
        let all = Self::ALL;
        let i = all.iter().position(|&t| t == self).unwrap_or(0);
        all[(i + 1) % all.len()]
    }

    fn from_u8(v: u8) -> Theme {
        Self::ALL.get(v as usize).copied().unwrap_or(Theme::Dark)
    }
}

/// Colors used across the UI. Variants are provided so the app reads well on
/// dark, light and monochrome terminals; the active one is picked at startup.
#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub bg: Color,
    pub accent: Color,
    pub accent_alt: Color,
    pub edit_accent: Color,
    pub selection: Color,
    pub grid_line: Color,
    pub hdr_bg: Color,
    pub sel_row_bg: Color,
    pub pass_fg: Color,
    pub fail_fg: Color,
    pub absent_fg: Color,
    pub muted: Color,
    pub fg: Color,
}

/// Default dark theme: VIT Pune blue and white.
const VIT_DARK: Palette = Palette {
    bg: Color::Rgb(0, 0, 0),
    accent: Color::Rgb(70, 130, 246),
    accent_alt: Color::Rgb(226, 238, 255),
    edit_accent: Color::Rgb(147, 197, 253),
    selection: Color::Rgb(37, 99, 235),
    grid_line: Color::Rgb(58, 76, 104),
    hdr_bg: Color::Rgb(18, 32, 54),
    sel_row_bg: Color::Rgb(28, 54, 92),
    pass_fg: Color::Rgb(110, 231, 160),
    fail_fg: Color::Rgb(255, 120, 130),
    absent_fg: Color::Rgb(253, 216, 90),
    muted: Color::Rgb(142, 160, 186),
    fg: Color::Rgb(243, 248, 255),
};

/// Default light theme: VIT blue on white.
const VIT_LIGHT: Palette = Palette {
    bg: Color::Reset,
    accent: Color::Rgb(0, 71, 171),
    accent_alt: Color::Rgb(0, 112, 192),
    edit_accent: Color::Rgb(0, 112, 192),
    selection: Color::Rgb(0, 71, 171),
    grid_line: Color::Rgb(188, 202, 222),
    hdr_bg: Color::Rgb(232, 241, 252),
    sel_row_bg: Color::Rgb(210, 228, 248),
    pass_fg: Color::Rgb(20, 120, 55),
    fail_fg: Color::Rgb(185, 30, 45),
    absent_fg: Color::Rgb(150, 95, 0),
    muted: Color::Rgb(94, 108, 130),
    fg: Color::Reset,
};

/// Cool teal/azure dark theme.
const OCEAN: Palette = Palette {
    bg: Color::Rgb(0, 0, 0),
    accent: Color::Rgb(56, 189, 248),
    accent_alt: Color::Rgb(94, 234, 212),
    edit_accent: Color::Rgb(103, 232, 249),
    selection: Color::Rgb(14, 116, 144),
    grid_line: Color::Rgb(55, 85, 105),
    hdr_bg: Color::Rgb(14, 40, 54),
    sel_row_bg: Color::Rgb(22, 60, 78),
    pass_fg: Color::Rgb(74, 222, 128),
    fail_fg: Color::Rgb(251, 113, 133),
    absent_fg: Color::Rgb(250, 204, 21),
    muted: Color::Rgb(125, 155, 170),
    fg: Color::Reset,
};

/// The original lavender and gold dark theme.
const VIOLET: Palette = Palette {
    bg: Color::Rgb(0, 0, 0),
    accent: Color::Rgb(175, 160, 250),
    accent_alt: Color::Rgb(235, 195, 110),
    edit_accent: Color::Rgb(240, 180, 90),
    selection: Color::Rgb(104, 82, 204),
    grid_line: Color::Rgb(72, 76, 94),
    hdr_bg: Color::Rgb(34, 36, 45),
    sel_row_bg: Color::Rgb(44, 46, 60),
    pass_fg: Color::Rgb(125, 215, 150),
    fail_fg: Color::Rgb(245, 115, 130),
    absent_fg: Color::Rgb(235, 190, 100),
    muted: Color::Rgb(120, 124, 142),
    fg: Color::Reset,
};

/// Warm paper/sepia light theme.
const PAPER: Palette = Palette {
    bg: Color::Reset,
    accent: Color::Rgb(128, 74, 20),
    accent_alt: Color::Rgb(176, 96, 20),
    edit_accent: Color::Rgb(176, 96, 20),
    selection: Color::Rgb(128, 74, 20),
    grid_line: Color::Rgb(190, 178, 158),
    hdr_bg: Color::Rgb(238, 228, 208),
    sel_row_bg: Color::Rgb(226, 214, 190),
    pass_fg: Color::Rgb(22, 110, 60),
    fail_fg: Color::Rgb(170, 40, 30),
    absent_fg: Color::Rgb(150, 95, 0),
    muted: Color::Rgb(115, 102, 86),
    fg: Color::Reset,
};

/// Fun "code rain" green-on-black theme.
const MATRIX: Palette = Palette {
    bg: Color::Rgb(0, 0, 0),
    accent: Color::Rgb(0, 255, 70),
    accent_alt: Color::Rgb(180, 255, 180),
    edit_accent: Color::Rgb(120, 255, 120),
    selection: Color::Rgb(0, 95, 35),
    grid_line: Color::Rgb(0, 95, 40),
    hdr_bg: Color::Rgb(0, 22, 8),
    sel_row_bg: Color::Rgb(0, 45, 16),
    pass_fg: Color::Rgb(0, 255, 90),
    fail_fg: Color::Rgb(255, 90, 90),
    absent_fg: Color::Rgb(255, 230, 80),
    muted: Color::Rgb(0, 170, 70),
    fg: Color::Rgb(185, 255, 185),
};

/// NO_COLOR: no colors at all, structure is carried by modifiers.
const MONO: Palette = Palette {
    bg: Color::Reset,
    accent: Color::Reset,
    accent_alt: Color::Reset,
    edit_accent: Color::Reset,
    selection: Color::Reset,
    grid_line: Color::Reset,
    hdr_bg: Color::Reset,
    sel_row_bg: Color::Reset,
    pass_fg: Color::Reset,
    fail_fg: Color::Reset,
    absent_fg: Color::Reset,
    muted: Color::Reset,
    fg: Color::Reset,
};

static ACTIVE_THEME: AtomicU8 = AtomicU8::new(Theme::Dark as u8);
static MONO_MODE: AtomicBool = AtomicBool::new(false);
static ASCII_MODE: AtomicBool = AtomicBool::new(false);

pub fn current_theme() -> Theme {
    Theme::from_u8(ACTIVE_THEME.load(Ordering::Relaxed))
}

pub fn set_theme(theme: Theme) {
    ACTIVE_THEME.store(theme as u8, Ordering::Relaxed);
}

pub fn next_theme() -> Theme {
    let theme = current_theme().next();
    set_theme(theme);
    theme
}

/// The active palette.
pub(super) fn pal() -> Palette {
    if MONO_MODE.load(Ordering::Relaxed) {
        MONO
    } else {
        match current_theme() {
            Theme::Dark => VIT_DARK,
            Theme::Light => VIT_LIGHT,
            Theme::Ocean => OCEAN,
            Theme::Violet => VIOLET,
            Theme::Paper => PAPER,
            Theme::Matrix => MATRIX,
        }
    }
}

pub(super) fn mono() -> bool {
    MONO_MODE.load(Ordering::Relaxed)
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

/// Clears a modal area back to the active theme background.
pub(super) fn clear_area(f: &mut Frame, area: Rect) {
    f.render_widget(Clear, area);
    let bg = pal().bg;
    if bg != Color::Reset {
        f.render_widget(Block::new().style(Style::new().bg(bg)), area);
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
    hl_on(pal().selection)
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
    let theme = saved_theme
        .and_then(Theme::parse)
        .or_else(|| std::env::var("MARKS_THEME").ok().and_then(|v| Theme::parse(&v)))
        .unwrap_or_else(|| if detect_light() { Theme::Light } else { Theme::Dark });
    set_theme(theme);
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
