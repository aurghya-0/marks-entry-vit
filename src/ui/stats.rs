use super::*;

struct SeriesRow {
    label: String,
    avg: Option<f64>,
    max: Option<f64>,
}

struct StatsData {
    title: String,
    total: usize,
    marked: usize,
    absent: usize,
    pending: usize,
    avg: Option<f64>,
    median: Option<f64>,
    high: Option<f64>,
    low: Option<f64>,
    pass: usize,
    fail: usize,
    has_pass: bool,
    pass_marks: Option<f64>,
    max_total: Option<f64>,
    bins: Vec<u64>,
    bin_upper: f64,
    series_title: &'static str,
    series: Vec<SeriesRow>,
}

const BINS: usize = 10;

fn histogram(scores: &[f64], upper: f64) -> Vec<u64> {
    let mut bins = vec![0u64; BINS];
    if upper <= 0.0 {
        return bins;
    }
    for &s in scores {
        let idx = ((s / upper) * BINS as f64).floor();
        let idx = if idx.is_finite() { (idx as isize).clamp(0, BINS as isize - 1) } else { 0 } as usize;
        bins[idx] += 1;
    }
    bins
}

fn median(scores: &mut [f64]) -> Option<f64> {
    if scores.is_empty() {
        return None;
    }
    scores.sort_by(f64::total_cmp);
    let n = scores.len();
    Some(if n % 2 == 1 {
        scores[n / 2]
    } else {
        (scores[n / 2 - 1] + scores[n / 2]) / 2.0
    })
}

#[allow(clippy::too_many_arguments)]
fn build(
    title: String,
    mut scores: Vec<f64>,
    absent: usize,
    pending: usize,
    fail: usize,
    pass_marks: Option<f64>,
    max_total: Option<f64>,
    series_title: &'static str,
    series: Vec<SeriesRow>,
) -> StatsData {
    let marked = scores.len();
    let avg = (!scores.is_empty()).then(|| scores.iter().sum::<f64>() / scores.len() as f64);
    let med = median(&mut scores);
    let high = scores.iter().copied().reduce(f64::max);
    let low = scores.iter().copied().reduce(f64::min);
    let bin_upper = max_total.filter(|m| *m > 0.0).or(high).unwrap_or(1.0);
    let bins = histogram(&scores, bin_upper);
    let has_pass = pass_marks.is_some();
    let pass = if has_pass { marked.saturating_sub(fail) } else { 0 };
    StatsData {
        title,
        total: absent + pending + marked,
        marked,
        absent,
        pending,
        avg,
        median: med,
        high,
        low,
        pass,
        fail,
        has_pass,
        pass_marks,
        max_total,
        bins,
        bin_upper,
        series_title,
        series,
    }
}

fn from_grid(g: &Grid) -> StatsData {
    let total = g.cells.len();
    let mut absent = 0usize;
    let mut pending = 0usize;
    let mut fail = 0usize;
    let mut scores = Vec::new();
    for ri in 0..total {
        if g.is_absent(ri) {
            absent += 1;
        } else if !g.has_any_mark(ri) {
            pending += 1;
        } else {
            scores.push(g.row_total(ri));
            if g.is_below_pass(ri) {
                fail += 1;
            }
        }
    }
    let max_total: Option<f64> = (0..g.nq)
        .map(|q| g.max_for(q))
        .collect::<Option<Vec<_>>>()
        .map(|v| v.into_iter().sum());
    let series = (0..g.nq)
        .map(|q| {
            let label = match g.co_for(q) {
                Some(co) => format!("Q{} {co}", q + 1),
                None => format!("Q{}", q + 1),
            };
            SeriesRow { label, avg: g.question_avg(q), max: g.max_for(q) }
        })
        .collect();
    let title = if g.exam_name.is_empty() {
        g.name.clone()
    } else {
        format!("{} · {}", g.name, g.exam_name)
    };
    build(
        title,
        scores,
        absent,
        pending,
        fail,
        g.pass_marks,
        max_total,
        "Per-question averages",
        series,
    )
}

