use super::*;

pub(super) fn draw_menu(f: &mut Frame, area: Rect, app: &App) {
    let total_batches = app.batches.len();
    let complete_batches = app.batches.iter().filter(|b| b.missing == 0).count();
    let pending_batches = total_batches.saturating_sub(complete_batches);

    let show_banner = area.height >= 14 && area.width >= 56;
    let card_w = 62u16.min(area.width);
    let list_h = 7u16;

    let menu_area = if show_banner {
        let banner_h = 4u16;
        let block_h = banner_h + 2 + list_h;
        let v_area = centered(area, area.width, block_h);
        let [banner_rect, stats_rect, list_rect] = Layout::vertical([
            Constraint::Length(banner_h),
            Constraint::Length(2),
            Constraint::Length(list_h),
        ])
        .areas(v_area);

        let masthead = vec![
            Line::from(vec![
                Span::styled(format!("{}  ", icon("🎓", "@")), Style::new().fg(pal().accent_alt)),
                Span::styled("VIT Pune", Style::new().fg(pal().accent_alt).bold()),
                Span::styled("  ·  Academic assessment workspace", Style::new().fg(pal().muted)),
            ])
            .alignment(Alignment::Center),
            Line::from(Span::styled("Marks Entry", Style::new().fg(pal().accent).bold()))
                .alignment(Alignment::Center),
            Line::from(Span::styled("Exam marks entry, review & export", Style::new().fg(pal().fg)))
                .alignment(Alignment::Center),
            Line::default(),
        ];
        f.render_widget(Paragraph::new(masthead), banner_rect);

        let theme_footer = Line::from(vec![
            Span::styled(format!("{} DB: ", icon("💾", "")), Style::new().fg(pal().muted)),
            Span::styled(db::db_path_short(), Style::new().fg(pal().accent)),
            Span::styled("  ·  Theme: ", Style::new().fg(pal().muted)),
            Span::styled(current_theme().label(), Style::new().fg(pal().accent_alt).bold()),
            Span::styled(" (t)", Style::new().fg(pal().muted)),
        ])
        .alignment(Alignment::Center);
        let stats_lines = if total_batches == 0 {
            vec![
                Line::from(vec![
                    Span::styled(format!(" {} ", icon("👋", "*")), Style::new().fg(pal().accent_alt).bold()),
                    Span::styled(
                        "No batches yet — press n to create your first batch.",
                        Style::new().fg(pal().fg).bold(),
                    ),
                ])
                .alignment(Alignment::Center),
                theme_footer,
            ]
        } else {
            vec![
                Line::from(vec![
                    Span::styled(format!("{} Batches: ", icon("📚", "#")), Style::new().fg(pal().muted)),
                    Span::styled(total_batches.to_string(), Style::new().fg(pal().fg).bold()),
                    Span::styled(format!("   {} Complete: ", icon("✅", "+")), Style::new().fg(pal().muted)),
                    Span::styled(complete_batches.to_string(), Style::new().fg(pal().pass_fg).bold()),
                    Span::styled(format!("   {} Pending: ", icon("⏳", "~")), Style::new().fg(pal().muted)),
                    Span::styled(
                        pending_batches.to_string(),
                        Style::new().fg(if pending_batches > 0 { pal().accent_alt } else { pal().muted }).bold(),
                    ),
                ])
                .alignment(Alignment::Center),
                theme_footer,
            ]
        };
        f.render_widget(Paragraph::new(stats_lines), stats_rect);

        centered(list_rect, card_w, list_h)
    } else {
        centered(area, card_w, list_h)
    };

    let view_badge = match total_batches {
        0 => "none yet".to_string(),
        1 => "1 saved".to_string(),
        n => format!("{n} saved"),
    };
    let entries: [(&str, String, &str); 5] = [
        ("n", format!("{} New entry", icon("📝", "*")), "Create a batch"),
        ("v", format!("{} View saved batches", icon("📚", "#")), view_badge.as_str()),
        ("m", format!("{} Marks query", icon("🔍", "?")), "Search & filter"),
        ("s", format!("{} Student marksheet", icon("🎓", "@")), "Single-student view"),
        ("q", format!("{} Quit", icon("🚪", "x")), "Exit"),
    ];
    let items = entries.iter().enumerate().map(|(i, (key, title, desc))| {
        let selected = app.menu_sel == i;
        let line = Line::from(vec![
            Span::raw(" "),
            Span::styled(
                format!("[{key}]"),
                if selected { Style::new().fg(on(pal().selection)).bold() } else { Style::new().fg(pal().accent_alt).bold() },
            ),
            Span::raw("  "),
            Span::styled(
                format!("{:<22}", title),
                if selected { Style::new().fg(on(pal().selection)).bold() } else { Style::new().fg(pal().fg).bold() },
            ),
            Span::styled(
                *desc,
                if selected { Style::new().fg(on(pal().selection)) } else { Style::new().fg(pal().muted) },
            ),
        ]);
        ListItem::new(line)
    });

    let list = List::new(items)
        .highlight_symbol("▶ ")
        .highlight_style(hl())
        .block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(pal().accent))
                .padding(Padding::horizontal(1))
                .title(if total_batches == 0 {
                    format!(" {} Main Menu — press n to create your first batch ", icon("📋", "="))
                } else {
                    format!(" {} Main Menu ", icon("📋", "="))
                }),
        );
    let mut st = ListState::default().with_selected(Some(app.menu_sel));
    f.render_stateful_widget(list, menu_area, &mut st);
    // Five fixed menu rows live inside the card's inner area, one line each.
    let inner = menu_area.inner(Margin { vertical: 1, horizontal: 2 });
    for i in 0..5u16 {
        if i < inner.height {
            app.register_hit(Rect::new(inner.x, inner.y + i, inner.width, 1), HitTarget::Menu(i as usize));
        }
    }
}

