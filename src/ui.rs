use crate::app::{App, AttainMode, Grid, Modal, Screen, SortDir, SortField, SortOrder, ABSENT};
use crate::db;
use ratatui::layout::{Alignment, Constraint, Flex, Layout, Margin, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Cell, Clear, List, ListItem, ListState, Padding, Paragraph, Row, Scrollbar,
    ScrollbarOrientation, ScrollbarState, Table, Wrap,
};
use ratatui::Frame;

const ACCENT: Color = Color::Rgb(175, 155, 255);
const ACCENT_ALT: Color = Color::Rgb(245, 195, 100);
const EDIT_ACCENT: Color = Color::Rgb(245, 185, 90);
const GRID_LINE: Color = Color::Rgb(105, 110, 140);
const HDR_BG: Color = Color::Rgb(42, 40, 68);
const ZEBRA_BG: Color = Color::Rgb(28, 29, 41);
const SEL_ROW_BG: Color = Color::Rgb(56, 54, 92);
const PASS_FG: Color = Color::Rgb(120, 215, 140);
const FAIL_FG: Color = Color::Rgb(245, 105, 120);
const ABSENT_FG: Color = Color::Rgb(245, 195, 100);
const MUTED: Color = Color::Rgb(135, 140, 165);

fn help_line(items: &[(&str, &str)]) -> Line<'static> {
    let mut spans = Vec::with_capacity(items.len() * 3);
    for (i, (key, label)) in items.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("   ", Style::new().fg(MUTED)));
        }
        spans.push(Span::styled(key.to_string(), Style::new().fg(ACCENT).bold()));
        spans.push(Span::styled(format!(" {label}"), Style::new().fg(MUTED)));
    }
    Line::from(spans)
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let [head, body, foot] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(5), Constraint::Length(2)]).areas(f.area());

    let subtitle = match app.screen {
        Screen::Menu => "Main menu",
        Screen::Setup => "New entry",
        Screen::Entry => "Enter marks",
        Screen::List => "Saved batches",
        Screen::Batch => "Batch assessments",
        Screen::View => "Assessment details",
        Screen::Consolidated => "Consolidated marks",
        Screen::Attainment => "CO attainment",
        Screen::Query => "Marks query",
        Screen::Student => "Student marksheet",
    };
    let top_bar = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(" 📝 Marks Entry ", Style::new().fg(Color::Black).bg(ACCENT).bold()),
            Span::styled(" › ", Style::new().fg(MUTED)),
            Span::styled(subtitle, Style::new().fg(Color::White).bold()),
        ])
        .style(Style::new().bg(HDR_BG)),
        Line::styled("─".repeat(head.width as usize), Style::new().fg(GRID_LINE)),
    ]);
    f.render_widget(top_bar, head);

    match app.screen {
        Screen::Menu => draw_menu(f, body, app),
        Screen::Setup => draw_setup(f, body, app),
        Screen::Entry => {
            if let Some(g) = app.grid.as_mut() {
                draw_grid(f, body, g, true);
            }
        }
        Screen::View => {
            if let Some(g) = app.grid.as_mut() {
                draw_grid(f, body, g, false);
            }
        }
        Screen::Batch => draw_batch(f, body, app),
        Screen::Consolidated => draw_consolidated(f, body, app),
        Screen::Attainment => draw_attainment(f, body, app),
        Screen::List => draw_list(f, body, app),
        Screen::Query => draw_query(f, body, app),
        Screen::Student => draw_student(f, body, app),
    }

    let help = match app.screen {
        Screen::Menu => help_line(&[
            ("↑↓", "select"),
            ("Enter", "open"),
            ("n/v/m/s", "jump"),
            ("q", "quit"),
        ]),
        Screen::Setup => help_line(&[("Tab/↑↓", "field"), ("Enter", "next/start"), ("Esc", "back")]),
        Screen::Entry => help_line(&[
            ("←↑↓→", "move"),
            ("A", "absent"),
            ("Ctrl+Z", "undo"),
            ("Ctrl+M", "max"),
            ("Ctrl+O", "COs"),
            ("Ctrl+S", "CSV"),
            ("Ctrl+N/+D", "row"),
            ("Esc", "back"),
        ]),
        Screen::List => help_line(&[
            ("↑↓", "select"),
            ("Enter", "open"),
            ("c", "consolidated"),
            ("/", "query"),
            ("i", "roster"),
            ("x", "export"),
            ("d", "delete"),
            ("Esc", "back"),
        ]),
        Screen::Batch => help_line(&[
            ("↑↓", "select"),
            ("Enter", "open"),
            ("n", "+ exam"),
            ("m", "max/Q"),
            ("c", "consolidated"),
            ("a", "COs"),
            ("w", "weight"),
            ("e", "rename"),
            ("i", "roster"),
            ("x", "export"),
            ("d", "delete"),
            ("Esc", "back"),
        ]),
        Screen::View => help_line(&[
            ("←↑↓→", "move"),
            ("[ ]", "exam"),
            ("Enter", "student"),
            ("r/t", "sort"),
            ("p/m/c/w", "rules"),
            ("a", "COs"),
            ("e", "edit"),
            ("x", "export"),
            ("Esc", "back"),
        ]),
        Screen::Consolidated => help_line(&[
            ("←↑↓→", "move"),
            ("r/t", "sort"),
            ("p", "pass"),
            ("a", "COs"),
            ("x", "export"),
            ("Esc", "back"),
        ]),
        Screen::Attainment => {
            if matches!(app.attain_mode, AttainMode::Combined { .. }) {
                help_line(&[("←→/t", "target %"), ("↑↓", "select"), ("x", "export"), ("Esc", "back")])
            } else {
                help_line(&[
                    ("c", "map COs"),
                    ("m", "max marks"),
                    ("←→/t", "target %"),
                    ("↑↓", "select"),
                    ("x", "export"),
                    ("Esc", "back"),
                ])
            }
        }
        Screen::Query => help_line(&[
            ("Tab", "filter"),
            ("←→", "option"),
            ("↑↓", "row"),
            ("Enter", "open"),
            ("Ctrl+X", "export"),
            ("Ctrl+R", "reset"),
            ("Esc", "back"),
        ]),
        Screen::Student => {
            if app.student_view.typing_lookup {
                help_line(&[("Enter", "show marksheet"), ("Esc", "back")])
            } else {
                help_line(&[("←→", "student"), ("↑↓", "questions"), ("/", "find"), ("x", "export"), ("Esc", "back")])
            }
        }
    };
    let mut lines = vec![help];
    if let Some((msg, ok)) = &app.status {
        lines.push(Line::styled(msg.clone(), Style::new().fg(if *ok { PASS_FG } else { FAIL_FG })));
    }
    f.render_widget(Paragraph::new(lines).alignment(Alignment::Left), foot);

    if let Some(modal) = &app.modal {
        match modal {
            Modal::Message(t) => {
                let area = centered(f.area(), 56, 7);
                f.render_widget(Clear, area);
                f.render_widget(
                    Paragraph::new(vec![
                        Line::raw(t.as_str()),
                        Line::raw(""),
                        Line::styled("Press any key", Style::new().fg(MUTED)),
                    ])
                    .wrap(Wrap { trim: true })
                    .block(
                        Block::bordered()
                            .title(" ❗ Problem ")
                            .border_type(BorderType::Rounded)
                            .border_style(Style::new().fg(FAIL_FG)),
                    ),
                    area,
                );
            }
            Modal::Confirm(t, _) => {
                let area = centered(f.area(), 56, 7);
                f.render_widget(Clear, area);
                f.render_widget(
                    Paragraph::new(vec![
                        Line::raw(t.as_str()),
                        Line::raw(""),
                        Line::styled("y / Enter = yes    n / Esc = no", Style::new().fg(MUTED)),
                    ])
                    .wrap(Wrap { trim: true })
                    .block(
                        Block::bordered()
                            .title(" ❓ Confirm ")
                            .border_type(BorderType::Rounded)
                            .border_style(Style::new().fg(ACCENT_ALT)),
                    ),
                    area,
                );
            }
            Modal::ExportMenu { title, items, sel } => {
                let box_h = (items.len() as u16) + 5;
                let area = centered(f.area(), 60, box_h);
                f.render_widget(Clear, area);
                let list_items = items.iter().enumerate().map(|(i, it)| {
                    let selected = i == *sel;
                    ListItem::new(Line::from(vec![
                        Span::raw(" "),
                        Span::styled(
                            format!("[{}]", i + 1),
                            if selected { Style::new().fg(Color::Black).bold() } else { Style::new().fg(ACCENT_ALT).bold() },
                        ),
                        Span::raw("  "),
                        Span::styled(
                            format!("{:<30}", it.label),
                            if selected { Style::new().fg(Color::Black).bold() } else { Style::new().fg(Color::White).bold() },
                        ),
                        Span::styled(
                            it.desc,
                            if selected { Style::new().fg(Color::Black) } else { Style::new().fg(MUTED) },
                        ),
                    ]))
                });
                let outer = Block::bordered()
                    .title(format!(" 📤 {} ", title.trim()))
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(ACCENT))
                    .padding(Padding::horizontal(1));
                let inner = outer.inner(area);
                f.render_widget(outer, area);
                let [list_rect, hint_rect] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);
                let list = List::new(list_items)
                    .highlight_symbol("▶ ")
                    .highlight_style(Style::new().fg(Color::Black).bg(ACCENT));
                let mut st = ListState::default().with_selected(Some(*sel));
                f.render_stateful_widget(list, list_rect, &mut st);
                f.render_widget(
                    Paragraph::new(Line::styled(
                        "↑↓/1-9 select   Enter export   Esc cancel",
                        Style::new().fg(MUTED),
                    )),
                    hint_rect,
                );
            }
            Modal::PassInput(buf, err) => draw_input_modal(
                f,
                " 🎯 Passing Threshold ",
                "Highlight rows with total marks less than:",
                buf,
                err.as_deref(),
                "Leave blank to disable red highlighting.",
                "Enter save   Delete clear   Esc cancel",
            ),
            Modal::MaxMarks { target_id: _, fields, focus, error } => {
                draw_per_q_modal(
                    f,
                    fields,
                    *focus,
                    error.as_deref(),
                    " 📏 Max Marks Per Question ",
                    "Leave blank for no limit on a question.",
                );
            }
            Modal::CoMap { fields, focus, error } => {
                draw_per_q_modal(
                    f,
                    fields,
                    *focus,
                    error.as_deref(),
                    " 🎯 CO Mapping Per Question ",
                    "Leave blank to unmap. Tip: type 1 for CO1, Ctrl+A copies to all.",
                );
            }
            Modal::CoTargetInput(buf, err) => draw_input_modal(
                f,
                " 🎯 CO Attainment Target % ",
                "Target percentage for CO attainment (1–100%):",
                buf,
                err.as_deref(),
                "Student attains a CO if scored % meets this target.",
                "Enter save   Delete clear   Esc cancel",
            ),
            Modal::ImportInput(id, buf, err) => draw_input_modal(
                f,
                " 📥 Import Roster CSV/TXT ",
                &format!("Roster file path for assessment #{id}:"),
                buf,
                err.as_deref(),
                "CSV (PRN, Name, Roll) or TXT (one roll number per line).",
                "Enter import   Delete clear   Esc cancel",
            ),
            Modal::ImportGroupInput(gid, buf, err) => draw_input_modal(
                f,
                " 📥 Import Shared Batch Roster ",
                &format!("Shared roster CSV/TXT path for batch #{gid}:"),
                buf,
                err.as_deref(),
                "Updates PRN/Name/Roll for all assessments in this batch.",
                "Enter import   Delete clear   Esc cancel",
            ),
            Modal::WeightInput(_, buf, err) => draw_input_modal(
                f,
                " ⚖ Assessment Weightage / Scaling ",
                "Scale this assessment's total marks to (optional):",
                buf,
                err.as_deref(),
                "Example: enter 20 to scale a 30-mark exam to 20. Blank = raw sum.",
                "Enter save   Delete clear   Esc cancel",
            ),
            Modal::RenameAssessment(_, buf, err) => draw_input_modal(
                f,
                " ✏ Rename Assessment ",
                "Assessment name (e.g. Mid Sem, Practicals, End Sem):",
                buf,
                err.as_deref(),
                "Shown in batch hub, grid header, and consolidated marksheet.",
                "Enter save   Delete clear   Esc cancel",
            ),
            Modal::AddAssessment { default_students, has_roster, fields, focus, error, .. } => {
                let area = centered(f.area(), 64, 19);
                f.render_widget(Clear, area);
                let outer = Block::bordered()
                    .title(" ➕ Add Assessment to Batch ")
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(ACCENT));
                let inner = outer.inner(area);
                f.render_widget(outer, area);
                let [r0, r1, r2, r3, err_rect] = Layout::vertical([
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Min(1),
                ])
                .areas(inner);
                let [r1_l, r1_r] = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(r1);
                let roster_hint = if *has_roster { " from roster" } else { "" };
                let slots = [
                    (r0, "Assessment name (e.g. Mid Sem, Practicals, End Sem)".to_string()),
                    (r1_l, "Questions (1-50)".to_string()),
                    (r1_r, format!("Students (blank = {default_students}{roster_hint})")),
                    (r2, "Weight / scale total to (optional, e.g. 20)".to_string()),
                    (r3, "Set max marks per Q? (y/n)".to_string()),
                ];
                for (i, (rect, label)) in slots.into_iter().enumerate() {
                    let focused = *focus == i;
                    let style = if focused { Style::new().fg(ACCENT_ALT) } else { Style::new().fg(MUTED) };
                    let text = if i == 4 {
                        if fields[4] == "y" {
                            "✅ Yes (set Q1..Qn next)"
                        } else {
                            "⬜ No (press m / Ctrl+M later)"
                        }
                    } else {
                        fields[i].as_str()
                    };
                    f.render_widget(
                        Paragraph::new(text).block(
                            Block::bordered().border_style(style).title(format!(" {label} ")),
                        ),
                        rect,
                    );
                    if focused && i != 4 {
                        let x = rect.x + 1 + fields[i].chars().count() as u16;
                        f.set_cursor_position((x.min(rect.right().saturating_sub(2)), rect.y + 1));
                    }
                }
                let footer_line = match error {
                    Some(msg) => Line::styled(msg.as_str(), Style::new().fg(FAIL_FG)),
                    None => Line::styled(
                        "Tab/↑↓ field   Enter next/create (inherits batch rolls)   Esc cancel",
                        Style::new().fg(MUTED),
                    ),
                };
                f.render_widget(Paragraph::new(footer_line).wrap(Wrap { trim: true }), err_rect);
            }
            Modal::AckForm { batch_name, fields, focus, error, .. } => {
                let area = centered(f.area(), 68, 22);
                f.render_widget(Clear, area);
                let outer = Block::bordered()
                    .title(format!(" 📄 Export FF: 876 Form · {batch_name} "))
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(ACCENT));
                let inner = outer.inner(area);
                f.render_widget(outer, area);
                let [r0, r1, r2, r3, r4, r5, err_rect] = Layout::vertical([
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Min(1),
                ])
                .areas(inner);
                let slots = [
                    (r0, "Department"),
                    (r1, "Course Name"),
                    (r2, "Course Code"),
                    (r3, "Year, Division and Branch"),
                    (r4, "Name of Faculty"),
                    (r5, "Date & Time slot for viewing ESE answer books"),
                ];
                for (i, (rect, label)) in slots.into_iter().enumerate() {
                    let focused = *focus == i;
                    let style = if focused { Style::new().fg(ACCENT_ALT) } else { Style::new().fg(MUTED) };
                    f.render_widget(
                        Paragraph::new(fields[i].as_str()).block(
                            Block::bordered().border_style(style).title(format!(" {label} ")),
                        ),
                        rect,
                    );
                    if focused {
                        let x = rect.x + 1 + fields[i].chars().count() as u16;
                        f.set_cursor_position((x.min(rect.right().saturating_sub(2)), rect.y + 1));
                    }
                }
                let footer_line = match error {
                    Some(msg) => Line::styled(msg.as_str(), Style::new().fg(FAIL_FG)),
                    None => Line::styled(
                        "Tab/↑↓ field   Enter next / save for batch & export .typ (+ .pdf)   Esc cancel",
                        Style::new().fg(MUTED),
                    ),
                };
                f.render_widget(Paragraph::new(footer_line).wrap(Wrap { trim: true }), err_rect);
            }
            Modal::Ff876Identifiers { batch_name, options, focus, .. } => {
                let area = centered(f.area(), 64, 14);
                f.render_widget(Clear, area);
                let outer = Block::bordered()
                    .title(format!(" 📄 FF: 876 Student Identifiers · {batch_name} "))
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(ACCENT))
                    .padding(Padding::horizontal(1));
                let inner = outer.inner(area);
                f.render_widget(outer, area);

                let choices = [
                    ("r", "Roll number", options.include_roll),
                    ("p", "PRN", options.include_prn),
                ];
                let mut lines = vec![
                    Line::raw("Choose what to print for each student. Both are optional."),
                    Line::raw(""),
                ];
                for (index, (key, label, checked)) in choices.into_iter().enumerate() {
                    let selected = index == *focus;
                    let marker = if checked { "☑" } else { "☐" };
                    let style = if selected {
                        Style::new().fg(Color::Black).bg(ACCENT_ALT).bold()
                    } else {
                        Style::new().fg(Color::White)
                    };
                    lines.push(Line::from(vec![
                        Span::styled(if selected { " ▶ " } else { "   " }, style),
                        Span::styled(format!("[{key}] {marker} {label}"), style),
                    ]));
                    lines.push(Line::raw(""));
                }
                lines.push(Line::styled(
                    "Neither selected: export names and signatures only.",
                    Style::new().fg(MUTED),
                ));
                lines.push(Line::styled(
                    "Space/r/p toggle   ↑↓ select   Enter export   Esc cancel",
                    Style::new().fg(MUTED),
                ));
                f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
            }
        }
    }
}

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let [r] = Layout::horizontal([Constraint::Length(w.min(area.width))]).flex(Flex::Center).areas(area);
    let [r] = Layout::vertical([Constraint::Length(h.min(area.height))]).flex(Flex::Center).areas(r);
    r
}

