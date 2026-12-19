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

    let [summary_area, table_area, rubric_area] = Layout::vertical([
        Constraint::Length(4),
        Constraint::Min(6),
        Constraint::Length(1),
    ])
    .areas(area);

    let mapped_q = total_qs.saturating_sub(rep.unmapped_questions);
    let summary_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(GRID_LINE))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(" 📊 CO Attainment · {title_name} "),
            Style::new().fg(ACCENT).bold(),
        ));
    let sum_inner = summary_block.inner(summary_area);
    f.render_widget(summary_block, summary_area);

    let [sum_l, sum_r] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(34)]).areas(sum_inner);
    let sum_l_lines = vec![
        Line::from(vec![
            Span::styled("Target   : ", Style::new().fg(MUTED)),
            Span::styled(format!("≥ {}%", db::fmt(co_target)), Style::new().fg(ACCENT_ALT).bold()),
            Span::styled("   Present: ", Style::new().fg(MUTED)),
            Span::styled(rep.present.to_string(), Style::new().fg(PASS_FG).bold()),
            Span::styled("   Absent (excl.): ", Style::new().fg(MUTED)),
            Span::styled(
                rep.absent.to_string(),
                Style::new().fg(if rep.absent > 0 { ABSENT_FG } else { MUTED }).bold(),
            ),
            Span::styled("   Pending: ", Style::new().fg(MUTED)),
            Span::styled(rep.pending.to_string(), Style::new().fg(MUTED)),
        ]),
        Line::from(vec![
            Span::styled("Mapped Q : ", Style::new().fg(MUTED)),
            Span::styled(format!("{mapped_q}/{total_qs}"), Style::new().fg(Color::White).bold()),
            Span::styled("   Distinct COs: ", Style::new().fg(MUTED)),
            Span::styled(rep.stats.len().to_string(), Style::new().fg(ACCENT).bold()),
            if rep.stats.iter().any(|s| s.max_marks.is_none()) {
                let msg = if is_combined {
                    "   ! Set max marks on assessments"
                } else {
                    "   ! Set max marks (press m)"
                };
                Span::styled(msg, Style::new().fg(FAIL_FG).bold())
            } else {
                Span::styled("   (present students only)", Style::new().fg(MUTED))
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
            Span::styled("Avg Attainment : ", Style::new().fg(MUTED)),
            Span::styled(ov_pct, Style::new().fg(PASS_FG).bold()),
        ])
        .alignment(Alignment::Right),
        Line::from(vec![
            Span::styled("Mean Level     : ", Style::new().fg(MUTED)),
            Span::styled(ov_lvl, Style::new().fg(ACCENT_ALT).bold()),
        ])
        .alignment(Alignment::Right),
    ];
    f.render_widget(Paragraph::new(sum_l_lines), sum_l);
    f.render_widget(Paragraph::new(sum_r_lines), sum_r);

    let table_block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT))
        .padding(Padding::horizontal(1))
        .title(Span::styled(" 🎯 Course Outcome Breakdown ", Style::new().fg(ACCENT).bold()));

    if rep.stats.is_empty() {
        let empty_msg = if is_combined {
            "No COs attached across this batch's assessments yet. Open an assessment and press c to map questions to COs."
        } else {
            "No COs attached to questions yet. Press c to map questions (Q1..Qn -> CO1..) and m to set max marks."
        };
        f.render_widget(
            Paragraph::new(empty_msg)
                .style(Style::new().fg(MUTED))
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true })
                .block(table_block),
            table_area,
        );
    } else {
        let vsep = || Cell::from(" │ ").style(Style::new().fg(GRID_LINE));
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
        .style(Style::new().fg(ACCENT).bg(HDR_BG).bold())
        .bottom_margin(1);

        let sel = app.attain_sel.min(rep.stats.len().saturating_sub(1));
        let rows: Vec<Row> = rep
            .stats
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let qs = s.question_labels.join(", ");
                let (max_str, max_style) = match s.max_marks {
                    Some(m) => (db::fmt((m * 100.0).round() / 100.0), Style::new().fg(Color::White)),
                    None => ("missing".into(), Style::new().fg(FAIL_FG).bold()),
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
                let (att_pct_str, att_pct_style) = match s.attainment_pct {
                    Some(p) if p + 1e-9 >= co_target => (format!("{p:.1}%"), Style::new().fg(PASS_FG).bold()),
                    Some(p) => (format!("{p:.1}%"), Style::new().fg(FAIL_FG).bold()),
                    None => ("—".into(), Style::new().fg(MUTED)),
                };
                let (lvl_str, lvl_style) = match s.level {
                    Some(3) => ("Level 3", Style::new().fg(PASS_FG).bold()),
                    Some(2) => ("Level 2", Style::new().fg(ACCENT).bold()),
                    Some(1) => ("Level 1", Style::new().fg(ACCENT_ALT).bold()),
                    Some(_) => ("Level 0", Style::new().fg(FAIL_FG).bold()),
                    None => ("—", Style::new().fg(MUTED)),
                };

                let row = Row::new([
                    Cell::from(s.co.clone()).style(Style::new().fg(ACCENT).bold()),
                    vsep(),
                    Cell::from(qs).style(Style::new().fg(Color::White)),
                    vsep(),
                    right(max_str, max_style),
                    vsep(),
                    right(s.present.to_string(), Style::new().fg(Color::White)),
                    vsep(),
                    right(avg_str, Style::new().fg(ACCENT_ALT)),
                    vsep(),
                    right(att_cnt_str, Style::new().fg(Color::White)),
                    vsep(),
                    right(att_pct_str, att_pct_style),
                    vsep(),
                    Cell::from(lvl_str).style(lvl_style),
                ]);
                if i == sel {
                    row.style(Style::new().bg(SEL_ROW_BG))
                } else if i % 2 == 1 {
                    row.style(Style::new().bg(ZEBRA_BG))
                } else {
                    row
                }
            })
            .collect();

        let widths = [
            Constraint::Length(8),
            Constraint::Length(3),
            Constraint::Min(18),
            Constraint::Length(3),
            Constraint::Length(7),
            Constraint::Length(3),
            Constraint::Length(7),
            Constraint::Length(3),
            Constraint::Length(15),
            Constraint::Length(3),
            Constraint::Length(10),
            Constraint::Length(3),
            Constraint::Length(9),
            Constraint::Length(3),
            Constraint::Length(8),
        ];
        f.render_widget(
            Table::new(rows, widths).column_spacing(0).header(header).block(table_block),
            table_area,
        );
    }

    let rubric = Line::from(vec![
        Span::styled("Levels: ", Style::new().fg(MUTED)),
        Span::styled("L3 ≥ 70%", Style::new().fg(PASS_FG)),
        Span::styled("  ·  ", Style::new().fg(MUTED)),
        Span::styled("L2 ≥ 60%", Style::new().fg(ACCENT)),
        Span::styled("  ·  ", Style::new().fg(MUTED)),
        Span::styled("L1 ≥ 50%", Style::new().fg(ACCENT_ALT)),
        Span::styled("  ·  ", Style::new().fg(MUTED)),
        Span::styled("L0 < 50%", Style::new().fg(FAIL_FG)),
        Span::styled("  ·  Absent excluded from attainment denominator", Style::new().fg(MUTED)),
    ]);
    f.render_widget(Paragraph::new(rubric), rubric_area);
}

