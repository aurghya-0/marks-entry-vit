use super::*;

pub(super) fn draw_menu(f: &mut Frame, area: Rect, app: &App) {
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

pub(super) fn draw_setup(f: &mut Frame, area: Rect, app: &App) {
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