fn from_consolidated(cs: &ConsolidatedState) -> StatsData {
    let mut absent = 0usize;
    let mut pending = 0usize;
    let mut fail = 0usize;
    let mut scores = Vec::new();
    for (ri, r) in cs.rows.iter().enumerate() {
        if r.all_absent {
            absent += 1;
        } else if !r.has_any {
            pending += 1;
        } else {
            scores.push(cs.combined_total(ri));
            if cs.is_below_pass(ri) {
                fail += 1;
            }
        }
    }
    let series = cs
        .assessments
        .iter()
        .enumerate()
        .map(|(ai, a)| {
            let vals: Vec<f64> = cs
                .rows
                .iter()
                .filter_map(|r| {
                    let c = r.cells.get(ai)?;
                    (!c.absent && !c.pending).then_some(c.scaled)
                })
                .collect();
            let avg = (!vals.is_empty()).then(|| vals.iter().sum::<f64>() / vals.len() as f64);
            SeriesRow { label: a.exam_name.clone(), avg, max: a.effective_max() }
        })
        .collect();
    build(
        format!("{} · Consolidated", cs.group.name),
        scores,
        absent,
        pending,
        fail,
        cs.group.pass_marks,
        cs.combined_max(),
        "Per-assessment averages",
        series,
    )
}

pub(super) fn draw_stats(f: &mut Frame, area: Rect, app: &App) {
    let data = match app.stats_source {
        StatsSource::Assessment => app.grid.as_ref().map(from_grid),
        StatsSource::Consolidated => app.consolidated.as_ref().map(from_consolidated),
    };
    let Some(d) = data else {
        f.render_widget(
            Paragraph::new("No marks available to analyse. Open an assessment or consolidated sheet first.")
                .style(Style::new().fg(pal().muted))
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true })
                .block(
                    Block::bordered()
                        .border_type(BorderType::Rounded)
                        .border_style(Style::new().fg(pal().grid_line))
                        .title(Span::styled(
                            format!(" {} Statistics ", icon("📈", "#")),
                            Style::new().fg(pal().accent).bold(),
                        )),
                ),
            area,
        );
        return;
    };

    let hist_h = if area.height >= 20 {
        8
    } else if area.height >= 18 {
        6
    } else {
        4
    };
    let [sum_area, hist_area, rest] =
        Layout::vertical([Constraint::Length(4), Constraint::Length(hist_h), Constraint::Min(0)])
            .areas(area);
    let [gauge_area, series_area] =
        Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(rest);

    draw_summary(f, sum_area, &d);
    draw_histogram(f, hist_area, &d);
    draw_gauge(f, gauge_area, &d);
    draw_series(f, series_area, &d);
}

