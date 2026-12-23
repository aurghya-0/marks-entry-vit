use super::*;

pub(super) fn draw_batch(f: &mut Frame, area: Rect, app: &mut App) {
    let Some(hub) = app.batch_hub.as_mut() else { return };
    let compact = area.width < 78;
    let [sum_area, list_area] = Layout::vertical([Constraint::Length(4), Constraint::Min(6)]).areas(area);

    let sum_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().grid_line))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(" {} Batch · {} ", icon("📚", "#"), hub.group.name),
            Style::new().fg(pal().accent).bold(),
        ));
    let sum_inner = sum_block.inner(sum_area);
    f.render_widget(sum_block, sum_area);

    let roster_txt = if hub.roster_count > 0 {
        format!("{} {} imported", icon("✅", "+"), hub.roster_count)
    } else {
        "— (press u to import)".into()
    };
    let pass_txt = hub
        .group
        .pass_marks
        .map(|p| format!("≥ {}", db::fmt(p)))
        .unwrap_or_else(|| "off".into());
    let summary_lines = if compact {
        vec![
            Line::from(vec![
                Span::styled("Exams ", Style::new().fg(pal().muted)),
                Span::styled(hub.assessments.len().to_string(), Style::new().fg(pal().accent).bold()),
                Span::styled(" · Students ", Style::new().fg(pal().muted)),
                Span::styled(hub.group.students.to_string(), Style::new().fg(pal().fg).bold()),
                Span::styled(" · Roster ", Style::new().fg(pal().muted)),
                Span::styled(
                    if hub.roster_count > 0 {
                        format!("{} imported", hub.roster_count)
                    } else {
                        "not imported (u)".into()
                    },
                    Style::new().fg(if hub.roster_count > 0 { pal().pass_fg } else { pal().muted }),
                ),
            ]),
            Line::from(vec![
                Span::styled("Pending ", Style::new().fg(pal().muted)),
                Span::styled(
                    hub.group.missing.to_string(),
                    Style::new().fg(if hub.group.missing > 0 { pal().accent_alt } else { pal().pass_fg }).bold(),
                ),
                Span::styled(" · Pass ", Style::new().fg(pal().muted)),
                Span::styled(pass_txt, Style::new().fg(pal().fg)),
                Span::styled(" · CO target ", Style::new().fg(pal().muted)),
                Span::styled(format!("≥ {}%", db::fmt(hub.group.co_target)), Style::new().fg(pal().accent_alt)),
                Span::styled(" · Sec/Grp ", Style::new().fg(pal().muted)),
                Span::styled(
                    format!("{}/{}", hub.section_count, hub.project_group_count),
                    Style::new().fg(pal().accent),
                ),
            ]),
        ]
    } else {
        vec![
            Line::from(vec![
                Span::styled("Assessments : ", Style::new().fg(pal().muted)),
                Span::styled(hub.assessments.len().to_string(), Style::new().fg(pal().accent).bold()),
                Span::styled("   Students: ", Style::new().fg(pal().muted)),
                Span::styled(hub.group.students.to_string(), Style::new().fg(pal().fg).bold()),
                Span::styled("   Shared Roster: ", Style::new().fg(pal().muted)),
                Span::styled(
                    roster_txt,
                    Style::new().fg(if hub.roster_count > 0 { pal().pass_fg } else { pal().muted }),
                ),
            ]),
            Line::from(vec![
                Span::styled("Pending     : ", Style::new().fg(pal().muted)),
                Span::styled(
                    hub.group.missing.to_string(),
                    Style::new().fg(if hub.group.missing > 0 { pal().accent_alt } else { pal().pass_fg }).bold(),
                ),
                Span::styled("   Consolidated Pass: ", Style::new().fg(pal().muted)),
                Span::styled(pass_txt, Style::new().fg(pal().fg)),
                Span::styled("   CO Target: ", Style::new().fg(pal().muted)),
                Span::styled(format!("≥ {}%", db::fmt(hub.group.co_target)), Style::new().fg(pal().accent_alt)),
                Span::styled("   Sections: ", Style::new().fg(pal().muted)),
                Span::styled(hub.section_count.to_string(), Style::new().fg(pal().accent)),
                Span::styled("   Project Groups: ", Style::new().fg(pal().muted)),
                Span::styled(hub.project_group_count.to_string(), Style::new().fg(pal().accent)),
            ]),
        ]
    };
    f.render_widget(Paragraph::new(summary_lines), sum_inner);

    let table_title = if hub.assessments.is_empty() {
        format!(" {} Assessments ", icon("📝", "*"))
    } else {
        format!(" {} Assessments · {} ", icon("📝", "*"), hub.assessments.len())
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().accent))
        .padding(Padding::horizontal(1))
        .title(Span::styled(table_title, Style::new().fg(pal().accent).bold()));

    if hub.assessments.is_empty() {
        f.render_widget(
            Paragraph::new(
                "No assessments in this batch yet.\nPress n to add one (Mid Sem, Practicals, End Sem, ...).",
            )
            .style(Style::new().fg(pal().muted))
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true })
            .block(block),
            list_area,
        );
        return;
    }

    let full = list_area.width >= 96;
    let medium = !full && list_area.width >= 76;
    let (assessment_min, perq_w) = if full {
        (18, 18)
    } else if medium {
        (14, 14)
    } else {
        (10, 12)
    };
    let sep = || Cell::from(" │ ").style(Style::new().fg(pal().grid_line));

    let mut header_cells = Vec::new();
    let mut widths = Vec::new();
    if full {
        header_cells.extend([Cell::from("ID"), sep()]);
        widths.extend([Constraint::Length(4), Constraint::Length(3)]);
    }
    header_cells.push(Cell::from("Assessment"));
    widths.push(Constraint::Min(assessment_min));
    if full || medium {
        header_cells.extend([sep(), Cell::from("Qs")]);
        widths.extend([Constraint::Length(3), Constraint::Length(4)]);
    }
    header_cells.extend([sep(), Cell::from("Per-Q Max")]);
    widths.extend([Constraint::Length(3), Constraint::Length(perq_w)]);
    if full || medium {
        header_cells.extend([sep(), Cell::from("Weight")]);
        widths.extend([Constraint::Length(3), Constraint::Length(12)]);
    }
    if full {
        header_cells.extend([sep(), Cell::from("COs")]);
        widths.extend([Constraint::Length(3), Constraint::Length(6)]);
    }
    header_cells.extend([sep(), Cell::from("Status")]);
    widths.extend([Constraint::Length(3), Constraint::Length(12)]);
    let header = Row::new(header_cells)
        .style(Style::new().fg(pal().accent).bg(pal().hdr_bg).bold())
        .bottom_margin(1);

    // Assessments are grouped under their subject (empty subject last).
    let groups = hub.subject_groups();

    let selected = hub.selected;
    let mut rows: Vec<Row> = Vec::new();
    let mut row_map: Vec<Option<usize>> = Vec::new();
    let mut display_sel = 0usize;
    for (subject, indices) in &groups {
        let title = if subject.trim().is_empty() { "No subject".to_string() } else { subject.clone() };
        let mut group_cells = Vec::new();
        if full {
            group_cells.extend([Cell::from(""), sep()]);
        }
        group_cells.push(
            Cell::from(format!("▸ {title}  · {} assessment(s)", indices.len()))
                .style(Style::new().fg(pal().accent_alt).bold()),
        );
        if full || medium {
            group_cells.extend([sep(), Cell::from("")]);
        }
        group_cells.extend([sep(), Cell::from("")]);
        if full || medium {
            group_cells.extend([sep(), Cell::from("")]);
        }
        if full {
            group_cells.extend([sep(), Cell::from("")]);
        }
        group_cells.extend([sep(), Cell::from("")]);
        rows.push(Row::new(group_cells).style(Style::new().bg(pal().hdr_bg)));
        row_map.push(None);

        for &ai in indices {
            if ai == selected {
                display_sel = rows.len();
            }
            row_map.push(Some(ai));
            let a = &hub.assessments[ai];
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
                    Some(tot) => fit_text(&format!("{joined} (={})", db::fmt(tot)), perq_w as usize),
                    None => fit_text(&joined, perq_w as usize),
                }
            };
            let (wt_str, wt_style) = match (a.weight_marks, raw_max) {
                (Some(w), Some(_)) => (format!("→ {}", db::fmt(w)), Style::new().fg(pal().accent_alt).bold()),
                (Some(_), None) => ("need max (m)".into(), Style::new().fg(pal().fail_fg).bold()),
                (None, _) => ("raw".into(), Style::new().fg(pal().muted)),
            };
            let co_count = a.co_map.iter().filter(|c| c.is_some()).count();
            let co_str = if co_count == 0 {
                "—".into()
            } else {
                format!("{co_count}/{}", a.questions)
            };
            let status_cell = if a.missing == 0 {
                Cell::from("✓ complete").style(Style::new().fg(pal().pass_fg))
            } else {
                Cell::from(format!("• {} empty", a.missing)).style(Style::new().fg(pal().accent_alt))
            };
            let mut cells = Vec::new();
            if full {
                cells.extend([Cell::from(a.id.to_string()), sep()]);
            }
            let mut exam_label = format!("[{}] {}", a.exam_type.short(), a.exam_name);
            if !a.exam_date.is_empty() {
                exam_label.push_str(&format!(" · {}", a.exam_date));
            }
            cells.push(Cell::from(exam_label).style(Style::new().bold()));
            if full || medium {
                cells.extend([sep(), Cell::from(a.questions.to_string())]);
            }
            cells.extend([sep(), Cell::from(per_q_str)]);
            if full || medium {
                cells.extend([sep(), Cell::from(wt_str).style(wt_style)]);
            }
            if full {
                cells.extend([sep(), Cell::from(co_str)]);
            }
            cells.extend([sep(), status_cell]);
            rows.push(Row::new(cells));
        }
    }
    hub.table_state.select(Some(display_sel));

    let table = Table::new(rows, widths)
        .column_spacing(0)
        .header(header)
        .row_highlight_style(hl())
        .highlight_symbol("▶ ")
        .block(block);
    f.render_stateful_widget(table, list_area, &mut hub.table_state);
    let offset = hub.table_state.offset();
    let rows_y = list_area.y + 3;
    let visible = list_area.height.saturating_sub(4) as usize;
    for i in 0..visible {
        let idx = offset + i;
        let Some(Some(ai)) = row_map.get(idx).copied() else { continue };
        app.register_hit(
            Rect::new(list_area.x + 1, rows_y + i as u16, list_area.width.saturating_sub(2), 1),
            HitTarget::BatchHubRow(ai),
        );
    }
}

