use super::*;

pub(super) fn draw_list(f: &mut Frame, area: Rect, app: &mut App) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT))
        .padding(Padding::horizontal(1))
        .title(" 📚 Saved batches ");
    if app.batches.is_empty() {
        f.render_widget(
            Paragraph::new("No batches saved yet. Go back and choose \"New entry\".")
                .alignment(Alignment::Center)
                .block(block),
            area,
        );
        return;
    }
    let sep = || Cell::from(" │ ").style(Style::new().fg(GRID_LINE));
    let header = Row::new([
        Cell::from("ID"),
        sep(),
        Cell::from("Batch"),
        sep(),
        Cell::from("Exams"),
        sep(),
        Cell::from("Students"),
        sep(),
        Cell::from("Created"),
        sep(),
        Cell::from("Status"),
    ])
    .style(Style::new().fg(ACCENT).bg(HDR_BG).bold())
    .bottom_margin(1);
    let rows = app.batches.iter().map(|b| {
        let status_cell = if b.missing == 0 {
            Cell::from("✓ complete").style(Style::new().fg(PASS_FG))
        } else {
            Cell::from(format!("• {} empty", b.missing)).style(Style::new().fg(ACCENT_ALT))
        };
        Row::new([
            Cell::from(b.id.to_string()),
            sep(),
            Cell::from(b.name.clone()),
            sep(),
            Cell::from(b.assessments.to_string()),
            sep(),
            Cell::from(b.students.to_string()),
            sep(),
            Cell::from(b.created.clone()),
            sep(),
            status_cell,
        ])
    });
    let table = Table::new(
        rows,
        [
            Constraint::Length(4),
            Constraint::Length(3),
            Constraint::Min(14),
            Constraint::Length(3),
            Constraint::Length(6),
            Constraint::Length(3),
            Constraint::Length(8),
            Constraint::Length(3),
            Constraint::Length(19),
            Constraint::Length(3),
            Constraint::Length(12),
        ],
    )
    .column_spacing(0)
    .header(header)
    .row_highlight_style(Style::new().fg(Color::Black).bg(ACCENT).bold())
    .highlight_symbol("▶ ")
    .block(block);
    f.render_stateful_widget(table, area, &mut app.list_state);
}

