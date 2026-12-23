use super::*;

/// A scrollable manager list (sections, project groups) with a hint line.
pub(super) fn draw_manager_list(
    f: &mut Frame,
    title: &str,
    entries: Vec<Line<'static>>,
    sel: usize,
    empty: &str,
    hint: &str,
    app: &App,
) {
    let entry_len = entries.len();
    let box_h = (entry_len.max(1) as u16 + 6).min(f.area().height);
    let area = centered(f.area(), 64, box_h);
    f.render_widget(Clear, area);
    let outer = Block::bordered()
        .title(title.to_string())
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().accent))
        .padding(Padding::horizontal(1));
    let inner = outer.inner(area);
    f.render_widget(outer, area);
    let [list_rect, hint_rect] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);
    if entries.is_empty() {
        f.render_widget(
            Paragraph::new(empty)
                .style(Style::new().fg(pal().muted))
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true }),
            list_rect,
        );
    } else {
        let items = entries.into_iter().map(ListItem::new);
        let list = List::new(items).highlight_symbol("▶ ").highlight_style(hl());
        let mut st = ListState::default().with_selected(Some(sel));
        f.render_stateful_widget(list, list_rect, &mut st);
        let offset = st.offset();
        let visible = list_rect.height as usize;
        for i in 0..visible {
            let idx = offset + i;
            if idx >= entry_len {
                break;
            }
            app.register_hit(
                Rect::new(list_rect.x, list_rect.y + i as u16, list_rect.width, 1),
                HitTarget::ModalRow(idx),
            );
        }
    }
    f.render_widget(
        Paragraph::new(Line::styled(hint.to_string(), Style::new().fg(pal().muted))),
        hint_rect,
    );
}

/// A stacked form of bordered text fields with an error/hint line.
pub(super) fn draw_fields_modal(
    f: &mut Frame,
    title: &str,
    labels: &[&str],
    fields: &[String],
    focus: usize,
    error: Option<&str>,
    hint: &str,
) {
    let h = labels.len() as u16 * 3 + 5;
    let area = centered(f.area(), 64, h);
    f.render_widget(Clear, area);
    let outer = Block::bordered()
        .title(title.to_string())
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().accent));
    let inner = outer.inner(area);
    f.render_widget(outer, area);
    let mut constraints: Vec<Constraint> = labels.iter().map(|_| Constraint::Length(3)).collect();
    constraints.push(Constraint::Min(1));
    let rects = Layout::vertical(constraints).split(inner);
    for (i, label) in labels.iter().enumerate() {
        let focused = i == focus;
        let style = if focused { Style::new().fg(pal().accent_alt) } else { Style::new().fg(pal().muted) };
        let rect = rects[i];
        f.render_widget(
            Paragraph::new(fields.get(i).map(String::as_str).unwrap_or(""))
                .block(Block::bordered().border_style(style).title(format!(" {label} "))),
            rect,
        );
        if focused {
            let x = rect.x + 1 + fields.get(i).map(|s| s.chars().count()).unwrap_or(0) as u16;
            f.set_cursor_position((x.min(rect.right().saturating_sub(2)), rect.y + 1));
        }
    }
    let footer = match error {
        Some(msg) => Line::styled(msg.to_string(), Style::new().fg(pal().fail_fg)),
        None => Line::styled(hint.to_string(), Style::new().fg(pal().muted)),
    };
    f.render_widget(Paragraph::new(footer).wrap(Wrap { trim: true }), rects[labels.len()]);
}

pub(super) fn draw_input_modal(
    f: &mut Frame,
    title: &str,
    prompt: &str,
    buf: &str,
    err: Option<&str>,
    hint: &str,
    keys_hint: &str,
) {
    let area = centered(f.area(), 64, 11);
    f.render_widget(Clear, area);
    let second = match err {
        Some(msg) => Line::from(vec![
            Span::styled(" ⚠ ", Style::new().fg(pal().fail_fg).bold()),
            Span::styled(msg, Style::new().fg(pal().fail_fg)),
        ]),
        None => Line::from(vec![
            Span::styled(" ℹ ", Style::new().fg(pal().accent).bold()),
            Span::styled(hint, Style::new().fg(pal().muted)),
        ]),
    };
    f.render_widget(
        Paragraph::new(vec![
            Line::raw(prompt),
            Line::from(vec![
                Span::styled("  > ", Style::new().fg(pal().accent).bold()),
                Span::styled(format!("{buf}▏"), Style::new().fg(pal().accent_alt).bold()),
            ]),
            Line::raw(""),
            second,
            Line::styled(keys_hint, Style::new().fg(pal().muted)),
        ])
        .wrap(Wrap { trim: true })
        .block(
            Block::bordered()
                .title(title)
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(pal().accent))
                .padding(Padding::horizontal(1)),
        ),
        area,
    );
}