fn draw_input_modal(
    f: &mut Frame,
    title: &str,
    prompt: &str,
    buf: &str,
    err: Option<&str>,
    hint: &str,
    keys_hint: &str,
) {
    let area = centered(f.area(), 62, 10);
    f.render_widget(Clear, area);
    let second = match err {
        Some(msg) => Line::styled(msg, Style::new().fg(FAIL_FG)),
        None => Line::styled(hint, Style::new().fg(MUTED)),
    };
    f.render_widget(
        Paragraph::new(vec![
            Line::raw(prompt),
            Line::from(vec![
                Span::styled("  > ", Style::new().fg(ACCENT).bold()),
                Span::styled(format!("{buf}▏"), Style::new().fg(ACCENT_ALT).bold()),
            ]),
            Line::raw(""),
            second,
            Line::styled(keys_hint, Style::new().fg(MUTED)),
        ])
        .wrap(Wrap { trim: true })
        .block(
            Block::bordered()
                .title(title)
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(ACCENT)),
        ),
        area,
    );
}

fn draw_per_q_modal(
    f: &mut Frame,
    fields: &[String],
    focus: usize,
    error: Option<&str>,
    title: &str,
    hint: &str,
) {
    let vis = (f.area().height.saturating_sub(11) as usize).clamp(3, 10).min(fields.len().max(1));
    let box_h = (vis as u16) + 7;
    let area = centered(f.area(), 62, box_h);
    f.render_widget(Clear, area);

    let start = if focus >= vis { focus + 1 - vis } else { 0 };
    let end = (start + vis).min(fields.len());
    let mut lines: Vec<Line> = Vec::with_capacity(vis + 4);
    for (q, val) in fields.iter().enumerate().take(end).skip(start) {
        let selected = q == focus;
        let q_label = format!("Q{:<2}", q + 1);
        let arrow_l = if q == start && start > 0 { "▲" } else { " " };
        let arrow_r = if q + 1 == end && end < fields.len() { "▼" } else { " " };
        if selected {
            lines.push(Line::from(vec![
                Span::styled(format!("{arrow_l} ▶ {q_label} : "), Style::new().fg(ACCENT_ALT).bold()),
                Span::styled(format!("{val}▏"), Style::new().fg(Color::Black).bg(ACCENT_ALT).bold()),
                Span::styled(format!("  {arrow_r}"), Style::new().fg(MUTED)),
            ]));
        } else {
            let display = if val.is_empty() { "—".to_string() } else { val.clone() };
            let val_style = if val.is_empty() { Style::new().fg(MUTED) } else { Style::new().fg(Color::White) };
            lines.push(Line::from(vec![
                Span::styled(format!("{arrow_l}   {q_label} : "), Style::new().fg(ACCENT)),
                Span::styled(display, val_style),
                Span::styled(format!("  {arrow_r}"), Style::new().fg(MUTED)),
            ]));
        }
    }
    lines.push(Line::raw(""));
    lines.push(match error {
        Some(msg) => Line::styled(msg, Style::new().fg(FAIL_FG)),
        None => Line::styled(hint, Style::new().fg(MUTED)),
    });
    lines.push(Line::styled(
        "↑↓/Tab next Q   Ctrl+A copy to all   Enter save   Esc cancel",
        Style::new().fg(MUTED),
    ));
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .title(title)
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(ACCENT))
                .padding(Padding::horizontal(1)),
        ),
        area,
    );
}

fn draw_menu(f: &mut Frame, area: Rect, app: &App) {
    let total_batches = app.batches.len();
    let complete_batches = app.batches.iter().filter(|b| b.missing == 0).count();
    let pending_batches = total_batches.saturating_sub(complete_batches);

    let show_banner = area.height >= 16 && area.width >= 60;
    let card_w = 62u16.min(area.width);
    let list_h = 7u16;

    let menu_area = if show_banner {
        let block_h = 6 + 2 + list_h;
        let v_area = centered(area, area.width, block_h);
        let [banner_rect, stats_rect, list_rect] = Layout::vertical([
            Constraint::Length(6),
            Constraint::Length(2),
            Constraint::Length(list_h),
        ])
        .areas(v_area);

        let logo = [
            r" __  __   _   ___ _  _____   ___ _  _ _____ _____   __",
            r"|  \/  | /_\ | _ \ |/ / __| | __| \| |_   _| _ \ \ / /",
            r"| |\/| |/ _ \|   / ' <\__ \ | _|| .` | | | |   /\ V / ",
            r"|_|  |_/_/ \_\_|_\_|\_\___/ |___|_|\_| |_| |_|_\ |_|  ",
        ];
        let mut banner_lines: Vec<Line> = logo
            .iter()
            .map(|l| Line::styled(*l, Style::new().fg(ACCENT).bold()).alignment(Alignment::Center))
            .collect();
        banner_lines.push(
            Line::from(vec![
                Span::styled("🎓 VIT ", Style::new().fg(ACCENT_ALT).bold()),
                Span::styled("Exam Marks Entry & Review", Style::new().fg(Color::Gray)),
            ])
            .alignment(Alignment::Center),
        );
        f.render_widget(Paragraph::new(banner_lines), banner_rect);

        let stats_line = Line::from(vec![
            Span::styled("📚 Batches: ", Style::new().fg(MUTED)),
            Span::styled(total_batches.to_string(), Style::new().fg(Color::White).bold()),
            Span::styled("   ✅ Complete: ", Style::new().fg(MUTED)),
            Span::styled(complete_batches.to_string(), Style::new().fg(PASS_FG).bold()),
            Span::styled("   ⏳ Pending: ", Style::new().fg(MUTED)),
            Span::styled(
                pending_batches.to_string(),
                Style::new().fg(if pending_batches > 0 { ACCENT_ALT } else { MUTED }).bold(),
            ),
            Span::styled("   💾 DB: ", Style::new().fg(MUTED)),
            Span::styled(db::DB_FILE, Style::new().fg(ACCENT)),
        ])
        .alignment(Alignment::Center);
        f.render_widget(Paragraph::new(stats_line), stats_rect);

        centered(list_rect, card_w, list_h)
    } else {
        centered(area, card_w, list_h)
    };

    let view_badge = match total_batches {
        0 => "none yet".to_string(),
        1 => "1 saved".to_string(),
        n => format!("{n} saved"),
    };
    let entries = [
        ("n", "📝 New entry", "Create a batch"),
        ("v", "📚 View saved batches", view_badge.as_str()),
        ("m", "🔍 Marks query", "Search & filter"),
        ("s", "🎓 Student marksheet", "Single-student view"),
        ("q", "🚪 Quit", "Exit"),
    ];
    let items = entries.iter().enumerate().map(|(i, (key, title, desc))| {
        let selected = app.menu_sel == i;
        let line = Line::from(vec![
            Span::raw(" "),
            Span::styled(
                format!("[{key}]"),
                if selected { Style::new().fg(Color::Black).bold() } else { Style::new().fg(ACCENT_ALT).bold() },
            ),
            Span::raw("  "),
            Span::styled(
                format!("{:<22}", title),
                if selected { Style::new().fg(Color::Black).bold() } else { Style::new().fg(Color::White).bold() },
            ),
            Span::styled(
                *desc,
                if selected { Style::new().fg(Color::Black) } else { Style::new().fg(MUTED) },
            ),
        ]);
        ListItem::new(line)
    });

    let list = List::new(items)
        .highlight_symbol("▶ ")
        .highlight_style(Style::new().fg(Color::Black).bg(ACCENT))
        .block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(ACCENT))
                .padding(Padding::horizontal(1))
                .title(" 📋 Main Menu "),
        );
    let mut st = ListState::default().with_selected(Some(app.menu_sel));
    f.render_stateful_widget(list, menu_area, &mut st);
}

