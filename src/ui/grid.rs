use super::*;

struct ViewStats {
    total: usize,
    marked: usize,
    absent: usize,
    pending: usize,
    avg: Option<f64>,
    high: Option<f64>,
    low: Option<f64>,
    pass_count: usize,
    fail_count: usize,
}

impl ViewStats {
    fn from_grid(g: &Grid) -> Self {
        let total = g.cells.len();
        let mut absent = 0usize;
        let mut pending = 0usize;
        let mut scores = Vec::new();
        let mut fail_count = 0usize;
        for ri in 0..total {
            if g.is_absent(ri) {
                absent += 1;
            } else if !g.has_any_mark(ri) {
                pending += 1;
            } else {
                let t = g.row_total(ri);
                scores.push(t);
                if g.is_below_pass(ri) {
                    fail_count += 1;
                }
            }
        }
        let marked = scores.len();
        let avg = (!scores.is_empty()).then(|| scores.iter().sum::<f64>() / scores.len() as f64);
        let high = scores.iter().copied().reduce(f64::max);
        let low = scores.iter().copied().reduce(f64::min);
        let pass_count = marked.saturating_sub(fail_count);
        ViewStats { total, marked, absent, pending, avg, high, low, pass_count, fail_count }
    }
}

/// A compact completion bar, e.g. `Done ▓▓▓▓░░░░ 50% · 2/4`.
fn progress_line(done: usize, total: usize, width: u16) -> Line<'static> {
    let pct = (done * 100).checked_div(total).unwrap_or(0);
    let label = "Done ";
    let suffix = format!(" {pct}% · {done}/{total}");
    let bar_w = (width as usize)
        .saturating_sub(label.chars().count() + suffix.chars().count() + 2)
        .clamp(4, 40);
    let filled = (bar_w * done + total / 2).checked_div(total).unwrap_or(0);
    let color = if total > 0 && done >= total { pal().pass_fg } else { pal().accent };
    Line::from(vec![
        Span::styled(label, Style::new().fg(pal().muted)),
        Span::styled(bar_filled().repeat(filled), Style::new().fg(color).bold()),
        Span::styled(bar_empty().repeat(bar_w - filled), Style::new().fg(pal().muted)),
        Span::styled(suffix, Style::new().fg(pal().muted)),
    ])
}

