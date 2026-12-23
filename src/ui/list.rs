use super::*;

pub(super) fn draw_list(f: &mut Frame, area: Rect, app: &mut App) {
    let count = app.batches.len();
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(pal().accent))
        .padding(Padding::horizontal(1))
        .title(if count == 0 {
            format!(" {} Saved Batches ", icon("📚", "#"))
        } else {
            format!(" {} Saved Batches · {count} ", icon("📚", "#"))
        });
    if app.batches.is_empty() {
        f.render_widget(
            Paragraph::new("No batches saved yet.\nPress Esc to go back, then choose \"New entry\" (n).")
                .alignment(Alignment::Center)
                .style(Style::new().fg(pal().muted))
                .block(block),
            area,
        );
        return;
    }

    let show_id = area.width >= 64;
    let show_created = area.width >= 90;
    let sep = || Cell::from(" │ ").style(Style::new().fg(pal().grid_line));

    let mut header_cells = Vec::new();
    let mut widths = Vec::new();
    if show_id {
        header_cells.extend([Cell::from("ID"), sep()]);
        widths.extend([Constraint::Length(4), Constraint::Length(3)]);
    }
    header_cells.push(Cell::from("Batch"));
    widths.push(Constraint::Min(if area.width >= 64 { 14 } else { 10 }));
    if area.width >= 64 {
        header_cells.extend([sep(), Cell::from("Exams")]);
        widths.extend([Constraint::Length(3), Constraint::Length(5)]);
    }
    header_cells.extend([sep(), Cell::from("Students")]);
    widths.extend([Constraint::Length(3), Constraint::Length(8)]);
    if show_created {
        header_cells.extend([sep(), Cell::from("Created")]);
        widths.extend([Constraint::Length(3), Constraint::Length(19)]);
    }
    header_cells.extend([sep(), Cell::from("Status")]);
    widths.extend([Constraint::Length(3), Constraint::Length(12)]);
    let header = Row::new(header_cells)
        .style(Style::new().fg(pal().accent).bg(pal().hdr_bg).bold())
        .bottom_margin(1);

    let rows = app.batches.iter().map(|b| {
        let status_cell = if b.missing == 0 {
            Cell::from("✓ complete").style(Style::new().fg(pal().pass_fg))
        } else {
            Cell::from(format!("• {} empty", b.missing)).style(Style::new().fg(pal().accent_alt))
        };
        let mut cells = Vec::new();
        if show_id {
            cells.extend([Cell::from(b.id.to_string()), sep()]);
        }
        cells.push(Cell::from(fit_text(
            &b.name,
            if area.width >= 64 { 24 } else { 16 },
        )));
        if area.width >= 64 {
            cells.extend([sep(), Cell::from(b.assessments.to_string())]);
        }
        cells.extend([
            sep(),
            Cell::from(b.students.to_string()),
        ]);
        if show_created {
            cells.extend([sep(), Cell::from(b.created.clone())]);
        }
        cells.extend([sep(), status_cell]);
        Row::new(cells)
    });
    let table = Table::new(rows, widths)
        .column_spacing(0)
        .header(header)
        .row_highlight_style(hl())
        .highlight_symbol("▶ ")
        .block(block);
    f.render_stateful_widget(table, area, &mut app.list_state);
    let offset = app.list_state.offset();
    let rows_y = area.y + 3;
    let visible = area.height.saturating_sub(4) as usize;
    for i in 0..visible {
        let idx = offset + i;
        if idx >= app.batches.len() {
            break;
        }
        app.register_hit(
            Rect::new(area.x + 1, rows_y + i as u16, area.width.saturating_sub(2), 1),
            HitTarget::BatchRow(idx),
        );
    }
}