pub(super) fn draw_consolidated(f: &mut Frame, area: Rect, app: &mut App) {
    let Some(cs) = app.consolidated.as_mut() else { return };
    let compact_summary = area.width < 88;
    let split = cs.has_theory() && cs.has_practical();
    let sheet_title = "Combined Assessment Totals";
    let sum_h = if compact_summary { 5 } else { 4 };
    let [sum_area, table_area] = Layout::vertical([Constraint::Length(sum_h), Constraint::Min(6)]).areas(area);

    let total_students = cs.rows.len();
    let mut graded_scores = Vec::new();
    let mut absent_n = 0usize;
    let mut fail_n = 0usize;
    for (ri, r) in cs.rows.iter().enumerate() {
        if r.all_absent {
            absent_n += 1;
        } else if r.has_any {
            graded_scores.push(r.grand_total);
            if cs.row_passed(ri) == Some(false) {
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

    let filter_tag = if cs.subject_filter_label.is_empty() {
        String::new()
    } else {
        format!(" · {}", cs.subject_filter_label)
    };
    let sum_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().grid_line))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(" {} Consolidated · {}{filter_tag} ", icon("📊", "%"), cs.group.name),
            Style::new().fg(pal().accent).bold(),
        ));
    let sum_inner = sum_block.inner(sum_area);
    f.render_widget(sum_block, sum_area);

    let row_pos = if cs.order.is_empty() { 0 } else { cs.row + 1 };
    if compact_summary {
        let mut line2 = vec![
            Span::styled("Average ", Style::new().fg(pal().muted)),
            Span::styled(format!("{avg_str} {grand_max_str}"), Style::new().fg(pal().accent_alt).bold()),
        ];
        if cs.unscaled_weights {
            line2.push(Span::styled(" · ! set max marks", Style::new().fg(pal().fail_fg).bold()));
        } else {
            line2.push(Span::styled(
                format!(" · Exams {}", cs.assessments.len()),
                Style::new().fg(pal().muted),
            ));
        }
        let mut line3 = Vec::new();
        if let Some(p) = cs.group.pass_marks {
            line3.extend([
                Span::styled("Pass ", Style::new().fg(pal().muted)),
                Span::styled(pass_n.to_string(), Style::new().fg(pal().pass_fg).bold()),
                Span::styled(format!(" (≥{}) · Fail ", db::fmt(p)), Style::new().fg(pal().muted)),
                Span::styled(
                    fail_n.to_string(),
                    Style::new().fg(if fail_n > 0 { pal().fail_fg } else { pal().muted }).bold(),
                ),
            ]);
        } else {
            line3.push(Span::styled("Pass off (press p)", Style::new().fg(pal().muted)));
        }
        line3.extend([
            Span::styled(" · Row ", Style::new().fg(pal().muted)),
            Span::styled(format!("{row_pos}/{total_students}"), Style::new().fg(pal().accent).bold()),
        ]);
        f.render_widget(
            Paragraph::new(vec![
                Line::from(vec![
                    Span::styled("Students ", Style::new().fg(pal().muted)),
                    Span::styled(total_students.to_string(), Style::new().fg(pal().fg).bold()),
                    Span::styled(" · Graded ", Style::new().fg(pal().muted)),
                    Span::styled(graded.to_string(), Style::new().fg(pal().pass_fg).bold()),
                    Span::styled(" · All-absent ", Style::new().fg(pal().muted)),
                    Span::styled(
                        absent_n.to_string(),
                        Style::new().fg(if absent_n > 0 { pal().absent_fg } else { pal().muted }).bold(),
                    ),
                ]),
                Line::from(line2),
                Line::from(line3),
            ]),
            sum_inner,
        );
    } else {
        let [sl, sr] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(36)]).areas(sum_inner);
        let pass_line = if let Some(p) = cs.group.pass_marks {
            Line::from(vec![
                Span::styled("Pass : ", Style::new().fg(pal().muted)),
                Span::styled(pass_n.to_string(), Style::new().fg(pal().pass_fg).bold()),
                Span::styled(format!(" (≥{})  Fail: ", db::fmt(p)), Style::new().fg(pal().muted)),
                Span::styled(
                    fail_n.to_string(),
                    Style::new().fg(if fail_n > 0 { pal().fail_fg } else { pal().muted }).bold(),
                ),
            ])
            .alignment(Alignment::Right)
        } else {
            Line::styled("Pass : off (press p)", Style::new().fg(pal().muted)).alignment(Alignment::Right)
        };
        f.render_widget(
            Paragraph::new(vec![
                Line::from(vec![
                    Span::styled("Students : ", Style::new().fg(pal().muted)),
                    Span::styled(total_students.to_string(), Style::new().fg(pal().fg).bold()),
                    Span::styled("   Graded: ", Style::new().fg(pal().muted)),
                    Span::styled(graded.to_string(), Style::new().fg(pal().pass_fg).bold()),
                    Span::styled("   All-Absent: ", Style::new().fg(pal().muted)),
                    Span::styled(absent_n.to_string(), Style::new().fg(if absent_n > 0 { pal().absent_fg } else { pal().muted })),
                ]),
                Line::from(vec![
                    Span::styled("Average  : ", Style::new().fg(pal().muted)),
                    Span::styled(format!("{avg_str} {grand_max_str}"), Style::new().fg(pal().accent_alt).bold()),
                    if cs.unscaled_weights {
                        Span::styled("   ! Set max marks on weighted exams to scale", Style::new().fg(pal().fail_fg).bold())
                    } else {
                        Span::styled(format!("   Exams: {}", cs.assessments.len()), Style::new().fg(pal().muted))
                    },
                ]),
            ]),
            sl,
        );
        f.render_widget(
            Paragraph::new(vec![
                Line::from(vec![
                    Span::styled("Row : ", Style::new().fg(pal().muted)),
                    Span::styled(
                        format!("{row_pos}/{total_students}"),
                        Style::new().fg(pal().accent).bold(),
                    ),
                ])
                .alignment(Alignment::Right),
                pass_line,
            ]),
            sr,
        );
    }

    if cs.order.is_empty() || cs.assessments.is_empty() {
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(pal().accent))
            .padding(Padding::horizontal(1))
            .title(Span::styled(format!(" {} {sheet_title} ", icon("📋", "=")), Style::new().fg(pal().accent).bold()));
        f.render_widget(
            Paragraph::new("No student marks to consolidate yet.")
                .style(Style::new().fg(pal().muted))
                .alignment(Alignment::Center)
                .block(block),
            table_area,
        );
        return;
    }

    let vsep = || Cell::from(" │ ").style(Style::new().fg(pal().grid_line));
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
    let (prn_w, name_w, roll_w, col_w, grand_w, status_w) = if table_area.width >= 100 {
        (10, 15, 10, 13, 13, 7)
    } else if table_area.width >= 80 {
        (8, 12, 9, 10, 10, 6)
    } else {
        (8, 10, 8, 9, 9, 6)
    };
    let show_roster = cs.has_roster && table_area.width >= 80;
    let split_col_w = 12u16;
    let totals_w = 3 + grand_w + if split { 3 + split_col_w + 3 + split_col_w } else { 0 };
    let fixed_w = idx_w
        + 3
        + if show_roster { prn_w + 3 + name_w + 3 } else { 0 }
        + roll_w
        + totals_w
        + 3
        + status_w
        + 4;
    let avail = table_area.width.saturating_sub(fixed_w);
    let n_vis = ((avail / (col_w + 3)) as usize).clamp(1, n_exams);
    cs.col_off = cs.col_off.min(n_exams - n_vis);
    let off = cs.col_off;

    let exam_span = if n_vis < n_exams {
        format!(" · Exams {}-{}/{}", off + 1, off + n_vis, n_exams)
    } else {
        String::new()
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().accent))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(" {} {sheet_title}{exam_span} ", icon("📋", "=")),
            Style::new().fg(pal().accent).bold(),
        ));

    let mut hdr_cells = vec![right("#".into(), Style::new().fg(pal().muted))];
    if show_roster {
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
        let mut base = String::new();
        let subject = a.subject_short();
        if !subject.is_empty() {
            base.push_str(&subject);
            base.push('·');
        }
        base.push_str(&a.exam_name);
        base.push_str(&format!("[{}]", a.exam_type.short()));
        let raw_lbl = match a.effective_max() {
            Some(m) => {
                let suffix = format!(" (/{})", db::fmt(m));
                let name_budget = max_chars.saturating_sub(suffix.chars().count()).max(3);
                format!("{}{}", fit_text(&base, name_budget), suffix)
            }
            None => fit_text(&base, max_chars),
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
    hdr_cells.extend([vsep(), right(tot_hdr, Style::default())]);
    if split {
        let theory_hdr = match cs.theory_max() {
            Some(m) => format!("Theory (/{})", db::fmt(m)),
            None => "Theory".into(),
        };
        let prac_hdr = match cs.practical_max() {
            Some(m) => format!("Prac (/{})", db::fmt(m)),
            None => "Prac".into(),
        };
        hdr_cells.extend([
            vsep(),
            right(theory_hdr, Style::default()),
            vsep(),
            right(prac_hdr, Style::default()),
        ]);
    }
    hdr_cells.extend([vsep(), Cell::from("Status")]);
    let header = Row::new(hdr_cells)
        .style(Style::new().fg(pal().accent).bg(pal().hdr_bg).bold())
        .bottom_margin(1);

    let rows: Vec<Row> = cs
        .order
        .iter()
        .enumerate()
        .map(|(di, &ri)| {
            let r = &cs.rows[ri];
            let selected = di == cs.row;
            let idx_style = if selected { Style::new().fg(pal().accent).bold() } else { Style::new().fg(pal().muted) };
            let mut cells = vec![right((di + 1).to_string(), idx_style)];
            if show_roster {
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
                    ("A".into(), Style::new().fg(pal().absent_fg).bold())
                } else if c.pending {
                    ("—".into(), Style::new().fg(pal().muted))
                } else {
                    (db::fmt((c.scaled * 100.0).round() / 100.0), Style::new().fg(pal().fg))
                };
                cells.push(vsep());
                cells.push(right(txt, st));
            }
            let (st_txt, st_style) = {
                let status = cs.row_status(ri);
                let style = match status {
                    "Absent" => Style::new().fg(pal().absent_fg).bold(),
                    "Below Pass" => Style::new().fg(pal().fail_fg).bold(),
                    "Pass" => Style::new().fg(pal().pass_fg),
                    "Marked" => Style::new().fg(pal().fg),
                    _ => Style::new().fg(pal().muted),
                };
                (status, style)
            };
            let (tot_txt, tot_st) = if r.all_absent {
                ("A".into(), Style::new().fg(pal().absent_fg).bold())
            } else if !r.has_any {
                ("—".into(), Style::new().fg(pal().muted))
            } else if cs.row_passed(ri) == Some(false) {
                (db::fmt((r.grand_total * 100.0).round() / 100.0), Style::new().fg(pal().fail_fg).bold())
            } else {
                (db::fmt((r.grand_total * 100.0).round() / 100.0), Style::new().fg(pal().pass_fg).bold())
            };
            cells.extend([vsep(), right(tot_txt, tot_st)]);
            if split {
                let part = |any: bool, absent: bool, total: f64| {
                    if absent {
                        ("A".to_string(), Style::new().fg(pal().absent_fg).bold())
                    } else if !any {
                        ("—".to_string(), Style::new().fg(pal().muted))
                    } else {
                        (db::fmt((total * 100.0).round() / 100.0), Style::new().fg(pal().fg))
                    }
                };
                let (th_txt, th_st) = part(r.theory_any, r.theory_absent, r.theory_total);
                let (pr_txt, pr_st) = part(r.practical_any, r.practical_absent, r.practical_total);
                cells.extend([
                    vsep(),
                    right(th_txt, th_st),
                    vsep(),
                    right(pr_txt, pr_st),
                ]);
            }
            cells.extend([vsep(), Cell::from(st_txt).style(st_style)]);
            let row = Row::new(cells);
            if selected {
                row.style(sel_row())
            } else {
                row
            }
        })
        .collect();

    let mut widths = vec![Constraint::Length(idx_w)];
    if show_roster {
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
    widths.extend([Constraint::Length(3), Constraint::Length(grand_w)]);
    if split {
        widths.extend([
            Constraint::Length(3),
            Constraint::Length(split_col_w),
            Constraint::Length(3),
            Constraint::Length(split_col_w),
        ]);
    }
    widths.extend([Constraint::Length(3), Constraint::Length(status_w)]);

    let table = Table::new(rows, widths).column_spacing(0).header(header).block(block);
    f.render_stateful_widget(table, table_area, &mut cs.table_state);
    let offset = cs.table_state.offset();
    let rows_y = table_area.y + 3;
    let visible = table_area.height.saturating_sub(4) as usize;
    for i in 0..visible {
        let idx = offset + i;
        if idx >= cs.order.len() {
            break;
        }
        app.hits.borrow_mut().push(HitArea {
            rect: Rect::new(table_area.x + 1, rows_y + i as u16, table_area.width.saturating_sub(2), 1),
            target: HitTarget::ConsolidatedRow(idx),
        });
    }
}

