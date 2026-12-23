use super::*;
use super::attainment::draw_attainment;
use super::batch::{draw_batch, draw_consolidated};
use super::grid::draw_grid;
use super::list::draw_list;
use super::menu::{draw_menu, draw_setup};
use super::modals::{draw_exam_settings, draw_fields_modal, draw_input_modal, draw_manager_list, draw_palette, draw_per_q_modal};
use super::stats::draw_stats;
use super::student::{draw_query, draw_student};

fn draw_help_modal(f: &mut Frame, app: &App, scroll: usize) {
    let area = centered(f.area(), 76, f.area().height.saturating_sub(4).max(10));
    clear_area(f, area);
    let outer = Block::bordered()
        .title(format!(" {} Help · {screen_name} ", icon("❓", "?"), screen_name = screen_title(app)))
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().accent))
        .padding(Padding::horizontal(1));
    let inner = outer.inner(area);
    f.render_widget(outer, area);
    let [list_rect, hint_rect] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);

    let mut lines: Vec<Line<'static>> = Vec::new();
    let push_section = |lines: &mut Vec<Line<'static>>, title: &str, items: &[(&str, &str)]| {
        if !lines.is_empty() {
            lines.push(Line::raw(""));
        }
        lines.push(Line::styled(title.to_string(), Style::new().fg(pal().accent).bold()));
        for (key, desc) in items {
            lines.push(Line::from(vec![
                Span::styled(format!("  {key:<14}"), Style::new().fg(pal().accent_alt).bold()),
                Span::styled((*desc).to_string(), Style::new().fg(pal().fg)),
            ]));
        }
    };

    push_section(
        &mut lines,
        "Everywhere",
        &[
            ("?", "Show this help"),
            (":", "Searchable command palette for this screen"),
            ("Ctrl+C", "Quit (asks for confirmation)"),
            ("↑↓ / j k", "Move selection or cursor"),
            ("PgUp / PgDn", "Page through long lists and grids"),
            ("g / G", "Jump to first / last row"),
            ("Mouse", "Click rows and cells; wheel scrolls lists"),
            ("Paste", "Ctrl+V / bracketed paste fills blocks and fields"),
            ("Esc", "Back or cancel"),
        ],
    );
    let (screen_keys, screen_items): (&str, &[(&str, &str)]) = match app.screen {
        Screen::Menu => (
            "Main menu",
            &[
                ("n", "Create a new batch"),
                ("v", "View saved batches"),
                ("m / /", "Open marks query"),
                ("s", "Look up a student marksheet"),
                ("t", "Switch color theme"),
                ("q", "Quit"),
            ],
        ),
        Screen::Setup => (
            "New entry",
            &[
                ("Tab / ↑↓", "Move between fields"),
                ("Enter", "Next field / submit"),
                ("Paste", "Paste text or a roster path into the focused field"),
                ("Esc", "Back to the menu"),
            ],
        ),
        Screen::Entry => (
            "Marks entry",
            &[
                ("Arrows / Tab", "Move between cells"),
                ("Type", "Replace the selected cell (F2 appends instead)"),
                ("A", "Mark the selected student absent"),
                ("Ctrl+Z", "Undo the last cell, row or paste change"),
                ("Ctrl+V / paste", "Paste a block from a spreadsheet (TSV/CSV)"),
                ("Ctrl+F", "Jump to the next empty mark"),
                ("Ctrl+L", "Fill the selected question column"),
                ("Ctrl+M / Ctrl+O", "Exam settings / CO mapping"),
                ("Ctrl+G", "Fill a project group's mark"),
                ("Ctrl+N / Ctrl+D", "Add / delete a row"),
                ("Ctrl+S", "Validate everything and write the CSV"),
                ("[ / ]", "Jump between sections"),
                ("Esc", "Back to assessment details"),
            ],
        ),
        Screen::List => (
            "Saved batches",
            &[
                ("Enter", "Open the selected batch hub"),
                ("c", "Consolidated marks"),
                ("/ / f", "Marks query"),
                ("i", "Import a shared roster"),
                ("x", "Export menu"),
                ("d", "Delete the selected batch"),
            ],
        ),
        Screen::Batch => (
            "Batch assessment hub",
            &[
                ("Enter", "Open the selected assessment"),
                ("n", "Add an assessment"),
                ("c", "Consolidated marks"),
                ("r", "Section & project group results"),
                ("a", "Combined CO attainment"),
                ("u", "Manage batch (roster, sections, subjects, groups, students, profile)"),
                ("x", "Export menu"),
                ("d", "Delete the selected assessment"),
            ],
        ),
        Screen::View => (
            "Assessment details",
            &[
                ("Enter", "Edit marks"),
                ("s", "Selected student's marksheet"),
                ("e", "Edit exam info inline"),
                ("m / w / p / c", "Max marks / weight / pass / CO map"),
                ("a", "CO attainment"),
                ("v", "Statistics"),
                ("r / t", "Sort by roll / total"),
                ("[ / ]", "Previous / next assessment"),
                (", / .", "Previous / next section"),
                ("i", "Import roster"),
                ("/ / f", "Marks query"),
                ("x", "Export menu"),
            ],
        ),
        Screen::Consolidated => (
            "Consolidated marks",
            &[
                ("r / t", "Sort by roll / average subject %"),
                ("f", "Filter by subject"),
                ("p", "Set passing threshold"),
                ("e", "Edit profile / grade bands"),
                ("a", "Combined CO attainment"),
                ("v", "Statistics"),
                ("x", "Export menu"),
            ],
        ),
        Screen::Attainment => (
            "CO attainment",
            &[
                ("↑↓", "Select a CO row"),
                ("← / → or - / +", "Change target percentage in 5% steps"),
                ("t", "Type a target percentage"),
                ("c / m", "CO mapping / max marks (assessment only)"),
                ("x", "Export menu"),
            ],
        ),
        Screen::Query => (
            "Marks query",
            &[
                ("Tab / Shift+Tab", "Next / previous filter"),
                ("← / → / Space", "Change the focused option"),
                ("Delete", "Clear the focused filter"),
                ("Ctrl+R", "Reset all filters"),
                ("Enter", "Open the selected record's assessment"),
                ("s", "Selected student's marksheet"),
                ("Ctrl+X", "Export matching rows"),
            ],
        ),
        Screen::Student => (
            "Student marksheet",
            &[
                ("Enter", "Look up the typed roll / PRN / name"),
                ("/", "Focus the lookup field"),
                ("← / →", "Previous / next matching student"),
                ("↑↓", "Scroll through questions"),
                ("x", "Export this marksheet"),
                ("Esc", "Clear lookup / back"),
            ],
        ),
        Screen::Stats => ("Statistics", &[("Esc / q", "Back to the previous screen")]),
    };
    push_section(&mut lines, screen_keys, screen_items);
    if app.student_view.typing_lookup && app.screen == Screen::Student {
        lines.push(Line::styled(
            "  Typing lookup: Enter searches, Esc clears.",
            Style::new().fg(pal().muted),
        ));
    }
    if app.screen == Screen::Attainment && matches!(app.attain_mode, AttainMode::Combined { .. }) {
        lines.push(Line::styled(
            "  Combined mode: c and m are available from an assessment screen.",
            Style::new().fg(pal().muted),
        ));
    }
    if !app.message_history().is_empty() {
        let items: Vec<(&str, String)> = app
            .message_history()
            .iter()
            .rev()
            .take(6)
            .map(|(msg, ok)| (if *ok { "ok" } else { "err" }, msg.clone()))
            .collect();
        if !lines.is_empty() {
            lines.push(Line::raw(""));
        }
        lines.push(Line::styled("Recent messages".to_string(), Style::new().fg(pal().accent).bold()));
        for (kind, msg) in items.into_iter().rev() {
            let (marker, style) = if kind == "ok" {
                (icon("✓", "+"), Style::new().fg(pal().pass_fg))
            } else {
                (icon("✗", "!"), Style::new().fg(pal().fail_fg))
            };
            lines.push(Line::from(vec![
                Span::styled(format!("  {marker} "), style.bold()),
                Span::styled(msg, Style::new().fg(pal().fg)),
            ]));
        }
    }

    let visible = list_rect.height as usize;
    let max_scroll = lines.len().saturating_sub(visible);
    let off = scroll.min(max_scroll);
    let shown: Vec<Line<'static>> = lines.iter().skip(off).take(visible).cloned().collect();
    f.render_widget(Paragraph::new(shown), list_rect);
    let mut hint = "↑↓ / PgUp / PgDn scroll · Esc / Enter close".to_string();
    if off < max_scroll {
        hint.push_str(&format!(" · {} more below", max_scroll - off));
    }
    f.render_widget(
        Paragraph::new(Line::styled(hint, Style::new().fg(pal().muted))),
        hint_rect,
    );
}