fn draw_setup(f: &mut Frame, area: Rect, app: &App) {
    let r = centered(area, 64, 16);
    let outer = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT))
        .title(" 📝 New entry ");
    let inner = outer.inner(r);
    f.render_widget(outer, r);
    let [row1, row2, row3, row4, err_rect] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Min(1),
    ])
    .areas(inner);
    let [r2_l, r2_r] = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(row2);
    let [r3_l, r3_r] = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(row3);

    let slots = [
        (row1, "Batch name"),
        (r2_l, "Students (auto if roster)"),
        (r2_r, "Questions (1-50)"),
        (r3_l, "Set max marks per Q? (y/n)"),
        (r3_r, "Pass total (optional)"),
        (row4, "Roster CSV/TXT (optional: rolls or PRN,Name,Roll)"),
    ];
    for (i, (rect, label)) in slots.into_iter().enumerate() {
        let focused = app.setup.focus == i;
        let style = if focused { Style::new().fg(ACCENT_ALT) } else { Style::new().fg(MUTED) };
        let text = if i == 3 {
            if app.setup.fields[3] == "y" {
                "✅ Yes (set Q1..Qn next)"
            } else {
                "⬜ No (Ctrl+M later)"
            }
        } else {
            app.setup.fields[i].as_str()
        };
        f.render_widget(
            Paragraph::new(text).block(
                Block::bordered().border_style(style).title(format!(" {label} ")),
            ),
            rect,
        );
        if focused && i != 3 {
            let x = rect.x + 1 + app.setup.fields[i].chars().count() as u16;
            f.set_cursor_position((x.min(rect.right().saturating_sub(2)), rect.y + 1));
        }
    }
    if let Some(msg) = &app.setup.error {
        f.render_widget(Paragraph::new(msg.as_str()).style(Style::new().fg(FAIL_FG)).wrap(Wrap { trim: true }), err_rect);
    }
}

fn draw_list(f: &mut Frame, area: Rect, app: &mut App) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT))
        .padding(Padding::horizontal(1))
        .title(" 📚 Saved batches ");
    if app.batches.is_empty() {
        f.render_widget(
            Paragraph::new("No batches saved yet. Go back and choose \"New entry\".")
                .alignment(Alignment::Center)
                .block(block),
            area,
        );
        return;
    }
    let sep = || Cell::from(" │ ").style(Style::new().fg(GRID_LINE));
    let header = Row::new([
        Cell::from("ID"),
        sep(),
        Cell::from("Batch"),
        sep(),
        Cell::from("Exams"),
        sep(),
        Cell::from("Students"),
        sep(),
        Cell::from("Created"),
        sep(),
        Cell::from("Status"),
    ])
    .style(Style::new().fg(ACCENT).bg(HDR_BG).bold())
    .bottom_margin(1);
    let rows = app.batches.iter().map(|b| {
        let status_cell = if b.missing == 0 {
            Cell::from("✓ complete").style(Style::new().fg(PASS_FG))
        } else {
            Cell::from(format!("• {} empty", b.missing)).style(Style::new().fg(ACCENT_ALT))
        };
        Row::new([
            Cell::from(b.id.to_string()),
            sep(),
            Cell::from(b.name.clone()),
            sep(),
            Cell::from(b.assessments.to_string()),
            sep(),
            Cell::from(b.students.to_string()),
            sep(),
            Cell::from(b.created.clone()),
            sep(),
            status_cell,
        ])
    });
    let table = Table::new(
        rows,
        [
            Constraint::Length(4),
            Constraint::Length(3),
            Constraint::Min(14),
            Constraint::Length(3),
            Constraint::Length(6),
            Constraint::Length(3),
            Constraint::Length(8),
            Constraint::Length(3),
            Constraint::Length(19),
            Constraint::Length(3),
            Constraint::Length(12),
        ],
    )
    .column_spacing(0)
    .header(header)
    .row_highlight_style(Style::new().fg(Color::Black).bg(ACCENT).bold())
    .highlight_symbol("▶ ")
    .block(block);
    f.render_stateful_widget(table, area, &mut app.list_state);
}

fn draw_batch(f: &mut Frame, area: Rect, app: &mut App) {
    let Some(hub) = app.batch_hub.as_mut() else { return };
    let [sum_area, list_area] = Layout::vertical([Constraint::Length(4), Constraint::Min(6)]).areas(area);

    let sum_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(GRID_LINE))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(" 📚 Batch · {} ", hub.group.name),
            Style::new().fg(ACCENT).bold(),
        ));
    let sum_inner = sum_block.inner(sum_area);
    f.render_widget(sum_block, sum_area);

    let roster_txt = if hub.roster_count > 0 {
        format!("✅ {} imported", hub.roster_count)
    } else {
        "— (press i to import)".into()
    };
    let pass_txt = hub
        .group
        .pass_marks
        .map(|p| format!("≥ {}", db::fmt(p)))
        .unwrap_or_else(|| "off".into());
    f.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                Span::styled("Assessments : ", Style::new().fg(MUTED)),
                Span::styled(hub.assessments.len().to_string(), Style::new().fg(ACCENT).bold()),
                Span::styled("   Students: ", Style::new().fg(MUTED)),
                Span::styled(hub.group.students.to_string(), Style::new().fg(Color::White).bold()),
                Span::styled("   Shared Roster: ", Style::new().fg(MUTED)),
                Span::styled(
                    roster_txt,
                    Style::new().fg(if hub.roster_count > 0 { PASS_FG } else { MUTED }),
                ),
            ]),
            Line::from(vec![
                Span::styled("Pending     : ", Style::new().fg(MUTED)),
                Span::styled(
                    hub.group.missing.to_string(),
                    Style::new().fg(if hub.group.missing > 0 { ACCENT_ALT } else { PASS_FG }).bold(),
                ),
                Span::styled("   Consolidated Pass: ", Style::new().fg(MUTED)),
                Span::styled(pass_txt, Style::new().fg(Color::White)),
                Span::styled("   CO Target: ", Style::new().fg(MUTED)),
                Span::styled(format!("≥ {}%", db::fmt(hub.group.co_target)), Style::new().fg(ACCENT_ALT)),
            ]),
        ]),
        sum_inner,
    );

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT))
        .padding(Padding::horizontal(1))
        .title(Span::styled(" 📝 Assessments (Practicals, Mid Sem, End Sem, ...) ", Style::new().fg(ACCENT).bold()));

    if hub.assessments.is_empty() {
        f.render_widget(
            Paragraph::new("No assessments in this batch yet. Press n to add one (Mid Sem, Practicals, End Sem).")
                .style(Style::new().fg(MUTED))
                .alignment(Alignment::Center)
                .block(block),
            list_area,
        );
        return;
    }

    let sep = || Cell::from(" │ ").style(Style::new().fg(GRID_LINE));
    let header = Row::new([
        Cell::from("ID"),
        sep(),
        Cell::from("Assessment"),
        sep(),
        Cell::from("Qs"),
        sep(),
        Cell::from("Per-Q Max"),
        sep(),
        Cell::from("Weight"),
        sep(),
        Cell::from("COs"),
        sep(),
        Cell::from("Status"),
    ])
    .style(Style::new().fg(ACCENT).bg(HDR_BG).bold())
    .bottom_margin(1);

    let rows = hub.assessments.iter().map(|a| {
        let raw_max = a.raw_max_total();
        let per_q_str = if a.max_marks.iter().all(|m| m.is_none()) {
            "—".into()
        } else {
            let parts: Vec<String> = a
                .max_marks
                .iter()
                .map(|m| m.map(db::fmt).unwrap_or_else(|| "—".into()))
                .collect();
            let joined = parts.join(", ");
            match raw_max {
                Some(tot) => fit_text(&format!("{joined} (={})", db::fmt(tot)), 18),
                None => fit_text(&joined, 18),
            }
        };
        let (wt_str, wt_style) = match (a.weight_marks, raw_max) {
            (Some(w), Some(_)) => (format!("→ {}", db::fmt(w)), Style::new().fg(ACCENT_ALT).bold()),
            (Some(_), None) => ("need max (m)".into(), Style::new().fg(FAIL_FG).bold()),
            (None, _) => ("raw".into(), Style::new().fg(MUTED)),
        };
        let co_count = a.co_map.iter().filter(|c| c.is_some()).count();
        let co_str = if co_count == 0 {
            "—".into()
        } else {
            format!("{co_count}/{}", a.questions)
        };
        let status_cell = if a.missing == 0 {
            Cell::from("✓ complete").style(Style::new().fg(PASS_FG))
        } else {
            Cell::from(format!("• {} empty", a.missing)).style(Style::new().fg(ACCENT_ALT))
        };
        Row::new([
            Cell::from(a.id.to_string()),
            sep(),
            Cell::from(a.exam_name.clone()).style(Style::new().bold()),
            sep(),
            Cell::from(a.questions.to_string()),
            sep(),
            Cell::from(per_q_str),
            sep(),
            Cell::from(wt_str).style(wt_style),
            sep(),
            Cell::from(co_str),
            sep(),
            status_cell,
        ])
    });

    let table = Table::new(
        rows,
        [
            Constraint::Length(4),
            Constraint::Length(3),
            Constraint::Min(18),
            Constraint::Length(3),
            Constraint::Length(4),
            Constraint::Length(3),
            Constraint::Length(18),
            Constraint::Length(3),
            Constraint::Length(12),
            Constraint::Length(3),
            Constraint::Length(6),
            Constraint::Length(3),
            Constraint::Length(12),
        ],
    )
    .column_spacing(0)
    .header(header)
    .row_highlight_style(Style::new().fg(Color::Black).bg(ACCENT).bold())
    .highlight_symbol("▶ ")
    .block(block);
    f.render_stateful_widget(table, list_area, &mut hub.table_state);
}

