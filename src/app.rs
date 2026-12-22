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
pub use model::{Action, DetailsEdit, ExamSettingsState, ExportAction, ExportFormat, ExportItem, Modal, PaletteCommand, Screen, Setup, StatsSource, UndoOp, ABSENT};
pub use query::{QuerySort, QueryState, StudentViewState};
pub use sort::{SortDir, SortField, SortOrder};

use crate::db::{self, BatchGroupInfo};
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::widgets::TableState;
use rusqlite::Connection;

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
}

impl App {
    pub fn new(conn: Connection) -> Self {
        let batches = db::list_groups(&conn).unwrap_or_default();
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
                Modal::StudentList { group_id, batch_name, students, sel } => {
                    self.key_student_list(key, group_id, batch_name, students, sel)
                }
                Modal::StudentInput { group_id, batch_name, edit_roll, fields, focus, error } => {
                    self.key_student_input(key, group_id, batch_name, edit_roll, fields, focus, error)
                }
                Modal::CommandPalette { input, sel, commands, filtered } => {
                    self.key_palette(key, input, sel, commands, filtered)
                }
                Modal::GroupAssign { group_id, batch_name, group_number, students, current, marked, sel } => {
                    self.key_group_assign(key, group_id, batch_name, group_number, students, current, marked, sel)
                }
                Modal::GroupMark { group_number, question, value, error } => {
                    self.key_group_mark(key, group_number, question, value, error)
                }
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
        if self.palette_trigger(key.code) {
            self.open_palette();
            return;
        }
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
                Modal::ProjectGroupList { sel, groups, .. } => *sel = step(*sel, delta, groups.len()),
                Modal::ProfileList { sel, profiles, .. } => *sel = step(*sel, delta, profiles.len()),
                Modal::SectionResults { sel, rows, .. } => *sel = step(*sel, delta, rows.len()),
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

    fn click_at(&mut self, x: u16, y: u16) {
        if self.modal.is_some() || !matches!(self.screen, Screen::View | Screen::Entry) {
            return;
        }
        let Some(g) = self.grid.as_ref() else { return };
        let hit = &g.hit;
        if !hit.rows.contains((x, y).into()) {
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

    fn run_action(&mut self, action: Action) {        match action {
            Action::Delete(id) => {
                let gid = self.batch_hub.as_ref().map(|h| h.group.id);
                match db::delete(&self.conn, id) {
                    Ok(()) => {
                        if let Some(gid) = gid {
                            if db::load_group(&self.conn, gid).ok().flatten().is_some() {
                                self.open_batch(gid);
                            } else {
                                self.open_list();
                            }
                        } else {
                            self.open_list();
                        }
                        self.status = Some((format!("Deleted assessment #{id}."), true));
                    }
                    Err(e) => self.err(format!("Could not delete: {e}")),
                }
            }
            Action::DeleteGroup(gid) => match db::delete_group(&self.conn, gid) {
                Ok(()) => {
                    self.refresh_list();
                    self.status = Some((format!("Deleted batch #{gid}."), true));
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

