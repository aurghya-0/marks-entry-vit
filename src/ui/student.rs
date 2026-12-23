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
            .border_style(Style::new().fg(pal().accent_alt))
            .padding(Padding::horizontal(1))
            .title(Span::styled(format!(" {} Find Student ", icon("🔍", "?")), Style::new().fg(pal().accent_alt).bold()));
        let line = Line::from(vec![
            Span::styled("Roll / PRN / Name: ", Style::new().fg(pal().muted)),
            Span::styled(format!("{}▏", sv.lookup), Style::new().fg(pal().accent_alt).bold()),
        ]);
        f.render_widget(Paragraph::new(line).block(lookup_block), lookup_rect);
        rest
    } else {
        centered(area, card_w, area.height)
    };

    let Some(rec) = sv.current() else {
        let empty_block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(pal().grid_line))
            .padding(Padding::horizontal(1))
            .title(format!(" {} Student Marksheet ", icon("🎓", "@")));
        let msg = if sv.records.is_empty() {
            "No saved student records yet. Create a batch first."
        } else {
            "Enter a student's Roll Number, PRN, or Name and press Enter to view only their marks."
        };
        f.render_widget(
            Paragraph::new(msg)
                .style(Style::new().fg(pal().muted))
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
    let card_title = format!(" {} Student Marksheet · {}{exam_tag}{pos_label}", icon("🎓", "@"), rec.batch_name);
    let card_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().accent))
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
        (format!(" {} ABSENT ", icon("🚫", "x")), Style::new().fg(on(pal().absent_fg)).bg(pal().absent_fg).bold())
    } else if rec.is_below_pass() {
        (format!(" {} BELOW PASS ", icon("❌", "x")), Style::new().fg(on(pal().fail_fg)).bg(pal().fail_fg).bold())
    } else if rec.is_passed() {
        (format!(" {} PASS ", icon("✅", "+")), Style::new().fg(on(pal().pass_fg)).bg(pal().pass_fg).bold())
    } else if rec.has_marks {
        (format!(" {} MARKED ", icon("📝", "*")), Style::new().fg(on(pal().selection)).bg(pal().selection).bold())
    } else {
        (format!(" {} PENDING ", icon("⏳", ".")), Style::new().fg(on(pal().muted)).bg(pal().muted).bold())
    };

    let mut info_lines = Vec::new();
    let roll_disp = if rec.roll_number.trim().is_empty() { "—" } else { rec.roll_number.as_str() };
    let mut meta_bits = Vec::new();
    let subject = db::subject_label(&rec.subject, &rec.subject_code);
    if !subject.is_empty() {
        meta_bits.push(format!("Subj {}", fit_text(&subject, 16)));
    }
    if !rec.section.is_empty() {
        meta_bits.push(format!("Sec {}", rec.section));
    }
    if !rec.group_number.is_empty() {
        meta_bits.push(format!("Grp {}", rec.group_number));
    }
    let meta_tag = if meta_bits.is_empty() { String::new() } else { format!("   {}", meta_bits.join(" · ")) };
    if has_identity_extras {
        let name_disp = if rec.name.is_empty() { "—" } else { rec.name.as_str() };
        let prn_disp = if rec.prn.is_empty() { "—" } else { rec.prn.as_str() };
        info_lines.push(Line::from(vec![
            Span::styled("Name        : ", Style::new().fg(pal().muted)),
            Span::styled(fit_text(name_disp, 32), Style::new().fg(pal().fg).bold()),
            Span::raw("   "),
            Span::styled(status_txt, status_style),
        ]));
        info_lines.push(Line::from(vec![
            Span::styled("PRN         : ", Style::new().fg(pal().muted)),
            Span::styled(fit_text(prn_disp, 36), Style::new().fg(pal().accent).bold()),
        ]));
        info_lines.push(Line::from(vec![
            Span::styled("Roll Number : ", Style::new().fg(pal().muted)),
            Span::styled(fit_text(roll_disp, 36), Style::new().fg(pal().fg).bold()),
            Span::styled(meta_tag.clone(), Style::new().fg(pal().accent_alt).bold()),
        ]));
    } else {
        info_lines.push(Line::from(vec![
            Span::styled("Roll Number : ", Style::new().fg(pal().muted)),
            Span::styled(fit_text(roll_disp, 36), Style::new().fg(pal().fg).bold()),
            Span::styled(meta_tag, Style::new().fg(pal().accent_alt).bold()),
            Span::raw("   "),
            Span::styled(status_txt, status_style),
        ]));
        info_lines.push(Line::from(vec![
            Span::styled("Batch       : ", Style::new().fg(pal().muted)),
            Span::styled(rec.batch_name.as_str(), Style::new().fg(pal().accent)),
        ]));
    }
    f.render_widget(Paragraph::new(info_lines), info_area);

    f.render_widget(
        Paragraph::new(Line::styled("─".repeat(inner.width as usize), Style::new().fg(pal().grid_line))),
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
    let vsep = || Cell::from(" │ ").style(Style::new().fg(pal().grid_line));
    let mut q_hdr = vec![Cell::from("Question"), vsep(), right("Marks".into(), Style::default())];
    let has_max = rec.max_marks.iter().any(|m| m.is_some());
    if has_max {
        q_hdr.push(vsep());
        q_hdr.push(right("Max".into(), Style::default()));
    }
    let q_header = Row::new(q_hdr).style(Style::new().fg(pal().accent).bg(pal().hdr_bg).bold()).bottom_margin(1);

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
                ("A".into(), Style::new().fg(pal().absent_fg).bold())
            } else if let Some(v) = rec.marks.get(qi).copied().flatten() {
                let over = max_opt.is_some_and(|mx| v > mx);
                (
                    db::fmt(v),
                    if over { Style::new().fg(pal().fail_fg).bold() } else { Style::new().fg(pal().fg).bold() },
                )
            } else {
                ("—".into(), Style::new().fg(pal().muted))
            };
            let mut cells = vec![Cell::from(label).style(Style::new().fg(pal().accent)), vsep(), right(m_str, m_style)];
            if has_max {
                let mx_str = max_opt.map(|m| format!("/ {}", db::fmt(m))).unwrap_or_else(|| "—".into());
                cells.push(vsep());
                cells.push(right(mx_str, Style::new().fg(pal().muted)));
            }
            Row::new(cells)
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
        ("Absent".into(), Style::new().fg(pal().absent_fg).bold())
    } else if !rec.has_marks {
        ("—".into(), Style::new().fg(pal().muted))
    } else {
        let pct = total_max
            .filter(|tm| *tm > 0.0)
            .map(|tm| format!(" ({:.1}%)", rec.total / tm * 100.0))
            .unwrap_or_default();
        let base = match total_max {
            Some(tm) => format!("{} / {}{}", db::fmt(rec.total), db::fmt(tm), pct),
            None => db::fmt(rec.total),
        };
        let st = if rec.is_below_pass() {
            Style::new().fg(pal().fail_fg).bold()
        } else {
            Style::new().fg(pal().pass_fg).bold()
        };
        (base, st)
    };
    let pass_note = rec
        .pass_marks
        .map(|p| format!("   (Pass ≥ {})", db::fmt(p)))
        .unwrap_or_default();
    let total_lines = vec![
        Line::styled("─".repeat(inner.width as usize), Style::new().fg(pal().grid_line)),
        Line::from(vec![
            Span::styled(" Total Marks : ", Style::new().fg(pal().accent).bold()),
            Span::styled(tot_val, tot_style),
            Span::styled(pass_note, Style::new().fg(pal().muted)),
        ])
        .style(Style::new().bg(pal().hdr_bg)),
    ];
    f.render_widget(Paragraph::new(total_lines), total_area);
}