fn draw_consolidated(f: &mut Frame, area: Rect, app: &mut App) {
    let Some(cs) = app.consolidated.as_mut() else { return };
    let [sum_area, table_area] = Layout::vertical([Constraint::Length(4), Constraint::Min(6)]).areas(area);

    let total_students = cs.rows.len();
    let mut graded_scores = Vec::new();
    let mut absent_n = 0usize;
    let mut fail_n = 0usize;
    for (ri, r) in cs.rows.iter().enumerate() {
        if r.all_absent {
            absent_n += 1;
        } else if r.has_any {
            graded_scores.push(r.grand_total);
            if cs.is_below_pass(ri) {
                fail_n += 1;
            }
        }
    }
    let graded = graded_scores.len();
    let pass_n = graded.saturating_sub(fail_n);
    let avg_str = if graded_scores.is_empty() {
        "—".into()
    } else {
        format!("{:.1}", graded_scores.iter().sum::<f64>() / graded_scores.len() as f64)
    };
    let grand_max_str = cs
        .grand_max()
        .map(|m| format!("/ {}", db::fmt(m)))
        .unwrap_or_default();

    let sum_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(GRID_LINE))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(" 📊 Consolidated · {} ", cs.group.name),
            Style::new().fg(ACCENT).bold(),
        ));
    let sum_inner = sum_block.inner(sum_area);
    f.render_widget(sum_block, sum_area);

    let [sl, sr] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(36)]).areas(sum_inner);
    let pass_line = if let Some(p) = cs.group.pass_marks {
        Line::from(vec![
            Span::styled("Pass : ", Style::new().fg(MUTED)),
            Span::styled(pass_n.to_string(), Style::new().fg(PASS_FG).bold()),
            Span::styled(format!(" (≥{})  Fail: ", db::fmt(p)), Style::new().fg(MUTED)),
            Span::styled(
                fail_n.to_string(),
                Style::new().fg(if fail_n > 0 { FAIL_FG } else { MUTED }).bold(),
            ),
        ])
        .alignment(Alignment::Right)
    } else {
        Line::styled("Pass : off (press p)", Style::new().fg(MUTED)).alignment(Alignment::Right)
    };
    f.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                Span::styled("Students : ", Style::new().fg(MUTED)),
                Span::styled(total_students.to_string(), Style::new().fg(Color::White).bold()),
                Span::styled("   Graded: ", Style::new().fg(MUTED)),
                Span::styled(graded.to_string(), Style::new().fg(PASS_FG).bold()),
                Span::styled("   All-Absent: ", Style::new().fg(MUTED)),
                Span::styled(absent_n.to_string(), Style::new().fg(if absent_n > 0 { ABSENT_FG } else { MUTED })),
            ]),
            Line::from(vec![
                Span::styled("Average  : ", Style::new().fg(MUTED)),
                Span::styled(format!("{avg_str} {grand_max_str}"), Style::new().fg(ACCENT_ALT).bold()),
                if cs.unscaled_weights {
                    Span::styled("   ! Set max marks on weighted exams to scale", Style::new().fg(FAIL_FG).bold())
                } else {
                    Span::styled(format!("   Exams: {}", cs.assessments.len()), Style::new().fg(MUTED))
                },
            ]),
        ]),
        sl,
    );
    f.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                Span::styled("Row : ", Style::new().fg(MUTED)),
                Span::styled(
                    format!("{}/{}", if cs.order.is_empty() { 0 } else { cs.row + 1 }, total_students),
                    Style::new().fg(ACCENT).bold(),
                ),
            ])
            .alignment(Alignment::Right),
            pass_line,
        ]),
        sr,
    );

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT))
        .padding(Padding::horizontal(1))
        .title(Span::styled(" 📋 Combined Assessment Totals ", Style::new().fg(ACCENT).bold()));

    if cs.order.is_empty() || cs.assessments.is_empty() {
        f.render_widget(
            Paragraph::new("No student marks to consolidate yet.")
                .style(Style::new().fg(MUTED))
                .alignment(Alignment::Center)
                .block(block),
            table_area,
        );
        return;
    }

    let vsep = || Cell::from(" │ ").style(Style::new().fg(GRID_LINE));
    let right = |s: String, style: Style| Cell::new(Line::from(s).right_aligned()).style(style);
    let arrow = |d: SortDir| if d == SortDir::Asc { "▲" } else { "▼" };

    let roll_hdr = match cs.sort {
        Some(SortOrder { field: SortField::Roll, dir }) => format!("Roll {}", arrow(dir)),
        _ => "Roll".into(),
    };
    let tot_hdr = match (cs.grand_max(), cs.sort) {
        (Some(gm), Some(SortOrder { field: SortField::Total, dir })) => format!("Grand (/{}) {}", db::fmt(gm), arrow(dir)),
        (Some(gm), _) => format!("Grand (/{})", db::fmt(gm)),
        (None, Some(SortOrder { field: SortField::Total, dir })) => format!("Grand {}", arrow(dir)),
        (None, _) => "Grand".into(),
    };

    let n_exams = cs.assessments.len();
    let idx_w = 3u16;
    let prn_w = 10u16;
    let name_w = 15u16;
    let roll_w = 10u16;
    let col_w = 13u16;
    let grand_w = 13u16;
    let status_w = 7u16;
    let fixed_w = idx_w + 3 + if cs.has_roster { prn_w + 3 + name_w + 3 } else { 0 } + roll_w + 3 + grand_w + 3 + status_w + 4;
    let avail = table_area.width.saturating_sub(fixed_w);
    let n_vis = ((avail / (col_w + 3)) as usize).clamp(1, n_exams);
    cs.col_off = cs.col_off.min(n_exams - n_vis);
    let off = cs.col_off;

    let mut hdr_cells = vec![right("#".into(), Style::new().fg(MUTED))];
    if cs.has_roster {
        hdr_cells.extend([vsep(), Cell::from("PRN"), vsep(), Cell::from("Name")]);
    }
    hdr_cells.extend([vsep(), Cell::from(roll_hdr)]);
    for i in 0..n_vis {
        let ai = off + i;
        let a = &cs.assessments[ai];
        let has_l = i == 0 && off > 0;
        let has_r = i + 1 == n_vis && off + n_vis < n_exams;
        let max_chars = (col_w as usize)
            .saturating_sub(if has_l { 2 } else { 0 } + if has_r { 2 } else { 0 });
        let raw_lbl = match a.effective_max() {
            Some(m) => {
                let suffix = format!(" (/{})", db::fmt(m));
                let name_budget = max_chars.saturating_sub(suffix.chars().count()).max(3);
                format!("{}{}", fit_text(&a.exam_name, name_budget), suffix)
            }
            None => fit_text(&a.exam_name, max_chars),
        };
        let mut lbl = fit_text(&raw_lbl, max_chars);
        if has_l {
            lbl = format!("◀ {lbl}");
        }
        if has_r {
            lbl = format!("{lbl} ▶");
        }
        hdr_cells.push(vsep());
        hdr_cells.push(right(lbl, Style::default()));
    }
    hdr_cells.extend([
        vsep(),
        right(tot_hdr, Style::default()),
        vsep(),
        Cell::from("Status"),
    ]);
    let header = Row::new(hdr_cells)
        .style(Style::new().fg(ACCENT).bg(HDR_BG).bold())
        .bottom_margin(1);

    let rows: Vec<Row> = cs
        .order
        .iter()
        .enumerate()
        .map(|(di, &ri)| {
            let r = &cs.rows[ri];
            let selected = di == cs.row;
            let idx_style = if selected { Style::new().fg(ACCENT).bold() } else { Style::new().fg(MUTED) };
            let mut cells = vec![right((di + 1).to_string(), idx_style)];
            if cs.has_roster {
                cells.extend([
                    vsep(),
                    Cell::from(if r.prn.is_empty() { "—".into() } else { fit_text(&r.prn, prn_w as usize) }),
                    vsep(),
                    Cell::from(if r.name.is_empty() { "—".into() } else { fit_text(&r.name, name_w as usize) }),
                ]);
            }
            cells.extend([
                vsep(),
                Cell::from(if r.roll_number.trim().is_empty() {
                    "—".into()
                } else {
                    fit_text(&r.roll_number, roll_w as usize)
                }),
            ]);
            for i in 0..n_vis {
                let c = &r.cells[off + i];
                let (txt, st) = if c.absent {
                    ("A".into(), Style::new().fg(ABSENT_FG).bold())
                } else if c.pending {
                    ("—".into(), Style::new().fg(MUTED))
                } else {
                    (db::fmt((c.scaled * 100.0).round() / 100.0), Style::new().fg(Color::White))
                };
                cells.push(vsep());
                cells.push(right(txt, st));
            }
            let (tot_txt, tot_st) = if r.all_absent {
                ("A".into(), Style::new().fg(ABSENT_FG).bold())
            } else if !r.has_any {
                ("—".into(), Style::new().fg(MUTED))
            } else if cs.is_below_pass(ri) {
                (db::fmt((r.grand_total * 100.0).round() / 100.0), Style::new().fg(FAIL_FG).bold())
            } else {
                (db::fmt((r.grand_total * 100.0).round() / 100.0), Style::new().fg(PASS_FG).bold())
            };
            let (st_txt, st_style) = if r.all_absent {
                ("Absent", Style::new().fg(ABSENT_FG).bold())
            } else if cs.is_below_pass(ri) {
                ("Below", Style::new().fg(FAIL_FG).bold())
            } else if cs.group.pass_marks.is_some() && r.has_any {
                ("Pass", Style::new().fg(PASS_FG))
            } else if r.has_any {
                ("Marked", Style::new().fg(Color::White))
            } else {
                ("Pending", Style::new().fg(MUTED))
            };
            cells.extend([
                vsep(),
                right(tot_txt, tot_st),
                vsep(),
                Cell::from(st_txt).style(st_style),
            ]);
            let row = Row::new(cells);
            if selected {
                row.style(Style::new().bg(SEL_ROW_BG))
            } else if di % 2 == 1 {
                row.style(Style::new().bg(ZEBRA_BG))
            } else {
                row
            }
        })
        .collect();

    let mut widths = vec![Constraint::Length(idx_w)];
    if cs.has_roster {
        widths.extend([
            Constraint::Length(3),
            Constraint::Length(prn_w),
            Constraint::Length(3),
            Constraint::Length(name_w),
        ]);
    }
    widths.extend([Constraint::Length(3), Constraint::Length(roll_w)]);
    for _ in 0..n_vis {
        widths.extend([Constraint::Length(3), Constraint::Length(col_w)]);
    }
    widths.extend([
        Constraint::Length(3),
        Constraint::Length(grand_w),
        Constraint::Length(3),
        Constraint::Length(status_w),
    ]);

    let table = Table::new(rows, widths).column_spacing(0).header(header).block(block);
    f.render_stateful_widget(table, table_area, &mut cs.table_state);
}

struct ViewStats {
    total: usize,
    marked: usize,
    absent: usize,
    pending: usize,
    avg: Option<f64>,
    high: Option<f64>,
    low: Option<f64>,
    pass_count: usize,
    fail_count: usize,
}

impl ViewStats {
    fn from_grid(g: &Grid) -> Self {
        let total = g.cells.len();
        let mut absent = 0usize;
        let mut pending = 0usize;
        let mut scores = Vec::new();
        let mut fail_count = 0usize;
        for ri in 0..total {
            if g.is_absent(ri) {
                absent += 1;
            } else if !g.has_any_mark(ri) {
                pending += 1;
            } else {
                let t = g.row_total(ri);
                scores.push(t);
                if g.is_below_pass(ri) {
                    fail_count += 1;
                }
            }
        }
        let marked = scores.len();
        let avg = (!scores.is_empty()).then(|| scores.iter().sum::<f64>() / scores.len() as f64);
        let high = scores.iter().copied().reduce(f64::max);
        let low = scores.iter().copied().reduce(f64::min);
        let pass_count = marked.saturating_sub(fail_count);
        ViewStats { total, marked, absent, pending, avg, high, low, pass_count, fail_count }
    }
}

fn draw_view_overview(f: &mut Frame, area: Rect, g: &Grid) {
    let st = ViewStats::from_grid(g);
    let col_label = if g.col == 0 { "Roll".to_string() } else { format!("Q{}", g.col) };
    let row_pos = if g.order.is_empty() { 0 } else { g.row + 1 };

    let fmt_opt = |v: Option<f64>| v.map(db::fmt).unwrap_or_else(|| "—".into());
    let avg_str = st.avg.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into());

    let c1_top = Line::from(vec![
        Span::styled("Students : ", Style::new().fg(MUTED)),
        Span::styled(st.total.to_string(), Style::new().fg(Color::White).bold()),
    ]);
    let c1_bot = Line::from(vec![
        Span::styled("Average  : ", Style::new().fg(MUTED)),
        Span::styled(avg_str, Style::new().fg(Color::White).bold()),
    ]);

    let c2_top = Line::from(vec![
        Span::styled("Marked : ", Style::new().fg(MUTED)),
        Span::styled(st.marked.to_string(), Style::new().fg(PASS_FG).bold()),
    ]);
    let c2_bot = Line::from(vec![
        Span::styled("High   : ", Style::new().fg(MUTED)),
        Span::styled(fmt_opt(st.high), Style::new().fg(PASS_FG).bold()),
    ]);

    let c3_top = if st.pending > 0 {
        Line::from(vec![
            Span::styled("Absent  : ", Style::new().fg(MUTED)),
            Span::styled(
                st.absent.to_string(),
                Style::new().fg(if st.absent > 0 { ABSENT_FG } else { MUTED }).bold(),
            ),
            Span::styled("  Pend: ", Style::new().fg(MUTED)),
            Span::styled(st.pending.to_string(), Style::new().fg(ACCENT_ALT).bold()),
        ])
    } else {
        Line::from(vec![
            Span::styled("Absent : ", Style::new().fg(MUTED)),
            Span::styled(
                st.absent.to_string(),
                Style::new().fg(if st.absent > 0 { ABSENT_FG } else { MUTED }).bold(),
            ),
        ])
    };
    let c3_bot = Line::from(vec![
        Span::styled("Low    : ", Style::new().fg(MUTED)),
        Span::styled(fmt_opt(st.low), Style::new().fg(ACCENT).bold()),
    ]);

    let c4_top = Line::from(vec![
        Span::styled("Cursor : ", Style::new().fg(MUTED)),
        Span::styled(format!("{row_pos}/{} · {col_label}", st.total), Style::new().fg(ACCENT).bold()),
    ])
    .alignment(Alignment::Right);
    let c4_bot = if let Some(p) = g.pass_marks {
        Line::from(vec![
            Span::styled("Pass   : ", Style::new().fg(MUTED)),
            Span::styled(st.pass_count.to_string(), Style::new().fg(PASS_FG).bold()),
            Span::styled(format!(" (≥{})  Fail: ", db::fmt(p)), Style::new().fg(MUTED)),
            Span::styled(
                st.fail_count.to_string(),
                Style::new().fg(if st.fail_count > 0 { FAIL_FG } else { MUTED }).bold(),
            ),
        ])
        .alignment(Alignment::Right)
    } else {
        Line::styled("Pass   : off (press p)", Style::new().fg(MUTED)).alignment(Alignment::Right)
    };

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(GRID_LINE))
        .padding(Padding::horizontal(1))
        .title(Span::styled(" 📊 Overview ", Style::new().fg(ACCENT).bold()));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let [col1, col2, col3, col4] = Layout::horizontal([
        Constraint::Length(18),
        Constraint::Length(15),
        Constraint::Length(20),
        Constraint::Fill(1),
    ])
    .areas(inner);

    f.render_widget(Paragraph::new(vec![c1_top, c1_bot]), col1);
    f.render_widget(Paragraph::new(vec![c2_top, c2_bot]), col2);
    f.render_widget(Paragraph::new(vec![c3_top, c3_bot]), col3);
    f.render_widget(Paragraph::new(vec![c4_top, c4_bot]), col4);
}

