use crate::app::{App, Grid, Modal, Screen, ABSENT};
use crate::db;
use ratatui::layout::{Alignment, Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Cell, Clear, List, ListItem, ListState, Paragraph, Row, Table, Wrap,
};
use ratatui::Frame;

const ACCENT: Color = Color::Cyan;

pub fn draw(f: &mut Frame, app: &mut App) {
    let [head, body, foot] =
        Layout::vertical([Constraint::Length(3), Constraint::Min(5), Constraint::Length(2)]).areas(f.area());

    let subtitle = match app.screen {
        Screen::Menu => "Main menu",
        Screen::Setup => "New entry",
        Screen::Entry => "Enter marks",
        Screen::List => "Saved batches",
        Screen::View => "Batch details",
    };
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" Marks Entry ", Style::new().fg(Color::Black).bg(ACCENT).bold()),
            Span::raw("  "),
            Span::styled(subtitle, Style::new().fg(ACCENT)),
        ]))
        .block(Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().fg(ACCENT))),
        head,
    );

    match app.screen {
        Screen::Menu => draw_menu(f, body, app),
        Screen::Setup => draw_setup(f, body, app),
        Screen::Entry => {
            if let Some(g) = app.grid.as_mut() {
                draw_grid(f, body, g, true);
            }
        }
        Screen::View => {
            if let Some(g) = app.grid.as_mut() {
                draw_grid(f, body, g, false);
            }
        }
        Screen::List => draw_list(f, body, app),
    }

    let help = match app.screen {
        Screen::Menu => "↑↓ select   Enter open   n new   v view   q quit",
        Screen::Setup => "Tab/↑↓ switch field   Enter next / start   Esc back",
        Screen::Entry => "←↑↓→ move   Tab/Enter next   A absent   Ctrl+S save + CSV   Ctrl+N add row   Ctrl+D delete row   Esc back",
        Screen::List => "↑↓ select   Enter open   x export CSV   d delete   Esc back",
        Screen::View => "←↑↓→ move   e edit   x export CSV   Esc back",
    };
    let mut lines = vec![Line::styled(help, Style::new().fg(Color::DarkGray))];
    if let Some((msg, ok)) = &app.status {
        lines.push(Line::styled(msg.clone(), Style::new().fg(if *ok { Color::Green } else { Color::Red })));
    }
    f.render_widget(Paragraph::new(lines).alignment(Alignment::Left), foot);

    if let Some(modal) = &app.modal {
        let (title, text, hint, color) = match modal {
            Modal::Message(t) => (" Problem ", t.as_str(), "Press any key", Color::Red),
            Modal::Confirm(t, _) => (" Confirm ", t.as_str(), "y / Enter = yes    n / Esc = no", Color::Yellow),
        };
        let area = centered(f.area(), 56, 7);
        f.render_widget(Clear, area);
        f.render_widget(
            Paragraph::new(vec![Line::raw(text), Line::raw(""), Line::styled(hint, Style::new().fg(Color::DarkGray))])
                .wrap(Wrap { trim: true })
                .block(
                    Block::bordered()
                        .title(title)
                        .border_type(BorderType::Rounded)
                        .border_style(Style::new().fg(color)),
                ),
            area,
        );
    }
}

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let [r] = Layout::horizontal([Constraint::Length(w.min(area.width))]).flex(Flex::Center).areas(area);
    let [r] = Layout::vertical([Constraint::Length(h.min(area.height))]).flex(Flex::Center).areas(r);
    r
}

fn draw_menu(f: &mut Frame, area: Rect, app: &App) {
    let items = ["New entry", "View saved batches", "Quit"];
    let list = List::new(items.iter().map(|s| ListItem::new(format!("  {s}"))))
        .highlight_symbol("▶")
        .highlight_style(Style::new().fg(Color::Black).bg(ACCENT).bold())
        .block(Block::bordered().border_type(BorderType::Rounded).title(" Menu "));
    let r = centered(area, 36, 7);
    let mut st = ListState::default().with_selected(Some(app.menu_sel));
    f.render_stateful_widget(list, r, &mut st);
}

fn draw_setup(f: &mut Frame, area: Rect, app: &App) {
    let r = centered(area, 50, 14);
    let outer = Block::bordered().border_type(BorderType::Rounded).title(" New entry ");
    let inner = outer.inner(r);
    f.render_widget(outer, r);
    let [a, b, c, e] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Min(1),
    ])
    .areas(inner);
    let labels = ["Batch name", "Number of students", "Number of questions"];
    for (i, rect) in [a, b, c].into_iter().enumerate() {
        let focused = app.setup.focus == i;
        let style = if focused { Style::new().fg(Color::Yellow) } else { Style::new().fg(Color::Gray) };
        f.render_widget(
            Paragraph::new(app.setup.fields[i].as_str()).block(
                Block::bordered().border_style(style).title(format!(" {} ", labels[i])),
            ),
            rect,
        );
        if focused {
            let x = rect.x + 1 + app.setup.fields[i].chars().count() as u16;
            f.set_cursor_position((x.min(rect.right().saturating_sub(2)), rect.y + 1));
        }
    }
    if let Some(msg) = &app.setup.error {
        f.render_widget(Paragraph::new(msg.as_str()).style(Style::new().fg(Color::Red)).wrap(Wrap { trim: true }), e);
    }
}