fn draw_summary(f: &mut Frame, area: Rect, d: &StatsData) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().grid_line))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(" {} Statistics · {} ", icon("📈", "#"), d.title),
            Style::new().fg(pal().accent).bold(),
        ));
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.height < 2 {
        return;
    }
    let fmt1 = |v: Option<f64>| v.map(|x| format!("{x:.1}")).unwrap_or_else(|| "—".into());
    let line1 = Line::from(vec![
        Span::styled("Students ", Style::new().fg(pal().muted)),
        Span::styled(d.total.to_string(), Style::new().fg(pal().fg).bold()),
        Span::styled(" · Marked ", Style::new().fg(pal().muted)),
        Span::styled(format!("{}/{}", d.marked, d.total), Style::new().fg(pal().pass_fg).bold()),
        Span::styled(" · Absent ", Style::new().fg(pal().muted)),
        Span::styled(
            d.absent.to_string(),
            Style::new().fg(if d.absent > 0 { pal().absent_fg } else { pal().muted }).bold(),
        ),
        Span::styled(" · Pending ", Style::new().fg(pal().muted)),
        Span::styled(
            d.pending.to_string(),
            Style::new().fg(if d.pending > 0 { pal().accent_alt } else { pal().muted }).bold(),
        ),
    ]);
    let mut line2 = vec![
        Span::styled("Average ", Style::new().fg(pal().muted)),
        Span::styled(fmt1(d.avg), Style::new().fg(pal().fg).bold()),
        Span::styled(" · Median ", Style::new().fg(pal().muted)),
        Span::styled(fmt1(d.median), Style::new().fg(pal().accent).bold()),
        Span::styled(" · High ", Style::new().fg(pal().muted)),
        Span::styled(fmt1(d.high), Style::new().fg(pal().pass_fg).bold()),
        Span::styled(" · Low ", Style::new().fg(pal().muted)),
        Span::styled(fmt1(d.low), Style::new().fg(pal().accent).bold()),
    ];
    if d.has_pass {
        line2.push(Span::styled(" · Pass ", Style::new().fg(pal().muted)));
        line2.push(Span::styled(
            format!("{}/{}", d.pass, d.marked),
            Style::new().fg(pal().pass_fg).bold(),
        ));
        line2.push(Span::styled(
            format!(" (below {})", d.fail),
            Style::new().fg(if d.fail > 0 { pal().fail_fg } else { pal().muted }),
        ));
    }
    if let Some(m) = d.max_total {
        line2.push(Span::styled(
            format!(" · Total max {}", db::fmt(m)),
            Style::new().fg(pal().muted),
        ));
    }
    f.render_widget(Paragraph::new(vec![line1, Line::from(line2)]), inner);
}

fn draw_histogram(f: &mut Frame, area: Rect, d: &StatsData) {
    if area.height < 4 {
        return;
    }
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().accent))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(
                " {} Score distribution · {} marked · 0–{} ",
                icon("📊", "#"),
                d.marked,
                db::fmt(d.bin_upper)
            ),
            Style::new().fg(pal().accent).bold(),
        ));
    let step = d.bin_upper / BINS as f64;
    let avg_bin = d.avg.map(|a| {
        if d.bin_upper > 0.0 {
            (((a / d.bin_upper) * BINS as f64).floor() as isize).clamp(0, BINS as isize - 1) as usize
        } else {
            0
        }
    });
    let bars: Vec<Bar> = d
        .bins
        .iter()
        .enumerate()
        .map(|(i, &count)| {
            let label = if i % 2 == 0 || i + 1 == BINS {
                Line::from(format!("{:.0}", step * i as f64))
            } else {
                Line::from("")
            };
            let color = if Some(i) == avg_bin { pal().accent_alt } else { pal().accent };
            Bar::default()
                .value(count)
                .label(label)
                .style(Style::new().fg(color))
        })
        .collect();
    let chart = BarChart::default()
        .block(block)
        .data(BarGroup::default().bars(&bars))
        .bar_width(3)
        .bar_gap(1)
        .bar_style(Style::new().fg(pal().accent))
        .value_style(Style::new().fg(pal().muted))
        .label_style(Style::new().fg(pal().muted));
    f.render_widget(chart, area);
}

fn draw_gauge(f: &mut Frame, area: Rect, d: &StatsData) {
    if area.height < 3 {
        return;
    }
    let (pct, label, color, title) = if d.has_pass {
        let pct = if d.marked == 0 {
            0
        } else {
            ((d.pass as f64 / d.marked as f64) * 100.0).round() as u16
        };
        let threshold = d
            .pass_marks
            .map(|p| format!(" · threshold ≥ {}", db::fmt(p)))
            .unwrap_or_default();
        (
            pct.min(100),
            format!("Pass {}/{} · {pct}%{threshold}", d.pass, d.marked),
            pal().pass_fg,
            "Pass rate (marked students)",
        )
    } else {
        let done = d.marked + d.absent;
        let pct = if d.total == 0 {
            0
        } else {
            ((done as f64 / d.total as f64) * 100.0).round() as u16
        };
        (
            pct.min(100),
            format!("Completion {done}/{} · {pct}% · no pass threshold set", d.total),
            pal().accent,
            "Completion",
        )
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().grid_line))
        .padding(Padding::horizontal(1))
        .title(Span::styled(format!(" {title} "), Style::new().fg(pal().accent).bold()));
    let inner = block.inner(area);
    f.render_widget(block, area);
    f.render_widget(
        Gauge::default()
            .gauge_style(Style::new().fg(color).bg(pal().hdr_bg))
            .percent(pct)
            .label(label),
        inner,
    );
}

