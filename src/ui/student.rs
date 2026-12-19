use super::*;

pub(super) fn draw_student(f: &mut Frame, area: Rect, app: &App) {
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

pub(super) fn draw_query(f: &mut Frame, area: Rect, app: &mut App) {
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