fn draw_list(f: &mut Frame, area: Rect, app: &mut App) {
    let block = Block::bordered().border_type(BorderType::Rounded).title(" Saved batches ");
    if app.batches.is_empty() {
        f.render_widget(
            Paragraph::new("No batches saved yet. Go back and choose \"New entry\".")
                .alignment(Alignment::Center)
                .block(block),
            area,
        );
        return;
    }
    let header = Row::new(["ID", "Batch", "Students", "Questions", "Created", "Status"])
        .style(Style::new().fg(ACCENT).add_modifier(Modifier::BOLD));
    let rows = app.batches.iter().map(|b| {
        Row::new([
            b.id.to_string(),
            b.name.clone(),
            b.students.to_string(),
            b.questions.to_string(),
            b.created.clone(),
            if b.missing == 0 { "complete".to_string() } else { format!("{} empty", b.missing) },
        ])
    });
    let table = Table::new(
        rows,
        [
            Constraint::Length(5),
            Constraint::Min(16),
            Constraint::Length(10),
            Constraint::Length(10),
            Constraint::Length(20),
            Constraint::Length(12),
        ],
    )
    .header(header)
    .row_highlight_style(Style::new().fg(Color::Black).bg(ACCENT).bold())
    .highlight_symbol("▶ ")
    .block(block);
    f.render_stateful_widget(table, area, &mut app.list_state);
}

fn draw_grid(f: &mut Frame, area: Rect, g: &mut Grid, editing: bool) {
    let nq = g.nq;
    let roll_w = g.cells.iter().map(|r| r[0].chars().count()).max().unwrap_or(0).clamp(11, 22) as u16 + 1;
    let (mark_w, total_w) = (8u16, 8u16);
    let inner_w = area.width.saturating_sub(2);
    let avail = inner_w.saturating_sub(roll_w + total_w + 2);
    let n_vis = ((avail / (mark_w + 1)) as usize).clamp(1, nq);

    // Keep the selected question column on screen.
    if g.col >= 1 {
        let sc = g.col - 1;
        if sc < g.col_off {
            g.col_off = sc;
        } else if sc >= g.col_off + n_vis {
            g.col_off = sc + 1 - n_vis;
        }
    }
    g.col_off = g.col_off.min(nq - n_vis);
    let off = g.col_off;

    let hl = Style::new().fg(Color::Black).bg(if editing { Color::Yellow } else { ACCENT }).bold();
    let right = |s: String, style: Style| Cell::new(Line::from(s).right_aligned()).style(style);

    let mut header = vec![Cell::from("Roll Number")];
    for i in 0..n_vis {
        let mut t = format!("Q{}", off + i + 1);
        if i == 0 && off > 0 {
            t = format!("◀ {t}");
        }
        if i == n_vis - 1 && off + n_vis < nq {
            t = format!("{t} ▶");
        }
        header.push(right(t, Style::default()));
    }
    header.push(right("Total".into(), Style::default()));
    let header = Row::new(header).style(Style::new().fg(ACCENT).add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = g
        .cells
        .iter()
        .enumerate()
        .map(|(ri, r)| {
            let cell_text = |ci: usize| {
                let mut t = r[ci].clone();
                if editing && ri == g.row && ci == g.col {
                    t.push('▏');
                }
                t
            };
            let dup = g.duplicate_of(ri).is_some();
            let style_for = |ci: usize| {
                let selected = ri == g.row && ci == g.col;
                match (selected, ci == 0 && dup) {
                    (true, true) => Style::new().fg(Color::White).bg(Color::Red).bold(),
                    (true, false) => hl,
                    (false, true) => Style::new().fg(Color::Red).bold(),
                    (false, false) if ci >= 1 && r[ci] == ABSENT => Style::new().fg(Color::Yellow).bold(),
                    _ => Style::default(),
                }
            };
            let mut cells = vec![Cell::new(cell_text(0)).style(style_for(0))];
            for i in 0..n_vis {
                let ci = 1 + off + i;
                cells.push(right(cell_text(ci), style_for(ci)));
            }
            if g.is_absent(ri) {
                cells.push(right("Absent".into(), Style::new().fg(Color::Yellow).bold()));
            } else {
                let total: f64 = r[1..].iter().filter_map(|s| s.trim().parse::<f64>().ok()).sum();
                cells.push(right(db::fmt(total), Style::new().fg(Color::Green)));
            }
            let row = Row::new(cells);
            if ri == g.row { row.style(Style::new().bg(Color::Rgb(40, 40, 50))) } else { row }
        })
        .collect();

    let mut widths = vec![Constraint::Length(roll_w)];
    widths.extend(std::iter::repeat(Constraint::Length(mark_w)).take(n_vis));
    widths.push(Constraint::Length(total_w));

    let mode = if editing { "EDIT" } else { "VIEW" };
    let dirty = if editing { " · autosaved" } else { "" };
    let title = format!(
        " {} · {} students × {} questions · {mode}{dirty} ",
        g.name,
        g.cells.len(),
        g.nq
    );
    let table = Table::new(rows, widths).header(header).block(
        Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(if editing { Color::Yellow } else { ACCENT }))
            .title(title),
    );
    g.state.select(Some(g.row));
    f.render_stateful_widget(table, area, &mut g.state);
}
