use crate::db;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use super::*;
impl App {
    // ---- batch list ----
    pub(super) fn open_list(&mut self) {
        self.refresh_list();
        self.screen = Screen::List;
    }

    pub(super) fn refresh_list(&mut self) {
        self.batches = db::list_groups(&self.conn).unwrap_or_default();
        let sel = self.list_state.selected().unwrap_or(0);
        self.list_state.select(if self.batches.is_empty() { None } else { Some(sel.min(self.batches.len() - 1)) });
    }

    pub(super) fn selected_batch(&self) -> Option<i64> {
        self.list_state.selected().and_then(|i| self.batches.get(i)).map(|b| b.id)
    }

    pub(super) fn key_list(&mut self, key: KeyEvent) {
        let n = self.batches.len();
        let sel = self.list_state.selected().unwrap_or(0);
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.open_menu(),
            KeyCode::Up | KeyCode::Char('k') if n > 0 => self.list_state.select(Some(sel.saturating_sub(1))),
            KeyCode::Down | KeyCode::Char('j') if n > 0 => self.list_state.select(Some((sel + 1).min(n - 1))),
            KeyCode::Home if n > 0 => self.list_state.select(Some(0)),
            KeyCode::End if n > 0 => self.list_state.select(Some(n - 1)),
            KeyCode::Char('g') if n > 0 => self.list_state.select(Some(0)),
            KeyCode::Char('G') if n > 0 => self.list_state.select(Some(n - 1)),
            KeyCode::PageUp if n > 0 => self.list_state.select(Some(sel.saturating_sub(10))),
            KeyCode::PageDown if n > 0 => self.list_state.select(Some((sel + 10).min(n - 1))),
            KeyCode::Enter => {
                if let Some(gid) = self.selected_batch() {
                    self.open_batch(gid);
                }
            }
            KeyCode::Char('i' | 'I') => {
                if let Some(gid) = self.selected_batch() {
                    self.modal = Some(Modal::ImportGroupInput(gid, String::new(), None));
                }
            }
            KeyCode::Char('/' | 'f' | 'F') => self.open_query(None, Screen::List),
            KeyCode::Char('c' | 'C') => {
                if let Some(gid) = self.selected_batch() {
                    self.open_consolidated(gid);
                }
            }
            KeyCode::Char('x' | 'X') => {
                if let Some(gid) = self.selected_batch() {
                    let bname = self
                        .batches
                        .iter()
                        .find(|b| b.id == gid)
                        .map(|b| b.name.clone())
                        .unwrap_or_else(|| format!("Batch #{gid}"));
                    self.modal = Some(Modal::ExportMenu {
                        title: format!(" Export · {bname} "),
                        items: vec![
                            ExportItem {
                                label: "Marks — CSV",
                                desc: ".csv",
                                action: ExportAction::GroupMarks { group_id: gid, typst: false },
                            },
                            ExportItem {
                                label: "Marks — Typst",
                                desc: ".typ (+ .pdf)",
                                action: ExportAction::GroupMarks { group_id: gid, typst: true },
                            },
                            ExportItem {
                                label: "VIT Form FF: 876",
                                desc: "ESE viewing sheet",
                                action: ExportAction::Ff876Form(gid),
                            },
                        ],
                        sel: 0,
                    });
                }
            }
            KeyCode::Char('d') => {
                if let Some(gid) = self.selected_batch() {
                    self.modal = Some(Modal::Confirm(
                        format!("Delete batch #{gid} and ALL its assessments/marks?"),
                        Action::DeleteGroup(gid),
                    ));
                }
            }
            _ => {}
        }
    }

    // ---- batch hub (assessments inside a batch) ----
    pub(super) fn open_batch(&mut self, group_id: i64) {
        match db::load_group(&self.conn, group_id) {
            Ok(Some((group, assessments))) => {
                let roster_count = db::load_group_students(&self.conn, group_id).map(|v| v.len()).unwrap_or(0);
                let prev_sel = self.batch_hub.as_ref().and_then(|h| h.table_state.selected()).unwrap_or(0);
                let sel = if assessments.is_empty() {
                    None
                } else {
                    Some(prev_sel.min(assessments.len() - 1))
                };
                self.batch_hub = Some(BatchHubState {
                    group,
                    assessments,
                    roster_count,
                    table_state: TableState::default().with_selected(sel),
                });
                self.screen = Screen::Batch;
            }
            Ok(None) => self.open_list(),
            Err(e) => self.err(format!("Could not load batch: {e}")),
        }
    }

    pub(super) fn key_batch(&mut self, key: KeyEvent) {
        let Some(hub) = self.batch_hub.as_mut() else {
            self.open_list();
            return;
        };
        let n = hub.assessments.len();
        let sel = hub.table_state.selected().unwrap_or(0);
        let group_id = hub.group.id;
        let selected_exam = hub.assessments.get(sel).cloned();
        let default_students = hub.group.students.max(1);
        let has_roster = hub.roster_count > 0;
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.batch_hub = None;
                self.open_list();
            }
            KeyCode::Up | KeyCode::Char('k') if n > 0 => hub.table_state.select(Some(sel.saturating_sub(1))),
            KeyCode::Down | KeyCode::Char('j') if n > 0 => hub.table_state.select(Some((sel + 1).min(n - 1))),
            KeyCode::Char('g') if n > 0 => hub.table_state.select(Some(0)),
            KeyCode::Char('G') if n > 0 => hub.table_state.select(Some(n - 1)),
            KeyCode::PageUp if n > 0 => hub.table_state.select(Some(sel.saturating_sub(10))),
            KeyCode::PageDown if n > 0 => hub.table_state.select(Some((sel + 10).min(n - 1))),
            KeyCode::Enter => {
                if let Some(a) = selected_exam {
                    self.view_sort = None;
                    self.open_view(a.id);
                }
            }
            KeyCode::Char('n' | 'N') => {
                self.modal = Some(Modal::AddAssessment {
                    group_id,
                    default_students,
                    has_roster,
                    fields: [String::new(), "5".into(), String::new(), String::new(), String::new()],
                    focus: 0,
                    error: None,
                });
            }
            KeyCode::Char('m' | 'M') => {
                if let Some(a) = selected_exam {
                    self.open_max_modal_for(&a);
                }
            }
            KeyCode::Char('c' | 'C') => self.open_consolidated(group_id),
            KeyCode::Char('a' | 'A') => self.open_batch_attainment(group_id, Screen::Batch),
            KeyCode::Char('w' | 'W') => {
                if let Some(a) = selected_exam {
                    let initial = a.weight_marks.map(db::fmt).unwrap_or_default();
                    self.modal = Some(Modal::WeightInput(a.id, initial, None));
                }
            }
            KeyCode::Char('e' | 'E' | 'r' | 'R') => {
                if let Some(a) = selected_exam {
                    self.modal = Some(Modal::RenameAssessment(a.id, a.exam_name.clone(), None));
                }
            }
            KeyCode::Char('i' | 'I') => {
                self.modal = Some(Modal::ImportGroupInput(group_id, String::new(), None));
            }
            KeyCode::Char('x' | 'X') => {
                let mut items = Vec::new();
                if let Some(a) = selected_exam {
                    items.push(ExportItem {
                        label: "Selected Assessment — CSV",
                        desc: ".csv",
                        action: ExportAction::Assessment { id: a.id, order: None, typst: false },
                    });
                    items.push(ExportItem {
                        label: "Selected Assessment — Typst",
                        desc: ".typ (+ .pdf)",
                        action: ExportAction::Assessment { id: a.id, order: None, typst: true },
                    });
                }
                items.extend([
                    ExportItem {
                        label: "Consolidated Marks — CSV",
                        desc: ".csv",
                        action: ExportAction::Consolidated { group_id, typst: false },
                    },
                    ExportItem {
                        label: "Consolidated Marks — Typst",
                        desc: ".typ (+ .pdf)",
                        action: ExportAction::Consolidated { group_id, typst: true },
                    },
                    ExportItem {
                        label: "Combined CO Attainment — CSV",
                        desc: ".csv",
                        action: ExportAction::CombinedCo { group_id, typst: false },
                    },
                    ExportItem {
                        label: "Combined CO Attainment — Typst",
                        desc: ".typ (+ .pdf)",
                        action: ExportAction::CombinedCo { group_id, typst: true },
                    },
                    ExportItem {
                        label: "VIT Form FF: 876",
                        desc: "ESE viewing sheet",
                        action: ExportAction::Ff876Form(group_id),
                    },
                ]);
                let bname = self
                    .batch_hub
                    .as_ref()
                    .map(|h| h.group.name.clone())
                    .unwrap_or_else(|| format!("Batch #{group_id}"));
                self.modal = Some(Modal::ExportMenu {
                    title: format!(" Export · {bname} "),
                    items,
                    sel: 0,
                });
            }
            KeyCode::Char('d') => {
                if let Some(a) = selected_exam {
                    self.modal = Some(Modal::Confirm(
                        format!("Delete assessment \"{}\" (#{})?", a.exam_name, a.id),
                        Action::Delete(a.id),
                    ));
                }
            }
            _ => {}
        }
    }

    // ---- consolidated batch sheet ----
    pub(super) fn open_consolidated(&mut self, group_id: i64) {
        match ConsolidatedState::build(&self.conn, group_id) {
            Ok(Some(cs)) => {
                self.consolidated = Some(cs);
                self.screen = Screen::Consolidated;
            }
            Ok(None) => self.open_list(),
            Err(e) => self.err(format!("Could not load consolidated marks: {e}")),
        }
    }

    pub(super) fn key_consolidated(&mut self, key: KeyEvent) {
        let Some(cs) = self.consolidated.as_mut() else {
            self.open_list();
            return;
        };
        let n = cs.order.len();
        let gid = cs.group.id;
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.open_batch(gid),
            KeyCode::Up | KeyCode::Char('k') if n > 0 => {
                cs.row = cs.row.saturating_sub(1);
                cs.table_state.select(Some(cs.row));
            }
            KeyCode::Down | KeyCode::Char('j') if n > 0 => {
                cs.row = (cs.row + 1).min(n - 1);
                cs.table_state.select(Some(cs.row));
            }
            KeyCode::PageUp if n > 0 => {
                cs.row = cs.row.saturating_sub(10);
                cs.table_state.select(Some(cs.row));
            }
            KeyCode::PageDown if n > 0 => {
                cs.row = (cs.row + 10).min(n - 1);
                cs.table_state.select(Some(cs.row));
            }
            KeyCode::Char('g') | KeyCode::Home if n > 0 => {
                cs.row = 0;
                cs.table_state.select(Some(0));
            }
            KeyCode::Char('G') | KeyCode::End if n > 0 => {
                cs.row = n - 1;
                cs.table_state.select(Some(n - 1));
            }
            KeyCode::Left | KeyCode::Char('h') => cs.col_off = cs.col_off.saturating_sub(1),
            KeyCode::Right | KeyCode::Char('l') => {
                if !cs.assessments.is_empty() {
                    cs.col_off = (cs.col_off + 1).min(cs.assessments.len() - 1);
                }
            }
            KeyCode::Char('r' | 'R') => {
                let next = SortOrder::cycle(cs.sort, SortField::Roll);
                cs.apply_sort(next);
            }
            KeyCode::Char('t' | 'T') => {
                let next = SortOrder::cycle(cs.sort, SortField::Total);
                cs.apply_sort(next);
            }
            KeyCode::Char('p' | 'P') => {
                let initial = cs.group.pass_marks.map(db::fmt).unwrap_or_default();
                self.modal = Some(Modal::PassInput(initial, None));
            }
            KeyCode::Char('a' | 'A') => self.open_batch_attainment(gid, Screen::Consolidated),
            KeyCode::Char('v' | 'V') => self.open_stats(StatsSource::Consolidated),
            KeyCode::Char('x' | 'X') => {
                let bname = cs.group.name.clone();
                self.modal = Some(Modal::ExportMenu {
                    title: format!(" Export · {bname} "),
                    items: vec![
                        ExportItem {
                            label: "Consolidated Marks — CSV",
                            desc: ".csv",
                            action: ExportAction::Consolidated { group_id: gid, typst: false },
                        },
                        ExportItem {
                            label: "Consolidated Marks — Typst",
                            desc: ".typ (+ .pdf)",
                            action: ExportAction::Consolidated { group_id: gid, typst: true },
                        },
                        ExportItem {
                            label: "Combined CO Attainment — CSV",
                            desc: ".csv",
                            action: ExportAction::CombinedCo { group_id: gid, typst: false },
                        },
                        ExportItem {
                            label: "Combined CO Attainment — Typst",
                            desc: ".typ (+ .pdf)",
                            action: ExportAction::CombinedCo { group_id: gid, typst: true },
                        },
                        ExportItem {
                            label: "VIT Form FF: 876",
                            desc: "ESE viewing sheet",
                            action: ExportAction::Ff876Form(gid),
                        },
                    ],
                    sel: 0,
                });
            }
            _ => {}
        }
    }

    // ---- batch view ----
    pub(super) fn open_view(&mut self, id: i64) {
        match db::load(&self.conn, id) {
            Ok(Some((info, rows))) => {
                let roster = db::load_students(&self.conn, id).unwrap_or_default();
                let mut g = Grid::from_rows(&info, &rows, roster);
                if self.view_sort.is_some() {
                    g.apply_sort(self.view_sort);
                }
                self.grid = Some(g);
                self.screen = Screen::View;
            }
            Ok(None) => self.err("That batch no longer exists.".into()),
            Err(e) => self.err(format!("Could not load batch: {e}")),
        }
    }

    pub(super) fn key_import_modal(&mut self, key: KeyEvent, id: i64, is_group: bool, mut buf: String, _err: Option<String>) {
        let wrap = |b: String, e: Option<String>| {
            if is_group {
                Modal::ImportGroupInput(id, b, e)
            } else {
                Modal::ImportInput(id, b, e)
            }
        };
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Backspace => {
                buf.pop();
                self.modal = Some(wrap(buf, None));
            }
            KeyCode::Delete => {
                buf.clear();
                self.modal = Some(wrap(buf, None));
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) && !c.is_control() && buf.chars().count() < 240 => {
                buf.push(c);
                self.modal = Some(wrap(buf, None));
            }
            KeyCode::Enter => match db::parse_students_csv(&buf) {
                Ok(students) => {
                    let res = if is_group {
                        db::import_group_students(&self.conn, id, &students)
                    } else {
                        db::import_students(&self.conn, id, &students)
                    };
                    match res {
                        Ok(prefilled) => {
                            let count = students.len();
                            if self.screen == Screen::View && !is_group {
                                self.open_view(id);
                            } else if self.screen == Screen::Batch && is_group {
                                self.open_batch(id);
                            } else if self.screen == Screen::List {
                                self.refresh_list();
                            }
                            let note = if prefilled {
                                format!("Imported {count} students (roll numbers pre-filled).")
                            } else {
                                format!("Imported {count} shared students for batch.")
                            };
                            self.status = Some((note, true));
                        }
                        Err(e) => self.err(format!("Could not save students: {e}")),
                    }
                }
                Err(msg) => {
                    self.modal = Some(wrap(buf, Some(msg)));
                }
            },
            _ => self.modal = Some(wrap(buf, None)),
        }
    }

    pub(super) fn toggle_view_sort(&mut self, field: SortField) {
        let Some(g) = self.grid.as_mut() else { return };
        let next = SortOrder::cycle(g.sort, field);
        g.apply_sort(next);
        self.view_sort = next;
    }

    pub(super) fn open_pass_modal(&mut self) {
        let initial = if self.screen == Screen::Consolidated {
            self.consolidated
                .as_ref()
                .and_then(|c| c.group.pass_marks)
                .map(db::fmt)
                .unwrap_or_default()
        } else {
            self.grid
                .as_ref()
                .and_then(|g| g.pass_marks)
                .map(db::fmt)
                .unwrap_or_default()
        };
        self.modal = Some(Modal::PassInput(initial, None));
    }

    pub(super) fn key_pass_modal(&mut self, key: KeyEvent, mut buf: String, _err: Option<String>) {
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Backspace => {
                buf.pop();
                self.modal = Some(Modal::PassInput(buf, None));
            }
            KeyCode::Delete => {
                buf.clear();
                self.modal = Some(Modal::PassInput(buf, None));
            }
            KeyCode::Char(c)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && buf.len() < 8
                    && (c.is_ascii_digit() || (c == '.' && !buf.contains('.'))) =>
            {
                buf.push(c);
                self.modal = Some(Modal::PassInput(buf, None));
            }
            KeyCode::Enter => {
                let raw = buf.trim();
                let parsed = if raw.is_empty() {
                    Ok(None)
                } else {
                    match raw.parse::<f64>() {
                        Ok(v) if v >= 0.0 && v.is_finite() => Ok(Some(v)),
                        _ => Err(()),
                    }
                };
                match parsed {
                    Ok(val) => {
                        if self.screen == Screen::Consolidated {
                            if let Some(cs) = self.consolidated.as_mut() {
                                if let Err(e) = db::set_group_pass_marks(&self.conn, cs.group.id, val) {
                                    return self.err(format!("Could not save to the database: {e}"));
                                }
                                cs.group.pass_marks = val;
                            }
                        } else if let Some(g) = self.grid.as_mut() {
                            if let Some(id) = g.id {
                                if let Err(e) = db::set_pass_marks(&self.conn, id, val) {
                                    return self.err(format!("Could not save to the database: {e}"));
                                }
                            }
                            g.pass_marks = val;
                        }
                        self.status = Some((
                            match val {
                                Some(v) => format!("Highlight threshold set: total < {} shown in red.", db::fmt(v)),
                                None => "Cleared passing threshold.".into(),
                            },
                            true,
                        ));
                    }
                    Err(()) => {
                        self.modal = Some(Modal::PassInput(
                            buf,
                            Some("Enter a non-negative number (or leave blank to clear).".into()),
                        ));
                    }
                }
            }
            _ => self.modal = Some(Modal::PassInput(buf, None)),
        }
    }

    pub(super) fn switch_sibling_assessment(&mut self, step: isize) {
        let Some(g) = self.grid.as_ref() else { return };
        let (Some(id), Some(gid)) = (g.id, g.group_id) else { return };
        let Ok(Some((_, assessments))) = db::load_group(&self.conn, gid) else { return };
        if assessments.len() <= 1 {
            return;
        }
        let Some(pos) = assessments.iter().position(|a| a.id == id) else { return };
        let next_pos = ((pos as isize + step).rem_euclid(assessments.len() as isize)) as usize;
        self.open_view(assessments[next_pos].id);
    }

    pub(super) fn key_view(&mut self, key: KeyEvent) {
        let Some(g) = self.grid.as_mut() else { return };
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                let gid = g.group_id;
                self.grid = None;
                self.view_sort = None;
                if let Some(gid) = gid {
                    if db::load_group(&self.conn, gid).ok().flatten().is_some() {
                        self.open_batch(gid);
                        return;
                    }
                }
                self.open_list();
            }
            KeyCode::Char('[') => self.switch_sibling_assessment(-1),
            KeyCode::Char(']') => self.switch_sibling_assessment(1),
            KeyCode::Up | KeyCode::Char('k') => g.row = g.row.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => g.row = (g.row + 1).min(g.order.len().saturating_sub(1)),
            KeyCode::Left | KeyCode::Char('h') => g.col = g.col.saturating_sub(1),
            KeyCode::Right | KeyCode::Char('l') => g.col = (g.col + 1).min(g.ncols() - 1),
            KeyCode::Char('g') => g.row = 0,
            KeyCode::Char('G') => g.row = g.order.len().saturating_sub(1),
            KeyCode::PageUp => g.row = g.row.saturating_sub(g.page),
            KeyCode::PageDown => g.row = (g.row + g.page).min(g.order.len().saturating_sub(1)),
            KeyCode::Home => g.col = 0,
            KeyCode::End => g.col = g.ncols() - 1,
            KeyCode::Char('r' | 'R') => self.toggle_view_sort(SortField::Roll),
            KeyCode::Char('t' | 'T') => self.toggle_view_sort(SortField::Total),
            KeyCode::Char('p' | 'P') => self.open_pass_modal(),
            KeyCode::Char('m' | 'M') => self.open_max_modal(),
            KeyCode::Char('c' | 'C') => self.open_co_modal(),
            KeyCode::Char('w' | 'W') => {
                if let Some(id) = g.id {
                    let initial = g.weight_marks.map(db::fmt).unwrap_or_default();
                    self.modal = Some(Modal::WeightInput(id, initial, None));
                }
            }
            KeyCode::Char('a' | 'A') => {
                self.attain_sel = 0;
                self.attain_mode = AttainMode::Assessment;
                self.screen = Screen::Attainment;
            }
            KeyCode::Char('v' | 'V') => self.open_stats(StatsSource::Assessment),
            KeyCode::Char('i' | 'I') => {
                if let Some(id) = g.id {
                    self.modal = Some(Modal::ImportInput(id, String::new(), None));
                }
            }
            KeyCode::Char('/' | 'f' | 'F') => {
                let id = g.id;
                self.open_query(id, Screen::View);
            }
            KeyCode::Enter | KeyCode::Char('s' | 'S') => self.open_student_from_view(),
            KeyCode::Char('e') => {
                g.apply_sort(None);
                self.screen = Screen::Entry;
            }
            KeyCode::Char('x' | 'X') => {
                if let Some(id) = g.id {
                    let order = g.sort.map(|_| g.order.clone());
                    let mut items = vec![
                        ExportItem {
                            label: "Assessment Marks — CSV",
                            desc: ".csv",
                            action: ExportAction::Assessment { id, order: order.clone(), typst: false },
                        },
                        ExportItem {
                            label: "Assessment Marks — Typst",
                            desc: ".typ (+ .pdf)",
                            action: ExportAction::Assessment { id, order, typst: true },
                        },
                    ];
                    if let Some(gid) = g.group_id {
                        items.push(ExportItem {
                            label: "VIT Form FF: 876",
                            desc: "ESE viewing sheet",
                            action: ExportAction::Ff876Form(gid),
                        });
                    }
                    let title = format!(" Export · {} · {} ", g.name, g.exam_name);
                    self.modal = Some(Modal::ExportMenu { title, items, sel: 0 });
                }
            }
            _ => {}
        }
    }
}