fn draw_series(f: &mut Frame, area: Rect, d: &StatsData) {
    if area.height < 4 {
        return;
    }
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().accent))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(" {} ", d.series_title),
            Style::new().fg(pal().accent).bold(),
        ));
    let inner = block.inner(area);
    f.render_widget(block, area);
    if d.series.is_empty() {
        f.render_widget(
            Paragraph::new("No questions or assessments to chart.").style(Style::new().fg(pal().muted)),
            inner,
        );
        return;
    }

    let label_w = d
        .series
        .iter()
        .map(|s| s.label.chars().count())
        .max()
        .unwrap_or(6)
        .clamp(6, 14) as u16;
    let val_w = 7u16;
    let bar_w = (inner.width.saturating_sub(label_w + 3 + val_w + 3 + val_w) as usize).clamp(6, 44);

    let vsep = || Cell::from(" │ ").style(Style::new().fg(pal().grid_line));
    let right = |s: String, style: Style| Cell::new(Line::from(s).right_aligned()).style(style);
    let header = Row::new(vec![
        Cell::from(if d.series_title.starts_with("Per-question") { "Question" } else { "Assessment" })
            .style(Style::new().fg(pal().accent).bold()),
        vsep(),
        Cell::from("Distribution").style(Style::new().fg(pal().accent).bold()),
        vsep(),
        right("Avg".into(), Style::new().fg(pal().accent).bold()),
        right("Max".into(), Style::new().fg(pal().accent).bold()),
    ])
    .bottom_margin(1);

    let rows = d.series.iter().map(|s| {
        let ratio = match (s.avg, s.max) {
            (Some(a), Some(m)) if m > 0.0 => (a / m).clamp(0.0, 1.0),
            _ => 0.0,
        };
        let filled = ((ratio * bar_w as f64).round() as usize).min(bar_w);
        let color = if s.avg.is_none() {
            pal().muted
        } else if ratio >= 0.7 {
            pal().pass_fg
        } else if ratio >= 0.5 {
            pal().accent
        } else {
            pal().fail_fg
        };
        let bar = Line::from(vec![
            Span::styled(bar_filled().repeat(filled), Style::new().fg(color)),
            Span::styled(bar_empty().repeat(bar_w - filled), Style::new().fg(pal().grid_line)),
        ]);
        let avg_txt = s.avg.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into());
        let max_txt = s.max.map(db::fmt).unwrap_or_else(|| "—".into());
        Row::new(vec![
            Cell::from(fit_text(&s.label, label_w as usize)).style(Style::new().fg(pal().fg)),
            vsep(),
            Cell::from(if s.avg.is_some() {
                bar
            } else {
                Line::from(Span::styled("no marks yet", Style::new().fg(pal().muted)))
            }),
            vsep(),
            right(avg_txt, Style::new().fg(pal().fg).bold()),
            right(max_txt, Style::new().fg(pal().muted)),
        ])
    });

    let widths = [
        Constraint::Length(label_w),
        Constraint::Length(3),
        Constraint::Min(bar_w as u16),
        Constraint::Length(3),
        Constraint::Length(val_w),
        Constraint::Length(val_w),
    ];
    f.render_widget(Table::new(rows, widths).column_spacing(0).header(header), inner);
}
