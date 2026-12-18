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
    Discard,
    Delete(i64),
    Quit,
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

/// A spreadsheet-like table: column 0 is the roll number, then one column per question.
pub struct Grid {
    pub id: Option<i64>,
    pub name: String,
    pub nq: usize,
    pub cells: Vec<Vec<String>>,
    pub row: usize,
    pub col: usize,
    pub col_off: usize,
    pub dirty: bool,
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
            dirty: false,
            state: TableState::default().with_selected(Some(0)),
        }
    }

    fn new(name: String, nq: usize, students: usize) -> Self {
        Self::blank(None, name, nq, vec![vec![String::new(); 1 + nq]; students])
    }

    fn from_rows(info: &BatchInfo, rows: &[Row]) -> Self {
        let cells = rows
            .iter()
            .map(|(roll, marks)| {
                let mut r = vec![roll.clone()];
                r.extend(marks.iter().map(|m| db::fmt(*m)));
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
                self.dirty = true;
            }
        } else if cell.len() < 8 && (c.is_ascii_digit() || (c == '.' && !cell.contains('.'))) {
            cell.push(c);
            self.dirty = true;
        }
    }

    /// Validates the grid and returns the rows, or the offending cell and a message.
    fn parse(&self) -> Result<Vec<Row>, (usize, usize, String)> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for (i, r) in self.cells.iter().enumerate() {
            let roll = r[0].trim();
            if roll.is_empty() {
                return Err((i, 0, format!("Row {}: roll number is empty.", i + 1)));
            }
            if !seen.insert(roll.to_string()) {
                return Err((i, 0, format!("Row {}: roll number {roll} is repeated.", i + 1)));
            }
            let mut marks = Vec::new();
            for q in 0..self.nq {
                match r[1 + q].trim().parse::<f64>() {
                    Ok(v) if v >= 0.0 && v.is_finite() => marks.push(v),
                    _ => {
                        return Err((
                            i,
                            1 + q,
                            format!("Row {} (roll {roll}): marks for Q{} are missing or invalid.", i + 1, q + 1),
                        ))
                    }
                }
            }
            out.push((roll.to_string(), marks));
        }
        Ok(out)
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
            if self.screen == Screen::Entry && self.grid.as_ref().is_some_and(|g| g.dirty) {
                self.modal = Some(Modal::Confirm("Quit and lose unsaved marks?".into(), Action::Quit));
            } else {
                self.quit = true;
            }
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
            Action::Quit => self.quit = true,
            Action::Discard => self.leave_entry(),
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
        self.grid = Some(Grid::new(name, questions, students));
        self.screen = Screen::Entry;
    }

    // ---- entry grid ----
    fn key_entry(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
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
        match key.code {
            KeyCode::Esc => {
                if g.dirty {
                    self.modal = Some(Modal::Confirm("Discard unsaved changes?".into(), Action::Discard));
                } else {
                    self.leave_entry();
                }
            }
            KeyCode::Char('s') if ctrl => self.save_grid(),
            KeyCode::Char('n') if ctrl => {
                let blank = vec![String::new(); g.ncols()];
                g.cells.insert(g.row + 1, blank);
                g.row += 1;
                g.col = 0;
                g.dirty = true;
            }
            KeyCode::Char('d') if ctrl => {
                if g.cells.len() > 1 {
                    g.cells.remove(g.row);
                    g.row = g.row.min(g.cells.len() - 1);
                    g.dirty = true;
                }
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
                g.dirty = true;
            }
            KeyCode::Delete => {
                g.cells[g.row][g.col].clear();
                g.dirty = true;
            }
            KeyCode::Char(c) if !ctrl => g.type_char(c),
            _ => {}
        }
    }

    fn save_grid(&mut self) {
        let Some(g) = self.grid.as_mut() else { return };
        let rows = match g.parse() {
            Ok(r) => r,
            Err((row, col, msg)) => {
                g.row = row;
                g.col = col;
                self.err(msg);
                return;
            }
        };
        let (id, name, nq) = (g.id, g.name.clone(), g.nq);
        let id = match db::save(&mut self.conn, id, &name, nq, &rows) {
            Ok(id) => id,
            Err(e) => return self.err(format!("Could not save: {e}")),
        };
        let msg = match db::export_csv(&self.conn, id) {
            Ok(path) => (format!("Saved batch #{id} to {} and exported {path}", db::DB_FILE), true),
            Err(e) => (format!("Saved batch #{id}, but CSV export failed: {e}"), false),
        };
        self.open_view(id);
        self.status = Some(msg);
    }

    fn leave_entry(&mut self) {
        match self.grid.as_ref().and_then(|g| g.id) {
            Some(id) => self.open_view(id),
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
