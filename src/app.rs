mod analysis;
mod attainment;
mod batches;
mod details;
mod entry;
mod export;
mod grid;
mod model;
mod modals;
mod palette;
mod paste;
mod profiles;
mod query;
mod sections;
mod sort;
mod stats;
mod students;
mod subjects;
#[cfg(test)]
mod tests;

pub use analysis::{
    compute_batch_co_report, compute_section_results, section_results_table, AttainMode, BatchHubState,
    ConsolidatedState, SectionResultRow,
};
pub use grid::{CoReport, Grid, GridHit};
pub use model::{
    Action, DetailsEdit, ExamSettingsState, ExportAction, ExportFormat, ExportItem, HitArea, HitTarget, Modal,
    PaletteCommand, Screen, Setup, StatsSource, UndoOp, ABSENT,
};
pub use query::{QuerySort, QueryState, StudentViewState};
pub use sort::{SortDir, SortField, SortOrder};

use crate::db::{self, BatchGroupInfo};
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use ratatui::widgets::TableState;
use rusqlite::Connection;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

const STATUS_TTL: Duration = Duration::from_secs(6);
const STATUS_LOG_LIMIT: usize = 30;

/// Kept undo history for an assessment while it is closed.
struct GridUndoCache {
    ncols: usize,
    rows: usize,
    ops: Vec<UndoOp>,
}

/// Export format carried by an export action, if it exports a configurable format.
pub(super) fn export_action_format(action: &ExportAction) -> Option<ExportFormat> {
    match action {
        ExportAction::GroupMarks { format, .. }
        | ExportAction::Assessment { format, .. }
        | ExportAction::Consolidated { format, .. }
        | ExportAction::CombinedCo { format, .. }
        | ExportAction::CurrentCo { format }
        | ExportAction::Query { format }
        | ExportAction::SectionResults { format, .. } => Some(*format),
        ExportAction::StudentTypst | ExportAction::AllMarksheets { .. } | ExportAction::Ff876Form(_) => None,
    }
}

/// Indices of students matching every whitespace-separated term of `filter`
/// against roll number, PRN and name.
pub fn student_matches(students: &[db::StudentInfo], filter: &str) -> Vec<usize> {
    let terms: Vec<String> = filter
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    if terms.is_empty() {
        return (0..students.len()).collect();
    }
    students
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            let hay = format!("{} {} {}", s.roll_number, s.prn, s.name).to_ascii_lowercase();
            terms.iter().all(|t| hay.contains(t))
        })
        .map(|(i, _)| i)
        .collect()
}

pub struct App {
    pub conn: Connection,
    pub screen: Screen,
    pub quit: bool,
    pub menu_sel: usize,
    pub setup: Setup,
    pub grid: Option<Grid>,
    pub batches: Vec<BatchGroupInfo>,
    pub list_state: TableState,
    pub batch_hub: Option<BatchHubState>,
    pub consolidated: Option<ConsolidatedState>,
    pub attain_mode: AttainMode,
    pub view_sort: Option<SortOrder>,
    pub attain_sel: usize,
    /// Inline exam-info editor on the assessment screen.
    pub details: Option<DetailsEdit>,
    pub query: QueryState,
    pub student_view: StudentViewState,
    pub stats_source: StatsSource,
    pub modal: Option<Modal>,
    /// (message, is_ok)
    pub status: Option<(String, bool)>,
    pub status_at: Option<Instant>,
    pub status_log: VecDeque<(String, bool)>,
    /// Last export format picked, remembered for preselecting the next export menu.
    pub last_export_format: ExportFormat,
    /// Cached undo history keyed by assessment id, restored when re-entering.
    undo_cache: HashMap<i64, GridUndoCache>,
    /// Clickable regions recorded by the last draw.
    pub hits: RefCell<Vec<HitArea>>,
}