pub(super) fn draw_per_q_modal(
    f: &mut Frame,
    fields: &[String],
    focus: usize,
    error: Option<&str>,
    title: &str,
    hint: &str,
) {
    let vis = (f.area().height.saturating_sub(11) as usize).clamp(3, 10).min(fields.len().max(1));
    let box_h = (vis as u16) + 7;
    let area = centered(f.area(), 68, box_h);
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
                Span::styled(format!("{arrow_l} ▶ {q_label} : "), Style::new().fg(pal().accent_alt).bold()),
                Span::styled(format!("{val}▏"), Style::new().fg(on(pal().accent_alt)).bg(pal().accent_alt).bold()),
                Span::styled(format!("  {arrow_r}"), Style::new().fg(pal().muted)),
            ]));
        } else {
            let display = if val.is_empty() { "—".to_string() } else { val.clone() };
            let val_style = if val.is_empty() { Style::new().fg(pal().muted) } else { Style::new().fg(pal().fg) };
            lines.push(Line::from(vec![
                Span::styled(format!("{arrow_l}   {q_label} : "), Style::new().fg(pal().accent)),
                Span::styled(display, val_style),
                Span::styled(format!("  {arrow_r}"), Style::new().fg(pal().muted)),
            ]));
        }
    }
    lines.push(Line::raw(""));
    lines.push(match error {
        Some(msg) => Line::from(vec![
            Span::styled(" ⚠ ", Style::new().fg(pal().fail_fg).bold()),
            Span::styled(msg, Style::new().fg(pal().fail_fg)),
        ]),
        None => Line::from(vec![
            Span::styled(" ℹ ", Style::new().fg(pal().accent).bold()),
            Span::styled(hint, Style::new().fg(pal().muted)),
        ]),
    });
    lines.push(Line::styled(
        "↑↓/Tab next Q   Ctrl+A copy to all   Enter save   Esc cancel",
        Style::new().fg(pal().muted),
    ));
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .title(Span::styled(title.to_string(), Style::new().fg(pal().accent).bold()))
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(pal().accent))
                .padding(Padding::horizontal(1)),
        ),
        area,
    );
}