fn screen_title(app: &App) -> &'static str {
    match app.screen {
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
    }
}

const SIDEBAR_MIN_WIDTH: u16 = 124;
const SIDEBAR_WIDTH: u16 = 22;

fn draw_sidebar(f: &mut Frame, area: Rect, app: &App) {
    let block = Block::new()
        .borders(Borders::RIGHT)
        .border_style(Style::new().fg(pal().grid_line))
        .padding(Padding::new(1, 1, 1, 1));
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let brand_h = 4u16.min(inner.height);
    let nav_h = 7u16.min(inner.height.saturating_sub(brand_h));
    let foot_h = 4u16.min(inner.height.saturating_sub(brand_h + nav_h));
    let ctx_h = inner.height.saturating_sub(brand_h + nav_h + foot_h);
    let [brand_rect, nav_rect, ctx_rect, foot_rect] = Layout::vertical([
        Constraint::Length(brand_h),
        Constraint::Length(nav_h),
        Constraint::Length(ctx_h),
        Constraint::Length(foot_h),
    ])
    .areas(inner);

    let brand = vec![
        Line::from(vec![
            Span::styled(format!("{} ", icon("🎓", "@")), Style::new().fg(pal().accent_alt)),
            Span::styled("Marks Entry", Style::new().fg(pal().accent).bold()),
        ]),
        Line::styled("VIT Pune", Style::new().fg(pal().muted)),
        Line::default(),
    ];
    f.render_widget(Paragraph::new(brand), brand_rect);

    let active = match app.screen {
        Screen::Menu => 0,
        Screen::Setup => 1,
        Screen::List => 2,
        Screen::Query => 3,
        Screen::Student => 4,
        _ => 2,
    };
    let nav = ["Main menu", "New entry", "Saved batches", "Marks query", "Student sheet"];
    if nav_rect.height > 0 {
        f.render_widget(
            Paragraph::new(Line::styled(" NAVIGATION", Style::new().fg(pal().muted).bold())),
            Rect::new(nav_rect.x, nav_rect.y, nav_rect.width, 1),
        );
    }
    for (i, label) in nav.iter().enumerate() {
        let row_y = nav_rect.y + 1 + i as u16;
        if row_y >= nav_rect.bottom() {
            break;
        }
        let rect = Rect::new(nav_rect.x, row_y, nav_rect.width, 1);
        let is_active = i == active;
        let row_style = if is_active { Style::new().bg(pal().selection) } else { Style::new() };
        let fg = if is_active { on(pal().selection) } else { pal().fg };
        let marker = if is_active { "▸ " } else { "  " };
        let text = fit_text(&format!(" {marker}{label}"), rect.width as usize);
        let line = Line::from(Span::styled(text, Style::new().fg(fg).bold())).style(row_style);
        f.render_widget(Paragraph::new(line), rect);
        app.register_hit(rect, HitTarget::SidebarNav(i));
    }

    let mut ctx: Vec<Line> = vec![Line::styled(" WORKSPACE", Style::new().fg(pal().muted).bold())];
    let w = inner.width as usize;
    let batch = app
        .grid
        .as_ref()
        .map(|g| g.name.clone())
        .or_else(|| app.batch_hub.as_ref().map(|h| h.group.name.clone()))
        .or_else(|| app.consolidated.as_ref().map(|c| c.group.name.clone()));
    if let Some(name) = batch {
        ctx.push(Line::styled(fit_text(&name, w), Style::new().fg(pal().accent_alt).bold()));
    }
    if let Some(g) = app.grid.as_ref() {
        if !g.exam_name.trim().is_empty() {
            ctx.push(Line::styled(fit_text(&g.exam_name, w), Style::new().fg(pal().fg)));
        }
    }
    ctx.push(Line::styled(fit_text(screen_title(app), w), Style::new().fg(pal().muted)));
    f.render_widget(Paragraph::new(ctx), ctx_rect);

    let footer = vec![
        Line::styled("─".repeat(w), Style::new().fg(pal().grid_line)),
        Line::styled(
            fit_text(current_theme().label(), w),
            Style::new().fg(pal().accent_alt).bold(),
        ),
        Line::styled("t  cycle theme", Style::new().fg(pal().muted)),
        Line::styled("?  help   :  palette", Style::new().fg(pal().muted)),
    ];
    f.render_widget(Paragraph::new(footer), foot_rect);
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let bg = pal().bg;
    if bg != Color::Reset {
        f.render_widget(Block::new().style(Style::new().bg(bg)), f.area());
    }
    app.hits.borrow_mut().clear();
    let student_help: &[(&str, &str)] = if app.student_view.typing_lookup {
        &[("Enter", "show marksheet"), ("Esc", "back")]
    } else {
        &[("←→", "student"), ("↑↓", "questions"), ("/", "find"), ("x", "export"), ("Esc", "back")]
    };
    let help_items: &[(&str, &str)] = if app.details.is_some() {
        &[
            ("Tab/↑↓", "field"),
            ("←→", "subject"),
            ("Enter", "next/save"),
            ("Esc", "cancel"),
        ]
    } else {
        match app.screen {
        Screen::Menu => &[
            ("↑↓", "select"),
            ("Enter", "open"),
            ("n/v/m/s", "jump"),
            ("t", "cycle theme"),
            ("?", "help"),
            ("q", "quit"),
        ],
        Screen::Setup => &[("Tab/↑↓", "field"), ("Enter", "next/start"), ("Esc", "back")],
        Screen::Entry => &[
            ("←↑↓→", "move"),
            ("A", "absent"),
            ("F2", "edit"),
            ("Ctrl+Z", "undo"),
            ("Ctrl+F", "empty"),
            ("Ctrl+L", "fill"),
            ("Ctrl+M", "max"),
            ("Ctrl+O", "COs"),
            ("Ctrl+G", "group"),
            ("Ctrl+S", "CSV"),
            ("Ctrl+N/D", "row"),
            ("[ ]", "section"),
            ("?", "help"),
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
            ("?", "help"),
            ("Esc", "back"),
        ],
        Screen::Batch => &[
            ("↑↓", "select"),
            ("Enter", "open"),
            ("n", "+ exam"),
            ("c", "consolidated"),
            ("r", "results"),
            ("a", "COs"),
            ("u", "manage"),
            ("x", "export"),
            ("d", "delete"),
            ("?", "help"),
            ("Esc", "back"),
        ],
        Screen::View => &[
            ("←↑↓→", "move"),
            ("[ ]", "exam"),
            (", .", "section"),
            ("Enter", "edit marks"),
            ("s", "student"),
            ("e", "exam info"),
            ("r/t", "sort"),
            ("m/w/p/c", "rules"),
            ("a", "COs"),
            ("v", "stats"),
            ("i", "import"),
            ("x", "export"),
            ("?", "help"),
            ("Esc", "back"),
        ],
        Screen::Consolidated => &[
            ("←↑↓→", "move"),
            ("r/t", "sort"),
            ("f", "subject"),
            ("p", "pass"),
            ("e", "profile/grades"),
            ("a", "COs"),
            ("v", "stats"),
            ("x", "export"),
            ("?", "help"),
            ("Esc", "back"),
        ],
        Screen::Attainment => {
            if matches!(app.attain_mode, AttainMode::Combined { .. }) {
                &[("←→/t", "target %"), ("↑↓", "select"), ("x", "export"), ("?", "help"), ("Esc", "back")]
            } else {
                &[
                    ("c", "map COs"),
                    ("m", "max marks"),
                    ("←→/t", "target %"),
                    ("↑↓", "select"),
                    ("x", "export"),
                    ("?", "help"),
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
            ("?", "help"),
            ("Esc", "back"),
        ],
        Screen::Student => student_help,
        Screen::Stats => &[("Esc", "back"), ("?", "help"), ("q", "back")],
        }
    };
    let footer_help = help_lines(help_items, f.area().width.saturating_sub(1) as usize, 2);
    let status_line = app.status.as_ref().map(|(msg, ok)| {
        Line::styled(msg.clone(), Style::new().fg(if *ok { pal().pass_fg } else { pal().fail_fg }))
    });
    let footer_h = (footer_help.len() + usize::from(status_line.is_some())).clamp(2, 3) as u16;
    let (sidebar, main_area) = if f.area().width >= SIDEBAR_MIN_WIDTH {
        let [side, main] = Layout::horizontal([
            Constraint::Length(SIDEBAR_WIDTH),
            Constraint::Fill(1),
        ])
        .areas(f.area());
        (Some(side), main)
    } else {
        (None, f.area())
    };
    if let Some(side) = sidebar {
        draw_sidebar(f, side, app);
    }
    let [head, body, foot] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(5), Constraint::Length(footer_h)])
            .areas(main_area);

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
            Span::styled(format!(" {} Marks Entry ", icon("📝", "*")), Style::new().fg(on(pal().selection)).bg(pal().selection).bold()),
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
                draw_grid(f, body, g, true, None);
            }
        }
        Screen::View => {
            if let Some(g) = app.grid.as_mut() {
                let details = app.details.as_ref();
                draw_grid(f, body, g, false, details);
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
                clear_area(f, area);
                f.render_widget(
                    Paragraph::new(vec![
                        Line::raw(t.as_str()),
                        Line::raw(""),
                        Line::styled("Esc / Enter to close", Style::new().fg(pal().muted)),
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
                clear_area(f, area);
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
                clear_area(f, area);
                let list_items = items.iter().enumerate().map(|(i, it)| {
                    let selected = i == *sel;
                    ListItem::new(Line::from(vec![
                        Span::raw(" "),
                        Span::styled(
                            format!("[{}]", i + 1),
                            if selected { Style::new().fg(on(pal().selection)).bold() } else { Style::new().fg(pal().accent_alt).bold() },
                        ),
                        Span::raw("  "),
                        Span::styled(
                            format!("{:<30}", it.label),
                            if selected { Style::new().fg(on(pal().selection)).bold() } else { Style::new().fg(pal().fg).bold() },
                        ),
                        Span::styled(
                            it.desc,
                            if selected { Style::new().fg(on(pal().selection)) } else { Style::new().fg(pal().muted) },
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
                let offset = st.offset();
                let visible = list_rect.height as usize;
                for i in 0..visible {
                    let idx = offset + i;
                    if idx >= items.len() {
                        break;
                    }
                    app.register_hit(
                        Rect::new(list_rect.x, list_rect.y + i as u16, list_rect.width, 1),
                        HitTarget::ModalRow(idx),
                    );
                }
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
            Modal::ExamSettings(s) => draw_exam_settings(f, s),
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
            Modal::SectionList { batch_name, sections, counts, overlaps, sel, .. } => {
                let entries = sections
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let mut spans = vec![
                            Span::styled(
                                format!("{:<6}", if s.label.trim().is_empty() { "S?" } else { s.label.as_str() }),
                                Style::new().fg(pal().accent_alt).bold(),
                            ),
                            Span::styled(
                                format!("{}  –  {}  ", s.start_roll, s.end_roll),
                                Style::new().fg(pal().fg),
                            ),
                            Span::styled(
                                format!("{} students", counts.get(i).copied().unwrap_or(0)),
                                Style::new().fg(pal().muted),
                            ),
                        ];
                        if overlaps.get(i).copied().unwrap_or(0) > 0 {
                            spans.push(Span::styled(
                                format!("  ⚠ {} overlap", overlaps[i]),
                                Style::new().fg(pal().fail_fg).bold(),
                            ));
                        }
                        Line::from(spans)
                    })
                    .collect();
                draw_manager_list(
                    f,
                    &format!(" {} Sections · {batch_name} ", icon("🧩", "=")),
                    entries,
                    *sel,
                    "No sections yet. Press a to add one (e.g. S1: 21BCE001 – 21BCE030).",
                    "a add   e/Enter edit   d delete   ↑↓ select   Esc close",
                    app,
                );
            }
            Modal::SectionInput { fields, focus, error, .. } => draw_fields_modal(
                f,
                &format!(" {} Section ", icon("🧩", "=")),
                &["Label (e.g. S1)", "Starting roll number", "Ending roll number"],
                fields,
                *focus,
                error.as_deref(),
                "Tab/↑↓ field   Enter save   Esc cancel",
            ),
            Modal::SubjectList { batch_name, subjects, sel, .. } => {
                let entries = subjects
                    .iter()
                    .map(|s| {
                        Line::from(vec![
                            Span::styled(
                                format!("{:<8}", if s.code.trim().is_empty() { "—" } else { s.code.as_str() }),
                                Style::new().fg(pal().accent_alt).bold(),
                            ),
                            Span::styled(
                                if s.name.trim().is_empty() { "(no name)".to_string() } else { s.name.clone() },
                                Style::new().fg(pal().fg),
                            ),
                        ])
                    })
                    .collect();
                draw_manager_list(
                    f,
                    &format!(" {} Subjects · {batch_name} ", icon("📚", "#")),
                    entries,
                    *sel,
                    "No subjects yet. Press a to add one (name + code).",
                    "a add   e/Enter edit   d delete   ↑↓ select   Esc close",
                    app,
                );
            }
            Modal::SubjectInput { fields, focus, error, .. } => draw_fields_modal(
                f,
                &format!(" {} Subject ", icon("📚", "#")),
                &["Subject name", "Subject code (e.g. DS201)"],
                fields,
                *focus,
                error.as_deref(),
                "Tab/↑↓ field   Enter save   Esc cancel",
            ),
            Modal::StudentList { students, sel, filter, filtering, .. } => {
                let visible = student_matches(students, filter);
                let entries = visible
                    .iter()
                    .map(|&i| &students[i])
                    .map(|s| {
                        Line::from(vec![
                            Span::styled(
                                format!("{:<12}", if s.roll_number.trim().is_empty() { "—" } else { s.roll_number.trim() }),
                                Style::new().fg(pal().accent_alt).bold(),
                            ),
                            Span::styled(fit_text(&s.name, 24), Style::new().fg(pal().fg)),
                            Span::styled(
                                if s.prn.trim().is_empty() { String::new() } else { format!("  PRN {}", s.prn) },
                                Style::new().fg(pal().muted),
                            ),
                        ])
                    })
                    .collect();
                let hint = if *filtering {
                    format!("Filter: {}▏   Enter keep · Esc clear", filter)
                } else if filter.is_empty() {
                    "a add · e/Enter edit · d delete · / filter · ↑↓ select · Esc close".to_string()
                } else {
                    format!("Filter: \"{filter}\" · / edit · a add · e edit · d delete · Esc close")
                };
                draw_manager_list(
                    f,
                    &format!(" Students · {}/{} ", visible.len(), students.len()),
                    entries,
                    *sel,
                    if students.is_empty() {
                        "No students yet. Press a to add one (or import a roster with u → 1)."
                    } else if visible.is_empty() {
                        "No students match this filter. Press / to edit or Esc to clear."
                    } else {
                        ""
                    },
                    &hint,
                    app,
                );
            }
            Modal::StudentInput { edit_roll, fields, focus, error, .. } => {
                let labels: &[&str] = if edit_roll.is_some() {
                    &["Roll number (fixed)", "PRN", "Name"]
                } else {
                    &["Roll number", "PRN", "Name"]
                };
                draw_fields_modal(
                    f,
                    &format!(" {} Student ", icon("🎓", "@")),
                    labels,
                    fields,
                    *focus,
                    error.as_deref(),
                    "Tab/↑↓ field   Enter save   Esc cancel",
                );
            }
            Modal::ManageMenu { batch_name, sel, .. } => {
                let entries = [
                    ("Import shared roster", "PRN, Name, Roll CSV/TXT"),
                    ("Sections", "roll-number ranges"),
                    ("Subjects", "name + code"),
                    ("Project groups", "group number + project title"),
                    ("Students", "add / remove / edit the roster"),
                    ("Semester profile", "shared settings, grades & subject catalog"),
                ]
                .iter()
                .enumerate()
                .map(|(i, (label, desc))| {
                    Line::from(vec![
                        Span::styled(format!("[{}] ", i + 1), Style::new().fg(pal().accent_alt).bold()),
                        Span::styled(format!("{:<18}", label), Style::new().fg(pal().fg).bold()),
                        Span::styled(*desc, Style::new().fg(pal().muted)),
                    ])
                })
                .collect();
                draw_manager_list(
                    f,
                    &format!(" {} Manage Batch · {batch_name} ", icon("⚙", "=")),
                    entries,
                    *sel,
                    "",
                    "Enter/1-6 open   ↑↓ select   Esc close",
                    app,
                );
            }
            Modal::CommandPalette { input, sel, commands, filtered } => {
                draw_palette(f, input, *sel, commands, filtered, app);
            }
            Modal::ProjectGroupList { batch_name, groups, sel, .. } => {
                let entries = groups
                    .iter()
                    .map(|g| {
                        Line::from(vec![
                            Span::styled(format!("{:<4}", g.number), Style::new().fg(pal().accent_alt).bold()),
                            Span::styled(
                                format!(" {} students  ", g.members),
                                Style::new().fg(pal().muted),
                            ),
                            Span::styled(
                                if g.title.trim().is_empty() { "— no project title".into() } else { g.title.clone() },
                                if g.title.trim().is_empty() {
                                    Style::new().fg(pal().muted)
                                } else {
                                    Style::new().fg(pal().fg).bold()
                                },
                            ),
                        ])
                    })
                    .collect();
                draw_manager_list(
                    f,
                    &format!(" {} Project Groups · {batch_name} ", icon("👥", "@")),
                    entries,
                    *sel,
                    "No project groups yet. Press a to add one (group number + project title).",
                    "a add   A assign students   e/Enter edit   d delete   ↑↓ select   Esc close",
                    app,
                );
            }
            Modal::ProjectGroupInput { fields, focus, error, .. } => draw_fields_modal(
                f,
                &format!(" {} Project Group ", icon("👥", "@")),
                &["Group number (manual)", "Project title"],
                fields,
                *focus,
                error.as_deref(),
                "Tab/↑↓ field   Enter save   Esc cancel",
            ),
            Modal::GroupAssign { group_number, students, current, marked, sel, filter, filtering, .. } => {
                let visible = student_matches(students, filter);
                let entries = visible
                    .iter()
                    .map(|&i| &students[i])
                    .map(|s| {
                        let key = s.roll_number.trim().to_ascii_lowercase();
                        let checked = marked.contains(&key);
                        let mut spans = vec![
                            Span::styled(
                                if checked { "[✓] " } else { "[ ] " },
                                if checked {
                                    Style::new().fg(pal().pass_fg).bold()
                                } else {
                                    Style::new().fg(pal().muted)
                                },
                            ),
                            Span::styled(
                                format!("{:<12}", s.roll_number),
                                Style::new().fg(pal().fg).bold(),
                            ),
                            Span::styled(fit_text(&s.name, 22), Style::new().fg(pal().fg)),
                        ];
                        if let Some(cur) = current.get(&key).filter(|c| !c.is_empty()) {
                            spans.push(Span::styled(format!("  now: {cur}"), Style::new().fg(pal().muted)));
                        }
                        Line::from(spans)
                    })
                    .collect();
                let hint = if *filtering {
                    format!("Filter: {}▏   Enter keep · Esc clear", filter)
                } else if filter.is_empty() {
                    "Space toggle · a all · n none · / filter · ↑↓ select · Enter save · Esc cancel".to_string()
                } else {
                    format!("Filter: \"{filter}\" · / edit · Space toggle · a visible · n none · Enter save")
                };
                draw_manager_list(
                    f,
                    &format!(" Assign Students to Group {group_number} · {}/{} ", visible.len(), students.len()),
                    entries,
                    *sel,
                    if students.is_empty() {
                        "No students to assign yet. Import a roster first."
                    } else if visible.is_empty() {
                        "No students match this filter. Press / to edit or Esc to clear."
                    } else {
                        ""
                    },
                    &hint,
                    app,
                );
            }
            Modal::GroupMark { group_number, question, value, error } => draw_input_modal(
                f,
                &format!(" {} Group Mark · {group_number} · Q{question} ", icon("👥", "@")),
                "Mark applied to every non-absent student in this group:",
                value,
                error.as_deref(),
                "Adjust individual students afterwards in the grid.",
                "Enter apply   Delete clear   Esc cancel",
            ),
            Modal::FillColumn { question, value, error } => draw_input_modal(
                f,
                &format!(" {} Fill Q{question} · Whole Column ", icon("📝", "=")),
                "Mark applied to every non-absent student for this question:",
                value,
                error.as_deref(),
                "Blank clears the column. Undo with Ctrl+Z in Entry.",
                "Enter apply   Delete clear   Esc cancel",
            ),
            Modal::Help { scroll } => draw_help_modal(f, app, *scroll),
            Modal::AddAssessment { default_students, has_roster, fields, focus, error, .. } => {
                let area = centered(f.area(), 64, 25);
                clear_area(f, area);
                let outer = Block::bordered()
                    .title(format!(" {} Add Assessment to Batch ", icon("➕", "+")))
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
                let [r2_l, r2_r] = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(r2);
                let [r3_l, r3_r] = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(r3);
                let roster_hint = if *has_roster { " from roster" } else { "" };
                let slots = [
                    (r0, 0, "Assessment name (e.g. Mid Sem, Practicals, End Sem)".to_string()),
                    (r1, 1, "Subject (name or code; manage with u)".to_string()),
                    (r2_l, 2, "Type (t = Theory / p = Practical)".to_string()),
                    (r2_r, 3, "Questions (1-50)".to_string()),
                    (r3_l, 4, format!("Students (blank = {default_students}{roster_hint})")),
                    (r3_r, 5, "Weight / scale total to (optional, e.g. 20)".to_string()),
                    (r4, 6, "Set max marks per Q? (y/n)".to_string()),
                    (r5, 7, "Sections (blank = all; e.g. 1,3 or S1,S3)".to_string()),
                ];
                for (rect, i, label) in slots {
                    let focused = *focus == i;
                    let style = if focused { Style::new().fg(pal().accent_alt) } else { Style::new().fg(pal().muted) };
                    let type_label = if fields[2].trim().is_empty() { "Theory" } else { fields[2].as_str() };
                    let type_text = format!("{type_label} (press t / p)");
                    let toggle = if fields[6] == "y" {
                        format!("{} Yes (set Q1..Qn next)", icon("✅", "+"))
                    } else {
                        format!("{} No (press m / Ctrl+M later)", icon("⬜", "[ ]"))
                    };
                    let text = match i {
                        2 => type_text.as_str(),
                        6 => toggle.as_str(),
                        _ => fields[i].as_str(),
                    };
                    f.render_widget(
                        Paragraph::new(text).block(
                            Block::bordered().border_style(style).title(format!(" {label} ")),
                        ),
                        rect,
                    );
                    if focused && i != 2 && i != 6 {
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
                clear_area(f, area);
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
                clear_area(f, area);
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
                                Style::new().fg(on(pal().selection)).bold()
                            } else {
                                Style::new().fg(pal().accent_alt).bold()
                            },
                        ),
                        Span::raw("  "),
                        Span::styled(
                            format!("{:<20}", label),
                            if selected {
                                Style::new().fg(on(pal().selection)).bold()
                            } else {
                                Style::new().fg(pal().fg).bold()
                            },
                        ),
                        Span::styled(
                            *desc,
                            if selected {
                                Style::new().fg(on(pal().selection))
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
                let offset = st.offset();
                let visible = list_rect.height as usize;
                for i in 0..visible {
                    let idx = offset + i;
                    if idx >= 4 {
                        break;
                    }
                    app.register_hit(
                        Rect::new(list_rect.x, list_rect.y + i as u16, list_rect.width, 1),
                        HitTarget::ModalRow(idx),
                    );
                }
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
                clear_area(f, area);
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
                app.register_hit(Rect::new(inner.x, inner.y + 2, inner.width, 1), HitTarget::ModalRow(0));
                app.register_hit(Rect::new(inner.x, inner.y + 4, inner.width, 1), HitTarget::ModalRow(1));
                f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
            }
            Modal::Ff876Preview { batch_name, meta, .. } => {
                let ids = match (meta.show_roll, meta.show_prn) {
                    (true, true) => "Roll number + PRN",
                    (true, false) => "Roll number only",
                    (false, true) => "PRN only",
                    (false, false) => "Neither (names only)",
                };
                let lines = vec![
                    Line::styled("Check the form details before generating.", Style::new().fg(pal().muted)),
                    Line::raw(""),
                    Line::from(vec![Span::styled("Department: ", Style::new().bold()), Span::raw(meta.department.as_str())]),
                    Line::from(vec![Span::styled("Course Name: ", Style::new().bold()), Span::raw(meta.course_name.as_str())]),
                    Line::from(vec![Span::styled("Course Code: ", Style::new().bold()), Span::raw(meta.course_code.as_str())]),
                    Line::from(vec![Span::styled("Year / Div / Branch: ", Style::new().bold()), Span::raw(meta.year_div_branch.as_str())]),
                    Line::from(vec![Span::styled("Faculty: ", Style::new().bold()), Span::raw(meta.faculty_name.as_str())]),
                    Line::from(vec![Span::styled("Viewing slot: ", Style::new().bold()), Span::raw(meta.viewing_slot.as_str())]),
                    Line::from(vec![Span::styled("Student identifiers: ", Style::new().bold()), Span::raw(ids)]),
                    Line::raw(""),
                    Line::styled(
                        "Metadata is remembered per subject, shared by every batch using it.",
                        Style::new().fg(pal().muted),
                    ),
                    Line::styled(
                        "Enter generate   e edit details   r/p toggle identifiers   Esc cancel",
                        Style::new().fg(pal().accent),
                    ),
                ];
                let area = centered(f.area(), 74, 24);
                clear_area(f, area);
                f.render_widget(
                    Paragraph::new(lines).wrap(Wrap { trim: true }).block(
                        Block::bordered()
                            .title(format!(" {} FF: 876 Preview · {batch_name} ", icon("👁", "o")))
                            .border_type(BorderType::Rounded)
                            .border_style(Style::new().fg(pal().accent))
                            .padding(Padding::horizontal(1)),
                    ),
                    area,
                );
            }
            Modal::ProfileList { batch_name, profiles, active_id, sel, .. } => {
                let entries = profiles
                    .iter()
                    .map(|p| {
                        let active = if p.id == *active_id { "● " } else { "  " };
                        let mut spans = vec![
                            Span::styled(
                                format!("{active}{:<24}", p.name),
                                Style::new().fg(if p.id == *active_id { pal().pass_fg } else { pal().accent_alt }).bold(),
                            ),
                            Span::styled(
                                format!("CO ≥ {}%  ", db::fmt(p.co_target)),
                                Style::new().fg(pal().fg),
                            ),
                            Span::styled(
                                format!("{} grade bands", p.grade_bands.len()),
                                Style::new().fg(pal().muted),
                            ),
                        ];
                        if p.theory_pass.is_some() || p.practical_pass.is_some() {
                            spans.push(Span::styled(
                                format!(
                                    "  ·  pass T {}% / P {}%",
                                    p.theory_pass.map(db::fmt).unwrap_or_else(|| "–".into()),
                                    p.practical_pass.map(db::fmt).unwrap_or_else(|| "–".into())
                                ),
                                Style::new().fg(pal().muted),
                            ));
                        }
                        Line::from(spans)
                    })
                    .collect();
                draw_manager_list(
                    f,
                    &format!(" {} Semester Profiles · {batch_name} ", icon("🎓", "@")),
                    entries,
                    *sel,
                    "No profiles yet. Press a to create one (e.g. Semester 5).",
                    "a add   e edit   d delete   Enter use for this batch   ↑↓ select   Esc close",
                    app,
                );
            }
            Modal::ProfileInput { fields, focus, error, .. } => draw_fields_modal(
                f,
                &format!(" {} Semester Profile ", icon("🎓", "@")),
                &[
                    "Profile name",
                    "Grade bands (90:A+,80:A,70:B+)",
                    "CO target %",
                    "Theory pass % (optional)",
                    "Practical pass % (optional)",
                ],
                fields,
                *focus,
                error.as_deref(),
                "Tab/↑↓ field   Enter save   Esc cancel",
            ),
            Modal::SectionResults { batch_name, rows, sel, .. } => {
                let entries = rows
                    .iter()
                    .map(|r| {
                        let mut spans = vec![
                            Span::styled(
                                format!("{:<14}", r.scope),
                                Style::new().fg(pal().muted),
                            ),
                            Span::styled(
                                format!("{:<14}", r.label),
                                Style::new().fg(pal().accent_alt).bold(),
                            ),
                            Span::styled(
                                format!("{:>3} students  ", r.students),
                                Style::new().fg(pal().fg),
                            ),
                            Span::styled(
                                format!(
                                    "avg {}  ",
                                    r.avg_pct.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "–".into())
                                ),
                                Style::new().fg(pal().fg),
                            ),
                            Span::styled(
                                format!(
                                    "pass {}  ",
                                    r.pass_rate.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "–".into())
                                ),
                                Style::new().fg(pal().pass_fg),
                            ),
                        ];
                        for (co, pct) in &r.co {
                            spans.push(Span::styled(
                                format!("{co} {}  ", pct.map(|v| format!("{v:.0}%")).unwrap_or_else(|| "–".into())),
                                Style::new().fg(pal().muted),
                            ));
                        }
                        Line::from(spans)
                    })
                    .collect();
                draw_manager_list(
                    f,
                    &format!(" {} Section & Project Group Results · {batch_name} ", icon("📊", "=")),
                    entries,
                    *sel,
                    "No students or sections to summarize yet.",
                    "x export   e profile/grades   ↑↓ select   Esc close",
                    app,
                );
            }
        }
    }
}