impl App {
    pub fn new(conn: Connection) -> Self {
        let batches = db::list_groups(&conn).unwrap_or_default();
        let last_export_format = db::get_setting(&conn, "export_format")
            .and_then(|s| ExportFormat::parse(&s))
            .unwrap_or(ExportFormat::Csv);
        App {
            conn,
            screen: Screen::Menu,
            quit: false,
            menu_sel: 0,
            setup: Setup { fields: Default::default(), focus: 0, error: None },
            grid: None,
            batches,
            list_state: TableState::default(),
            batch_hub: None,
            consolidated: None,
            attain_mode: AttainMode::Assessment,
            view_sort: None,
            attain_sel: 0,
            details: None,
            query: QueryState::default(),
            student_view: StudentViewState { return_to: Screen::Menu, ..Default::default() },
            stats_source: StatsSource::default(),
            modal: None,
            status: None,
            status_at: None,
            status_log: VecDeque::new(),
            last_export_format,
            undo_cache: HashMap::new(),
            hits: RefCell::new(Vec::new()),
        }
    }

    /// Records a clickable region for the frame currently being drawn.
    pub fn register_hit(&self, rect: Rect, target: HitTarget) {
        if rect.width > 0 && rect.height > 0 {
            self.hits.borrow_mut().push(HitArea { rect, target });
        }
    }

    /// Records a footer message and adds it to the message history.
    pub(super) fn set_status(&mut self, msg: impl Into<String>, ok: bool) {
        let msg = msg.into();
        self.status = Some((msg.clone(), ok));
        self.status_at = Some(Instant::now());
        if self.status_log.len() >= STATUS_LOG_LIMIT {
            self.status_log.pop_front();
        }
        self.status_log.push_back((msg, ok));
    }

    /// Clears the active footer message (the history keeps it).
    pub(super) fn clear_status(&mut self) {
        self.status = None;
        self.status_at = None;
    }

    /// Expires a successful footer message after its display window.
    /// Returns true when the status was cleared so a redraw is needed.
    pub fn tick(&mut self) -> bool {
        if self.status.is_some() && self.status_at.is_none() {
            self.status_at = Some(Instant::now());
            return false;
        }
        let expired = self
            .status_at
            .is_some_and(|at| at.elapsed() >= STATUS_TTL)
            && self.status.as_ref().is_some_and(|(_, ok)| *ok);
        if expired {
            self.status = None;
            self.status_at = None;
        }
        expired
    }

    /// Opens an export menu with the last used format preselected.
    pub(super) fn open_export_menu(&mut self, title: String, items: Vec<ExportItem>) {
        let sel = items
            .iter()
            .position(|it| export_action_format(&it.action) == Some(self.last_export_format))
            .unwrap_or(0);
        self.modal = Some(Modal::ExportMenu { title, items, sel });
    }

    /// Drawn message history shared by the help overlay.
    pub fn message_history(&self) -> &VecDeque<(String, bool)> {
        &self.status_log
    }

    /// Remembers the current grid's undo history before it is reloaded.
    pub(super) fn remember_grid_undo(&mut self) {
        let Some(g) = self.grid.as_ref() else { return };
        let Some(id) = g.id else { return };
        if g.undo_stack.is_empty() {
            self.undo_cache.remove(&id);
            return;
        }
        self.undo_cache.insert(
            id,
            GridUndoCache { ncols: g.ncols(), rows: g.cells.len(), ops: g.undo_stack.clone() },
        );
    }

    /// Restores cached undo history when the reloaded grid has the same shape.
    pub(super) fn restore_grid_undo(&mut self, g: &mut Grid) {
        let Some(id) = g.id else { return };
        if let Some(cache) = self.undo_cache.get(&id) {
            if cache.ncols == g.ncols() && cache.rows == g.cells.len() {
                g.undo_stack = cache.ops.clone();
            }
        }
    }

    pub(super) fn open_help(&mut self) {
        self.modal = Some(Modal::Help { scroll: 0 });
    }

    pub(super) fn key_help(&mut self, key: KeyEvent, scroll: usize) {
        let next = match key.code {
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q' | 'Q' | '?') => return,
            KeyCode::Up | KeyCode::Char('k') => scroll.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => scroll.saturating_add(1),
            KeyCode::PageUp => scroll.saturating_sub(8),
            KeyCode::PageDown => scroll.saturating_add(8),
            KeyCode::Home | KeyCode::Char('g') => 0,
            KeyCode::End | KeyCode::Char('G') => scroll.saturating_add(1000),
            _ => scroll,
        };
        self.modal = Some(Modal::Help { scroll: next });
    }