/// The unified exam-settings panel with tabs for max marks, weight, pass and CO map.
pub(super) fn draw_exam_settings(f: &mut Frame, s: &ExamSettingsState) {
    let vis = (f.area().height.saturating_sub(14) as usize).clamp(3, 8);
    let box_h = (vis as u16) + 10;
    let area = centered(f.area(), 72, box_h);
    f.render_widget(Clear, area);

    let tabs = ["Max marks", "Weight", "Pass", "CO map"];
    let mut tab_spans = Vec::new();
    for (i, t) in tabs.iter().enumerate() {
        let active = i == s.tab;
        let style = if active {
            Style::new().fg(on(pal().accent)).bg(pal().accent).bold()
        } else {
            Style::new().fg(pal().muted)
        };
        tab_spans.push(Span::styled(format!(" {} {} ", i + 1, t), style));
        tab_spans.push(Span::raw(" "));
    }
    let mut lines: Vec<Line> = vec![Line::from(tab_spans), Line::raw("")];

    match s.tab {
        0 | 3 => {
            let fields = if s.tab == 0 { &s.max_fields } else { &s.co_fields };
            let start = if s.focus >= vis { s.focus + 1 - vis } else { 0 };
            let end = (start + vis).min(fields.len());
            for (q, val) in fields.iter().enumerate().take(end).skip(start) {
                let selected = q == s.focus;
                let q_label = format!("Q{:<2}", q + 1);
                let arrow_l = if q == start && start > 0 { "▲" } else { " " };
                let arrow_r = if q + 1 == end && end < fields.len() { "▼" } else { " " };
                if selected {
                    lines.push(Line::from(vec![
                        Span::styled(format!("{arrow_l} ▶ {q_label} : "), Style::new().fg(pal().accent_alt).bold()),
                        Span::styled(
                            format!("{val}▏"),
                            Style::new().fg(on(pal().accent_alt)).bg(pal().accent_alt).bold(),
                        ),
                        Span::styled(format!("  {arrow_r}"), Style::new().fg(pal().muted)),
                    ]));
                } else {
                    let display = if val.is_empty() { "—".to_string() } else { val.clone() };
                    let val_style = if val.is_empty() {
                        Style::new().fg(pal().muted)
                    } else {
                        Style::new().fg(pal().fg)
                    };
                    lines.push(Line::from(vec![
                        Span::styled(format!("{arrow_l}   {q_label} : "), Style::new().fg(pal().accent)),
                        Span::styled(display, val_style),
                        Span::styled(format!("  {arrow_r}"), Style::new().fg(pal().muted)),
                    ]));
                }
            }
        }
        1 => {
            lines.push(Line::from(vec![
                Span::styled(" Weight / scale total: ", Style::new().fg(pal().accent_alt).bold()),
                Span::styled(
                    format!("{}▏", s.weight),
                    Style::new().fg(on(pal().accent_alt)).bg(pal().accent_alt).bold(),
                ),
            ]));
            lines.push(Line::raw(""));
            lines.push(Line::styled(
                " Scales this assessment's total for consolidated marks (blank = raw total).",
                Style::new().fg(pal().muted),
            ));
        }
        _ => {
            lines.push(Line::from(vec![
                Span::styled(" Passing total: ", Style::new().fg(pal().accent_alt).bold()),
                Span::styled(
                    format!("{}▏", s.pass),
                    Style::new().fg(on(pal().accent_alt)).bg(pal().accent_alt).bold(),
                ),
            ]));
            lines.push(Line::raw(""));
            lines.push(Line::styled(
                " Totals below this are highlighted red (blank = off).",
                Style::new().fg(pal().muted),
            ));
        }
    }

    lines.push(Line::raw(""));
    lines.push(match &s.error {
        Some(msg) => Line::from(vec![
            Span::styled(" ⚠ ", Style::new().fg(pal().fail_fg).bold()),
            Span::styled(msg.clone(), Style::new().fg(pal().fail_fg)),
        ]),
        None => Line::from(vec![
            Span::styled(" ℹ ", Style::new().fg(pal().accent).bold()),
            Span::styled(
                match s.tab {
                    0 => "Per-question maximum marks (blank = no limit).",
                    1 => "Weight scales the exam total in the consolidated sheet.",
                    2 => "Pass threshold used for red highlighting.",
                    _ => "Type 1 for CO1; Ctrl+A copies to all questions.",
                },
                Style::new().fg(pal().muted),
            ),
        ]),
    });
    lines.push(Line::styled(
        "Tab field · ←/→ tab · Enter save all · Esc cancel",
        Style::new().fg(pal().muted),
    ));

    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .title(format!(" {} Exam Settings ", icon("⚙", "=")))
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(pal().accent))
                .padding(Padding::horizontal(1)),
        ),
        area,
    );
}

/// The searchable command palette: input line, matching commands, hint.
pub(super) fn draw_palette(
    f: &mut Frame,
    input: &str,
    sel: usize,
    commands: &[PaletteCommand],
    filtered: &[usize],
    app: &App,
) {
    let rows = filtered.len().min(10) as u16;
    let area = centered(f.area(), 66, rows + 6);
    f.render_widget(Clear, area);
    let outer = Block::bordered()
        .title(format!(" {} Commands ", icon("⌘", ">")))
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().accent))
        .padding(Padding::horizontal(1));
    let inner = outer.inner(area);
    f.render_widget(outer, area);
    let [input_rect, list_rect, hint_rect] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(inner);

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("> ", Style::new().fg(pal().accent).bold()),
            Span::styled(format!("{input}▏"), Style::new().fg(pal().accent_alt).bold()),
        ])),
        input_rect,
    );
    if filtered.is_empty() {
        f.render_widget(
            Paragraph::new("No matching commands.")
                .style(Style::new().fg(pal().muted))
                .alignment(Alignment::Center),
            list_rect,
        );
    } else {
        let items = filtered.iter().filter_map(|&i| commands.get(i)).map(|c| {
            ListItem::new(Line::from(vec![
                Span::styled(format!("{:<24}", c.label), Style::new().fg(pal().fg).bold()),
                Span::styled(c.hint.clone(), Style::new().fg(pal().muted)),
            ]))
        });
        let list = List::new(items).highlight_symbol("▶ ").highlight_style(hl());
        let mut st = ListState::default().with_selected(Some(sel.min(filtered.len() - 1)));
        f.render_stateful_widget(list, list_rect, &mut st);
        let offset = st.offset();
        let visible = list_rect.height as usize;
        for i in 0..visible {
            let idx = offset + i;
            if idx >= filtered.len() {
                break;
            }
            app.register_hit(
                Rect::new(list_rect.x, list_rect.y + i as u16, list_rect.width, 1),
                HitTarget::ModalRow(idx),
            );
        }
    }
    f.render_widget(
        Paragraph::new(Line::styled(
            "↑↓ select · Enter run · Esc close",
            Style::new().fg(pal().muted),
        )),
        hint_rect,
    );
}