fn fit_text(s: &str, max_chars: usize) -> String {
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

fn draw_grid(f: &mut Frame, area: Rect, g: &mut Grid, editing: bool) {
    let (overview_area, table_area) = if !editing && area.height >= 12 {
        let [ov, tb] = Layout::vertical([Constraint::Length(4), Constraint::Min(5)]).areas(area);
        (Some(ov), tb)
    } else {
        (None, area)
    };
    if let Some(ov) = overview_area {
        draw_view_overview(f, ov, g);
    }

    let nq = g.nq;
    let show_roster = !editing && g.has_roster();
    let idx_w = (g.cells.len().max(1).to_string().len().max(2)) as u16;
    let prn_w = if show_roster {
        g.students
            .values()
            .map(|s| s.prn.chars().count())
            .max()
            .unwrap_or(0)
            .clamp(6, 16) as u16
    } else {
        0
    };
    let max_name_len = if show_roster {
        g.students.values().map(|s| s.name.chars().count()).max().unwrap_or(0)
    } else {
        0
    };
    let base_name_w = if show_roster { max_name_len.clamp(10, 22) as u16 } else { 0 };
    let roll_min = if matches!(g.sort, Some(SortOrder { field: SortField::Roll, .. })) { 13 } else { 11 };
    let roll_w = g.cells.iter().map(|r| r[0].chars().count()).max().unwrap_or(0).clamp(roll_min, 22) as u16;
    let arrow = |d| match d {
        SortDir::Asc => "▲",
        SortDir::Desc => "▼",
    };
    let total_max: Option<f64> = (0..nq)
        .map(|q| g.max_for(q))
        .collect::<Option<Vec<_>>>()
        .map(|v| v.into_iter().sum());
    let total_hdr = match (total_max, g.sort) {
        (Some(tm), Some(SortOrder { field: SortField::Total, dir })) if !editing => {
            format!("Total (/{}) {}", db::fmt(tm), arrow(dir))
        }
        (Some(tm), _) => format!("Total (/{})", db::fmt(tm)),
        (None, Some(SortOrder { field: SortField::Total, dir })) if !editing => format!("Total {}", arrow(dir)),
        (None, _) => "Total".into(),
    };
    fn q_hdr_text(g: &Grid, q: usize) -> String {
        match (g.co_for(q), g.max_for(q)) {
            (Some(co), Some(m)) => format!("Q{} {co} (/{})", q + 1, db::fmt(m)),
            (Some(co), None) => format!("Q{} {co}", q + 1),
            (None, Some(m)) => format!("Q{} (/{})", q + 1, db::fmt(m)),
            (None, None) => format!("Q{}", q + 1),
        }
    }
    let (mark_w, total_w) = {
        let mw = if g.has_max_marks() || g.has_cos() {
            (0..nq)
                .map(|q| q_hdr_text(g, q).chars().count())
                .max()
                .unwrap_or(7)
                .clamp(9, 15) as u16
        } else {
            7u16
        };
        let tw = total_hdr.chars().count().clamp(8, 16) as u16;
        (mw, tw)
    };
    // Separator column " │ " = 3, left border "│ " = 2, right border " │" = 2.
    let inner_w = table_area.width.saturating_sub(3);
    let base_roster_w = if show_roster { prn_w + 3 + base_name_w + 3 } else { 0 };
    let base_fixed_w = 2 + idx_w + 3 + base_roster_w + roll_w + 3 + total_w + 2;
    let avail = inner_w.saturating_sub(base_fixed_w);
    let n_vis = ((avail / (mark_w + 3)) as usize).clamp(1, nq);
    let name_w = if show_roster && n_vis == nq {
        let used = base_fixed_w + (n_vis as u16) * (mark_w + 3);
        let spare = inner_w.saturating_sub(used);
        (base_name_w + spare).min(max_name_len.max(10) as u16)
    } else {
        base_name_w
    };

    // Keep the selected question column on screen.
    if g.col >= 1 {
        let sc = g.col - 1;
        if sc < g.col_off {
            g.col_off = sc;
        } else if sc >= g.col_off + n_vis {
            g.col_off = sc + 1 - n_vis;
        }
    }
    g.col_off = g.col_off.min(nq - n_vis);
    let off = g.col_off;

    let hl = Style::new().fg(Color::Black).bg(if editing { EDIT_ACCENT } else { ACCENT }).bold();
    let right = |s: String, style: Style| Cell::new(Line::from(s).right_aligned()).style(style);
    let vsep = || Cell::from(" │ ").style(Style::new().fg(GRID_LINE));
    let lborder = || Cell::from("│").style(Style::new().fg(GRID_LINE).bg(Color::Reset));
    let lpad = || Cell::from(" ");
    let rpad = || Cell::from(" ");
    let rborder = || Cell::from("│").style(Style::new().fg(GRID_LINE).bg(Color::Reset));

    let roll_hdr = match g.sort {
        Some(SortOrder { field: SortField::Roll, dir }) if !editing => format!("Roll Number {}", arrow(dir)),
        _ => "Roll Number".into(),
    };

    let mut header_cells = vec![
        lborder(),
        lpad(),
        right("#".into(), Style::new().fg(MUTED)),
    ];
    if show_roster {
        header_cells.push(vsep());
        header_cells.push(Cell::from("PRN"));
        header_cells.push(vsep());
        header_cells.push(Cell::from("Name"));
    }
    header_cells.push(vsep());
    header_cells.push(Cell::from(roll_hdr));
    for i in 0..n_vis {
        let q = off + i;
        let mut t = q_hdr_text(g, q);
        if i == 0 && off > 0 {
            t = format!("◀ {t}");
        }
        if i == n_vis - 1 && off + n_vis < nq {
            t = format!("{t} ▶");
        }
        header_cells.push(vsep());
        header_cells.push(right(t, Style::default()));
    }
    header_cells.push(vsep());
    header_cells.push(right(total_hdr, Style::default()));
    header_cells.push(rpad());
    header_cells.push(rborder());
    let header = Row::new(header_cells).style(Style::new().fg(ACCENT).bg(HDR_BG).bold());

    let hline_cells = |left: &str, mid: &str, right_end: &str| -> Vec<Cell<'static>> {
        let line_style = Style::new().fg(GRID_LINE);
        let seg = |w: u16| Cell::from("─".repeat(w as usize)).style(line_style);
        let junc = || Cell::from(mid.to_string()).style(line_style);
        let mut c = vec![
            Cell::from(left.to_string()).style(line_style),
            Cell::from("─").style(line_style),
            seg(idx_w),
        ];
        if show_roster {
            c.push(junc());
            c.push(seg(prn_w));
            c.push(junc());
            c.push(seg(name_w));
        }
        c.push(junc());
        c.push(seg(roll_w));
        for _ in 0..n_vis {
            c.push(junc());
            c.push(seg(mark_w));
        }
        c.push(junc());
        c.push(seg(total_w));
        c.push(Cell::from("─").style(line_style));
        c.push(Cell::from(right_end.to_string()).style(line_style));
        c
    };

    let show_avg = !editing && table_area.height >= 9 && !g.order.is_empty();

    let mut rows: Vec<Row> = Vec::with_capacity(g.order.len() * 2 + 2);
    rows.push(Row::new(hline_cells("├", "─┼─", "┤")));

    for (di, &ri) in g.order.iter().enumerate() {
        let r = &g.cells[ri];
        let cell_text = |ci: usize| {
            let mut t = r[ci].clone();
            if editing && di == g.row && ci == g.col {
                t.push('▏');
            } else if !editing && t.trim().is_empty() {
                t = if ci == 0 { "—".into() } else { "·".into() };
            }
            t
        };
        let dup = g.duplicate_of(ri).is_some();
        let style_for = |ci: usize| {
            let selected = di == g.row && ci == g.col;
            let invalid = (ci == 0 && dup) || (ci >= 1 && g.is_over_max(ri, ci - 1));
            match (selected, invalid) {
                (true, true) => Style::new().fg(Color::White).bg(FAIL_FG).bold(),
                (true, false) => hl,
                (false, true) => Style::new().fg(FAIL_FG).bold(),
                (false, false) if ci >= 1 && r[ci] == ABSENT => Style::new().fg(ABSENT_FG).bold(),
                (false, false) if !editing && r[ci].trim().is_empty() => Style::new().fg(MUTED),
                _ => Style::default(),
            }
        };
        let idx_style = if di == g.row {
            Style::new().fg(ACCENT).bold()
        } else {
            Style::new().fg(MUTED)
        };
        let mut cells = vec![
            lborder(),
            lpad(),
            right((di + 1).to_string(), idx_style),
        ];
        if show_roster {
            let st = g.student_for(ri);
            let (prn_txt, prn_style) = match st.filter(|s| !s.prn.is_empty()) {
                Some(s) => (fit_text(&s.prn, prn_w as usize), Style::default()),
                None => ("—".into(), Style::new().fg(MUTED)),
            };
            let (name_txt, name_style) = match st.filter(|s| !s.name.is_empty()) {
                Some(s) => (fit_text(&s.name, name_w as usize), Style::default()),
                None => ("—".into(), Style::new().fg(MUTED)),
            };
            cells.push(vsep());
            cells.push(Cell::new(prn_txt).style(prn_style));
            cells.push(vsep());
            cells.push(Cell::new(name_txt).style(name_style));
        }
        cells.push(vsep());
        cells.push(Cell::new(cell_text(0)).style(style_for(0)));
        for i in 0..n_vis {
            let ci = 1 + off + i;
            cells.push(vsep());
            cells.push(right(cell_text(ci), style_for(ci)));
        }
        cells.push(vsep());
        if g.is_absent(ri) {
            cells.push(right("Absent".into(), Style::new().fg(ABSENT_FG).bold()));
        } else {
            let total_style = if g.is_below_pass(ri) {
                Style::new().fg(FAIL_FG).bold()
            } else {
                Style::new().fg(PASS_FG)
            };
            cells.push(right(db::fmt(g.row_total(ri)), total_style));
        }
        cells.push(rpad());
        cells.push(rborder());
        let row = Row::new(cells);
        let row = if di == g.row {
            row.style(Style::new().bg(SEL_ROW_BG))
        } else if di % 2 == 1 {
            row.style(Style::new().bg(ZEBRA_BG))
        } else {
            row
        };
        rows.push(row);
        if di + 1 < g.order.len() {
            rows.push(Row::new(hline_cells("├", "─┼─", "┤")));
        } else if !show_avg {
            rows.push(Row::new(hline_cells("└", "─┴─", "┘")));
        }
    }

    let mut widths = vec![
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(idx_w),
    ];
    if show_roster {
        widths.push(Constraint::Length(3));
        widths.push(Constraint::Length(prn_w));
        widths.push(Constraint::Length(3));
        widths.push(Constraint::Length(name_w));
    }
    widths.push(Constraint::Length(3));
    widths.push(Constraint::Length(roll_w));
    for _ in 0..n_vis {
        widths.push(Constraint::Length(3));
        widths.push(Constraint::Length(mark_w));
    }
    widths.push(Constraint::Length(3));
    widths.push(Constraint::Length(total_w));
    widths.push(Constraint::Length(1));
    widths.push(Constraint::Length(1));

    let grid_w: u16 = widths
        .iter()
        .map(|w| match *w {
            Constraint::Length(n) => n,
            _ => 0,
        })
        .sum();

    let [title_rect, grid_outer] = Layout::vertical([Constraint::Length(1), Constraint::Min(4)]).areas(table_area);

    let [grid_rect] = Layout::horizontal([Constraint::Length(grid_w.min(grid_outer.width.saturating_sub(2)))])
        .flex(Flex::Center)
        .areas(grid_outer);
    let aligned_title_rect = Rect::new(grid_rect.x, title_rect.y, grid_rect.width, 1);

    let mode = if editing { "📝 EDIT" } else { "👀 VIEW" };
    let mode_style = Style::new()
        .fg(Color::Black)
        .bg(if editing { EDIT_ACCENT } else { ACCENT })
        .bold();
    let title_batch = if g.exam_name.is_empty() {
        g.name.clone()
    } else {
        format!("{} · {}", g.name, g.exam_name)
    };
    let mut title_spans = vec![
        Span::styled(format!(" {} ", mode), mode_style),
        Span::raw("  "),
        Span::styled(title_batch, Style::new().fg(Color::White).bold()),
        Span::styled(format!("  {}×{}Q", g.cells.len(), g.nq), Style::new().fg(MUTED)),
    ];
    if let Some(w) = g.weight_marks {
        title_spans.push(Span::styled(format!("  scale→{}", db::fmt(w)), Style::new().fg(ACCENT_ALT)));
    }
    if editing {
        title_spans.push(Span::styled("  autosaved", Style::new().fg(PASS_FG)));
    }
    if let Some(p) = g.pass_marks {
        title_spans.push(Span::styled(format!("  pass ≥ {}", db::fmt(p)), Style::new().fg(MUTED)));
    }
    if show_roster {
        title_spans.push(Span::styled(format!("  {} in roster", g.students.len()), Style::new().fg(ACCENT)));
    }
    let mapped_cos = (0..g.nq).filter(|&q| g.co_for(q).is_some()).count();
    if mapped_cos > 0 {
        title_spans.push(Span::styled(format!("  {mapped_cos}/{nq} COs"), Style::new().fg(PASS_FG)));
    }
    let sort_label = match g.sort {
        Some(SortOrder { field: SortField::Roll, dir: SortDir::Asc }) if !editing => Some("Roll ↑"),
        Some(SortOrder { field: SortField::Roll, dir: SortDir::Desc }) if !editing => Some("Roll ↓"),
        Some(SortOrder { field: SortField::Total, dir: SortDir::Asc }) if !editing => Some("Total ↑"),
        Some(SortOrder { field: SortField::Total, dir: SortDir::Desc }) if !editing => Some("Total ↓"),
        _ => None,
    };
    if let Some(sl) = sort_label {
        title_spans.push(Span::styled(format!("  sort: {sl}"), Style::new().fg(ACCENT_ALT)));
    }
    f.render_widget(Paragraph::new(Line::from(title_spans)), aligned_title_rect);

    let top_line: String = {
        let mut s = String::from("┌─");
        s.push_str(&"─".repeat(idx_w as usize));
        if show_roster {
            s.push_str("─┬─");
            s.push_str(&"─".repeat(prn_w as usize));
            s.push_str("─┬─");
            s.push_str(&"─".repeat(name_w as usize));
        }
        s.push_str("─┬─");
        s.push_str(&"─".repeat(roll_w as usize));
        for _ in 0..n_vis {
            s.push_str("─┬─");
            s.push_str(&"─".repeat(mark_w as usize));
        }
        s.push_str("─┬─");
        s.push_str(&"─".repeat(total_w as usize));
        s.push_str("─┐");
        s
    };

    let (top_border_rect, body_grid_rect, avg_rect) = if show_avg {
        let max_body_h = grid_rect.height.saturating_sub(4);
        let natural_body_h = (1 + g.order.len() * 2).min(u16::MAX as usize) as u16;
        let body_h = natural_body_h.min(max_body_h).max(2);
        let [tb_top, tb_body, tb_avg] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(body_h),
            Constraint::Length(3),
        ])
        .areas(grid_rect);
        (tb_top, tb_body, Some(tb_avg))
    } else {
        let [tb_top, tb_body] = Layout::vertical([Constraint::Length(1), Constraint::Min(2)]).areas(grid_rect);
        (tb_top, tb_body, None)
    };

    f.render_widget(Paragraph::new(Line::styled(top_line, Style::new().fg(GRID_LINE))), top_border_rect);

    let table = Table::new(rows, widths.clone()).column_spacing(0).header(header);
    // Row 0 is the header separator line, so student `di` sits at row `1 + di * 2`.
    g.state.select(if g.order.is_empty() { None } else { Some(1 + g.row * 2) });
    f.render_stateful_widget(table, body_grid_rect, &mut g.state);

    if let Some(avg_area) = avg_rect {
        let fmt_avg = |v: Option<f64>| v.map(|x| format!("{x:.1}")).unwrap_or_else(|| "—".into());
        let mut avg_cells = vec![
            lborder(),
            lpad(),
            right(" ".into(), Style::new().fg(MUTED)),
        ];
        if show_roster {
            avg_cells.push(vsep());
            avg_cells.push(Cell::from(""));
            avg_cells.push(vsep());
            avg_cells.push(Cell::from(""));
        }
        avg_cells.push(vsep());
        avg_cells.push(Cell::from("Average").style(Style::new().fg(ACCENT_ALT).bold()));
        for i in 0..n_vis {
            let v = g.question_avg(off + i);
            let style = if v.is_some() { Style::new().fg(ACCENT_ALT).bold() } else { Style::new().fg(MUTED) };
            avg_cells.push(vsep());
            avg_cells.push(right(fmt_avg(v), style));
        }
        let tot_v = g.total_avg();
        let tot_style = if tot_v.is_some() { Style::new().fg(ACCENT).bold() } else { Style::new().fg(MUTED) };
        avg_cells.push(vsep());
        avg_cells.push(right(fmt_avg(tot_v), tot_style));
        avg_cells.push(rpad());
        avg_cells.push(rborder());

        let avg_rows = vec![
            Row::new(hline_cells("├", "─┼─", "┤")),
            Row::new(avg_cells).style(Style::new().bg(HDR_BG)),
            Row::new(hline_cells("└", "─┴─", "┘")),
        ];
        f.render_widget(Table::new(avg_rows, widths).column_spacing(0), avg_area);
    }

    let visible_rows = if show_avg {
        (body_grid_rect.height.saturating_sub(1) / 2) as usize
    } else {
        (body_grid_rect.height.saturating_sub(2) / 2) as usize
    };
    if g.order.len() > visible_rows && visible_rows > 0 && body_grid_rect.height > 1 {
        let mut sb_state = ScrollbarState::new(g.order.len()).position(g.row);
        let sb_x = (grid_rect.right() + 1).min(grid_outer.right().saturating_sub(1));
        let sb_rect = Rect::new(sb_x, body_grid_rect.y + 1, 1, body_grid_rect.height.saturating_sub(1));
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .thumb_style(Style::new().fg(ACCENT)),
            sb_rect,
            &mut sb_state,
        );
    }
}

