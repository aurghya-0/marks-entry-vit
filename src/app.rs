use crate::db::{self, BatchInfo, Row};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::TableState;
use rusqlite::Connection;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq)]
pub enum Screen {
    Menu,
    Setup,
    Entry,
    List,
    View,
}

pub enum Action {
    Delete(i64),
}

pub enum Modal {
    Message(String),
    Confirm(String, Action),
}

pub struct Setup {
    pub fields: [String; 3],
    pub focus: usize,
    pub error: Option<String>,
}

/// What an absent student shows in every marks cell.
pub const ABSENT: &str = "A";

/// A spreadsheet-like table: column 0 is the roll number, then one column per question.
pub struct Grid {
    pub id: Option<i64>,
    pub name: String,
    pub nq: usize,
    pub cells: Vec<Vec<String>>,
    pub row: usize,
    pub col: usize,
    pub col_off: usize,
    /// Created in this session (so an untouched one can be dropped again).
    pub fresh: bool,
    pub state: TableState,
}

impl Grid {
    fn blank(id: Option<i64>, name: String, nq: usize, cells: Vec<Vec<String>>) -> Self {
        Grid {
            id,
            name,
            nq,
            cells,
            row: 0,
            col: 0,
            col_off: 0,
            fresh: false,
            state: TableState::default().with_selected(Some(0)),
        }
    }

    fn new(id: i64, name: String, nq: usize, students: usize) -> Self {
        let mut g = Self::blank(Some(id), name, nq, vec![vec![String::new(); 1 + nq]; students]);
        g.fresh = true;
        g
    }

    fn from_rows(info: &BatchInfo, rows: &[Row]) -> Self {
        let cells = rows
            .iter()
            .map(|(roll, marks, absent)| {
                let mut r = vec![roll.clone()];
                if *absent {
                    r.extend(marks.iter().map(|_| ABSENT.to_string()));
                } else {
                    r.extend(marks.iter().map(|m| m.map(db::fmt).unwrap_or_default()));
                }
                r.resize(1 + info.questions, String::new());
                r
            })
            .collect();
        Self::blank(Some(info.id), info.name.clone(), info.questions, cells)
    }

    /// If this row's roll number is already used by another row, returns that row's index.
    pub fn duplicate_of(&self, row: usize) -> Option<usize> {
        let roll = self.cells[row][0].trim();
        if roll.is_empty() {
            return None;
        }
        self.cells.iter().enumerate().position(|(i, r)| i != row && r[0].trim() == roll)
    }

    /// A student is absent when every marks cell of the row holds the absent marker.
    pub fn is_absent(&self, row: usize) -> bool {
        self.nq > 0 && self.cells[row][1..].iter().all(|c| c == ABSENT)
    }

    fn ncols(&self) -> usize {
        1 + self.nq
    }

    fn advance(&mut self) {
        if self.col + 1 < self.ncols() {
            self.col += 1;
        } else if self.row + 1 < self.cells.len() {
            self.row += 1;
            self.col = 0;
        }
    }

    fn retreat(&mut self) {
        if self.col > 0 {
            self.col -= 1;
        } else if self.row > 0 {
            self.row -= 1;
            self.col = self.ncols() - 1;
        }
    }

    fn type_char(&mut self, c: char) {
        let cell = &mut self.cells[self.row][self.col];
        if self.col == 0 {
            if cell.chars().count() < 20 && !c.is_control() {
                cell.push(c);
            }
        } else if cell.len() < 8 && (c.is_ascii_digit() || (c == '.' && !cell.contains('.'))) {
            cell.push(c);
        }
    }

    /// Checks that every cell is filled in, or returns the offending cell and a message.
    fn validate(&self) -> Result<(), (usize, usize, String)> {
        let mut seen = HashSet::new();
        for (i, r) in self.cells.iter().enumerate() {
            let roll = r[0].trim();
            if roll.is_empty() {
                return Err((i, 0, format!("Row {}: roll number is empty.", i + 1)));
            }
            if !seen.insert(roll.to_string()) {
                return Err((i, 0, format!("Row {}: roll number {roll} is repeated.", i + 1)));
            }
            if self.is_absent(i) {
                continue;
            }
            for q in 0..self.nq {
                match r[1 + q].trim().parse::<f64>() {
                    Ok(v) if v >= 0.0 && v.is_finite() => {}
                    _ => {
                        return Err((
                            i,
                            1 + q,
                            format!("Row {} (roll {roll}): marks for Q{} are missing or invalid.", i + 1, q + 1),
                        ))
                    }
                }
            }
        }
        Ok(())
    }
}

