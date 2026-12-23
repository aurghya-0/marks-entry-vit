use super::*;

pub(super) fn draw_attainment(f: &mut Frame, area: Rect, app: &App) {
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

    let summary_h = if area.height >= 18 { 5 } else { 4 };
    let [summary_area, table_area, rubric_area] = Layout::vertical([
        Constraint::Length(summary_h),
        Constraint::Min(6),
        Constraint::Length(1),
    ])
    .areas(area);

    let mapped_q = total_qs.saturating_sub(rep.unmapped_questions);
    let summary_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().grid_line))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(" {} CO Attainment · {title_name} ", icon("📊", "%")),
            Style::new().fg(pal().accent).bold(),
        ));
    let sum_inner = summary_block.inner(summary_area);
    f.render_widget(summary_block, summary_area);

    let [sum_text_area, gauge_area] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).areas(sum_inner);
    let [sum_l, sum_r] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(34)]).areas(sum_text_area);
    let sum_l_lines = vec![
        Line::from(vec![
            Span::styled("Target   : ", Style::new().fg(pal().muted)),
            Span::styled(format!("≥ {}%", db::fmt(co_target)), Style::new().fg(pal().accent_alt).bold()),
            Span::styled("   Present: ", Style::new().fg(pal().muted)),
            Span::styled(rep.present.to_string(), Style::new().fg(pal().pass_fg).bold()),
            Span::styled("   Absent (excl.): ", Style::new().fg(pal().muted)),
            Span::styled(
                rep.absent.to_string(),
                Style::new().fg(if rep.absent > 0 { pal().absent_fg } else { pal().muted }).bold(),
            ),
            Span::styled("   Pending: ", Style::new().fg(pal().muted)),
            Span::styled(rep.pending.to_string(), Style::new().fg(pal().muted)),
        ]),
        Line::from(vec![
            Span::styled("Mapped Q : ", Style::new().fg(pal().muted)),
            Span::styled(format!("{mapped_q}/{total_qs}"), Style::new().fg(pal().fg).bold()),
            Span::styled("   Distinct COs: ", Style::new().fg(pal().muted)),
            Span::styled(rep.stats.len().to_string(), Style::new().fg(pal().accent).bold()),
            if rep.stats.iter().any(|s| s.max_marks.is_none()) {
                let msg = if is_combined {
                    "   ! Set max marks on assessments"
                } else {
                    "   ! Set max marks (press m)"
                };
                Span::styled(msg, Style::new().fg(pal().fail_fg).bold())
            } else {
                Span::styled("   (present students only)", Style::new().fg(pal().muted))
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
            Span::styled("Avg Attainment : ", Style::new().fg(pal().muted)),
            Span::styled(ov_pct, Style::new().fg(pal().pass_fg).bold()),
        ])
        .alignment(Alignment::Right),
        Line::from(vec![
            Span::styled("Mean Level     : ", Style::new().fg(pal().muted)),
            Span::styled(ov_lvl, Style::new().fg(pal().accent_alt).bold()),
        ])
        .alignment(Alignment::Right),
    ];
    f.render_widget(Paragraph::new(sum_l_lines), sum_l);
    f.render_widget(Paragraph::new(sum_r_lines), sum_r);

    // Overall attainment / mean level gauges when the summary has room for a third line.
    if gauge_area.height >= 1 {
        let [gl, gr] =
            Layout::horizontal([Constraint::Percentage(60), Constraint::Percentage(40)]).areas(gauge_area);
        match rep.overall_attainment_pct {
            Some(p) => {
                let pct = p.round().clamp(0.0, 100.0) as u16;
                f.render_widget(
                    Gauge::default()
                        .gauge_style(Style::new().fg(pal().pass_fg).bg(pal().hdr_bg))
                        .percent(pct)
                        .label(format!(" Overall attainment {p:.1}% ")),
                    gl,
                );
            }
            None => {
                f.render_widget(
                    Paragraph::new(Line::styled(
                        " Overall attainment: map COs to compute it",
                        Style::new().fg(pal().muted),
                    )),
                    gl,
                );
            }
        }
        match rep.mean_level {
            Some(l) => {
                let pct = ((l / 3.0) * 100.0).round().clamp(0.0, 100.0) as u16;
                f.render_widget(
                    Gauge::default()
                        .gauge_style(Style::new().fg(pal().accent_alt).bg(pal().hdr_bg))
                        .percent(pct)
                        .label(format!(" Mean level {l:.2}/3 ")),
                    gr,
                );
            }
            None => {
                f.render_widget(
                    Paragraph::new(Line::styled(
                        " Mean level: no data",
                        Style::new().fg(pal().muted),
                    )),
                    gr,
                );
            }
        }
    }

    let table_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().accent))
        .padding(Padding::horizontal(1))
        .title(Span::styled(format!(" {} Course Outcome Breakdown ", icon("🎯", "!")), Style::new().fg(pal().accent).bold()));

    if rep.stats.is_empty() {
        let empty_msg = if is_combined {
            "No COs attached across this batch's assessments yet. Open an assessment and press c to map questions to COs."
        } else {
            "No COs attached to questions yet. Press c to map questions (Q1..Qn -> CO1..) and m to set max marks."
        };
        f.render_widget(
            Paragraph::new(empty_msg)
                .style(Style::new().fg(pal().muted))
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true })
                .block(table_block),
            table_area,
        );
    } else {
        let vsep = || Cell::from(" │ ").style(Style::new().fg(pal().grid_line));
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
        .style(Style::new().fg(pal().accent).bg(pal().hdr_bg).bold())
        .bottom_margin(1);

        let sel = app.attain_sel.min(rep.stats.len().saturating_sub(1));
        let bar_w = if table_area.width >= 108 { 7usize } else { 0 };
        let pct_w = if bar_w > 0 { 14u16 } else { 9 };
        let rows: Vec<Row> = rep
            .stats
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let qs = s.question_labels.join(", ");
                let (max_str, max_style) = match s.max_marks {
                    Some(m) => (db::fmt((m * 100.0).round() / 100.0), Style::new().fg(pal().fg)),
                    None => ("missing".into(), Style::new().fg(pal().fail_fg).bold()),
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
                let (att_pct_str, att_pct_style, att_bar_color) = match s.attainment_pct {
                    Some(p) if p + 1e-9 >= co_target => {
                        (format!("{p:.1}%"), Style::new().fg(pal().pass_fg).bold(), pal().pass_fg)
                    }
                    Some(p) => (format!("{p:.1}%"), Style::new().fg(pal().fail_fg).bold(), pal().fail_fg),
                    None => ("—".into(), Style::new().fg(pal().muted), pal().muted),
                };
                let att_cell = match (s.attainment_pct, bar_w) {
                    (Some(p), w) if w > 0 => {
                        let filled = (((p / 100.0) * w as f64).round() as usize).min(w);
                        Cell::new(Line::from(vec![
                            Span::styled(format!("{att_pct_str} "), att_pct_style),
                            Span::styled(bar_filled().repeat(filled), Style::new().fg(att_bar_color)),
                            Span::styled(bar_empty().repeat(w - filled), Style::new().fg(pal().grid_line)),
                        ]))
                    }
                    _ => right(att_pct_str, att_pct_style),
                };
                let (lvl_str, lvl_style) = match s.level {
                    Some(3) => ("Level 3", Style::new().fg(pal().pass_fg).bold()),
                    Some(2) => ("Level 2", Style::new().fg(pal().accent).bold()),
                    Some(1) => ("Level 1", Style::new().fg(pal().accent_alt).bold()),
                    Some(_) => ("Level 0", Style::new().fg(pal().fail_fg).bold()),
                    None => ("—", Style::new().fg(pal().muted)),
                };

                let row = Row::new([
                    Cell::from(s.co.clone()).style(Style::new().fg(pal().accent).bold()),
                    vsep(),
                    Cell::from(qs).style(Style::new().fg(pal().fg)),
                    vsep(),
                    right(max_str, max_style),
                    vsep(),
                    right(s.present.to_string(), Style::new().fg(pal().fg)),
                    vsep(),
                    right(avg_str, Style::new().fg(pal().accent_alt)),
                    vsep(),
                    right(att_cnt_str, Style::new().fg(pal().fg)),
                    vsep(),
                    att_cell,
                    vsep(),
                    Cell::from(lvl_str).style(lvl_style),
                ]);
                if i == sel {
                    row.style(sel_row())
                } else {
                    row
                }
            })
            .collect();

        let widths = [
            Constraint::Length(6),
            Constraint::Length(3),
            Constraint::Min(14),
            Constraint::Length(3),
            Constraint::Length(7),
            Constraint::Length(3),
            Constraint::Length(7),
            Constraint::Length(3),
            Constraint::Length(13),
            Constraint::Length(3),
            Constraint::Length(9),
            Constraint::Length(3),
            Constraint::Length(pct_w),
            Constraint::Length(3),
            Constraint::Length(7),
        ];
        f.render_widget(
            Table::new(rows, widths).column_spacing(0).header(header).block(table_block),
            table_area,
        );
        let rows_y = table_area.y + 3;
        let visible = table_area.height.saturating_sub(4) as usize;
        for i in 0..visible {
            if i >= rep.stats.len() {
                break;
            }
            app.register_hit(
                Rect::new(table_area.x + 1, rows_y + i as u16, table_area.width.saturating_sub(2), 1),
                HitTarget::AttainmentRow(i),
            );
        }
    }

    let rubric = Line::from(vec![
        Span::styled("Levels: ", Style::new().fg(pal().muted)),
        Span::styled("L3 ≥ 70%", Style::new().fg(pal().pass_fg)),
        Span::styled("  ·  ", Style::new().fg(pal().muted)),
        Span::styled("L2 ≥ 60%", Style::new().fg(pal().accent)),
        Span::styled("  ·  ", Style::new().fg(pal().muted)),
        Span::styled("L1 ≥ 50%", Style::new().fg(pal().accent_alt)),
        Span::styled("  ·  ", Style::new().fg(pal().muted)),
        Span::styled("L0 < 50%", Style::new().fg(pal().fail_fg)),
        Span::styled("  ·  Absent excluded from attainment denominator", Style::new().fg(pal().muted)),
    ]);
    f.render_widget(Paragraph::new(rubric), rubric_area);
}