fn draw_student(f: &mut Frame, area: Rect, app: &App) {
    let sv = &app.student_view;
    let card_w = 68u16.min(area.width);
    let show_lookup = sv.typing_lookup || sv.current().is_none();

    let card_area = if show_lookup {
        let [lookup_rect, rest] = Layout::vertical([Constraint::Length(3), Constraint::Min(5)])
            .areas(centered(area, card_w, area.height));
        let lookup_block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(ACCENT_ALT))
            .padding(Padding::horizontal(1))
            .title(Span::styled(" 🔍 Find Student ", Style::new().fg(ACCENT_ALT).bold()));
        let line = Line::from(vec![
            Span::styled("Roll / PRN / Name: ", Style::new().fg(MUTED)),
            Span::styled(format!("{}▏", sv.lookup), Style::new().fg(ACCENT_ALT).bold()),
        ]);
        f.render_widget(Paragraph::new(line).block(lookup_block), lookup_rect);
        rest
    } else {
        centered(area, card_w, area.height)
    };

    let Some(rec) = sv.current() else {
        let empty_block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(GRID_LINE))
            .padding(Padding::horizontal(1))
            .title(" 🎓 Student Marksheet ");
        let msg = if sv.records.is_empty() {
            "No saved student records yet. Create a batch first."
        } else {
            "Enter a student's Roll Number, PRN, or Name and press Enter to view only their marks."
        };
        f.render_widget(
            Paragraph::new(msg)
                .style(Style::new().fg(MUTED))
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true })
                .block(empty_block),
            centered(card_area, card_w, 5),
        );
        return;
    };

    let pos_label = if sv.matches.len() > 1 {
        format!(" · {}/{} ", sv.pos + 1, sv.matches.len())
    } else {
        " ".to_string()
    };
    let exam_tag = if rec.exam_name.is_empty() || rec.exam_name == db::DEFAULT_EXAM_NAME {
        String::new()
    } else {
        format!(" · {}", rec.exam_name)
    };
    let card_title = format!(" 🎓 Student Marksheet · {}{exam_tag}{pos_label}", rec.batch_name);
    let card_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT))
        .padding(Padding::horizontal(1))
        .title(card_title);

    let nq = rec.marks.len();
    let has_identity_extras = !rec.name.is_empty() || !rec.prn.is_empty();
    let info_h: u16 = if has_identity_extras { 3 } else { 2 };
    let desired_h = 2 + info_h + 1 + 1 + 2 + (nq as u16).max(1) + 2;
    let box_rect = centered(card_area, card_w, desired_h.min(card_area.height));
    let inner = card_block.inner(box_rect);
    f.render_widget(card_block, box_rect);

    if inner.height < 5 {
        return;
    }

    let [info_area, sep_area, q_area, total_area] = Layout::vertical([
        Constraint::Length(info_h),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(2),
    ])
    .areas(inner);

    let (status_txt, status_style) = if rec.absent {
        (" 🚫 ABSENT ", Style::new().fg(Color::Black).bg(ABSENT_FG).bold())
    } else if rec.is_below_pass() {
        (" ❌ BELOW PASS ", Style::new().fg(Color::White).bg(FAIL_FG).bold())
    } else if rec.is_passed() {
        (" ✅ PASS ", Style::new().fg(Color::Black).bg(PASS_FG).bold())
    } else if rec.has_marks {
        (" 📝 MARKED ", Style::new().fg(Color::Black).bg(ACCENT).bold())
    } else {
        (" ⏳ PENDING ", Style::new().fg(Color::White).bg(MUTED).bold())
    };

    let mut info_lines = Vec::new();
    let roll_disp = if rec.roll_number.trim().is_empty() { "—" } else { rec.roll_number.as_str() };
    if has_identity_extras {
        let name_disp = if rec.name.is_empty() { "—" } else { rec.name.as_str() };
        let prn_disp = if rec.prn.is_empty() { "—" } else { rec.prn.as_str() };
        info_lines.push(Line::from(vec![
            Span::styled("Name        : ", Style::new().fg(MUTED)),
            Span::styled(fit_text(name_disp, 32), Style::new().fg(Color::White).bold()),
            Span::raw("   "),
            Span::styled(status_txt, status_style),
        ]));
        info_lines.push(Line::from(vec![
            Span::styled("PRN         : ", Style::new().fg(MUTED)),
            Span::styled(prn_disp, Style::new().fg(ACCENT).bold()),
        ]));
        info_lines.push(Line::from(vec![
            Span::styled("Roll Number : ", Style::new().fg(MUTED)),
            Span::styled(roll_disp, Style::new().fg(Color::White).bold()),
        ]));
    } else {
        info_lines.push(Line::from(vec![
            Span::styled("Roll Number : ", Style::new().fg(MUTED)),
            Span::styled(roll_disp, Style::new().fg(Color::White).bold()),
            Span::raw("   "),
            Span::styled(status_txt, status_style),
        ]));
        info_lines.push(Line::from(vec![
            Span::styled("Batch       : ", Style::new().fg(MUTED)),
            Span::styled(rec.batch_name.as_str(), Style::new().fg(ACCENT)),
        ]));
    }
    f.render_widget(Paragraph::new(info_lines), info_area);

    f.render_widget(
        Paragraph::new(Line::styled("─".repeat(inner.width as usize), Style::new().fg(GRID_LINE))),
        sep_area,
    );

    // Question-wise marks breakdown table (scrollable when `nq` exceeds viewport).
    let vis_q = q_area.height.saturating_sub(2) as usize;
    let start = if nq <= vis_q || vis_q == 0 {
        0
    } else {
        sv.q_scroll.min(nq - vis_q)
    };
    let end = (start + vis_q).min(nq);

    let right = |s: String, style: Style| Cell::new(Line::from(s).right_aligned()).style(style);
    let vsep = || Cell::from(" │ ").style(Style::new().fg(GRID_LINE));
    let mut q_hdr = vec![Cell::from("Question"), vsep(), right("Marks".into(), Style::default())];
    let has_max = rec.max_marks.iter().any(|m| m.is_some());
    if has_max {
        q_hdr.push(vsep());
        q_hdr.push(right("Max".into(), Style::default()));
    }
    let q_header = Row::new(q_hdr).style(Style::new().fg(ACCENT).bg(HDR_BG).bold()).bottom_margin(1);

    let q_rows: Vec<Row> = (start..end)
        .map(|qi| {
            let mut label = match rec.co_map.get(qi).and_then(|c| c.as_deref()) {
                Some(co) => format!("Q{} · {co}", qi + 1),
                None => format!("Q{}", qi + 1),
            };
            if qi == start && start > 0 {
                label = format!("{label} ▲");
            } else if qi + 1 == end && end < nq {
                label = format!("{label} ▼");
            }
            let max_opt = rec.max_marks.get(qi).copied().flatten();
            let (m_str, m_style) = if rec.absent {
                ("A".into(), Style::new().fg(ABSENT_FG).bold())
            } else if let Some(v) = rec.marks.get(qi).copied().flatten() {
                let over = max_opt.is_some_and(|mx| v > mx);
                (
                    db::fmt(v),
                    if over { Style::new().fg(FAIL_FG).bold() } else { Style::new().fg(Color::White).bold() },
                )
            } else {
                ("—".into(), Style::new().fg(MUTED))
            };
            let mut cells = vec![Cell::from(label).style(Style::new().fg(ACCENT)), vsep(), right(m_str, m_style)];
            if has_max {
                let mx_str = max_opt.map(|m| format!("/ {}", db::fmt(m))).unwrap_or_else(|| "—".into());
                cells.push(vsep());
                cells.push(right(mx_str, Style::new().fg(MUTED)));
            }
            let row = Row::new(cells);
            if (qi - start) % 2 == 1 {
                row.style(Style::new().bg(ZEBRA_BG))
            } else {
                row
            }
        })
        .collect();

    let mut q_widths = vec![Constraint::Length(12), Constraint::Length(3), Constraint::Length(10)];
    if has_max {
        q_widths.push(Constraint::Length(3));
        q_widths.push(Constraint::Length(10));
    }
    q_widths.push(Constraint::Fill(1));
    f.render_widget(Table::new(q_rows, q_widths).column_spacing(0).header(q_header), q_area);

    // Total footer summary
    let total_max: Option<f64> = if !rec.max_marks.is_empty() {
        rec.max_marks.iter().copied().collect::<Option<Vec<_>>>().map(|v| v.into_iter().sum())
    } else {
        None
    };
    let (tot_val, tot_style) = if rec.absent {
        ("Absent".into(), Style::new().fg(ABSENT_FG).bold())
    } else if !rec.has_marks {
        ("—".into(), Style::new().fg(MUTED))
    } else {
        let base = match total_max {
            Some(tm) => format!("{} / {}", db::fmt(rec.total), db::fmt(tm)),
            None => db::fmt(rec.total),
        };
        let st = if rec.is_below_pass() {
            Style::new().fg(FAIL_FG).bold()
        } else {
            Style::new().fg(PASS_FG).bold()
        };
        (base, st)
    };
    let pass_note = rec
        .pass_marks
        .map(|p| format!("   (Pass ≥ {})", db::fmt(p)))
        .unwrap_or_default();
    let total_lines = vec![
        Line::styled("─".repeat(inner.width as usize), Style::new().fg(GRID_LINE)),
        Line::from(vec![
            Span::styled(" Total Marks : ", Style::new().fg(ACCENT).bold()),
            Span::styled(tot_val, tot_style),
            Span::styled(pass_note, Style::new().fg(MUTED)),
        ])
        .style(Style::new().bg(HDR_BG)),
    ];
    f.render_widget(Paragraph::new(total_lines), total_area);
}

