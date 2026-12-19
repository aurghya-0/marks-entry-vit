use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};

pub(super) const ACCENT: Color = Color::Rgb(175, 155, 255);
pub(super) const ACCENT_ALT: Color = Color::Rgb(245, 195, 100);
pub(super) const EDIT_ACCENT: Color = Color::Rgb(245, 185, 90);
pub(super) const GRID_LINE: Color = Color::Rgb(105, 110, 140);
pub(super) const HDR_BG: Color = Color::Rgb(42, 40, 68);
pub(super) const ZEBRA_BG: Color = Color::Rgb(28, 29, 41);
pub(super) const SEL_ROW_BG: Color = Color::Rgb(56, 54, 92);
pub(super) const PASS_FG: Color = Color::Rgb(120, 215, 140);
pub(super) const FAIL_FG: Color = Color::Rgb(245, 105, 120);
pub(super) const ABSENT_FG: Color = Color::Rgb(245, 195, 100);
pub(super) const MUTED: Color = Color::Rgb(135, 140, 165);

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
            spans.push(Span::styled("   ", Style::new().fg(MUTED)));
            used += 3;
        }
        spans.push(Span::styled((*key).to_string(), Style::new().fg(ACCENT).bold()));
        spans.push(Span::styled(format!(" {label}"), Style::new().fg(MUTED)));
        used += part_len;
    }
    if !spans.is_empty() {
        if omitted && used + 2 <= max_width {
            spans.push(Span::styled(" …", Style::new().fg(MUTED)));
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