pub struct App {
    pub conn: Connection,
    pub screen: Screen,
    pub quit: bool,
    pub menu_sel: usize,
    pub setup: Setup,
    pub grid: Option<Grid>,
    pub batches: Vec<BatchInfo>,
    pub list_state: TableState,
    pub modal: Option<Modal>,
    /// (message, is_ok)
    pub status: Option<(String, bool)>,
}

impl App {
    pub fn new(conn: Connection) -> Self {
        App {
            conn,
            screen: Screen::Menu,
            quit: false,
            menu_sel: 0,
            setup: Setup { fields: Default::default(), focus: 0, error: None },
            grid: None,
            batches: Vec::new(),
            list_state: TableState::default(),
            modal: None,
            status: None,
        }
    }

    fn err(&mut self, msg: String) {
        self.modal = Some(Modal::Message(msg));
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        self.status = None;
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            if self.screen == Screen::Entry {
                self.commit_current();
            }
            self.quit = true;
            return;
        }
        if let Some(modal) = self.modal.take() {
            match modal {
                Modal::Message(_) => {}
                Modal::Confirm(text, action) => match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => self.run_action(action),
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {}
                    _ => self.modal = Some(Modal::Confirm(text, action)),
                },
            }
            return;
        }
        match self.screen {
            Screen::Menu => self.key_menu(key),
            Screen::Setup => self.key_setup(key),
            Screen::Entry => self.key_entry(key),
            Screen::List => self.key_list(key),
            Screen::View => self.key_view(key),
        }
    }

    fn run_action(&mut self, action: Action) {
        match action {
            Action::Delete(id) => match db::delete(&self.conn, id) {
                Ok(()) => {
                    self.refresh_list();
                    self.status = Some((format!("Deleted batch #{id}."), true));
                }
                Err(e) => self.err(format!("Could not delete: {e}")),
            },
        }
    }

    // ---- menu ----
    fn key_menu(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => self.menu_sel = self.menu_sel.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => self.menu_sel = (self.menu_sel + 1).min(2),
            KeyCode::Char('n') => self.menu_sel = 0,
            KeyCode::Char('v') => self.menu_sel = 1,
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Enter => match self.menu_sel {
                0 => self.start_setup(),
                1 => self.open_list(),
                _ => self.quit = true,
            },
            _ => return,
        }
        if let KeyCode::Char(c @ ('n' | 'v')) = key.code {
            if c == 'n' {
                self.start_setup()
            } else {
                self.open_list()
            }
        }
    }

    fn start_setup(&mut self) {
        self.setup = Setup { fields: Default::default(), focus: 0, error: None };
        self.screen = Screen::Setup;
    }

    // ---- setup form ----
    fn key_setup(&mut self, key: KeyEvent) {
        let s = &mut self.setup;
        match key.code {
            KeyCode::Esc => self.screen = Screen::Menu,
            KeyCode::Tab | KeyCode::Down => s.focus = (s.focus + 1) % 3,
            KeyCode::BackTab | KeyCode::Up => s.focus = (s.focus + 2) % 3,
            KeyCode::Enter => {
                if s.focus < 2 {
                    s.focus += 1;
                } else {
                    self.submit_setup();
                }
            }
            KeyCode::Backspace => {
                s.fields[s.focus].pop();
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                let f = &mut s.fields[s.focus];
                if s.focus == 0 {
                    if f.chars().count() < 40 && !c.is_control() {
                        f.push(c);
                    }
                } else if c.is_ascii_digit() && f.len() < 4 {
                    f.push(c);
                }
            }
            _ => {}
        }
    }

    fn submit_setup(&mut self) {
        let s = &mut self.setup;
        let name = s.fields[0].trim().to_string();
        let students = s.fields[1].parse::<usize>().unwrap_or(0);
        let questions = s.fields[2].parse::<usize>().unwrap_or(0);
        let problem = if name.is_empty() {
            Some((0, "Enter a batch name."))
        } else if !(1..=1000).contains(&students) {
            Some((1, "Number of students must be between 1 and 1000."))
        } else if !(1..=50).contains(&questions) {
            Some((2, "Number of questions must be between 1 and 50."))
        } else {
            None
        };
        if let Some((focus, msg)) = problem {
            s.focus = focus;
            s.error = Some(msg.into());
            return;
        }
        match db::create_batch(&self.conn, &name, questions, students) {
            Ok(id) => {
                self.grid = Some(Grid::new(id, name, questions, students));
                self.screen = Screen::Entry;
            }
            Err(e) => self.err(format!("Could not create the batch: {e}")),
        }
    }

    // ---- entry grid ----
    fn key_entry(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        // In a marks cell: `A` marks the student absent; typing or deleting on an absent row clears that.
        if let Some(g) = self.grid.as_ref() {
            if g.col >= 1 {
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
        // A repeated roll number must be fixed before the cursor can leave the cell.
        let navigates = matches!(
            key.code,
            KeyCode::Up | KeyCode::Down | KeyCode::Right | KeyCode::PageUp | KeyCode::PageDown
                | KeyCode::End | KeyCode::Tab | KeyCode::BackTab | KeyCode::Enter
        );
        if navigates && g.col == 0 {
            if let Some(other) = g.duplicate_of(g.row) {
                self.status = Some((
                    format!(
                        "Roll number {} is already used in row {}. Change it to continue.",
                        g.cells[g.row][0].trim(),
                        other + 1
                    ),
                    false,
                ));
                return;
            }
        }
        let before = (g.row, g.col);
        match key.code {
            KeyCode::Esc => {
                self.commit_current();
                self.leave_entry();
                return;
            }
            KeyCode::Char('s') if ctrl => {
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
            KeyCode::Up => g.row = g.row.saturating_sub(1),
            KeyCode::Down => g.row = (g.row + 1).min(g.cells.len() - 1),
            KeyCode::Left => g.col = g.col.saturating_sub(1),
            KeyCode::Right => g.col = (g.col + 1).min(g.ncols() - 1),
            KeyCode::PageUp => g.row = g.row.saturating_sub(10),
            KeyCode::PageDown => g.row = (g.row + 10).min(g.cells.len() - 1),
            KeyCode::Home => g.col = 0,
            KeyCode::End => g.col = g.ncols() - 1,
            KeyCode::Tab | KeyCode::Enter => g.advance(),
            KeyCode::BackTab => g.retreat(),
            KeyCode::Backspace => {
                g.cells[g.row][g.col].pop();
            }
            KeyCode::Delete => g.cells[g.row][g.col].clear(),
            KeyCode::Char(c) if !ctrl => g.type_char(c),
            _ => {}
        }
        // Moving off a cell saves it to the database.
        if (g.row, g.col) != before {
            self.commit_cell(before.0, before.1);
        }
    }

    /// Pressing `A`: toggles the current student absent, and moves on to the next student's first marks cell.
    fn mark_absent(&mut self) {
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

    fn set_absent(&mut self, row: usize, absent: bool) {
        let Some(g) = self.grid.as_mut() else { return };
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
    fn commit_cell(&mut self, row: usize, col: usize) {
        let Some(g) = self.grid.as_ref() else { return };
        let Some(id) = g.id else { return };
        if row >= g.cells.len() || col >= g.ncols() {
            return;
        }
        let text = g.cells[row][col].trim().to_string();
        let res = if col == 0 {
            if g.duplicate_of(row).is_some() {
                return;
            }
            db::set_roll(&self.conn, id, row, &text)
        } else {
            let v = text.parse::<f64>().ok().filter(|v| *v >= 0.0 && v.is_finite());
            db::set_mark(&self.conn, id, row, col, v)
        };
        if let Err(e) = res {
            self.err(format!("Could not save to the database: {e}"));
        }
    }

    fn commit_current(&mut self) {
        if let Some((row, col)) = self.grid.as_ref().map(|g| (g.row, g.col)) {
            self.commit_cell(row, col);
        }
    }

    fn insert_row_below(&mut self) {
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
        }
    }

    fn delete_current_row(&mut self) {
        let Some(g) = self.grid.as_ref() else { return };
        if g.cells.len() <= 1 {
            return;
        }
        let (id, row) = (g.id, g.row);
        if let Some(id) = id {
            if let Err(e) = db::delete_row(&self.conn, id, row) {
                return self.err(format!("Could not save to the database: {e}"));
            }
        }
        if let Some(g) = self.grid.as_mut() {
            g.cells.remove(row);
            g.row = g.row.min(g.cells.len() - 1);
        }
    }

    /// Ctrl+S: checks everything is filled in and writes the CSV (the database is already up to date).
    fn save_grid(&mut self) {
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
        self.status = Some(msg);
    }

    fn leave_entry(&mut self) {
        let Some(g) = self.grid.as_ref() else {
            self.screen = Screen::Menu;
            return;
        };
        let (id, fresh) = (g.id, g.fresh);
        let all_blank = g.cells.iter().all(|r| r.iter().all(|c| c.trim().is_empty()));
        match id {
            Some(id) if fresh && all_blank => {
                // Nothing was entered: don't leave an empty batch behind.
                let _ = db::delete(&self.conn, id);
                self.grid = None;
                self.screen = Screen::Menu;
            }
            Some(id) => {
                self.open_view(id);
                self.status = Some(("Progress is saved in the database. Press e to keep editing.".into(), true));
            }
            None => {
                self.grid = None;
                self.screen = Screen::Menu;
            }
        }
    }

    // ---- batch list ----
    fn open_list(&mut self) {
        self.refresh_list();
        self.screen = Screen::List;
    }

    fn refresh_list(&mut self) {
        self.batches = db::list(&self.conn).unwrap_or_default();
        let sel = self.list_state.selected().unwrap_or(0);
        self.list_state.select(if self.batches.is_empty() { None } else { Some(sel.min(self.batches.len() - 1)) });
    }

    fn selected_batch(&self) -> Option<i64> {
        self.list_state.selected().and_then(|i| self.batches.get(i)).map(|b| b.id)
    }

    fn key_list(&mut self, key: KeyEvent) {
        let n = self.batches.len();
        let sel = self.list_state.selected().unwrap_or(0);
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.screen = Screen::Menu,
            KeyCode::Up | KeyCode::Char('k') if n > 0 => self.list_state.select(Some(sel.saturating_sub(1))),
            KeyCode::Down | KeyCode::Char('j') if n > 0 => self.list_state.select(Some((sel + 1).min(n - 1))),
            KeyCode::Home if n > 0 => self.list_state.select(Some(0)),
            KeyCode::End if n > 0 => self.list_state.select(Some(n - 1)),
            KeyCode::Enter => {
                if let Some(id) = self.selected_batch() {
                    self.open_view(id);
                }
            }
            KeyCode::Char('x') => {
                if let Some(id) = self.selected_batch() {
                    self.export(id);
                }
            }
            KeyCode::Char('d') => {
                if let Some(id) = self.selected_batch() {
                    self.modal = Some(Modal::Confirm(format!("Delete batch #{id} and all its marks?"), Action::Delete(id)));
                }
            }
            _ => {}
        }
    }

    fn export(&mut self, id: i64) {
        self.status = Some(match db::export_csv(&self.conn, id) {
            Ok(path) => (format!("Exported {path}"), true),
            Err(e) => (format!("Export failed: {e}"), false),
        });
    }

    // ---- batch view ----
    fn open_view(&mut self, id: i64) {
        match db::load(&self.conn, id) {
            Ok(Some((info, rows))) => {
                self.grid = Some(Grid::from_rows(&info, &rows));
                self.screen = Screen::View;
            }
            Ok(None) => self.err("That batch no longer exists.".into()),
            Err(e) => self.err(format!("Could not load batch: {e}")),
        }
    }

    fn key_view(&mut self, key: KeyEvent) {
        let Some(g) = self.grid.as_mut() else { return };
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.grid = None;
                self.open_list();
            }
            KeyCode::Up | KeyCode::Char('k') => g.row = g.row.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => g.row = (g.row + 1).min(g.cells.len().saturating_sub(1)),
            KeyCode::Left | KeyCode::Char('h') => g.col = g.col.saturating_sub(1),
            KeyCode::Right | KeyCode::Char('l') => g.col = (g.col + 1).min(g.ncols() - 1),
            KeyCode::PageUp => g.row = g.row.saturating_sub(10),
            KeyCode::PageDown => g.row = (g.row + 10).min(g.cells.len().saturating_sub(1)),
            KeyCode::Home => g.col = 0,
            KeyCode::End => g.col = g.ncols() - 1,
            KeyCode::Char('e') => self.screen = Screen::Entry,
            KeyCode::Char('x') => {
                if let Some(id) = g.id {
                    self.export(id);
                }
            }
            _ => {}
        }
    }
}
