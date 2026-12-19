use super::*;
use super::attainment::draw_attainment;
use super::batch::{draw_batch, draw_consolidated};
use super::grid::draw_grid;
use super::list::draw_list;
use super::menu::{draw_menu, draw_setup};
use super::modals::{draw_input_modal, draw_per_q_modal};
use super::stats::draw_stats;
use super::student::{draw_query, draw_student};

pub fn draw(f: &mut Frame, app: &mut App) {
    let student_help: &[(&str, &str)] = if app.student_view.typing_lookup {
        &[("Enter", "show marksheet"), ("Esc", "back")]
    } else {
        &[("←→", "student"), ("↑↓", "questions"), ("/", "find"), ("x", "export"), ("Esc", "back")]
    };
    let help_items: &[(&str, &str)] = match app.screen {
        Screen::Menu => &[
            ("↑↓", "select"),
            ("Enter", "open"),
            ("n/v/m/s", "jump"),
            ("t", "theme"),
            ("q", "quit"),
        ],
        Screen::Setup => &[("Tab/↑↓", "field"), ("Enter", "next/start"), ("Esc", "back")],
        Screen::Entry => &[
            ("←↑↓→", "move"),
            ("A", "absent"),
            ("Ctrl+Z", "undo"),
            ("Ctrl+M", "max"),
            ("Ctrl+O", "COs"),
            ("Ctrl+S", "CSV"),
            ("Ctrl+N/+D", "row"),
            ("Esc", "back"),
        ],
        Screen::List => &[
            ("↑↓", "select"),
            ("Enter", "open"),
            ("c", "consolidated"),
            ("/", "query"),
            ("i", "roster"),
            ("x", "export"),
            ("d", "delete"),
            ("Esc", "back"),
        ],
        Screen::Batch => &[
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
        ],
        Screen::View => &[
            ("←↑↓→", "move"),
            ("[ ]", "exam"),
            ("Enter", "student"),
            ("r/t", "sort"),
            ("p/m/c/w", "rules"),
            ("a", "COs"),
            ("v", "stats"),
            ("e", "edit"),
            ("x", "export"),
            ("Esc", "back"),
        ],
        Screen::Consolidated => &[
            ("←↑↓→", "move"),
            ("r/t", "sort"),
            ("p", "pass"),
            ("a", "COs"),
            ("v", "stats"),
            ("x", "export"),
            ("Esc", "back"),
        ],
        Screen::Attainment => {
            if matches!(app.attain_mode, AttainMode::Combined { .. }) {
                &[("←→/t", "target %"), ("↑↓", "select"), ("x", "export"), ("Esc", "back")]
            } else {
                &[
                    ("c", "map COs"),
                    ("m", "max marks"),
                    ("←→/t", "target %"),
                    ("↑↓", "select"),
                    ("x", "export"),
                    ("Esc", "back"),
                ]
            }
        }
        Screen::Query => &[
            ("Tab", "filter"),
            ("←→", "option"),
            ("↑↓", "row"),
            ("Enter", "open"),
            ("s", "marksheet"),
            ("Ctrl+X", "export"),
            ("Ctrl+R", "reset"),
            ("Esc", "back"),
        ],
        Screen::Student => student_help,
        Screen::Stats => &[("Esc", "back"), ("q", "back")],
    };
    let footer_help = help_lines(help_items, f.area().width.saturating_sub(1) as usize, 2);
    let status_line = app.status.as_ref().map(|(msg, ok)| {
        Line::styled(msg.clone(), Style::new().fg(if *ok { pal().pass_fg } else { pal().fail_fg }))
    });
    let footer_h = (footer_help.len() + usize::from(status_line.is_some())).clamp(2, 3) as u16;
    let [head, body, foot] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(5), Constraint::Length(footer_h)])
            .areas(f.area());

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
        Screen::Stats => "Statistics",
    };
    let top_bar = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(format!(" {} Marks Entry ", icon("📝", "*")), Style::new().fg(on(pal().accent)).bg(pal().accent).bold()),
            Span::styled(" › ", Style::new().fg(pal().muted)),
            Span::styled(subtitle, Style::new().fg(pal().fg).bold()),
        ])
        .style(Style::new().bg(pal().hdr_bg)),
        Line::styled("─".repeat(head.width as usize), Style::new().fg(pal().grid_line)),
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
        Screen::Stats => draw_stats(f, body, app),
    }

    let mut footer_lines = footer_help;
    if let Some(line) = status_line {
        footer_lines.push(line);
    }
    f.render_widget(Paragraph::new(footer_lines).alignment(Alignment::Left), foot);

    if let Some(modal) = &app.modal {
        match modal {
            Modal::Message(t) => {
                let area = centered(f.area(), 56, 7);
                f.render_widget(Clear, area);
                f.render_widget(
                    Paragraph::new(vec![
                        Line::raw(t.as_str()),
                        Line::raw(""),
                        Line::styled("Press any key", Style::new().fg(pal().muted)),
                    ])
                    .wrap(Wrap { trim: true })
                    .block(
                        Block::bordered()
                            .title(format!(" {} Problem ", icon("❗", "!")))
                            .border_type(BorderType::Rounded)
                            .border_style(Style::new().fg(pal().fail_fg)),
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
                        Line::styled("y / Enter = yes    n / Esc = no", Style::new().fg(pal().muted)),
                    ])
                    .wrap(Wrap { trim: true })
                    .block(
                        Block::bordered()
                            .title(format!(" {} Confirm ", icon("❓", "?")))
                            .border_type(BorderType::Rounded)
                            .border_style(Style::new().fg(pal().accent_alt)),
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
                            if selected { Style::new().fg(on(pal().accent)).bold() } else { Style::new().fg(pal().accent_alt).bold() },
                        ),
                        Span::raw("  "),
                        Span::styled(
                            format!("{:<30}", it.label),
                            if selected { Style::new().fg(on(pal().accent)).bold() } else { Style::new().fg(pal().fg).bold() },
                        ),
                        Span::styled(
                            it.desc,
                            if selected { Style::new().fg(on(pal().accent)) } else { Style::new().fg(pal().muted) },
                        ),
                    ]))
                });
                let outer = Block::bordered()
                    .title(format!(" {} {} ", icon("📤", "^"), title.trim()))
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(pal().accent))
                    .padding(Padding::horizontal(1));
                let inner = outer.inner(area);
                f.render_widget(outer, area);
                let [list_rect, hint_rect] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);
                let list = List::new(list_items)
                    .highlight_symbol("▶ ")
                    .highlight_style(hl());
                let mut st = ListState::default().with_selected(Some(*sel));
                f.render_stateful_widget(list, list_rect, &mut st);
                f.render_widget(
                    Paragraph::new(Line::styled(
                        "↑↓/1-9 select   Enter export   Esc cancel",
                        Style::new().fg(pal().muted),
                    )),
                    hint_rect,
                );
            }
            Modal::PassInput(buf, err) => draw_input_modal(
                f,
                &format!(" {} Passing Threshold ", icon("🎯", "!")),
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
                    &format!(" {} Max Marks Per Question ", icon("📏", "-")),
                    "Leave blank for no limit on a question.",
                );
            }
            Modal::CoMap { fields, focus, error } => {
                draw_per_q_modal(
                    f,
                    fields,
                    *focus,
                    error.as_deref(),
                    &format!(" {} CO Mapping Per Question ", icon("🎯", "!")),
                    "Leave blank to unmap. Tip: type 1 for CO1, Ctrl+A copies to all.",
                );
            }
            Modal::CoTargetInput(buf, err) => draw_input_modal(
                f,
                &format!(" {} CO Attainment Target % ", icon("🎯", "!")),
                "Target percentage for CO attainment (1–100%):",
                buf,
                err.as_deref(),
                "Student attains a CO if scored % meets this target.",
                "Enter save   Delete clear   Esc cancel",
            ),
            Modal::ImportInput(id, buf, err) => draw_input_modal(
                f,
                &format!(" {} Import Roster CSV/TXT ", icon("📥", "v")),
                &format!("Roster file path for assessment #{id}:"),
                buf,
                err.as_deref(),
                "CSV (PRN, Name, Roll) or TXT (one roll number per line).",
                "Enter import   Delete clear   Esc cancel",
            ),
            Modal::ImportGroupInput(gid, buf, err) => draw_input_modal(
                f,
                &format!(" {} Import Shared Batch Roster ", icon("📥", "v")),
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
                &format!(" {} Rename Assessment ", icon("✏", "*")),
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
                    .title(format!(" {} Add Assessment to Batch ", icon("➕", "+")))
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(pal().accent));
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
                    let style = if focused { Style::new().fg(pal().accent_alt) } else { Style::new().fg(pal().muted) };
                    let toggle = if fields[4] == "y" {
                        format!("{} Yes (set Q1..Qn next)", icon("✅", "+"))
                    } else {
                        format!("{} No (press m / Ctrl+M later)", icon("⬜", "[ ]"))
                    };
                    let text = if i == 4 { toggle.as_str() } else { fields[i].as_str() };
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
                    Some(msg) => Line::styled(msg.as_str(), Style::new().fg(pal().fail_fg)),
                    None => Line::styled(
                        "Tab/↑↓ field   Enter next/create (inherits batch rolls)   Esc cancel",
                        Style::new().fg(pal().muted),
                    ),
                };
                f.render_widget(Paragraph::new(footer_line).wrap(Wrap { trim: true }), err_rect);
            }
            Modal::AckForm { batch_name, fields, focus, error, .. } => {
                let area = centered(f.area(), 68, 22);
                f.render_widget(Clear, area);
                let outer = Block::bordered()
                    .title(format!(" {} Export FF: 876 Form · {batch_name} ", icon("📄", "#")))
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(pal().accent));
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
                    let style = if focused { Style::new().fg(pal().accent_alt) } else { Style::new().fg(pal().muted) };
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
                    Some(msg) => Line::styled(msg.as_str(), Style::new().fg(pal().fail_fg)),
                    None => Line::styled(
                        "Tab/↑↓ field   Enter next / choose student IDs   Esc cancel",
                        Style::new().fg(pal().muted),
                    ),
                };
                f.render_widget(Paragraph::new(footer_line).wrap(Wrap { trim: true }), err_rect);
            }
            Modal::AckIdChoice { batch_name, sel, .. } => {
                let options = [
                    ("Roll Number + PRN", "both identifiers"),
                    ("Roll Number only", "roll no / GR no"),
                    ("PRN only", "PRN"),
                    ("Neither", "student names only"),
                ];
                let area = centered(f.area(), 64, 11);
                f.render_widget(Clear, area);
                let outer = Block::bordered()
                    .title(format!(" {} FF: 876 Student Identifiers · {batch_name} ", icon("🪪", "i")))
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(pal().accent))
                    .padding(Padding::horizontal(1));
                let inner = outer.inner(area);
                f.render_widget(outer, area);
                let [prompt_rect, list_rect, hint_rect] = Layout::vertical([
                    Constraint::Length(2),
                    Constraint::Min(4),
                    Constraint::Length(1),
                ])
                .areas(inner);
                f.render_widget(
                    Paragraph::new("Which student identifier(s) should appear in the document?")
                        .style(Style::new().fg(pal().muted)),
                    prompt_rect,
                );
                let items = options.iter().enumerate().map(|(i, (label, desc))| {
                    let selected = i == *sel;
                    ListItem::new(Line::from(vec![
                        Span::raw(" "),
                        Span::styled(
                            format!("[{}]", i + 1),
                            if selected {
                                Style::new().fg(on(pal().accent)).bold()
                            } else {
                                Style::new().fg(pal().accent_alt).bold()
                            },
                        ),
                        Span::raw("  "),
                        Span::styled(
                            format!("{:<20}", label),
                            if selected {
                                Style::new().fg(on(pal().accent)).bold()
                            } else {
                                Style::new().fg(pal().fg).bold()
                            },
                        ),
                        Span::styled(
                            *desc,
                            if selected {
                                Style::new().fg(on(pal().accent))
                            } else {
                                Style::new().fg(pal().muted)
                            },
                        ),
                    ]))
                });
                let list = List::new(items)
                    .highlight_symbol("▶ ")
                    .highlight_style(hl());
                let mut st = ListState::default().with_selected(Some(*sel));
                f.render_stateful_widget(list, list_rect, &mut st);
                f.render_widget(
                    Paragraph::new(Line::styled(
                        "↑↓ select   Space customise   Enter export   Esc cancel",
                        Style::new().fg(pal().muted),
                    )),
                    hint_rect,
                );
            }
            Modal::Ff876Identifiers { batch_name, options, focus, .. } => {
                let area = centered(f.area(), 64, 14);
                f.render_widget(Clear, area);
                let outer = Block::bordered()
                    .title(format!(" 📄 FF: 876 Student Identifiers · {batch_name} "))
                    .border_type(BorderType::Rounded)
                    .border_style(Style::new().fg(pal().accent))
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
                        Style::new().fg(on(pal().accent_alt)).bg(pal().accent_alt).bold()
                    } else {
                        Style::new().fg(pal().fg)
                    };
                    lines.push(Line::from(vec![
                        Span::styled(if selected { " ▶ " } else { "   " }, style),
                        Span::styled(format!("[{key}] {marker} {label}"), style),
                    ]));
                    lines.push(Line::raw(""));
                }
                lines.push(Line::styled(
                    "Neither selected: export names and signatures only.",
                    Style::new().fg(pal().muted),
                ));
                lines.push(Line::styled(
                    "Space/r/p toggle   ↑↓ select   Enter export   Esc cancel",
                    Style::new().fg(pal().muted),
                ));
                f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
            }
        }
    }
}