pub(super) fn draw_setup(f: &mut Frame, area: Rect, app: &App) {
    let expanded = area.height >= 19 && area.width >= 66;
    let form_h = if expanded { 20 } else { 16 };
    let r = centered(area, 68, form_h.min(area.height));
    let outer = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().accent))
        .padding(Padding::horizontal(1))
        .title(format!(" {} New Entry · Create a Batch ", icon("📝", "*")));
    let inner = outer.inner(r);
    f.render_widget(outer, r);
    let [intro_rect, row1, row2, row3, row4, _spacer, footer_rect] = Layout::vertical([
        Constraint::Length(if expanded { 1 } else { 0 }),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(inner);
    if expanded {
        f.render_widget(
            Paragraph::new(Line::styled(
                "Fill in the batch details below. Fields marked * are required.",
                Style::new().fg(pal().muted),
            )),
            intro_rect,
        );
    }
    let [r2_l, r2_r] = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(row2);
    let [r3_l, r3_r] = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(row3);

    let slots = [
        (row1, "Batch name *", "e.g. CSDS-A"),
        (r2_l, "Students (1–1000) *", "e.g. 60 (roster overrides)"),
        (r2_r, "Questions (1–50) *", "e.g. 5"),
        (r3_l, "Per-question max marks? (y/n)", ""),
        (r3_r, "Pass total (optional)", "e.g. 25"),
        (row4, "Roster CSV/TXT path (optional)", "e.g. students.csv"),
    ];
    for (i, (rect, label, placeholder)) in slots.into_iter().enumerate() {
        let focused = app.setup.focus == i;
        let style = if focused { Style::new().fg(pal().accent_alt) } else { Style::new().fg(pal().muted) };
        let toggle_text = if app.setup.fields[3] == "y" {
            format!("{} Yes (set Q1..Qn next)", icon("✅", "+"))
        } else {
            format!("{} No (Ctrl+M later)", icon("⬜", "[ ]"))
        };
        let (text, placeholder_shown) = if i == 3 {
            (toggle_text.as_str(), false)
        } else if app.setup.fields[i].is_empty() {
            (placeholder, true)
        } else {
            (app.setup.fields[i].as_str(), false)
        };
        let paragraph = Paragraph::new(text).block(
            Block::bordered().border_style(style).title(format!(" {label} ")),
        );
        f.render_widget(
            if placeholder_shown {
                paragraph.style(Style::new().fg(pal().muted))
            } else {
                paragraph
            },
            rect,
        );
        if focused && i != 3 {
            let x = rect.x + 1 + app.setup.fields[i].chars().count() as u16;
            f.set_cursor_position((x.min(rect.right().saturating_sub(2)), rect.y + 1));
        }
    }
    let focus_hint = match app.setup.focus {
        0 => "Batch name appears in saved lists and exports.",
        1 => "Students: 1–1000. A roster file overrides this.",
        2 => "Questions per assessment: 1–50.",
        3 => "Use y / Space to toggle per-question max marks.",
        4 => "Optional pass total. Blank disables pass/fail checks.",
        _ => "CSV: PRN, Name, Roll · TXT: one roll per line.",
    };
    let roster_note = {
        let path = app.setup.fields[5].trim();
        if path.is_empty() || !std::path::Path::new(path).is_file() {
            None
        } else {
            match db::parse_students_csv(path) {
                Ok(students) => Some((format!("Roster: {} student(s) parsed", students.len()), true)),
                Err(msg) => Some((msg, false)),
            }
        }
    };
    let footer_line = match &app.setup.error {
        Some(msg) => Line::from(vec![
            Span::styled("⚠ ", Style::new().fg(pal().fail_fg).bold()),
            Span::styled(msg.as_str(), Style::new().fg(pal().fail_fg)),
        ]),
        None => {
            let mut spans = vec![
                Span::styled("ℹ ", Style::new().fg(pal().accent).bold()),
                Span::styled(focus_hint.to_string(), Style::new().fg(pal().muted)),
            ];
            if let Some((note, ok)) = roster_note {
                spans.push(Span::styled("  ·  ", Style::new().fg(pal().muted)));
                if ok {
                    spans.push(Span::styled(format!("{} {note}", icon("✓", "+")), Style::new().fg(pal().pass_fg).bold()));
                } else {
                    spans.push(Span::styled(format!("⚠ {note}"), Style::new().fg(pal().fail_fg)));
                }
            }
            Line::from(spans)
        }
    };
    f.render_widget(Paragraph::new(footer_line), footer_rect);
}