pub(super) fn draw_view_overview(f: &mut Frame, area: Rect, g: &Grid, editing: bool) {
    let st = ViewStats::from_grid(g);
    let col_label = if g.col == 0 {
        "Roll".to_string()
    } else if g.is_mark_col(g.col) {
        match g.co_for(g.col - 1) {
            Some(co) => format!("Q{} {co}", g.col),
            None => format!("Q{}", g.col),
        }
    } else if Some(g.col) == g.section_col() {
        "Section".to_string()
    } else if Some(g.col) == g.group_col() {
        "Group".to_string()
    } else {
        format!("Col {}", g.col + 1)
    };
    let row_pos = if g.order.is_empty() { 0 } else { g.row + 1 };

    let fmt_opt = |v: Option<f64>| v.map(db::fmt).unwrap_or_else(|| "—".into());
    let avg_str = st.avg.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into());
    let done = st.marked + st.absent;

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().grid_line))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            if editing { format!(" {} Entry Progress ", icon("📝", "*")) } else { format!(" {} Overview ", icon("📊", "%")) },
            Style::new().fg(pal().accent).bold(),
        ));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if area.width < 64 {
        let tiny = area.width < 50;
        let mut ctx = vec![
            Span::styled(if tiny { "R " } else { "Row " }, Style::new().fg(pal().muted)),
            Span::styled(
                format!("{row_pos}/{}", st.total),
                Style::new().fg(pal().accent).bold(),
            ),
            Span::styled(" · ", Style::new().fg(pal().muted)),
            Span::styled(col_label, Style::new().fg(pal().accent).bold()),
        ];
        if g.pass_marks.is_some() {
            ctx.push(Span::styled(if tiny { " · P " } else { " · Pass " }, Style::new().fg(pal().muted)));
            ctx.push(Span::styled(st.pass_count.to_string(), Style::new().fg(pal().pass_fg).bold()));
            ctx.push(Span::styled("/", Style::new().fg(pal().muted)));
            ctx.push(Span::styled(
                st.fail_count.to_string(),
                Style::new().fg(if st.fail_count > 0 { pal().fail_fg } else { pal().muted }).bold(),
            ));
        }
        let mut lines = vec![
            Line::from(vec![
                Span::styled("Students ", Style::new().fg(pal().muted)),
                Span::styled(st.total.to_string(), Style::new().fg(pal().fg).bold()),
                Span::styled(" · Marked ", Style::new().fg(pal().muted)),
                Span::styled(format!("{}/{}", st.marked, st.total), Style::new().fg(pal().pass_fg).bold()),
            ]),
            Line::from(vec![
                Span::styled("Pending ", Style::new().fg(pal().muted)),
                Span::styled(
                    st.pending.to_string(),
                    Style::new().fg(if st.pending > 0 { pal().accent_alt } else { pal().muted }).bold(),
                ),
                Span::styled(" · Absent ", Style::new().fg(pal().muted)),
                Span::styled(
                    st.absent.to_string(),
                    Style::new().fg(if st.absent > 0 { pal().absent_fg } else { pal().muted }).bold(),
                ),
            ]),
            Line::from(vec![
                Span::styled("Avg ", Style::new().fg(pal().muted)),
                Span::styled(avg_str, Style::new().fg(pal().fg).bold()),
                Span::styled(" · High ", Style::new().fg(pal().muted)),
                Span::styled(fmt_opt(st.high), Style::new().fg(pal().pass_fg).bold()),
                Span::styled(" · Low ", Style::new().fg(pal().muted)),
                Span::styled(fmt_opt(st.low), Style::new().fg(pal().accent).bold()),
            ]),
            Line::from(ctx),
        ];
        lines.push(progress_line(done, st.total, inner.width));
        f.render_widget(Paragraph::new(lines), inner);
        return;
    }

    if area.width < 84 {
        let mut top = vec![
            Span::styled("Students ", Style::new().fg(pal().muted)),
            Span::styled(st.total.to_string(), Style::new().fg(pal().fg).bold()),
            Span::styled(" · Marked ", Style::new().fg(pal().muted)),
            Span::styled(
                format!("{}/{}", st.marked, st.total),
                Style::new().fg(pal().pass_fg).bold(),
            ),
            Span::styled(" · Pending ", Style::new().fg(pal().muted)),
            Span::styled(
                st.pending.to_string(),
                Style::new().fg(if st.pending > 0 { pal().accent_alt } else { pal().muted }).bold(),
            ),
            Span::styled(" · Absent ", Style::new().fg(pal().muted)),
            Span::styled(
                st.absent.to_string(),
                Style::new().fg(if st.absent > 0 { pal().absent_fg } else { pal().muted }).bold(),
            ),
        ];
        if area.width < 68 {
            top = vec![
                Span::styled("Stu ", Style::new().fg(pal().muted)),
                Span::styled(st.total.to_string(), Style::new().fg(pal().fg).bold()),
                Span::styled(" · Done ", Style::new().fg(pal().muted)),
                Span::styled(format!("{}/{}", st.marked, st.total), Style::new().fg(pal().pass_fg).bold()),
                Span::styled(" · Pend ", Style::new().fg(pal().muted)),
                Span::styled(st.pending.to_string(), Style::new().fg(pal().accent_alt).bold()),
                Span::styled(" · Abs ", Style::new().fg(pal().muted)),
                Span::styled(st.absent.to_string(), Style::new().fg(pal().absent_fg).bold()),
            ];
        }
        let mut bottom = vec![
            Span::styled("Avg ", Style::new().fg(pal().muted)),
            Span::styled(avg_str, Style::new().fg(pal().fg).bold()),
            Span::styled(" · High ", Style::new().fg(pal().muted)),
            Span::styled(fmt_opt(st.high), Style::new().fg(pal().pass_fg).bold()),
            Span::styled(" · Low ", Style::new().fg(pal().muted)),
            Span::styled(fmt_opt(st.low), Style::new().fg(pal().accent).bold()),
            Span::styled(
                format!(" · Row {row_pos}/{} · {col_label}", st.total),
                Style::new().fg(pal().accent).bold(),
            ),
        ];
        if g.pass_marks.is_some() && area.width >= 74 {
            bottom.push(Span::styled(" · Pass ", Style::new().fg(pal().muted)));
            bottom.push(Span::styled(st.pass_count.to_string(), Style::new().fg(pal().pass_fg).bold()));
            bottom.push(Span::styled("/", Style::new().fg(pal().muted)));
            bottom.push(Span::styled(
                st.fail_count.to_string(),
                Style::new().fg(if st.fail_count > 0 { pal().fail_fg } else { pal().muted }).bold(),
            ));
        }
        f.render_widget(
            Paragraph::new(vec![
                Line::from(top),
                Line::from(bottom),
                progress_line(done, st.total, inner.width),
            ])
            .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    }

    let c1_top = Line::from(vec![
        Span::styled("Students : ", Style::new().fg(pal().muted)),
        Span::styled(st.total.to_string(), Style::new().fg(pal().fg).bold()),
    ]);
    let c1_bot = Line::from(vec![
        Span::styled("Average  : ", Style::new().fg(pal().muted)),
        Span::styled(avg_str, Style::new().fg(pal().fg).bold()),
    ]);

    let c2_top = Line::from(vec![
        Span::styled("Marked : ", Style::new().fg(pal().muted)),
        Span::styled(
            format!("{}/{}", st.marked, st.total),
            Style::new().fg(pal().pass_fg).bold(),
        ),
    ]);
    let c2_bot = Line::from(vec![
        Span::styled("High   : ", Style::new().fg(pal().muted)),
        Span::styled(fmt_opt(st.high), Style::new().fg(pal().pass_fg).bold()),
    ]);

    let c3_top = if st.pending > 0 {
        Line::from(vec![
            Span::styled("Absent : ", Style::new().fg(pal().muted)),
            Span::styled(
                st.absent.to_string(),
                Style::new().fg(if st.absent > 0 { pal().absent_fg } else { pal().muted }).bold(),
            ),
            Span::styled("  Pending: ", Style::new().fg(pal().muted)),
            Span::styled(st.pending.to_string(), Style::new().fg(pal().accent_alt).bold()),
        ])
    } else {
        Line::from(vec![
            Span::styled("Absent : ", Style::new().fg(pal().muted)),
            Span::styled(
                st.absent.to_string(),
                Style::new().fg(if st.absent > 0 { pal().absent_fg } else { pal().muted }).bold(),
            ),
        ])
    };
    let c3_bot = Line::from(vec![
        Span::styled("Low    : ", Style::new().fg(pal().muted)),
        Span::styled(fmt_opt(st.low), Style::new().fg(pal().accent).bold()),
    ]);

    let c4_top = Line::from(vec![
        Span::styled("Cursor : ", Style::new().fg(pal().muted)),
        Span::styled(
            format!("{row_pos}/{} · {col_label}", st.total),
            Style::new().fg(pal().accent).bold(),
        ),
    ])
    .alignment(Alignment::Right);
    let c4_bot = if let Some(p) = g.pass_marks {
        Line::from(vec![
            Span::styled("Pass   : ", Style::new().fg(pal().muted)),
            Span::styled(st.pass_count.to_string(), Style::new().fg(pal().pass_fg).bold()),
            Span::styled(format!(" (≥{})  Fail: ", db::fmt(p)), Style::new().fg(pal().muted)),
            Span::styled(
                st.fail_count.to_string(),
                Style::new().fg(if st.fail_count > 0 { pal().fail_fg } else { pal().muted }).bold(),
            ),
        ])
        .alignment(Alignment::Right)
    } else {
        Line::styled("Pass   : off (press p)", Style::new().fg(pal().muted)).alignment(Alignment::Right)
    };

    let [stats_area, bar_area] = Layout::vertical([Constraint::Length(2), Constraint::Length(1)])
        .areas(inner);
    let [col1, col2, col3, col4] = Layout::horizontal([
        Constraint::Length(17),
        Constraint::Length(16),
        Constraint::Length(23),
        Constraint::Fill(1),
    ])
    .areas(stats_area);

    f.render_widget(Paragraph::new(vec![c1_top, c1_bot]), col1);
    f.render_widget(Paragraph::new(vec![c2_top, c2_bot]), col2);
    f.render_widget(Paragraph::new(vec![c3_top, c3_bot]), col3);
    f.render_widget(Paragraph::new(vec![c4_top, c4_bot]), col4);
    f.render_widget(Paragraph::new(progress_line(done, st.total, bar_area.width)), bar_area);
}


