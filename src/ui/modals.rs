use super::*;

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