pub(super) fn draw_query(f: &mut Frame, area: Rect, app: &mut App) {
    let compact_filters = area.width < 78;
    let filter_h = if compact_filters { 7 } else { 6 };
    let [filter_area, results_area] =
        Layout::vertical([Constraint::Length(filter_h), Constraint::Min(6)]).areas(area);

    let q = &mut app.query;
    let filter_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().accent))
        .padding(Padding::horizontal(1))
        .title(Span::styled(format!(" {} Query Filters ", icon("🔍", "?")), Style::new().fg(pal().accent).bold()));
    let filter_inner = filter_block.inner(filter_area);
    f.render_widget(filter_block, filter_area);

    let field_spans = |idx: usize, label: &str, val: String, is_text: bool| -> Vec<Span<'static>> {
        let focused = q.focus == idx;
        let lbl_style = if focused { Style::new().fg(pal().accent_alt).bold() } else { Style::new().fg(pal().muted) };
        let val_style = if focused {
            Style::new().fg(on(pal().accent_alt)).bg(pal().accent_alt).bold()
        } else if val == "—" || val == "All" || val == "All batches" || val == "All statuses" || val == "All exams" || val == "All subjects" {
            Style::new().fg(pal().fg)
        } else {
            Style::new().fg(pal().accent).bold()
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

    let hint_spans: Vec<Span<'static>> = if q.min_max_inverted() {
        vec![
            Span::styled(" ⚠ ", Style::new().fg(pal().fail_fg).bold()),
            Span::styled(
                "Min total is greater than max total.",
                Style::new().fg(pal().fail_fg),
            ),
        ]
    } else if compact_filters {
        vec![Span::styled(
            "Tab field · ←→ option · Del clear · Ctrl+R reset",
            Style::new().fg(pal().muted),
        )]
    } else {
        vec![Span::styled(
            "Tab next field · ←→ change option · Delete clears field · Ctrl+R reset · Ctrl+X export",
            Style::new().fg(pal().muted),
        )]
    };

    if compact_filters {
        let [row1, row2, row3, row4, hint_row] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(filter_inner);
        let cols2 = |rect: Rect| {
            Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(rect)
        };
        let [a1, b1] = cols2(row1);
        let [a2, b2] = cols2(row2);
        let [a3, b3] = cols2(row3);
        let [a4, b4] = cols2(row4);
        let search_val = fit_text(q.search.trim(), 11);
        let batch_val = fit_text(&q.batch_label(), 11);
        let status_val = q.status.label().to_string();
        let min_val = q.min_total.clone();
        let max_val = q.max_total.clone();
        let sort_val = q.sort.label().to_string();
        let exam_val = fit_text(&q.exam_label(), 11);
        let subject_val = fit_text(&q.subject_label(), 11);
        f.render_widget(Paragraph::new(Line::from(field_spans(0, "Search", search_val, true))), a1);
        f.render_widget(Paragraph::new(Line::from(field_spans(1, "Batch", batch_val, false))), b1);
        f.render_widget(Paragraph::new(Line::from(field_spans(2, "Status", status_val, false))), a2);
        f.render_widget(Paragraph::new(Line::from(field_spans(3, "Min total", min_val, true))), b2);
        f.render_widget(Paragraph::new(Line::from(field_spans(4, "Max total", max_val, true))), a3);
        f.render_widget(Paragraph::new(Line::from(field_spans(5, "Sort", sort_val, false))), b3);
        f.render_widget(Paragraph::new(Line::from(field_spans(6, "Exam", exam_val, false))), a4);
        f.render_widget(Paragraph::new(Line::from(field_spans(7, "Subject", subject_val, false))), b4);
        f.render_widget(Paragraph::new(Line::from(hint_spans)), hint_row);
    } else {
        let [f_row1, f_row2, f_row3, hint_row] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(filter_inner);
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
        let [e0, e1] =
            Layout::horizontal([Constraint::Percentage(60), Constraint::Percentage(40)]).areas(f_row3);
        f.render_widget(
            Paragraph::new(Line::from(field_spans(6, "Exam", fit_text(&q.exam_label(), 30), false))),
            e0,
        );
        f.render_widget(
            Paragraph::new(Line::from(field_spans(7, "Subject", fit_text(&q.subject_label(), 24), false))),
            e1,
        );
        f.render_widget(Paragraph::new(Line::from(hint_spans)), hint_row);
    }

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
    let row_part = if q.filtered.is_empty() {
        String::new()
    } else {
        format!(" · Row {}/{}", q.sel + 1, q.filtered.len())
    };
    let res_title = format!(
        " {} Results · {}/{} matches{avg_part}{pf_part}{abs_part}{row_part} ",
        icon("📋", "="),
        q.filtered.len(),
        q.records.len()
    );

    let res_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().accent))
        .padding(Padding::horizontal(1))
        .title(res_title);
    if q.filtered.is_empty() {
        f.render_widget(
            Paragraph::new("No records match the current filters. Press Ctrl+R to reset.")
                .style(Style::new().fg(pal().muted))
                .alignment(Alignment::Center)
                .block(res_block),
            results_area,
        );
        return;
    }

    let table_w = results_area.width;
    let wide = table_w >= 96;
    let show_roster = wide && q.has_roster();
    let show_batch = table_w >= 64;
    let show_status = table_w >= 58;
    let (batch_w, roll_w, marks_w, marks_min) = if wide {
        (16usize, 12usize, 22usize, 14u16)
    } else if table_w >= 76 {
        (12, 10, 10, 10)
    } else {
        (10, 8, 8, 8)
    };
    let vsep = || Cell::from(" │ ").style(Style::new().fg(pal().grid_line));
    let right = |s: String, style: Style| Cell::new(Line::from(s).right_aligned()).style(style);

    let (roll_hdr, total_hdr) = match q.sort {
        QuerySort::RollAsc => ("Roll Number ▲".to_string(), "Total".to_string()),
        QuerySort::RollDesc => ("Roll Number ▼".to_string(), "Total".to_string()),
        QuerySort::TotalAsc => ("Roll Number".to_string(), "Total ▲".to_string()),
        QuerySort::TotalDesc => ("Roll Number".to_string(), "Total ▼".to_string()),
        QuerySort::Batch => ("Roll Number".to_string(), "Total".to_string()),
    };
    let mut hdr_cells = vec![right("#".into(), Style::new().fg(pal().muted))];
    if show_batch {
        hdr_cells.extend([vsep(), Cell::from("Batch")]);
    }
    if show_roster {
        hdr_cells.extend([vsep(), Cell::from("PRN"), vsep(), Cell::from("Name")]);
    }
    hdr_cells.extend([
        vsep(),
        Cell::from(roll_hdr),
        vsep(),
        Cell::from("Marks"),
        vsep(),
        right(total_hdr, Style::default()),
    ]);
    if show_status {
        hdr_cells.extend([vsep(), Cell::from("Status")]);
    }
    let header = Row::new(hdr_cells)
        .style(Style::new().fg(pal().accent).bg(pal().hdr_bg).bold())
        .bottom_margin(1);

    let rows: Vec<Row> = q
        .filtered
        .iter()
        .enumerate()
        .map(|(di, &ri)| {
            let r = &q.records[ri];
            let selected = di == q.sel;
            let idx_style = if selected { Style::new().fg(pal().accent).bold() } else { Style::new().fg(pal().muted) };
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
                ("A".into(), Style::new().fg(pal().absent_fg).bold())
            } else if !r.has_marks {
                ("—".into(), Style::new().fg(pal().muted))
            } else if r.is_below_pass() {
                (db::fmt(r.total), Style::new().fg(pal().fail_fg).bold())
            } else {
                (db::fmt(r.total), Style::new().fg(pal().pass_fg))
            };
            let (status_str, status_style) = if r.absent {
                ("Absent", Style::new().fg(pal().absent_fg).bold())
            } else if r.is_below_pass() {
                ("Below", Style::new().fg(pal().fail_fg).bold())
            } else if r.is_passed() {
                ("Pass", Style::new().fg(pal().pass_fg))
            } else if r.has_marks {
                ("Entered", Style::new().fg(pal().fg))
            } else {
                ("Pending", Style::new().fg(pal().muted))
            };

            let mut cells = vec![right((di + 1).to_string(), idx_style)];
            if show_batch {
                cells.extend([vsep(), Cell::from(fit_text(&r.batch_name, batch_w))]);
            }
            if show_roster {
                let prn = if r.prn.is_empty() { "—".into() } else { fit_text(&r.prn, 14) };
                let name = if r.name.is_empty() { "—".into() } else { fit_text(&r.name, 18) };
                cells.extend([
                    vsep(),
                    Cell::from(prn).style(if r.prn.is_empty() { Style::new().fg(pal().muted) } else { Style::default() }),
                    vsep(),
                    Cell::from(name).style(if r.name.is_empty() { Style::new().fg(pal().muted) } else { Style::default() }),
                ]);
            }
            cells.extend([
                vsep(),
                Cell::from(if r.roll_number.trim().is_empty() {
                    "—".into()
                } else {
                    fit_text(&r.roll_number, roll_w)
                }),
                vsep(),
                Cell::from(fit_text(&marks_str, marks_w))
                    .style(if r.absent { Style::new().fg(pal().absent_fg) } else { Style::new().fg(pal().muted) }),
                vsep(),
                right(total_str, total_style),
            ]);
            if show_status {
                cells.extend([vsep(), Cell::from(status_str).style(status_style)]);
            }

            let row = Row::new(cells);
            if selected {
                row.style(sel_row())
            } else {
                row
            }
        })
        .collect();

    let mut widths = vec![Constraint::Length(4)];
    if show_batch {
        widths.extend([Constraint::Length(3), Constraint::Length(batch_w as u16)]);
    }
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
        Constraint::Length(roll_w as u16),
        Constraint::Length(3),
        Constraint::Min(marks_min),
        Constraint::Length(3),
        Constraint::Length(7),
    ]);
    if show_status {
        widths.extend([Constraint::Length(3), Constraint::Length(8)]);
    }

    let table = Table::new(rows, widths)
        .column_spacing(0)
        .header(header)
        .block(res_block);
    q.table_state.select(Some(q.sel));
    f.render_stateful_widget(table, results_area, &mut q.table_state);
    let offset = q.table_state.offset();
    let rows_y = results_area.y + 3;
    let visible = results_area.height.saturating_sub(4) as usize;
    for i in 0..visible {
        let idx = offset + i;
        if idx >= q.filtered.len() {
            break;
        }
        app.hits.borrow_mut().push(HitArea {
            rect: Rect::new(results_area.x + 1, rows_y + i as u16, results_area.width.saturating_sub(2), 1),
            target: HitTarget::QueryRow(idx),
        });
    }

    let visible_rows = results_area.height.saturating_sub(4) as usize;
    if q.filtered.len() > visible_rows && visible_rows > 0 {
        let mut sb_state = ScrollbarState::new(q.filtered.len()).position(q.sel);
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .thumb_style(Style::new().fg(pal().accent)),
            results_area.inner(Margin { vertical: 1, horizontal: 0 }),
            &mut sb_state,
        );
    }
}