fn draw_query(f: &mut Frame, area: Rect, app: &mut App) {
    let [filter_area, results_area] =
        Layout::vertical([Constraint::Length(5), Constraint::Min(6)]).areas(area);

    let q = &mut app.query;
    let filter_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT))
        .padding(Padding::horizontal(1))
        .title(Span::styled(" 🔍 Query Filters ", Style::new().fg(ACCENT).bold()));
    let filter_inner = filter_block.inner(filter_area);
    f.render_widget(filter_block, filter_area);

    let [f_row1, _, f_row2] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(filter_inner);

    let field_spans = |idx: usize, label: &str, val: String, is_text: bool| -> Vec<Span<'static>> {
        let focused = q.focus == idx;
        let lbl_style = if focused { Style::new().fg(ACCENT_ALT).bold() } else { Style::new().fg(MUTED) };
        let val_style = if focused {
            Style::new().fg(Color::Black).bg(ACCENT_ALT).bold()
        } else if val == "—" || val == "All" || val == "All batches" {
            Style::new().fg(Color::White)
        } else {
            Style::new().fg(ACCENT).bold()
        };
        let shown = if focused && is_text {
            format!(" {val}▏ ")
        } else if is_text {
            if val.is_empty() { " — ".into() } else { format!(" {val} ") }
        } else if focused {
            format!(" ◀ {val} ▶ ")
        } else {
            format!(" {val} ")
        };
        vec![Span::styled(format!("{label}: "), lbl_style), Span::styled(shown, val_style)]
    };

    let [c0, c1, c2] = Layout::horizontal([
        Constraint::Percentage(38),
        Constraint::Percentage(34),
        Constraint::Percentage(28),
    ])
    .areas(f_row1);
    let batch_txt = fit_text(&q.batch_label(), 20);
    f.render_widget(
        Paragraph::new(Line::from(field_spans(0, "Search", q.search.clone(), true))),
        c0,
    );
    f.render_widget(
        Paragraph::new(Line::from(field_spans(1, "Batch", batch_txt, false))),
        c1,
    );
    f.render_widget(
        Paragraph::new(Line::from(field_spans(2, "Status", q.status.label().into(), false))),
        c2,
    );

    let [d0, d1, d2] = Layout::horizontal([
        Constraint::Percentage(38),
        Constraint::Percentage(34),
        Constraint::Percentage(28),
    ])
    .areas(f_row2);
    f.render_widget(
        Paragraph::new(Line::from(field_spans(3, "Min total", q.min_total.clone(), true))),
        d0,
    );
    f.render_widget(
        Paragraph::new(Line::from(field_spans(4, "Max total", q.max_total.clone(), true))),
        d1,
    );
    f.render_widget(
        Paragraph::new(Line::from(field_spans(5, "Sort", q.sort.label().into(), false))),
        d2,
    );

    // Summary stats across matching records
    let mut marked_totals = Vec::new();
    let mut pass_n = 0usize;
    let mut fail_n = 0usize;
    let mut abs_n = 0usize;
    for &idx in &q.filtered {
        let r = &q.records[idx];
        if r.absent {
            abs_n += 1;
        } else if r.has_marks {
            marked_totals.push(r.total);
            if r.is_below_pass() {
                fail_n += 1;
            } else if r.is_passed() {
                pass_n += 1;
            }
        }
    }
    let avg_part = if marked_totals.is_empty() {
        String::new()
    } else {
        let avg = marked_totals.iter().sum::<f64>() / marked_totals.len() as f64;
        format!(" · Avg: {avg:.1}")
    };
    let pf_part = if pass_n + fail_n > 0 {
        format!(" · Pass: {pass_n} · Below: {fail_n}")
    } else {
        String::new()
    };
    let abs_part = if abs_n > 0 { format!(" · Absent: {abs_n}") } else { String::new() };
    let res_title = format!(
        " 📋 Results · {}/{} matches{avg_part}{pf_part}{abs_part} ",
        q.filtered.len(),
        q.records.len()
    );

    let res_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT))
        .padding(Padding::horizontal(1))
        .title(res_title);
    if q.filtered.is_empty() {
        f.render_widget(
            Paragraph::new("No records match the current filters. Press Ctrl+R to reset.")
                .style(Style::new().fg(MUTED))
                .alignment(Alignment::Center)
                .block(res_block),
            results_area,
        );
        return;
    }

    let show_roster = q.has_roster();
    let vsep = || Cell::from(" │ ").style(Style::new().fg(GRID_LINE));
    let right = |s: String, style: Style| Cell::new(Line::from(s).right_aligned()).style(style);

    let mut hdr_cells = vec![right("#".into(), Style::new().fg(MUTED)), vsep(), Cell::from("Batch")];
    if show_roster {
        hdr_cells.extend([vsep(), Cell::from("PRN"), vsep(), Cell::from("Name")]);
    }
    hdr_cells.extend([
        vsep(),
        Cell::from("Roll Number"),
        vsep(),
        Cell::from("Marks"),
        vsep(),
        right("Total".into(), Style::default()),
        vsep(),
        Cell::from("Status"),
    ]);
    let header = Row::new(hdr_cells)
        .style(Style::new().fg(ACCENT).bg(HDR_BG).bold())
        .bottom_margin(1);

    let rows: Vec<Row> = q
        .filtered
        .iter()
        .enumerate()
        .map(|(di, &ri)| {
            let r = &q.records[ri];
            let selected = di == q.sel;
            let idx_style = if selected { Style::new().fg(ACCENT).bold() } else { Style::new().fg(MUTED) };
            let marks_str = if r.absent {
                "Absent".to_string()
            } else {
                r.marks
                    .iter()
                    .map(|m| m.map(db::fmt).unwrap_or_else(|| "·".into()))
                    .collect::<Vec<_>>()
                    .join("  ")
            };
            let (total_str, total_style) = if r.absent {
                ("A".into(), Style::new().fg(ABSENT_FG).bold())
            } else if !r.has_marks {
                ("—".into(), Style::new().fg(MUTED))
            } else if r.is_below_pass() {
                (db::fmt(r.total), Style::new().fg(FAIL_FG).bold())
            } else {
                (db::fmt(r.total), Style::new().fg(PASS_FG))
            };
            let (status_str, status_style) = if r.absent {
                ("Absent", Style::new().fg(ABSENT_FG).bold())
            } else if r.is_below_pass() {
                ("Below", Style::new().fg(FAIL_FG).bold())
            } else if r.is_passed() {
                ("Pass", Style::new().fg(PASS_FG))
            } else if r.has_marks {
                ("Entered", Style::new().fg(Color::White))
            } else {
                ("Pending", Style::new().fg(MUTED))
            };

            let mut cells = vec![
                right((di + 1).to_string(), idx_style),
                vsep(),
                Cell::from(fit_text(&r.batch_name, 16)),
            ];
            if show_roster {
                let prn = if r.prn.is_empty() { "—".into() } else { fit_text(&r.prn, 14) };
                let name = if r.name.is_empty() { "—".into() } else { fit_text(&r.name, 18) };
                cells.extend([
                    vsep(),
                    Cell::from(prn).style(if r.prn.is_empty() { Style::new().fg(MUTED) } else { Style::default() }),
                    vsep(),
                    Cell::from(name).style(if r.name.is_empty() { Style::new().fg(MUTED) } else { Style::default() }),
                ]);
            }
            cells.extend([
                vsep(),
                Cell::from(if r.roll_number.trim().is_empty() { "—".into() } else { r.roll_number.clone() }),
                vsep(),
                Cell::from(fit_text(&marks_str, 22))
                    .style(if r.absent { Style::new().fg(ABSENT_FG) } else { Style::new().fg(Color::Gray) }),
                vsep(),
                right(total_str, total_style),
                vsep(),
                Cell::from(status_str).style(status_style),
            ]);

            let row = Row::new(cells);
            if selected {
                row.style(Style::new().bg(SEL_ROW_BG))
            } else if di % 2 == 1 {
                row.style(Style::new().bg(ZEBRA_BG))
            } else {
                row
            }
        })
        .collect();

    let mut widths = vec![Constraint::Length(4), Constraint::Length(3), Constraint::Length(16)];
    if show_roster {
        widths.extend([
            Constraint::Length(3),
            Constraint::Length(14),
            Constraint::Length(3),
            Constraint::Length(18),
        ]);
    }
    widths.extend([
        Constraint::Length(3),
        Constraint::Length(12),
        Constraint::Length(3),
        Constraint::Min(14),
        Constraint::Length(3),
        Constraint::Length(7),
        Constraint::Length(3),
        Constraint::Length(8),
    ]);

    let table = Table::new(rows, widths)
        .column_spacing(0)
        .header(header)
        .block(res_block);
    q.table_state.select(Some(q.sel));
    f.render_stateful_widget(table, results_area, &mut q.table_state);

    let visible_rows = results_area.height.saturating_sub(4) as usize;
    if q.filtered.len() > visible_rows && visible_rows > 0 {
        let mut sb_state = ScrollbarState::new(q.filtered.len()).position(q.sel);
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .thumb_style(Style::new().fg(ACCENT)),
            results_area.inner(Margin { vertical: 1, horizontal: 0 }),
            &mut sb_state,
        );
    }
}

