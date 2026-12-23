use crate::db;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::collections::HashSet;
use super::*;
impl App {
    // ---- menu ----
    pub(super) fn key_menu(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => self.menu_sel = self.menu_sel.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => self.menu_sel = (self.menu_sel + 1).min(4),
            KeyCode::Char('n') => self.menu_sel = 0,
            KeyCode::Char('v') => self.menu_sel = 1,
            KeyCode::Char('m' | '/') => self.menu_sel = 2,
            KeyCode::Char('s') => self.menu_sel = 3,
            KeyCode::Char('t') => {
                let light = !crate::ui::is_light();
                crate::ui::set_light(light);
                let _ = db::set_setting(&self.conn, "theme", if light { "light" } else { "dark" });
                self.set_status(format!("Theme: {}.", if light { "light" } else { "dark" }), true);
            }
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Enter => match self.menu_sel {
                0 => self.start_setup(),
                1 => self.open_list(),
                2 => self.open_query(None, Screen::Menu),
                3 => self.open_student_lookup(),
                _ => self.quit = true,
            },
            _ => return,
        }
        match key.code {
            KeyCode::Char('n') => self.start_setup(),
            KeyCode::Char('v') => self.open_list(),
            KeyCode::Char('m' | '/') => self.open_query(None, Screen::Menu),
            KeyCode::Char('s') => self.open_student_lookup(),
            _ => {}
        }
    }

    pub(crate) fn start_setup(&mut self) {
        self.setup = Setup { fields: Default::default(), focus: 0, error: None };
        self.screen = Screen::Setup;
    }

    // ---- setup form ----
    pub(super) fn key_setup(&mut self, key: KeyEvent) {
        let s = &mut self.setup;
        match key.code {
            KeyCode::Esc => self.open_menu(),
            KeyCode::Tab | KeyCode::Down => s.focus = (s.focus + 1) % 6,
            KeyCode::BackTab | KeyCode::Up => s.focus = (s.focus + 5) % 6,
            KeyCode::Enter => {
                if s.focus < 5 {
                    s.focus += 1;
                } else {
                    self.submit_setup();
                }
            }
            KeyCode::Backspace => {
                if s.focus == 3 {
                    s.fields[3].clear();
                } else {
                    s.fields[s.focus].pop();
                }
            }
            KeyCode::Delete => {
                if s.focus == 3 {
                    s.fields[3].clear();
                }
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                let f = &mut s.fields[s.focus];
                match s.focus {
                    0 => {
                        if f.chars().count() < 40 && !c.is_control() {
                            f.push(c);
                        }
                    }
                    1 | 2 => {
                        if c.is_ascii_digit() && f.len() < 4 {
                            f.push(c);
                        }
                    }
                    3 => match c {
                        'y' | 'Y' => *f = "y".into(),
                        'n' | 'N' => f.clear(),
                        ' ' => {
                            if f.is_empty() {
                                *f = "y".into();
                            } else {
                                f.clear();
                            }
                        }
                        _ => {}
                    },
                    4 => {
                        if f.len() < 8 && (c.is_ascii_digit() || (c == '.' && !f.contains('.'))) {
                            f.push(c);
                        }
                    }
                    _ => {
                        if f.chars().count() < 240 && !c.is_control() {
                            f.push(c);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn submit_setup(&mut self) {
        let s = &mut self.setup;
        let name = s.fields[0].trim().to_string();
        let csv_raw = s.fields[5].trim().to_string();
        let parsed_csv = if csv_raw.is_empty() {
            Ok(None)
        } else {
            db::parse_students_csv(&csv_raw).map(Some)
        };
        let students = match &parsed_csv {
            Ok(Some(list)) if !list.is_empty() => list.len(),
            _ => s.fields[1].parse::<usize>().unwrap_or(0),
        };
        let questions = s.fields[2].parse::<usize>().unwrap_or(0);
        let want_per_q_max = s.fields[3] == "y";
        let pass_raw = s.fields[4].trim();
        let pass_marks = if pass_raw.is_empty() {
            Ok(None)
        } else {
            match pass_raw.parse::<f64>() {
                Ok(v) if v >= 0.0 && v.is_finite() => Ok(Some(v)),
                _ => Err(()),
            }
        };

        let problem: Option<(usize, String)> = if name.is_empty() {
            Some((0, "Enter a batch name.".into()))
        } else if let Err(msg) = &parsed_csv {
            Some((5, msg.clone()))
        } else if !(1..=1000).contains(&students) {
            Some((1, "Number of students must be between 1 and 1000.".into()))
        } else if !(1..=50).contains(&questions) {
            Some((2, "Number of questions must be between 1 and 50.".into()))
        } else if pass_marks.is_err() {
            Some((4, "Passing mark must be a non-negative number (or leave blank).".into()))
        } else {
            None
        };
        if let Some((focus, msg)) = problem {
            s.focus = focus;
            s.error = Some(msg);
            return;
        }
        let pass_marks = pass_marks.unwrap_or(None);
        let max_marks = vec![None; questions];
        match db::create_batch(&self.conn, &name, questions, students, pass_marks, &max_marks) {
            Ok(id) => {
                if let Ok(Some(roster)) = parsed_csv {
                    if let Err(e) = db::import_students(&self.conn, id, &roster) {
                        return self.err(format!("Created batch, but roster import failed: {e}"));
                    }
                    if let Ok(Some(mut g)) = Grid::load(&self.conn, id) {
                        g.col = 1.min(g.ncols().saturating_sub(1));
                        let student_count = g.cells.len();
                        self.grid = Some(g);
                        self.screen = Screen::Entry;
                        self.set_status(format!("Pre-filled {student_count} roll numbers from file."), true);
                        if want_per_q_max {
                            self.open_exam_settings(0);
                        }
                        return;
                    }
                }
                if let Ok(Some(g)) = Grid::load(&self.conn, id) {
                    self.grid = Some(g);
                } else {
                    self.grid = Some(Grid::new(id, name, questions, students, pass_marks, max_marks));
                }
                self.screen = Screen::Entry;
                if want_per_q_max {
                    self.open_exam_settings(0);
                }
            }
            Err(e) => self.err(format!("Could not create the batch: {e}")),
        }
    }

    // ---- entry grid ----
    pub(super) fn key_entry(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('z') {
            self.undo_entry();
            return;
        }
        if ctrl && key.code == KeyCode::Char('m') {
            if let Some(g) = self.grid.as_mut() {
                g.flush_cell_edit();
            }
            self.commit_current();
            self.open_exam_settings(0);
            return;
        }
        if ctrl && key.code == KeyCode::Char('o') {
            if let Some(g) = self.grid.as_mut() {
                g.flush_cell_edit();
            }
            self.commit_current();
            self.open_exam_settings(3);
            return;
        }
        if ctrl && key.code == KeyCode::Char('g') {
            if let Some(g) = self.grid.as_mut() {
                g.flush_cell_edit();
            }
            self.commit_current();
            self.open_group_mark();
            return;
        }
        if ctrl && key.code == KeyCode::Char('f') {
            self.jump_next_empty();
            return;
        }
        if ctrl && key.code == KeyCode::Char('l') {
            self.open_fill_column();
            return;
        }
        // In a marks cell: `A` marks the student absent; typing or deleting on an absent row clears that.
        if let Some(g) = self.grid.as_ref() {
            if g.is_mark_col(g.col) {
                match key.code {
                    KeyCode::Char('a' | 'A') if !ctrl => return self.mark_absent(),
                    KeyCode::Backspace | KeyCode::Delete if g.is_absent(g.row) => {
                        return self.set_absent(g.row, false);
                    }
                    KeyCode::Char(c) if !ctrl && (c.is_ascii_digit() || c == '.') && g.is_absent(g.row) => {
                        self.set_absent(g.row, false);
                    }
                    _ => {}
                }
            }
        }
        let Some(g) = self.grid.as_mut() else { return };
        // A repeated roll number or out-of-range mark must be fixed before the cursor can leave the cell.
        let navigates = matches!(
            key.code,
            KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right | KeyCode::PageUp
                | KeyCode::PageDown | KeyCode::Home | KeyCode::End | KeyCode::Tab | KeyCode::BackTab | KeyCode::Enter
        );
        if navigates && g.col == 0 {
            if let Some(other) = g.duplicate_of(g.row) {
                let roll = g.cells[g.row][0].trim().to_string();
                self.set_status(
                    format!("Roll number {roll} is already used in row {}. Change it to continue.", other + 1),
                    false,
                );
                return;
            }
        }
        if navigates && g.is_mark_col(g.col) {
            let q = g.col - 1;
            if g.is_over_max(g.row, q) {
                let max = g.max_for(q).unwrap_or(0.0);
                let row = g.row;
                let val = g.cells[g.row][g.col].trim().to_string();
                self.set_status(
                    format!(
                        "Row {}: Q{} mark {val} exceeds max ({}). Fix or Ctrl+Z to undo.",
                        row + 1,
                        q + 1,
                        db::fmt(max)
                    ),
                    false,
                );
                return;
            }
        }
        let before = (g.row, g.col);
        match key.code {
            KeyCode::Esc => {
                g.flush_cell_edit();
                self.commit_current();
                self.leave_entry();
                return;
            }
            KeyCode::Char('s') if ctrl => {
                g.flush_cell_edit();
                self.save_grid();
                return;
            }
            KeyCode::Char('n') if ctrl => {
                self.insert_row_below();
                return;
            }
            KeyCode::Char('d') if ctrl => {
                self.delete_current_row();
                return;
            }
            KeyCode::F(2) => {
                if g.col == 0 || g.is_mark_col(g.col) || Some(g.col) == g.group_col() {
                    g.begin_cell_append();
                    self.set_status("Editing existing value — type to append.", true);
                }
                return;
            }
            KeyCode::Up => g.row = g.row.saturating_sub(1),
            KeyCode::Down => g.row = (g.row + 1).min(g.cells.len() - 1),
            KeyCode::Left => g.col = g.col.saturating_sub(1),
            KeyCode::Right => g.col = (g.col + 1).min(g.ncols() - 1),
            KeyCode::PageUp => g.row = g.row.saturating_sub(g.page),
            KeyCode::PageDown => g.row = (g.row + g.page).min(g.cells.len() - 1),
            KeyCode::Home => g.col = 0,
            KeyCode::End => g.col = g.ncols() - 1,
            KeyCode::Char('[') => {
                g.jump_section(-1);
            }
            KeyCode::Char(']') => {
                g.jump_section(1);
            }
            KeyCode::Tab | KeyCode::Enter => g.advance(),
            KeyCode::BackTab => g.retreat(),
            KeyCode::Backspace => {
                g.begin_cell_edit();
                g.edit_fresh = false;
                g.cells[g.row][g.col].pop();
            }
            KeyCode::Delete => {
                g.begin_cell_edit();
                g.edit_fresh = false;
                g.cells[g.row][g.col].clear();
            }
            KeyCode::Char(c) if !ctrl => {
                g.begin_cell_edit();
                g.type_char(c);
            }
            _ => {}
        }
        // Moving off a cell finalizes its undo entry and saves it to the database.
        if (g.row, g.col) != before {
            g.flush_cell_edit();
            self.commit_cell(before.0, before.1);
        }
    }

    pub(super) fn undo_entry(&mut self) {
        let Some(g) = self.grid.as_mut() else { return };
        // If actively editing the current cell and it changed, restore it directly first.
        if let Some((r, c, prev)) = g.edit_origin.take() {
            if r < g.cells.len() && c < g.ncols() && g.cells[r][c] != prev {
                g.cells[r][c] = prev;
                g.row = r;
                g.col = c;
                let col_name = if c == 0 { "Roll".to_string() } else { format!("Q{c}") };
                self.commit_cell(r, c);
                self.set_status(format!("Undid edit in row {}, {col_name}.", r + 1), true);
                return;
            }
        }
        let Some(op) = g.undo_stack.pop() else {
            self.set_status("Nothing to undo.", false);
            return;
        };
        match op {
            UndoOp::Cell { row, col, prev } => {
                if row < g.cells.len() && col < g.ncols() {
                    g.cells[row][col] = prev;
                    g.row = row;
                    g.col = col;
                    let col_name = if col == 0 { "Roll".to_string() } else { format!("Q{col}") };
                    self.commit_cell(row, col);
                    self.set_status(format!("Undid edit in row {}, {col_name}.", row + 1), true);
                }
            }
            UndoOp::Absent { row, prev_marks, was_absent } => {
                if row < g.cells.len() {
                    let id = g.id;
                    for (q, val) in prev_marks.iter().enumerate() {
                        if 1 + q < g.ncols() {
                            g.cells[row][1 + q] = val.clone();
                        }
                    }
                    g.row = row;
                    g.col = 1.min(g.ncols().saturating_sub(1));
                    if let Some(id) = id {
                        if was_absent {
                            let _ = db::set_absent(&self.conn, id, row, true);
                        } else {
                            let _ = db::set_absent(&self.conn, id, row, false);
                            for q in 1..=g.nq {
                                self.commit_cell(row, q);
                            }
                        }
                    }
                    self.set_status(format!("Undid absent change in row {}.", row + 1), true);
                }
            }
            UndoOp::InsertRow { at } => {
                if g.cells.len() > 1 && at < g.cells.len() {
                    if let Some(id) = g.id {
                        if let Err(e) = db::delete_row(&self.conn, id, at) {
                            return self.err(format!("Could not undo in database: {e}"));
                        }
                    }
                    if let Some(g) = self.grid.as_mut() {
                        g.cells.remove(at);
                        g.row = g.row.min(g.cells.len() - 1);
                        g.apply_sort(None);
                    }
                    self.set_status(format!("Undid row {} insertion.", at + 1), true);
                }
            }
            UndoOp::Paste { changes } => {
                if changes.is_empty() {
                    return;
                }
                let affected_rows: HashSet<usize> = changes.iter().map(|(r, _, _)| *r).collect();
                let (id, absent_updates, commits) = {
                    let Some(g) = self.grid.as_mut() else { return };
                    for (r, c, prev) in changes.iter() {
                        if *r < g.cells.len() && *c < g.ncols() {
                            g.cells[*r][*c] = prev.clone();
                        }
                    }
                    let id = g.id;
                    let nq = g.nq;
                    let mut absent_updates = Vec::new();
                    let mut commits = Vec::new();
                    for &ri in &affected_rows {
                        let full_row = (1..=nq).all(|q| changes.iter().any(|(r, c, _)| *r == ri && *c == q));
                        let is_abs = g.is_absent(ri);
                        if full_row {
                            absent_updates.push((ri, is_abs));
                        }
                        for (r, c, _) in changes.iter().filter(|(r, _, _)| *r == ri) {
                            let keeps_marks_out_of_db = is_abs && g.is_mark_col(*c);
                            if !keeps_marks_out_of_db
                                && commits.iter().all(|&(cr, cc)| !(cr == *r && cc == *c))
                            {
                                commits.push((*r, *c));
                            }
                        }
                    }
                    (id, absent_updates, commits)
                };
                if let Some(id) = id {
                    for (ri, abs) in absent_updates {
                        let _ = db::set_absent(&self.conn, id, ri, abs);
                    }
                    for (r, c) in commits {
                        self.commit_cell(r, c);
                    }
                }
                if let Some(&(r, c, _)) = changes.first() {
                    if let Some(g) = self.grid.as_mut() {
                        g.row = g.order.iter().position(|&ri| ri == r).unwrap_or(0);
                        g.col = c;
                    }
                }
                self.set_status("Undid pasted edits.", true);
            }
            UndoOp::DeleteRow { at, row_data, was_absent } => {
                let id = g.id;
                let nq = g.nq;
                let at = at.min(g.cells.len());
                if let Some(id) = id {
                    if let Err(e) = db::insert_row(&self.conn, id, at, nq) {
                        return self.err(format!("Could not undo in database: {e}"));
                    }
                }
                if let Some(g) = self.grid.as_mut() {
                    let mut restored = row_data;
                    restored.resize(g.ncols(), String::new());
                    g.cells.insert(at, restored);
                    g.row = at;
                    g.col = 0;
                    g.apply_sort(None);
                }
                if let Some(id) = id {
                    self.commit_cell(at, 0);
                    if was_absent {
                        let _ = db::set_absent(&self.conn, id, at, true);
                    } else {
                        for q in 1..=nq {
                            self.commit_cell(at, q);
                        }
                    }
                }
                self.set_status(format!("Restored deleted row {}.", at + 1), true);
            }
        }
    }

    /// Pressing `A`: toggles the current student absent, and moves on to the next student's first marks cell.
    pub(super) fn mark_absent(&mut self) {
        let Some(g) = self.grid.as_ref() else { return };
        let row = g.row;
        if g.is_absent(row) {
            return self.set_absent(row, false);
        }
        self.set_absent(row, true);
        if let Some(g) = self.grid.as_mut() {
            if g.row + 1 < g.cells.len() {
                g.row += 1;
                g.col = 1;
            }
        }
    }

    pub(super) fn set_absent(&mut self, row: usize, absent: bool) {
        let Some(g) = self.grid.as_mut() else { return };
        g.flush_cell_edit();
        let prev_marks = g.cells[row][1..=g.nq].to_vec();
        let was_absent = g.is_absent(row);
        if was_absent != absent {
            g.push_undo(UndoOp::Absent { row, prev_marks, was_absent });
        }
        for q in 1..=g.nq {
            g.cells[row][q] = if absent { ABSENT.to_string() } else { String::new() };
        }
        if let Some(id) = g.id {
            if let Err(e) = db::set_absent(&self.conn, id, row, absent) {
                self.err(format!("Could not save to the database: {e}"));
            }
        }
    }

    /// Writes one cell to the database (a roll number that repeats another row is skipped).
    pub(super) fn commit_cell(&mut self, row: usize, col: usize) {
        let (res, group_col, roll) = {
            let Some(g) = self.grid.as_ref() else { return };
            let Some(id) = g.id else { return };
            if row >= g.cells.len() || col >= g.ncols() {
                return;
            }
            let text = g.cells[row][col].trim().to_string();
            let group_col = g.group_col();
            let roll = g.cells[row][0].clone();
            let res = if col == 0 {
                if g.duplicate_of(row).is_some() {
                    return;
                }
                db::set_roll(&self.conn, id, row, &text)
            } else if g.is_mark_col(col) {
                let v = text.parse::<f64>().ok().filter(|v| *v >= 0.0 && v.is_finite());
                db::set_mark(&self.conn, id, row, col, v)
            } else if Some(col) == group_col {
                match g.group_id {
                    Some(gid) => db::set_student_group(&self.conn, gid, &roll, &text),
                    None => Ok(()),
                }
            } else {
                Ok(())
            };
            (res, group_col, roll)
        };
        if let Err(e) = res {
            return self.err(format!("Could not save to the database: {e}"));
        }
        if self.status.as_ref().is_some_and(|(_, ok)| !*ok) {
            self.clear_status();
        }
        if Some(col) == group_col {
            let key = roll.trim().to_ascii_lowercase();
            if key.is_empty() {
                return;
            }
            let text = self
                .grid
                .as_ref()
                .and_then(|g| g.cells.get(row)?.get(col))
                .map(|s| s.trim().to_ascii_uppercase())
                .unwrap_or_default();
            if let Some(g) = self.grid.as_mut() {
                if text.is_empty() {
                    g.student_groups.remove(&key);
                } else {
                    g.student_groups.insert(key, text.clone());
                }
            }
            let unknown = !text.is_empty()
                && self
                    .grid
                    .as_ref()
                    .is_some_and(|g| !g.project_groups.iter().any(|p| p.number == text));
            if unknown {
                self.set_status(
                    format!("Group {text} has no project title yet. Add it with u in the Batch Hub."),
                    false,
                );
            }
        }
    }

    pub(super) fn commit_current(&mut self) {
        if let Some((row, col)) = self.grid.as_ref().map(|g| (g.row, g.col)) {
            self.commit_cell(row, col);
        }
    }

    pub(super) fn insert_row_below(&mut self) {
        if let Some(g) = self.grid.as_mut() {
            g.flush_cell_edit();
        }
        self.commit_current();
        let Some(g) = self.grid.as_ref() else { return };
        let (id, at, nq) = (g.id, g.row + 1, g.nq);
        if let Some(id) = id {
            if let Err(e) = db::insert_row(&self.conn, id, at, nq) {
                return self.err(format!("Could not save to the database: {e}"));
            }
        }
        if let Some(g) = self.grid.as_mut() {
            let blank = vec![String::new(); g.ncols()];
            g.cells.insert(at, blank);
            g.row = at;
            g.col = 0;
            g.push_undo(UndoOp::InsertRow { at });
            g.apply_sort(None);
        }
    }

    pub(super) fn delete_current_row(&mut self) {
        if let Some(g) = self.grid.as_mut() {
            g.flush_cell_edit();
        }
        let Some(g) = self.grid.as_ref() else { return };
        if g.cells.len() <= 1 {
            return;
        }
        let (id, row) = (g.id, g.row);
        let row_data = g.cells[row].clone();
        let was_absent = g.is_absent(row);
        if let Some(id) = id {
            if let Err(e) = db::delete_row(&self.conn, id, row) {
                return self.err(format!("Could not save to the database: {e}"));
            }
        }
        if let Some(g) = self.grid.as_mut() {
            g.cells.remove(row);
            g.row = g.row.min(g.cells.len() - 1);
            g.push_undo(UndoOp::DeleteRow { at: row, row_data, was_absent });
            g.apply_sort(None);
        }
    }

    /// Ctrl+S: checks everything is filled in and writes the CSV (the database is already up to date).
    pub(super) fn save_grid(&mut self) {
        self.commit_current();
        let Some(g) = self.grid.as_mut() else { return };
        if let Err((row, col, msg)) = g.validate() {
            g.row = row;
            g.col = col;
            return self.err(msg);
        }
        let Some(id) = g.id else { return };
        let msg = match db::export_csv(&self.conn, id) {
            Ok(path) => (format!("Saved batch #{id}. CSV written to {path}"), true),
            Err(e) => (format!("CSV export failed: {e}"), false),
        };
        self.open_view(id);
        self.set_status(msg.0, msg.1);
    }

    pub(super) fn leave_entry(&mut self) {
        let Some(g) = self.grid.as_ref() else {
            self.open_menu();
            return;
        };
        let (id, fresh) = (g.id, g.fresh);
        let all_blank = g.cells.iter().all(|r| r.iter().all(|c| c.trim().is_empty()));
        match id {
            Some(id) if fresh && all_blank => {
                // Nothing was entered: don't leave an empty batch behind.
                let _ = db::delete(&self.conn, id);
                self.grid = None;
                self.view_sort = None;
                self.open_menu();
            }
            Some(id) => {
                self.open_view(id);
                self.set_status("Progress is saved in the database. Press e to keep editing.", true);
            }
            None => {
                self.grid = None;
                self.view_sort = None;
                self.open_menu();
            }
        }
    }

    // ---- group marks ----

    /// Ctrl+F: moves to the next empty marks cell, wrapping around the grid.
    pub(super) fn jump_next_empty(&mut self) {
        if let Some(g) = self.grid.as_mut() {
            g.flush_cell_edit();
        }
        self.commit_current();
        let Some(g) = self.grid.as_ref() else { return };
        let (row, col) = (g.row, g.col);
        match g.next_empty_after(row, col) {
            Some((r, c)) => {
                if let Some(g) = self.grid.as_mut() {
                    g.row = r;
                    g.col = c;
                }
                self.set_status(format!("Next empty cell: row {}, Q{c}.", r + 1), true);
            }
            None => self.set_status("All marks are filled in.", true),
        }
    }

    /// Ctrl+L: opens the fill-column prompt for the current question.
    pub(super) fn open_fill_column(&mut self) {
        if let Some(g) = self.grid.as_mut() {
            g.flush_cell_edit();
        }
        self.commit_current();
        let Some(g) = self.grid.as_ref() else { return };
        if !g.is_mark_col(g.col) {
            self.set_status("Put the cursor on a marks cell first.", false);
            return;
        }
        let value = g.cells[g.row][g.col].clone();
        self.modal = Some(Modal::FillColumn { question: g.col, value, error: None });
    }

    pub(super) fn key_fill_column(
        &mut self,
        key: KeyEvent,
        question: usize,
        mut value: String,
        _err: Option<String>,
    ) {
        let reopen = |this: &mut Self, value: String, error: Option<String>| {
            this.modal = Some(Modal::FillColumn { question, value, error });
        };
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Backspace => {
                value.pop();
                reopen(self, value, None);
            }
            KeyCode::Delete => {
                value.clear();
                reopen(self, value, None);
            }
            KeyCode::Char(c)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && value.len() < 8
                    && (c.is_ascii_digit() || (c == '.' && !value.contains('.'))) =>
            {
                value.push(c);
                reopen(self, value, None);
            }
            KeyCode::Enter => {
                let parsed = if value.trim().is_empty() {
                    Ok(None)
                } else {
                    value
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|v| *v >= 0.0 && v.is_finite())
                        .map(Some)
                        .ok_or(())
                };
                let Ok(marks) = parsed else {
                    reopen(self, value, Some("Enter a non-negative number, or leave blank to clear.".into()));
                    return;
                };
                let Some(g) = self.grid.as_ref() else { return };
                let q_idx = question.saturating_sub(1);
                if let (Some(m), Some(v)) = (g.max_for(q_idx), marks) {
                    if v > m {
                        reopen(
                            self,
                            value,
                            Some(format!("Q{question}: {} exceeds max ({}).", db::fmt(v), db::fmt(m))),
                        );
                        return;
                    }
                }
                let rows: Vec<usize> = (0..g.cells.len()).filter(|&ri| !g.is_absent(ri)).collect();
                if rows.is_empty() {
                    self.set_status(format!("No non-absent students for Q{question}."), false);
                    return;
                }
                let shown = marks.map(db::fmt).unwrap_or_default();
                let (non_absent, changed_rows) = {
                    let Some(g) = self.grid.as_mut() else { return };
                    let mut changes = Vec::new();
                    let mut changed = Vec::new();
                    for &ri in &rows {
                        let prev = g.cells[ri][question].clone();
                        if prev != shown {
                            changes.push((ri, question, prev));
                            changed.push(ri);
                            g.cells[ri][question] = shown.clone();
                        }
                    }
                    if !changes.is_empty() {
                        g.push_undo(UndoOp::Paste { changes });
                    }
                    (rows.len(), changed)
                };
                let overwritten = changed_rows.len();
                for ri in changed_rows {
                    self.commit_cell(ri, question);
                }
                self.set_status(
                    match marks {
                        Some(m) => format!(
                            "Q{question} = {} for {} student(s) (updated {}).",
                            db::fmt(m),
                            non_absent,
                            overwritten
                        ),
                        None => format!("Cleared Q{question} for {} student(s) (updated {}).", non_absent, overwritten),
                    },
                    true,
                );
            }
            _ => reopen(self, value, None),
        }
    }

    /// Opens the "common mark for a project group" prompt for the current question cell.
    pub(super) fn open_group_mark(&mut self) {
        let Some(g) = self.grid.as_ref() else { return };
        if !g.is_mark_col(g.col) {
            self.set_status("Put the cursor on a marks cell first.", false);
            return;
        }
        let Some(number) = g.group_for_row(g.row) else {
            self.set_status(
                "This student is not in a project group. Type a group number in the Group column first.",
                false,
            );
            return;
        };
        let value = g.cells[g.row][g.col].clone();
        self.modal = Some(Modal::GroupMark {
            group_number: number.to_string(),
            question: g.col,
            value,
            error: None,
        });
    }

    pub(super) fn key_group_mark(
        &mut self,
        key: KeyEvent,
        group_number: String,
        question: usize,
        mut value: String,
        _err: Option<String>,
    ) {
        let reopen = |this: &mut Self, value: String, error: Option<String>| {
            this.modal = Some(Modal::GroupMark {
                group_number: group_number.clone(),
                question,
                value,
                error,
            });
        };
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Backspace => {
                value.pop();
                reopen(self, value, None);
            }
            KeyCode::Delete => {
                value.clear();
                reopen(self, value, None);
            }
            KeyCode::Char(c)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && value.len() < 8
                    && (c.is_ascii_digit() || (c == '.' && !value.contains('.'))) =>
            {
                value.push(c);
                reopen(self, value, None);
            }
            KeyCode::Enter => {
                let parsed = if value.trim().is_empty() {
                    Ok(None)
                } else {
                    value
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|v| *v >= 0.0 && v.is_finite())
                        .map(Some)
                        .ok_or(())
                };
                let Ok(marks) = parsed else {
                    reopen(self, value, Some("Enter a non-negative number, or leave blank to clear.".into()));
                    return;
                };
                let Some(g) = self.grid.as_ref() else { return };
                let id = g.id;
                let rows: Vec<usize> = (0..g.cells.len())
                    .filter(|&ri| !g.is_absent(ri) && g.group_for_row(ri) == Some(group_number.as_str()))
                    .collect();
                if rows.is_empty() {
                    self.set_status(format!("No non-absent students in group {group_number}."), false);
                    return;
                }
                if let Some(id) = id {
                    for &ri in &rows {
                        if let Err(e) = db::set_mark(&self.conn, id, ri, question, marks) {
                            self.err(format!("Could not save the group mark: {e}"));
                            return;
                        }
                    }
                }
                if let Some(g) = self.grid.as_mut() {
                    let shown = marks.map(db::fmt).unwrap_or_default();
                    for &ri in &rows {
                        let prev = g.cells[ri][question].clone();
                        if prev != shown {
                            g.push_undo(UndoOp::Cell { row: ri, col: question, prev });
                            g.cells[ri][question] = shown.clone();
                        }
                    }
                }
                self.set_status(
                    match marks {
                        Some(m) => format!(
                            "Q{question} = {} for {} student(s) in group {group_number}. Adjust individuals in the grid.",
                            db::fmt(m),
                            rows.len()
                        ),
                        None => format!("Cleared Q{question} for {} student(s) in group {group_number}.", rows.len()),
                    },
                    true,
                );
            }
            _ => reopen(self, value, None),
        }
    }
}