/// Inline editor strip for the assessment's name, subject, type, schedule and sections.
fn draw_details_strip(f: &mut Frame, area: Rect, d: &DetailsEdit) {
    let labels = ["Name", "Subject", "Type", "Date", "From", "To", "Sections"];
    let mut line1: Vec<Span> = Vec::new();
    let mut line2: Vec<Span> = Vec::new();
    for i in 0..7 {
        let focused = d.focus == i;
        let key_style = if focused {
            Style::new().fg(on(pal().accent_alt)).bg(pal().accent_alt).bold()
        } else {
            Style::new().fg(pal().muted)
        };
        let val_style = if focused { key_style } else { Style::new().fg(pal().fg) };
        let mut val = d.fields[i].clone();
        if focused {
            val.push('▏');
        }
        let target = if i < 3 { &mut line1 } else { &mut line2 };
        target.push(Span::styled(format!(" {} ", labels[i]), key_style));
        target.push(Span::styled(val, val_style));
        target.push(Span::raw(" "));
    }
    let third = match &d.error {
        Some(msg) => Line::styled(msg.clone(), Style::new().fg(pal().fail_fg)),
        None if d.focus == 1 && !d.subjects.is_empty() => Line::styled(
            format!(
                "Subjects: {}  (←/→ to choose)",
                d.subjects.iter().map(|s| s.label()).collect::<Vec<_>>().join(" · ")
            ),
            Style::new().fg(pal().muted),
        ),
        None => Line::styled(
            "Tab/↑↓ field · ←/→ subject · Enter next/save · Esc cancel",
            Style::new().fg(pal().muted),
        ),
    };
    f.render_widget(
        Paragraph::new(vec![Line::from(line1), Line::from(line2), third])
            .style(Style::new().bg(pal().hdr_bg)),
        area,
    );
}

