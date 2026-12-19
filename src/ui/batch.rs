use super::*;

pub(super) fn draw_batch(f: &mut Frame, area: Rect, app: &mut App) {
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

pub(super) fn draw_consolidated(f: &mut Frame, area: Rect, app: &mut App) {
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