fn draw_attainment(f: &mut Frame, area: Rect, app: &App) {
    let (title_name, co_target, total_qs, rep, is_combined) = match &app.attain_mode {
        AttainMode::Combined { group, assessments, report, .. } => {
            let tq: usize = assessments.iter().map(|a| a.questions).sum();
            (
                format!("{} (All Assessments Combined)", group.name),
                group.co_target,
                tq,
                report.clone(),
                true,
            )
        }
        AttainMode::Assessment => {
            let Some(g) = app.grid.as_ref() else { return };
            (
                format!("{} · {}", g.name, g.exam_name),
                g.co_target,
                g.nq,
                g.co_report(),
                false,
            )
        }
    };

    let [summary_area, table_area, rubric_area] = Layout::vertical([
        Constraint::Length(4),
        Constraint::Min(6),
        Constraint::Length(1),
    ])
    .areas(area);

    let mapped_q = total_qs.saturating_sub(rep.unmapped_questions);
    let summary_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(GRID_LINE))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(" 📊 CO Attainment · {title_name} "),
            Style::new().fg(ACCENT).bold(),
        ));
    let sum_inner = summary_block.inner(summary_area);
    f.render_widget(summary_block, summary_area);

    let [sum_l, sum_r] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(34)]).areas(sum_inner);
    let sum_l_lines = vec![
        Line::from(vec![
            Span::styled("Target   : ", Style::new().fg(MUTED)),
            Span::styled(format!("≥ {}%", db::fmt(co_target)), Style::new().fg(ACCENT_ALT).bold()),
            Span::styled("   Present: ", Style::new().fg(MUTED)),
            Span::styled(rep.present.to_string(), Style::new().fg(PASS_FG).bold()),
            Span::styled("   Absent (excl.): ", Style::new().fg(MUTED)),
            Span::styled(
                rep.absent.to_string(),
                Style::new().fg(if rep.absent > 0 { ABSENT_FG } else { MUTED }).bold(),
            ),
            Span::styled("   Pending: ", Style::new().fg(MUTED)),
            Span::styled(rep.pending.to_string(), Style::new().fg(MUTED)),
        ]),
        Line::from(vec![
            Span::styled("Mapped Q : ", Style::new().fg(MUTED)),
            Span::styled(format!("{mapped_q}/{total_qs}"), Style::new().fg(Color::White).bold()),
            Span::styled("   Distinct COs: ", Style::new().fg(MUTED)),
            Span::styled(rep.stats.len().to_string(), Style::new().fg(ACCENT).bold()),
            if rep.stats.iter().any(|s| s.max_marks.is_none()) {
                let msg = if is_combined {
                    "   ! Set max marks on assessments"
                } else {
                    "   ! Set max marks (press m)"
                };
                Span::styled(msg, Style::new().fg(FAIL_FG).bold())
            } else {
                Span::styled("   (present students only)", Style::new().fg(MUTED))
            },
        ]),
    ];
    let ov_pct = rep
        .overall_attainment_pct
        .map(|v| format!("{v:.1}%"))
        .unwrap_or_else(|| "—".into());
    let ov_lvl = rep
        .mean_level
        .map(|v| format!("{v:.2} / 3"))
        .unwrap_or_else(|| "—".into());
    let sum_r_lines = vec![
        Line::from(vec![
            Span::styled("Avg Attainment : ", Style::new().fg(MUTED)),
            Span::styled(ov_pct, Style::new().fg(PASS_FG).bold()),
        ])
        .alignment(Alignment::Right),
        Line::from(vec![
            Span::styled("Mean Level     : ", Style::new().fg(MUTED)),
            Span::styled(ov_lvl, Style::new().fg(ACCENT_ALT).bold()),
        ])
        .alignment(Alignment::Right),
    ];
    f.render_widget(Paragraph::new(sum_l_lines), sum_l);
    f.render_widget(Paragraph::new(sum_r_lines), sum_r);

    let table_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT))
        .padding(Padding::horizontal(1))
        .title(Span::styled(" 🎯 Course Outcome Breakdown ", Style::new().fg(ACCENT).bold()));

    if rep.stats.is_empty() {
        let empty_msg = if is_combined {
            "No COs attached across this batch's assessments yet. Open an assessment and press c to map questions to COs."
        } else {
            "No COs attached to questions yet. Press c to map questions (Q1..Qn -> CO1..) and m to set max marks."
        };
        f.render_widget(
            Paragraph::new(empty_msg)
                .style(Style::new().fg(MUTED))
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true })
                .block(table_block),
            table_area,
        );
    } else {
        let vsep = || Cell::from(" │ ").style(Style::new().fg(GRID_LINE));
        let right = |s: String, style: Style| Cell::new(Line::from(s).right_aligned()).style(style);

        let header = Row::new([
            Cell::from("CO"),
            vsep(),
            Cell::from("Questions"),
            vsep(),
            right("Max".into(), Style::default()),
            vsep(),
            right("Present".into(), Style::default()),
            vsep(),
            right("Class Avg".into(), Style::default()),
            vsep(),
            right("Attained".into(), Style::default()),
            vsep(),
            right("Attain %".into(), Style::default()),
            vsep(),
            Cell::from("Level"),
        ])
        .style(Style::new().fg(ACCENT).bg(HDR_BG).bold())
        .bottom_margin(1);

        let sel = app.attain_sel.min(rep.stats.len().saturating_sub(1));
        let rows: Vec<Row> = rep
            .stats
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let qs = s.question_labels.join(", ");
                let (max_str, max_style) = match s.max_marks {
                    Some(m) => (db::fmt((m * 100.0).round() / 100.0), Style::new().fg(Color::White)),
                    None => ("missing".into(), Style::new().fg(FAIL_FG).bold()),
                };
                let avg_str = match (s.avg_marks, s.avg_pct) {
                    (Some(a), Some(p)) => format!("{a:.1} ({p:.1}%)"),
                    (Some(a), None) => format!("{a:.1}"),
                    _ => "—".into(),
                };
                let att_cnt_str = if s.max_marks.is_some() && s.present > 0 {
                    format!("{}/{}", s.attained_count, s.present)
                } else {
                    "—".into()
                };
                let (att_pct_str, att_pct_style) = match s.attainment_pct {
                    Some(p) if p + 1e-9 >= co_target => (format!("{p:.1}%"), Style::new().fg(PASS_FG).bold()),
                    Some(p) => (format!("{p:.1}%"), Style::new().fg(FAIL_FG).bold()),
                    None => ("—".into(), Style::new().fg(MUTED)),
                };
                let (lvl_str, lvl_style) = match s.level {
                    Some(3) => ("Level 3", Style::new().fg(PASS_FG).bold()),
                    Some(2) => ("Level 2", Style::new().fg(ACCENT).bold()),
                    Some(1) => ("Level 1", Style::new().fg(ACCENT_ALT).bold()),
                    Some(_) => ("Level 0", Style::new().fg(FAIL_FG).bold()),
                    None => ("—", Style::new().fg(MUTED)),
                };

                let row = Row::new([
                    Cell::from(s.co.clone()).style(Style::new().fg(ACCENT).bold()),
                    vsep(),
                    Cell::from(qs).style(Style::new().fg(Color::White)),
                    vsep(),
                    right(max_str, max_style),
                    vsep(),
                    right(s.present.to_string(), Style::new().fg(Color::White)),
                    vsep(),
                    right(avg_str, Style::new().fg(ACCENT_ALT)),
                    vsep(),
                    right(att_cnt_str, Style::new().fg(Color::White)),
                    vsep(),
                    right(att_pct_str, att_pct_style),
                    vsep(),
                    Cell::from(lvl_str).style(lvl_style),
                ]);
                if i == sel {
                    row.style(Style::new().bg(SEL_ROW_BG))
                } else if i % 2 == 1 {
                    row.style(Style::new().bg(ZEBRA_BG))
                } else {
                    row
                }
            })
            .collect();

        let widths = [
            Constraint::Length(8),
            Constraint::Length(3),
            Constraint::Min(18),
            Constraint::Length(3),
            Constraint::Length(7),
            Constraint::Length(3),
            Constraint::Length(7),
            Constraint::Length(3),
            Constraint::Length(15),
            Constraint::Length(3),
            Constraint::Length(10),
            Constraint::Length(3),
            Constraint::Length(9),
            Constraint::Length(3),
            Constraint::Length(8),
        ];
        f.render_widget(
            Table::new(rows, widths).column_spacing(0).header(header).block(table_block),
            table_area,
        );
    }

    let rubric = Line::from(vec![
        Span::styled("Levels: ", Style::new().fg(MUTED)),
        Span::styled("L3 ≥ 70%", Style::new().fg(PASS_FG)),
        Span::styled("  ·  ", Style::new().fg(MUTED)),
        Span::styled("L2 ≥ 60%", Style::new().fg(ACCENT)),
        Span::styled("  ·  ", Style::new().fg(MUTED)),
        Span::styled("L1 ≥ 50%", Style::new().fg(ACCENT_ALT)),
        Span::styled("  ·  ", Style::new().fg(MUTED)),
        Span::styled("L0 < 50%", Style::new().fg(FAIL_FG)),
        Span::styled("  ·  Absent excluded from attainment denominator", Style::new().fg(MUTED)),
    ]);
    f.render_widget(Paragraph::new(rubric), rubric_area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::Terminal;

    #[test]
    fn draw_menu_and_view_at_standard_and_compact_sizes() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "Quiz 1", 2, 3, Some(10.0), &[Some(10.0), Some(10.0)]).unwrap();
        db::set_roll(&conn, id, 0, "23BCE001").unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(7.0)).unwrap();
        db::set_roll(&conn, id, 1, "23BCE002").unwrap();
        db::set_mark(&conn, id, 1, 1, Some(3.0)).unwrap();
        db::set_mark(&conn, id, 1, 2, Some(4.0)).unwrap();
        db::set_roll(&conn, id, 2, "23BCE003").unwrap();
        db::set_absent(&conn, id, 2, true).unwrap();

        let mut app = App::new(conn);
        for (w, h) in [(80, 24), (50, 12)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
            let content: String = buf.content.iter().map(|c| c.symbol()).collect();
            assert!(content.contains("New entry"));
            assert!(content.contains("Quit"));
        }

        // Open batch hub -> assessment view, sort by total descending, and render.
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Batch);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::View);

        let mut term = Terminal::new(TestBackend::new(90, 24)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("Overview"));
        assert!(content.contains("Total (/20) ▼"));
        assert!(content.contains("Absent"));
        assert!(content.contains("Pass"));
    }

    #[test]
    fn draw_view_shows_prn_and_name_when_roster_imported() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "CSDS-A", 2, 2, Some(10.0), &[Some(10.0), Some(10.0)]).unwrap();
        let roster = vec![
            db::StudentInfo { prn: "2310001".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
            db::StudentInfo { prn: "2310002".into(), name: "Diya Patel".into(), roll_number: "102".into() },
        ];
        db::import_students(&conn, id, &roster).unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(7.0)).unwrap();
        db::set_mark(&conn, id, 1, 1, Some(3.0)).unwrap();
        db::set_mark(&conn, id, 1, 2, Some(4.0)).unwrap();

        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::View);

        let mut term = Terminal::new(TestBackend::new(110, 24)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("PRN"));
        assert!(content.contains("Name"));
        assert!(content.contains("2310001"));
        assert!(content.contains("Aarav Sharma"));
        assert!(content.contains("2 in roster"));
        assert!(content.contains("Average"));
        // Q1 avg = (8 + 3) / 2 = 5.5, Q2 avg = (7 + 4) / 2 = 5.5, Total avg = 11.0
        assert!(content.contains("5.5"));
        assert!(content.contains("11.0"));
        assert!(content.contains("Q1 (/10)"));
        assert!(content.contains("Total (/20)"));
    }

    #[test]
    fn draw_query_renders_filters_and_matching_rows() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "CSDS-A", 2, 2, Some(10.0), &[]).unwrap();
        db::import_students(
            &conn,
            id,
            &[
                db::StudentInfo { prn: "2310001".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
                db::StudentInfo { prn: "2310002".into(), name: "Diya Patel".into(), roll_number: "102".into() },
            ],
        )
        .unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(7.0)).unwrap();
        db::set_mark(&conn, id, 1, 1, Some(3.0)).unwrap();
        db::set_mark(&conn, id, 1, 2, Some(4.0)).unwrap();

        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Query);

        let mut term = Terminal::new(TestBackend::new(110, 24)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("Query Filters"));
        assert!(content.contains("Results"));
        assert!(content.contains("2/2 matches"));
        assert!(content.contains("Aarav Sharma"));
        assert!(content.contains("Below"));
        assert!(content.contains("Pass"));
    }

    #[test]
    fn draw_student_renders_single_student_marksheet_without_others() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "CSDS-A", 2, 2, Some(10.0), &[Some(10.0), Some(10.0)]).unwrap();
        db::import_students(
            &conn,
            id,
            &[
                db::StudentInfo { prn: "2310001".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
                db::StudentInfo { prn: "2310002".into(), name: "Diya Patel".into(), roll_number: "102".into() },
            ],
        )
        .unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(7.0)).unwrap();
        db::set_mark(&conn, id, 1, 1, Some(3.0)).unwrap();
        db::set_mark(&conn, id, 1, 2, Some(4.0)).unwrap();

        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
        for c in "101".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Student);

        let mut term = Terminal::new(TestBackend::new(90, 24)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("Student Marksheet"));
        assert!(content.contains("Aarav Sharma"));
        assert!(content.contains("2310001"));
        assert!(content.contains("15 / 20"));
        assert!(content.contains("PASS"));
        // Other student must not appear on the individual marksheet screen.
        assert!(!content.contains("Diya Patel"));
    }

    #[test]
    fn draw_attainment_renders_co_breakdown_and_grid_shows_co_tags() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "COA-B", 2, 2, Some(10.0), &[Some(10.0), Some(10.0)]).unwrap();
        db::set_co_map(&conn, id, &[Some("CO1".into()), Some("CO2".into())]).unwrap();
        db::set_roll(&conn, id, 0, "101").unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(6.0)).unwrap();
        db::set_roll(&conn, id, 1, "102").unwrap();
        db::set_absent(&conn, id, 1, true).unwrap();

        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::View);

        let mut term = Terminal::new(TestBackend::new(110, 26)).unwrap();
        let view_buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let view_text: String = view_buf.content.iter().map(|c| c.symbol()).collect();
        assert!(view_text.contains("Q1 CO1 (/10)"));
        assert!(view_text.contains("Q2 CO2 (/10)"));

        app.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Attainment);
        let att_buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let att_text: String = att_buf.content.iter().map(|c| c.symbol()).collect();
        assert!(att_text.contains("CO Attainment"));
        assert!(att_text.contains("CO1"));
        assert!(att_text.contains("CO2"));
        assert!(att_text.contains("Level 3"));
    }

    #[test]
    fn draw_batch_hub_and_consolidated_sheet_render_cleanly() {
        let conn = db::open_in_memory().unwrap();
        let mse = db::create_batch_with_exam(
            &conn,
            "CSDS-A",
            "Mid Sem",
            2,
            2,
            None,
            &[Some(15.0), Some(15.0)],
        )
        .unwrap();
        db::import_students(
            &conn,
            mse,
            &[
                db::StudentInfo { prn: "231001".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
                db::StudentInfo { prn: "231002".into(), name: "Diya Patel".into(), roll_number: "102".into() },
            ],
        )
        .unwrap();
        let gid = db::load(&conn, mse).unwrap().unwrap().0.group_id;
        db::set_weight_marks(&conn, mse, Some(20.0)).unwrap();
        db::set_mark(&conn, mse, 0, 1, Some(15.0)).unwrap();
        db::set_mark(&conn, mse, 0, 2, Some(15.0)).unwrap(); // 30/30 -> 20 scaled
        db::set_mark(&conn, mse, 1, 1, Some(9.0)).unwrap();
        db::set_mark(&conn, mse, 1, 2, Some(6.0)).unwrap();  // 15/30 -> 10 scaled

        let prac = db::create_assessment(&conn, gid, "Practicals", 1, None, None, &[Some(20.0)], None).unwrap();
        db::set_mark(&conn, prac, 0, 1, Some(18.0)).unwrap();
        db::set_absent(&conn, prac, 1, true).unwrap();
        db::set_group_pass_marks(&conn, gid, Some(25.0)).unwrap();

        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Batch);

        let mut term = Terminal::new(TestBackend::new(110, 26)).unwrap();
        let hub_buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let hub_txt: String = hub_buf.content.iter().map(|c| c.symbol()).collect();
        assert!(hub_txt.contains("Mid Sem"));
        assert!(hub_txt.contains("Practicals"));
        assert!(hub_txt.contains("Per-Q Max"));
        assert!(hub_txt.contains("15, 15 (=30)"));
        assert!(hub_txt.contains("2 imported"));

        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Consolidated);
        let con_buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let con_txt: String = con_buf.content.iter().map(|c| c.symbol()).collect();
        assert!(con_txt.contains("Consolidated"));
        assert!(con_txt.contains("Aarav Sharma"));
        assert!(con_txt.contains("38")); // 20 + 18
        assert!(con_txt.contains("Below"));
        assert!(con_txt.contains("Pass"));
    }
}