pub(super) fn draw_grid(f: &mut Frame, area: Rect, g: &mut Grid, editing: bool, details: Option<&DetailsEdit>) {
    let details_h = if details.is_some() { 3 } else { 0 };
    let area = if details_h > 0 {
        let [d_area, rest] =
            Layout::vertical([Constraint::Length(details_h), Constraint::Min(5)]).areas(area);
        if let Some(d) = details {
            draw_details_strip(f, d_area, d);
        }
        rest
    } else {
        area
    };
    let ov_h = if area.width < 64 { 7 } else { 5 };
    let overview_min_h = if editing { ov_h + 10 } else { ov_h + 8 };
    let (overview_area, table_area) = if area.width >= 44 && area.height >= overview_min_h {
        let [ov, tb] = Layout::vertical([Constraint::Length(ov_h), Constraint::Min(5)]).areas(area);
        (Some(ov), tb)
    } else {
        (None, area)
    };
    if let Some(ov) = overview_area {
        draw_view_overview(f, ov, g, editing);
    }

    let nq = g.nq;
    let show_roster = !editing && g.has_roster();
    let sec_col = g.section_col();
    let group_col = g.group_col();
    let sec_w = if sec_col.is_some() {
        g.sections
            .iter()
            .map(|s| s.label.chars().count())
            .max()
            .unwrap_or(0)
            .clamp(3, 10) as u16
    } else {
        0
    };
    let group_w = if group_col.is_some() {
        g.project_groups
            .iter()
            .map(|p| p.number.chars().count())
            .chain(g.student_groups.values().map(|s| s.chars().count()))
            .max()
            .unwrap_or(0)
            .clamp(5, 8) as u16
    } else {
        0
    };
    let idx_w = (g.cells.len().max(1).to_string().len().max(2)) as u16;
    let prn_w = if show_roster {
        g.students
            .values()
            .map(|s| s.prn.chars().count())
            .max()
            .unwrap_or(0)
            .clamp(6, 16) as u16
    } else {
        0
    };
    let max_name_len = if show_roster {
        g.students.values().map(|s| s.name.chars().count()).max().unwrap_or(0)
    } else {
        0
    };
    let base_name_w = if show_roster { max_name_len.clamp(10, 22) as u16 } else { 0 };
    let roll_min = if matches!(g.sort, Some(SortOrder { field: SortField::Roll, .. })) { 13 } else { 11 };
    let roll_w = g.cells.iter().map(|r| r[0].chars().count()).max().unwrap_or(0).clamp(roll_min, 22) as u16;
    let arrow = |d| match d {
        SortDir::Asc => "▲",
        SortDir::Desc => "▼",
    };
    let total_max: Option<f64> = (0..nq)
        .map(|q| g.max_for(q))
        .collect::<Option<Vec<_>>>()
        .map(|v| v.into_iter().sum());
    let total_hdr = match (total_max, g.sort) {
        (Some(tm), Some(SortOrder { field: SortField::Total, dir })) if !editing => {
            format!("Total (/{}) {}", db::fmt(tm), arrow(dir))
        }
        (Some(tm), _) => format!("Total (/{})", db::fmt(tm)),
        (None, Some(SortOrder { field: SortField::Total, dir })) if !editing => format!("Total {}", arrow(dir)),
        (None, _) => "Total".into(),
    };
    fn q_hdr_text(g: &Grid, q: usize) -> String {
        match (g.co_for(q), g.max_for(q)) {
            (Some(co), Some(m)) => format!("Q{} {co} (/{})", q + 1, db::fmt(m)),
            (Some(co), None) => format!("Q{} {co}", q + 1),
            (None, Some(m)) => format!("Q{} (/{})", q + 1, db::fmt(m)),
            (None, None) => format!("Q{}", q + 1),
        }
    }
    let (mark_w, total_w) = {
        let mw = if g.has_max_marks() || g.has_cos() {
            (0..nq)
                .map(|q| q_hdr_text(g, q).chars().count())
                .max()
                .unwrap_or(7)
                .clamp(9, 15) as u16
        } else {
            7u16
        };
        let total_extra = if g.pass_marks.is_some() { 2 } else { 0 };
        let tw = (total_hdr.chars().count() + total_extra).clamp(8, 18) as u16;
        (mw, tw)
    };
    // Separator column " │ " = 3, left border "│ " = 2, right border " │" = 2.
    let inner_w = table_area.width.saturating_sub(3);
    let base_roster_w = if show_roster { prn_w + 3 + base_name_w + 3 } else { 0 };
    let extra_w = (if sec_col.is_some() { sec_w + 3 } else { 0 })
        + (if group_col.is_some() { group_w + 3 } else { 0 });
    let base_fixed_w = 2 + idx_w + 3 + base_roster_w + roll_w + 3 + extra_w + total_w + 2;
    let avail = inner_w.saturating_sub(base_fixed_w);
    let n_vis = ((avail / (mark_w + 3)) as usize).clamp(1, nq);
    let name_w = if show_roster && n_vis == nq {
        let used = base_fixed_w + (n_vis as u16) * (mark_w + 3);
        let spare = inner_w.saturating_sub(used);
        (base_name_w + spare).min(max_name_len.max(10) as u16)
    } else {
        base_name_w
    };

    // Keep the selected question column on screen.
    if g.is_mark_col(g.col) {
        let sc = g.col - 1;
        if sc < g.col_off {
            g.col_off = sc;
        } else if sc >= g.col_off + n_vis {
            g.col_off = sc + 1 - n_vis;
        }
    }
    g.col_off = g.col_off.min(nq - n_vis);
    let off = g.col_off;

    let hl = hl_on(if editing { pal().edit_accent } else { pal().selection });
    let right = |s: String, style: Style| Cell::new(Line::from(s).right_aligned()).style(style);
    let vsep = || Cell::from(" │ ").style(Style::new().fg(pal().grid_line));
    let lborder = || Cell::from("│").style(Style::new().fg(pal().grid_line).bg(Color::Reset));
    let lpad = || Cell::from(" ");
    let rpad = || Cell::from(" ");
    let rborder = || Cell::from("│").style(Style::new().fg(pal().grid_line).bg(Color::Reset));

    let roll_hdr = match g.sort {
        Some(SortOrder { field: SortField::Roll, dir }) if !editing => format!("Roll Number {}", arrow(dir)),
        _ => "Roll Number".into(),
    };
    let selected_hdr_style = hl;

    let mut header_cells = vec![
        lborder(),
        lpad(),
        right("#".into(), Style::new().fg(pal().muted)),
    ];
    if show_roster {
        header_cells.push(vsep());
        header_cells.push(Cell::from("PRN"));
        header_cells.push(vsep());
        header_cells.push(Cell::from("Name"));
    }
    header_cells.push(vsep());
    header_cells.push(Cell::from(roll_hdr).style(if g.col == 0 {
        selected_hdr_style
    } else {
        Style::default()
    }));
    if let Some(sc) = sec_col {
        header_cells.push(vsep());
        header_cells.push(right(
            "Sec".into(),
            if g.col == sc { selected_hdr_style } else { Style::default() },
        ));
    }
    for i in 0..n_vis {
        let q = off + i;
        let mut t = q_hdr_text(g, q);
        if i == 0 && off > 0 {
            t = format!("◀ {t}");
        }
        if i == n_vis - 1 && off + n_vis < nq {
            t = format!("{t} ▶");
        }
        let q_selected = g.is_mark_col(g.col) && g.col - 1 == q;
        header_cells.push(vsep());
        header_cells.push(right(
            t,
            if q_selected { selected_hdr_style } else { Style::default() },
        ));
    }
    if let Some(gc) = group_col {
        header_cells.push(vsep());
        header_cells.push(right(
            "Group".into(),
            if g.col == gc { selected_hdr_style } else { Style::default() },
        ));
    }
    header_cells.push(vsep());
    header_cells.push(right(total_hdr, Style::default()));
    header_cells.push(rpad());
    header_cells.push(rborder());
    let header = Row::new(header_cells).style(Style::new().fg(pal().accent).bg(pal().hdr_bg).bold());

    let hline_cells = |left: &str, mid: &str, right_end: &str| -> Vec<Cell<'static>> {
        let line_style = Style::new().fg(pal().grid_line);
        let seg = |w: u16| Cell::from("─".repeat(w as usize)).style(line_style);
        let junc = || Cell::from(mid.to_string()).style(line_style);
        let mut c = vec![
            Cell::from(left.to_string()).style(line_style),
            Cell::from("─").style(line_style),
            seg(idx_w),
        ];
        if show_roster {
            c.push(junc());
            c.push(seg(prn_w));
            c.push(junc());
            c.push(seg(name_w));
        }
        c.push(junc());
        c.push(seg(roll_w));
        if sec_col.is_some() {
            c.push(junc());
            c.push(seg(sec_w));
        }
        for _ in 0..n_vis {
            c.push(junc());
            c.push(seg(mark_w));
        }
        if group_col.is_some() {
            c.push(junc());
            c.push(seg(group_w));
        }
        c.push(junc());
        c.push(seg(total_w));
        c.push(Cell::from("─").style(line_style));
        c.push(Cell::from(right_end.to_string()).style(line_style));
        c
    };

    let show_avg = !editing && table_area.height >= 9 && !g.order.is_empty();

    let mut rows: Vec<Row> = Vec::with_capacity(g.order.len() * 2 + 2);
    rows.push(Row::new(hline_cells("├", "─┼─", "┤")));

    for (di, &ri) in g.order.iter().enumerate() {
        let r = &g.cells[ri];
        let cell_text = |ci: usize| {
            let mut t = r[ci].clone();
            if editing && di == g.row && ci == g.col {
                t.push('▏');
            } else if !editing && t.trim().is_empty() {
                t = if ci == 0 { "—".into() } else { "·".into() };
            }
            t
        };
        let dup = g.duplicate_of(ri).is_some();
        let invalid_base = if mono() {
            Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD | Modifier::UNDERLINED)
        } else {
            Style::new().fg(pal().fail_fg).bold().underlined()
        };
        let invalid_selected = if mono() {
            Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD | Modifier::UNDERLINED)
        } else {
            Style::new().fg(on(pal().fail_fg)).bg(pal().fail_fg).bold().underlined()
        };
        let style_for = |ci: usize| {
            let selected = di == g.row && ci == g.col;
            let invalid = (ci == 0 && dup) || (g.is_mark_col(ci) && g.is_over_max(ri, ci - 1));
            match (selected, invalid) {
                (true, true) => invalid_selected,
                (true, false) => hl,
                (false, true) => invalid_base,
                (false, false) if g.is_mark_col(ci) && r[ci] == ABSENT => Style::new().fg(pal().absent_fg).bold(),
                (false, false) if !editing && r[ci].trim().is_empty() => Style::new().fg(pal().muted),
                _ => Style::default(),
            }
        };
        let idx_style = if di == g.row {
            Style::new().fg(pal().accent).bold()
        } else {
            Style::new().fg(pal().muted)
        };
        let mut cells = vec![
            if di == g.row {
                Cell::from("▌").style(Style::new().fg(pal().accent).bold())
            } else {
                lborder()
            },
            lpad(),
            right((di + 1).to_string(), idx_style),
        ];
        if show_roster {
            let st = g.student_for(ri);
            let (prn_txt, prn_style) = match st.filter(|s| !s.prn.is_empty()) {
                Some(s) => (fit_text(&s.prn, prn_w as usize), Style::default()),
                None => ("—".into(), Style::new().fg(pal().muted)),
            };
            let (name_txt, name_style) = match st.filter(|s| !s.name.is_empty()) {
                Some(s) => (fit_text(&s.name, name_w as usize), Style::default()),
                None => ("—".into(), Style::new().fg(pal().muted)),
            };
            cells.push(vsep());
            cells.push(Cell::new(prn_txt).style(prn_style));
            cells.push(vsep());
            cells.push(Cell::new(name_txt).style(name_style));
        }
        cells.push(vsep());
        cells.push(Cell::new(cell_text(0)).style(style_for(0)));
        if let Some(sc) = sec_col {
            let (txt, st) = match g.section_for_row(ri) {
                Some(sec) => (
                    fit_text(if sec.label.trim().is_empty() { "S" } else { sec.label.as_str() }, sec_w as usize),
                    Style::new().fg(pal().accent_alt).bold(),
                ),
                None => ("·".into(), Style::new().fg(pal().muted)),
            };
            cells.push(vsep());
            cells.push(Cell::new(txt).style(if di == g.row && g.col == sc { hl } else { st }));
        }
        for i in 0..n_vis {
            let ci = 1 + off + i;
            cells.push(vsep());
            cells.push(right(cell_text(ci), style_for(ci)));
        }
        if let Some(gc) = group_col {
            cells.push(vsep());
            cells.push(right(cell_text(gc), style_for(gc)));
        }
        cells.push(vsep());
        if g.is_absent(ri) {
            cells.push(right(format!("{} Absent", icon("✗", "x")), Style::new().fg(pal().absent_fg).bold()));
        } else {
            let total_txt = db::fmt(g.row_total(ri));
            let (txt, total_style) = if g.pass_marks.is_none() {
                (total_txt, Style::new().fg(pal().fg).bold())
            } else if g.is_below_pass(ri) {
                (
                    format!("{} {total_txt}", icon("✗", "F")),
                    Style::new().fg(pal().fail_fg).bold(),
                )
            } else {
                (
                    format!("{} {total_txt}", icon("✓", "P")),
                    Style::new().fg(pal().pass_fg).bold(),
                )
            };
            cells.push(right(txt, total_style));
        }
        cells.push(rpad());
        cells.push(rborder());
        let row = Row::new(cells);
        let row = if di == g.row { row.style(sel_row()) } else { row };
        rows.push(row);
    }

    if !show_avg {
        rows.push(Row::new(hline_cells("└", "─┴─", "┘")));
    }

    let mut widths = vec![
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(idx_w),
    ];
    if show_roster {
        widths.push(Constraint::Length(3));
        widths.push(Constraint::Length(prn_w));
        widths.push(Constraint::Length(3));
        widths.push(Constraint::Length(name_w));
    }
    widths.push(Constraint::Length(3));
    widths.push(Constraint::Length(roll_w));
    if sec_col.is_some() {
        widths.push(Constraint::Length(3));
        widths.push(Constraint::Length(sec_w));
    }
    for _ in 0..n_vis {
        widths.push(Constraint::Length(3));
        widths.push(Constraint::Length(mark_w));
    }
    if group_col.is_some() {
        widths.push(Constraint::Length(3));
        widths.push(Constraint::Length(group_w));
    }
    widths.push(Constraint::Length(3));
    widths.push(Constraint::Length(total_w));
    widths.push(Constraint::Length(1));
    widths.push(Constraint::Length(1));

    let grid_w: u16 = widths
        .iter()
        .map(|w| match *w {
            Constraint::Length(n) => n,
            _ => 0,
        })
        .sum();

    let [title_rect, grid_outer] = Layout::vertical([Constraint::Length(1), Constraint::Min(4)]).areas(table_area);

    let [grid_rect] = Layout::horizontal([Constraint::Length(grid_w.min(grid_outer.width.saturating_sub(2)))])
        .flex(Flex::Center)
        .areas(grid_outer);
    let aligned_title_rect = Rect::new(grid_rect.x, title_rect.y, grid_rect.width, 1);

    let mode = if editing { format!("{} EDIT", icon("📝", "*")) } else { format!("{} VIEW", icon("👀", "o")) };
    let mode_style = hl;
    let title_batch = if g.exam_name.is_empty() {
        g.name.clone()
    } else {
        format!("{} · {}", g.name, g.exam_name)
    };
    let mut title_spans = vec![
        Span::styled(format!(" {} ", mode), mode_style),
        Span::raw("  "),
        Span::styled(title_batch, Style::new().fg(pal().fg).bold()),
        Span::styled(format!("  {}×{}Q", g.cells.len(), g.nq), Style::new().fg(pal().muted)),
    ];
    let subject_label = db::subject_label(&g.subject, &g.subject_code);
    if !subject_label.is_empty() {
        title_spans.push(Span::styled(format!("  {subject_label}"), Style::new().fg(pal().accent)));
    }
    title_spans.push(Span::styled(
        format!("  [{}]", g.exam_type.label()),
        Style::new().fg(pal().accent_alt).bold(),
    ));
    let phys = g.order.get(g.row).copied().unwrap_or(g.row);
    if let Some(sec) = g.section_for_row(phys) {
        title_spans.push(Span::styled(
            format!(
                "  {} {}–{}",
                if sec.label.trim().is_empty() { "Section" } else { sec.label.as_str() },
                sec.start_roll,
                sec.end_roll
            ),
            Style::new().fg(pal().accent_alt),
        ));
    }
    if let Some(no) = g.group_for_row(phys) {
        let label = match g.project_title_for_row(phys) {
            Some(t) => format!("  Group {no} · {t}"),
            None => format!("  Group {no}"),
        };
        title_spans.push(Span::styled(label, Style::new().fg(pal().accent_alt).bold()));
    }
    if !g.exam_date.is_empty() || !g.exam_from.is_empty() || !g.exam_to.is_empty() {
        let time = match (g.exam_from.is_empty(), g.exam_to.is_empty()) {
            (false, false) => format!(" {}–{}", g.exam_from, g.exam_to),
            (false, true) => format!(" from {}", g.exam_from),
            (true, false) => format!(" until {}", g.exam_to),
            (true, true) => String::new(),
        };
        let date = if g.exam_date.is_empty() { String::new() } else { format!(" {}", g.exam_date) };
        title_spans.push(Span::styled(
            format!("  {}{date}{time}", icon("🗓", "@")),
            Style::new().fg(pal().accent_alt),
        ));
    }
    if !g.section_ids.is_empty() {
        let labels = g
            .sections
            .iter()
            .filter(|s| g.section_ids.contains(&s.id))
            .map(|s| s.label.clone())
            .collect::<Vec<_>>()
            .join(", ");
        if !labels.is_empty() {
            title_spans.push(Span::styled(
                format!("  Sections: {labels}"),
                Style::new().fg(pal().accent_alt),
            ));
        }
    }
    if let Some(w) = g.weight_marks {
        title_spans.push(Span::styled(format!("  scale→{}", db::fmt(w)), Style::new().fg(pal().accent_alt)));
    }
    if editing {
        title_spans.push(Span::styled("  autosaved", Style::new().fg(pal().pass_fg)));
    }
    if let Some(p) = g.pass_marks {
        title_spans.push(Span::styled(format!("  pass ≥ {}", db::fmt(p)), Style::new().fg(pal().muted)));
    }
    if show_roster {
        title_spans.push(Span::styled(format!("  {} in roster", g.students.len()), Style::new().fg(pal().accent)));
    }
    let mapped_cos = (0..g.nq).filter(|&q| g.co_for(q).is_some()).count();
    if mapped_cos > 0 {
        title_spans.push(Span::styled(format!("  {mapped_cos}/{nq} COs"), Style::new().fg(pal().pass_fg)));
    }
    if n_vis < nq {
        title_spans.push(Span::styled(
            format!("  Q{}–{} of {nq}", off + 1, off + n_vis),
            Style::new().fg(pal().accent_alt),
        ));
    }
    let sort_label = match g.sort {
        Some(SortOrder { field: SortField::Roll, dir: SortDir::Asc }) if !editing => Some("Roll ↑"),
        Some(SortOrder { field: SortField::Roll, dir: SortDir::Desc }) if !editing => Some("Roll ↓"),
        Some(SortOrder { field: SortField::Total, dir: SortDir::Asc }) if !editing => Some("Total ↑"),
        Some(SortOrder { field: SortField::Total, dir: SortDir::Desc }) if !editing => Some("Total ↓"),
        _ => None,
    };
    if let Some(sl) = sort_label {
        title_spans.push(Span::styled(format!("  sort: {sl}"), Style::new().fg(pal().accent_alt)));
    }
    f.render_widget(Paragraph::new(Line::from(title_spans)), aligned_title_rect);

    let top_line: String = {
        let mut s = String::from("┌─");
        s.push_str(&"─".repeat(idx_w as usize));
        if show_roster {
            s.push_str("─┬─");
            s.push_str(&"─".repeat(prn_w as usize));
            s.push_str("─┬─");
            s.push_str(&"─".repeat(name_w as usize));
        }
        s.push_str("─┬─");
        s.push_str(&"─".repeat(roll_w as usize));
        if sec_col.is_some() {
            s.push_str("─┬─");
            s.push_str(&"─".repeat(sec_w as usize));
        }
        for _ in 0..n_vis {
            s.push_str("─┬─");
            s.push_str(&"─".repeat(mark_w as usize));
        }
        if group_col.is_some() {
            s.push_str("─┬─");
            s.push_str(&"─".repeat(group_w as usize));
        }
        s.push_str("─┬─");
        s.push_str(&"─".repeat(total_w as usize));
        s.push_str("─┐");
        s
    };

    let (top_border_rect, body_grid_rect, avg_rect) = if show_avg {
        let max_body_h = grid_rect.height.saturating_sub(4);
        let natural_body_h = (2 + g.order.len()).min(u16::MAX as usize) as u16;
        let body_h = natural_body_h.min(max_body_h).max(2);
        let [tb_top, tb_body, tb_avg] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(body_h),
            Constraint::Length(3),
        ])
        .areas(grid_rect);
        (tb_top, tb_body, Some(tb_avg))
    } else {
        let [tb_top, tb_body] = Layout::vertical([Constraint::Length(1), Constraint::Min(2)]).areas(grid_rect);
        (tb_top, tb_body, None)
    };

    f.render_widget(Paragraph::new(Line::styled(top_line, Style::new().fg(pal().grid_line))), top_border_rect);

    let table = Table::new(rows, widths.clone()).column_spacing(0).header(header);
    // Row 0 is the header separator line, so student `di` sits at row `1 + di`.
    g.state.select(if g.order.is_empty() { None } else { Some(1 + g.row) });
    f.render_stateful_widget(table, body_grid_rect, &mut g.state);

    // Remember where the rows/columns landed so mouse clicks can be mapped back.
    let mut col_spans = Vec::new();
    let mut x = grid_rect.x + 1 + 1 + idx_w;
    if show_roster {
        x += 3 + prn_w + 3 + name_w;
    }
    x += 3;
    col_spans.push((x, x + roll_w, 0));
    x += roll_w;
    if let Some(sc) = sec_col {
        x += 3;
        col_spans.push((x, x + sec_w, sc));
        x += sec_w;
    }
    for i in 0..n_vis {
        x += 3;
        col_spans.push((x, x + mark_w, 1 + off + i));
        x += mark_w;
    }
    if let Some(gc) = group_col {
        x += 3;
        col_spans.push((x, x + group_w, gc));
    }
    g.hit = super::GridHit {
        rows: Rect::new(
            body_grid_rect.x,
            body_grid_rect.y + 1,
            body_grid_rect.width,
            body_grid_rect.height.saturating_sub(1),
        ),
        offset: g.state.offset(),
        cols: col_spans,
    };

    if let Some(avg_area) = avg_rect {
        let fmt_avg = |v: Option<f64>| v.map(|x| format!("{x:.1}")).unwrap_or_else(|| "—".into());
        let mut avg_cells = vec![
            lborder(),
            lpad(),
            right(" ".into(), Style::new().fg(pal().muted)),
        ];
        if show_roster {
            avg_cells.push(vsep());
            avg_cells.push(Cell::from(""));
            avg_cells.push(vsep());
            avg_cells.push(Cell::from(""));
        }
        avg_cells.push(vsep());
        avg_cells.push(Cell::from("Average").style(Style::new().fg(pal().accent_alt).bold()));
        if sec_col.is_some() {
            avg_cells.push(vsep());
            avg_cells.push(Cell::from(""));
        }
        for i in 0..n_vis {
            let v = g.question_avg(off + i);
            let style = if v.is_some() { Style::new().fg(pal().accent_alt).bold() } else { Style::new().fg(pal().muted) };
            avg_cells.push(vsep());
            avg_cells.push(right(fmt_avg(v), style));
        }
        if group_col.is_some() {
            avg_cells.push(vsep());
            avg_cells.push(Cell::from(""));
        }
        let tot_v = g.total_avg();
        let tot_style = if tot_v.is_some() { Style::new().fg(pal().accent).bold() } else { Style::new().fg(pal().muted) };
        avg_cells.push(vsep());
        avg_cells.push(right(fmt_avg(tot_v), tot_style));
        avg_cells.push(rpad());
        avg_cells.push(rborder());

        let avg_rows = vec![
            Row::new(hline_cells("├", "─┼─", "┤")),
            Row::new(avg_cells).style(Style::new().bg(pal().hdr_bg)),
            Row::new(hline_cells("└", "─┴─", "┘")),
        ];
        f.render_widget(Table::new(avg_rows, widths).column_spacing(0), avg_area);
    }

    let visible_rows = body_grid_rect.height.saturating_sub(2) as usize;
    g.page = visible_rows.max(1);
    if g.order.len() > visible_rows && visible_rows > 0 && body_grid_rect.height > 1 {
        let mut sb_state = ScrollbarState::new(g.order.len()).position(g.row);
        let sb_x = (grid_rect.right() + 1).min(grid_outer.right().saturating_sub(1));
        let sb_rect = Rect::new(sb_x, body_grid_rect.y + 1, 1, body_grid_rect.height.saturating_sub(1));
        f.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .thumb_style(Style::new().fg(pal().accent)),
            sb_rect,
            &mut sb_state,
        );
    }
}