    fn can_open_help(&self) -> bool {
        if self.modal.is_some() || self.details.is_some() {
            return false;
        }
        match self.screen {
            Screen::Setup => false,
            Screen::Query => !matches!(self.query.focus, 0 | 3 | 4),
            Screen::Student => !self.student_view.typing_lookup,
            _ => true,
        }
    }

    fn open_menu(&mut self) {
        self.batches = db::list_groups(&self.conn).unwrap_or_default();
        self.screen = Screen::Menu;
    }

    fn err(&mut self, msg: String) {
        self.modal = Some(Modal::Message(msg));
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            if self.screen == Screen::Entry {
                if let Some(g) = self.grid.as_mut() {
                    g.flush_cell_edit();
                }
                self.commit_current();
            }
            self.modal = Some(Modal::Confirm(
                "Quit marks-entry-vit? Your changes are saved automatically.".into(),
                Action::Quit,
            ));
            return;
        }
        if let Some(modal) = self.modal.take() {
            match modal {
                Modal::Message(text) => match key.code {
                    KeyCode::Esc | KeyCode::Enter | KeyCode::Char(' ' | 'q' | 'Q') => {}
                    _ => self.modal = Some(Modal::Message(text)),
                },
                Modal::Confirm(text, action) => match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => self.run_action(action),
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {}
                    _ => self.modal = Some(Modal::Confirm(text, action)),
                },
                Modal::ExportMenu { title, items, sel } => self.key_export_menu(key, title, items, sel),
                Modal::PassInput(buf, err) => self.key_pass_modal(key, buf, err),
                Modal::MaxMarks { target_id, fields, focus, error } => {
                    self.key_max_modal(key, target_id, fields, focus, error)
                }
                Modal::CoMap { fields, focus, error } => self.key_co_modal(key, fields, focus, error),
                Modal::CoTargetInput(buf, err) => self.key_co_target_modal(key, buf, err),
                Modal::ImportInput(id, buf, err) => self.key_import_modal(key, id, false, buf, err),
                Modal::ImportGroupInput(gid, buf, err) => self.key_import_modal(key, gid, true, buf, err),
                Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error } => {
                    self.key_add_assessment_modal(key, group_id, default_students, has_roster, fields, focus, error)
                }
                Modal::ExamSettings(state) => self.key_exam_settings(key, state),
                Modal::SectionList { group_id, batch_name, sections, counts, overlaps, sel } => {
                    self.key_section_list(key, group_id, batch_name, sections, counts, overlaps, sel)
                }
                Modal::SectionInput { group_id, batch_name, edit_id, fields, focus, error } => {
                    self.key_section_input(key, group_id, batch_name, edit_id, fields, focus, error)
                }
                Modal::SubjectList { group_id, batch_name, subjects, sel } => {
                    self.key_subject_list(key, group_id, batch_name, subjects, sel)
                }
                Modal::SubjectInput { group_id, batch_name, edit_id, fields, focus, error } => {
                    self.key_subject_input(key, group_id, batch_name, edit_id, fields, focus, error)
                }
                Modal::ProjectGroupList { group_id, batch_name, groups, sel } => {
                    self.key_project_group_list(key, group_id, batch_name, groups, sel)
                }
                Modal::ProjectGroupInput { group_id, batch_name, edit_number, fields, focus, error } => {
                    self.key_project_group_input(key, group_id, batch_name, edit_number, fields, focus, error)
                }
                Modal::ManageMenu { group_id, batch_name, sel } => {
                    self.key_manage_menu(key, group_id, batch_name, sel)
                }
                Modal::StudentList { group_id, batch_name, students, sel, filter, filtering } => {
                    self.key_student_list(key, group_id, batch_name, students, sel, filter, filtering)
                }
                Modal::StudentInput { group_id, batch_name, edit_roll, fields, focus, error } => {
                    self.key_student_input(key, group_id, batch_name, edit_roll, fields, focus, error)
                }
                Modal::CommandPalette { input, sel, commands, filtered } => {
                    self.key_palette(key, input, sel, commands, filtered)
                }
                Modal::GroupAssign { group_id, batch_name, group_number, students, current, marked, sel, filter, filtering } => {
                    self.key_group_assign(
                        key, group_id, batch_name, group_number, students, current, marked, sel, filter, filtering,
                    )
                }
                Modal::GroupMark { group_number, question, value, error } => {
                    self.key_group_mark(key, group_number, question, value, error)
                }
                Modal::FillColumn { question, value, error } => {
                    self.key_fill_column(key, question, value, error)
                }
                Modal::Help { scroll } => self.key_help(key, scroll),
                Modal::AckForm { group_id, batch_name, fields, focus, error } => {
                    self.key_ack_form_modal(key, group_id, batch_name, fields, focus, error)
                }
                Modal::AckIdChoice { group_id, batch_name, meta, sel } => {
                    self.key_ack_id_choice(key, group_id, batch_name, meta, sel)
                }
                Modal::Ff876Identifiers { group_id, batch_name, meta, options, focus } => {
                    self.key_ff876_identifiers_modal(key, group_id, batch_name, meta, options, focus)
                }
                Modal::Ff876Preview { group_id, batch_name, meta } => {
                    self.key_ff876_preview(key, group_id, batch_name, meta)
                }
                Modal::ProfileList { group_id, batch_name, profiles, active_id, sel } => {
                    self.key_profile_list(key, group_id, batch_name, profiles, active_id, sel)
                }
                Modal::ProfileInput { group_id, batch_name, edit_id, fields, focus, error } => {
                    self.key_profile_input(key, group_id, batch_name, edit_id, fields, focus, error)
                }
                Modal::SectionResults { group_id, batch_name, rows, sel } => {
                    self.key_section_results(key, group_id, batch_name, rows, sel)
                }
            }
            return;
        }
        if self.details.is_some() {
            self.key_details_inline(key);
            return;
        }
        if self.can_open_help() && key.code == KeyCode::Char('?') {
            self.open_help();
            return;
        }
        if self.palette_trigger(key.code) {
            self.open_palette();
            return;
        }
        let before_screen = self.screen;
        let before_status = self.status.clone();
        match self.screen {
            Screen::Menu => self.key_menu(key),
            Screen::Setup => self.key_setup(key),
            Screen::Entry => self.key_entry(key),
            Screen::List => self.key_list(key),
            Screen::Batch => self.key_batch(key),
            Screen::View => self.key_view(key),
            Screen::Consolidated => self.key_consolidated(key),
            Screen::Attainment => self.key_attainment(key),
            Screen::Query => self.key_query(key),
            Screen::Student => self.key_student(key),
            Screen::Stats => self.key_stats(key),
        }
        // Moving to another screen drops a stale message unless this key set a new one.
        if self.screen != before_screen && self.status == before_status {
            self.clear_status();
        }
    }

    /// Mouse wheel scrolls the active list/grid; a left click selects a cell in the marks grid.
    pub fn on_mouse(&mut self, mouse: MouseEvent) {
        if self.details.is_some() {
            return;
        }
        match mouse.kind {
            MouseEventKind::ScrollUp => self.scroll(-1),
            MouseEventKind::ScrollDown => self.scroll(1),
            MouseEventKind::Down(MouseButton::Left) => self.click_at(mouse.column, mouse.row),
            _ => {}
        }
    }

    fn scroll(&mut self, delta: isize) {
        fn step(cur: usize, delta: isize, len: usize) -> usize {
            if len == 0 {
                return 0;
            }
            (cur as isize + delta).clamp(0, len as isize - 1) as usize
        }
        if let Some(modal) = &mut self.modal {
            match modal {
                Modal::ExportMenu { sel, items, .. } => *sel = step(*sel, delta, items.len()),
                Modal::AckIdChoice { sel, .. } => *sel = step(*sel, delta, 4),
                Modal::Ff876Identifiers { focus, .. } => *focus = step(*focus, delta, 2),
                Modal::SectionList { sel, sections, .. } => *sel = step(*sel, delta, sections.len()),
                Modal::SubjectList { sel, subjects, .. } => *sel = step(*sel, delta, subjects.len()),
                Modal::ProjectGroupList { sel, groups, .. } => *sel = step(*sel, delta, groups.len()),
                Modal::ProfileList { sel, profiles, .. } => *sel = step(*sel, delta, profiles.len()),
                Modal::SectionResults { sel, rows, .. } => *sel = step(*sel, delta, rows.len()),
                Modal::ManageMenu { sel, .. } => *sel = step(*sel, delta, 6),
                Modal::StudentList { sel, students, filter, .. } => {
                    *sel = step(*sel, delta, student_matches(students, filter).len())
                }
                Modal::GroupAssign { sel, students, filter, .. } => {
                    *sel = step(*sel, delta, student_matches(students, filter).len())
                }
                Modal::CommandPalette { sel, filtered, .. } => *sel = step(*sel, delta, filtered.len()),
                Modal::Help { scroll } => {
                    *scroll = if delta < 0 { scroll.saturating_sub(delta.unsigned_abs()) } else { scroll.saturating_add(delta as usize) };
                }
                _ => {}
            }
            return;
        }
        match self.screen {
            Screen::Menu => self.menu_sel = step(self.menu_sel, delta, 5),
            Screen::List => {
                let sel = self.list_state.selected().unwrap_or(0);
                self.list_state.select(Some(step(sel, delta, self.batches.len())));
            }
            Screen::Batch => {
                if let Some(hub) = self.batch_hub.as_mut() {
                    hub.move_selection(delta);
                }
            }
            Screen::View | Screen::Entry => {
                if self.screen == Screen::Entry {
                    if let Some(g) = self.grid.as_mut() {
                        g.flush_cell_edit();
                    }
                    self.commit_current();
                }
                if let Some(g) = self.grid.as_mut() {
                    g.row = step(g.row, delta, g.order.len());
                }
            }
            Screen::Consolidated => {
                if let Some(cs) = self.consolidated.as_mut() {
                    cs.row = step(cs.row, delta, cs.order.len());
                    cs.table_state.select(Some(cs.row));
                }
            }
            Screen::Attainment => self.attain_sel = step(self.attain_sel, delta, self.attain_rows()),
            Screen::Query => {
                self.query.sel = step(self.query.sel, delta, self.query.filtered.len());
                self.query.table_state.select(Some(self.query.sel));
            }
            Screen::Student => {
                if !self.student_view.typing_lookup {
                    let nq = self.student_view.current().map(|r| r.marks.len()).unwrap_or(0);
                    self.student_view.q_scroll = step(self.student_view.q_scroll, delta, nq);
                }
            }
            Screen::Setup => {}
            Screen::Stats => {}
        }
    }

    pub(super) fn sidebar_nav(&mut self, idx: usize) {
        if self.screen == Screen::Entry {
            if let Some(g) = self.grid.as_mut() {
                g.flush_cell_edit();
            }
            self.commit_current();
        }
        self.modal = None;
        self.details = None;
        match idx {
            0 => self.open_menu(),
            1 => self.start_setup(),
            2 => self.open_list(),
            3 => {
                let return_to = match self.screen {
                    Screen::List | Screen::Batch | Screen::View | Screen::Consolidated | Screen::Menu => {
                        self.screen
                    }
                    _ => Screen::Menu,
                };
                self.open_query(None, return_to);
            }
            4 => self.open_student_lookup(),
            _ => {}
        }
    }

    fn click_at(&mut self, x: u16, y: u16) {
        let pos = (x, y).into();
        if self.modal.is_some() {
            let target = self
                .hits
                .borrow()
                .iter()
                .rev()
                .find(|h| h.rect.contains(pos))
                .map(|h| h.target);
            if let Some(HitTarget::ModalRow(idx)) = target {
                self.click_modal_row(idx);
            }
            return;
        }
        let sidebar_idx = {
            let hits = self.hits.borrow();
            hits.iter().rev().find(|h| h.rect.contains(pos)).and_then(|h| match h.target {
                HitTarget::SidebarNav(i) => Some(i),
                _ => None,
            })
        };
        if let Some(idx) = sidebar_idx {
            self.sidebar_nav(idx);
            return;
        }
        if !matches!(self.screen, Screen::View | Screen::Entry) {
            let target = self
                .hits
                .borrow()
                .iter()
                .rev()
                .find(|h| h.rect.contains(pos))
                .map(|h| h.target);
            match target {
                Some(HitTarget::Menu(i)) => {
                    if self.menu_sel == i {
                        self.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
                    } else {
                        self.menu_sel = i;
                    }
                }
                Some(HitTarget::BatchRow(i)) if i < self.batches.len() => {
                    let cur = self.list_state.selected().unwrap_or(0);
                    self.list_state.select(Some(i));
                    if cur == i {
                        self.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
                    }
                }
                Some(HitTarget::BatchHubRow(i)) => {
                    if let Some(hub) = self.batch_hub.as_mut().filter(|h| i < h.assessments.len()) {
                        let cur = hub.selected;
                        hub.selected = i;
                        if cur == i {
                            self.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
                        }
                    }
                }
                Some(HitTarget::QueryRow(i)) if i < self.query.filtered.len() => {
                    let cur = self.query.sel;
                    self.query.sel = i;
                    self.query.table_state.select(Some(i));
                    if cur == i {
                        self.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
                    }
                }
                Some(HitTarget::ConsolidatedRow(i)) => {
                    if let Some(cs) = self.consolidated.as_mut().filter(|c| i < c.order.len()) {
                        cs.row = i;
                        cs.table_state.select(Some(i));
                    }
                }
                Some(HitTarget::AttainmentRow(i)) if i < self.attain_rows() => {
                    self.attain_sel = i;
                }
                _ => {}
            }
            return;
        }
        let Some(g) = self.grid.as_ref() else { return };
        let hit = &g.hit;
        if !hit.rows.contains(pos) {
            return;
        }
        // The table's rows start with the header separator line at index 0.
        let line = hit.offset + (y - hit.rows.y) as usize;
        let Some(di) = line.checked_sub(1) else { return };
        if di >= g.order.len() {
            return;
        }
        let Some(&(_, _, col)) = hit.cols.iter().find(|(x0, x1, _)| x >= *x0 && x < *x1) else {
            return;
        };
        let entry = self.screen == Screen::Entry;
        let before = (g.row, g.col);
        if let Some(g) = self.grid.as_mut() {
            if entry {
                g.flush_cell_edit();
            }
            g.row = di;
            g.col = col.min(g.ncols().saturating_sub(1));
        }
        if entry && before != (di, col) {
            self.commit_cell(before.0, before.1);
        }
    }

    /// Clicking a modal list row selects it; clicking the selected row activates it.
    fn click_modal_row(&mut self, idx: usize) {
        let key = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
        let activate = match self.modal.as_mut() {
            Some(Modal::ExportMenu { sel, items, .. }) => {
                if idx >= items.len() {
                    return;
                }
                let was = *sel == idx;
                *sel = idx;
                was
            }
            Some(Modal::AckIdChoice { sel, .. }) => {
                if idx >= 4 {
                    return;
                }
                let was = *sel == idx;
                *sel = idx;
                was
            }
            Some(Modal::SectionList { sel, sections, .. }) => {
                if idx >= sections.len() {
                    return;
                }
                let was = *sel == idx;
                *sel = idx;
                was
            }
            Some(Modal::SubjectList { sel, subjects, .. }) => {
                if idx >= subjects.len() {
                    return;
                }
                let was = *sel == idx;
                *sel = idx;
                was
            }
            Some(Modal::ProjectGroupList { sel, groups, .. }) => {
                if idx >= groups.len() {
                    return;
                }
                let was = *sel == idx;
                *sel = idx;
                was
            }
            Some(Modal::ProfileList { sel, profiles, .. }) => {
                if idx >= profiles.len() {
                    return;
                }
                let was = *sel == idx;
                *sel = idx;
                was
            }
            Some(Modal::StudentList { sel, students, filter, .. }) => {
                let visible: Vec<usize> = student_matches(students, filter);
                if idx >= visible.len() {
                    return;
                }
                let was = *sel == idx;
                *sel = idx;
                was
            }
            Some(Modal::GroupAssign { sel, students, filter, .. }) => {
                let visible: Vec<usize> = student_matches(students, filter);
                if idx >= visible.len() {
                    return;
                }
                let was = *sel == idx;
                *sel = idx;
                was
            }
            Some(Modal::SectionResults { sel, rows, .. }) => {
                if idx >= rows.len() {
                    return;
                }
                let was = *sel == idx;
                *sel = idx;
                was
            }
            Some(Modal::ManageMenu { sel, .. }) => {
                if idx >= 6 {
                    return;
                }
                let was = *sel == idx;
                *sel = idx;
                was
            }
            Some(Modal::CommandPalette { sel, filtered, .. }) => {
                if idx >= filtered.len() {
                    return;
                }
                let was = *sel == idx;
                *sel = idx;
                was
            }
            Some(Modal::Ff876Identifiers { focus, .. }) => {
                if idx >= 2 {
                    return;
                }
                let was = *focus == idx;
                *focus = idx;
                was
            }
            Some(Modal::Help { scroll }) => {
                *scroll = scroll.saturating_add(idx);
                return;
            }
            _ => return,
        };
        if activate
            && matches!(
                self.modal,
                Some(Modal::ExportMenu { .. })
                    | Some(Modal::ManageMenu { .. })
                    | Some(Modal::AckIdChoice { .. })
                    | Some(Modal::CommandPalette { .. })
            )
        {
            self.on_key(key);
        }
    }

    fn run_action(&mut self, action: Action) {
        match action {
            Action::Quit => self.quit = true,
            Action::Delete(id) => {
                let gid = self.batch_hub.as_ref().map(|h| h.group.id);
                match db::delete(&self.conn, id) {
                    Ok(()) => {
                        self.undo_cache.remove(&id);
                        if let Some(gid) = gid {
                            if db::load_group(&self.conn, gid).ok().flatten().is_some() {
                                self.open_batch(gid);
                            } else {
                                self.open_list();
                            }
                        } else {
                            self.open_list();
                        }
                        self.set_status(format!("Deleted assessment #{id}."), true);
                    }
                    Err(e) => self.err(format!("Could not delete: {e}")),
                }
            }
            Action::DeleteGroup(gid) => match db::delete_group(&self.conn, gid) {
                Ok(()) => {
                    self.undo_cache.clear();
                    self.refresh_list();
                    self.set_status(format!("Deleted batch #{gid}."), true);
                }
                Err(e) => self.err(format!("Could not delete batch: {e}")),
            },
            Action::DeleteSection { group_id, batch_name, id } => {
                match db::delete_section(&self.conn, id) {
                    Ok(()) => {
                        if let Some(g) = self.grid.as_mut().filter(|g| g.group_id == Some(group_id)) {
                            g.reload_meta(&self.conn);
                        }
                        self.refresh_batch_hub(group_id);
                        self.open_section_list(group_id, batch_name);
                    }
                    Err(e) => self.err(format!("Could not delete section: {e}")),
                }
            }
            Action::DeleteProjectGroup { group_id, batch_name, number } => {
                match db::delete_project_group(&self.conn, group_id, &number) {
                    Ok(()) => {
                        if let Some(g) = self.grid.as_mut().filter(|g| g.group_id == Some(group_id)) {
                            g.reload_meta(&self.conn);
                        }
                        self.refresh_batch_hub(group_id);
                        self.open_project_group_list(group_id, batch_name);
                    }
                    Err(e) => self.err(format!("Could not delete project group: {e}")),
                }
            }
            Action::DeleteSubject { group_id, batch_name, id } => {
                match db::delete_subject(&self.conn, id) {
                    Ok(()) => {
                        self.refresh_batch_hub(group_id);
                        self.open_subject_list(group_id, batch_name);
                    }
                    Err(e) => self.err(format!("Could not delete subject: {e}")),
                }
            }
            Action::DeleteStudent { group_id, batch_name, roll } => {
                match db::remove_student(&self.conn, group_id, &roll) {
                    Ok(()) => {
                        self.refresh_batch_hub(group_id);
                        self.open_student_list(group_id, batch_name);
                    }
                    Err(e) => self.err(format!("Could not delete student: {e}")),
                }
            }
            Action::ApplyExamDetails { batch_id, group_id, return_to, name, subject, exam_type, date, from, to, section_ids } => {
                self.finish_exam_details(
                    batch_id,
                    group_id,
                    return_to,
                    &name,
                    &subject,
                    exam_type,
                    &date,
                    &from,
                    &to,
                    &section_ids,
                );
            }
        }
    }
}

