use crate::db;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use super::*;
impl App {
    // ---- batch list ----
    pub(crate) fn open_list(&mut self) {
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
                                action: ExportAction::GroupMarks { group_id: gid, format: ExportFormat::Csv },
                            },
                            ExportItem {
                                label: "Marks — Typst",
                                desc: ".typ (+ .pdf)",
                                action: ExportAction::GroupMarks { group_id: gid, format: ExportFormat::Typst },
                            },
                            ExportItem {
                                label: "Marks — JSON",
                                desc: ".json",
                                action: ExportAction::GroupMarks { group_id: gid, format: ExportFormat::Json },
                            },
                            ExportItem {
                                label: "Marks — Excel",
                                desc: ".xlsx",
                                action: ExportAction::GroupMarks { group_id: gid, format: ExportFormat::Xlsx },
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
    pub(crate) fn open_batch(&mut self, group_id: i64) {
        match db::load_group(&self.conn, group_id) {
            Ok(Some((group, assessments))) => {
                let roster_count = db::load_group_students(&self.conn, group_id).map(|v| v.len()).unwrap_or(0);
                let section_count = db::load_sections(&self.conn, group_id).map(|v| v.len()).unwrap_or(0);
                let project_group_count = db::load_project_groups(&self.conn, group_id).map(|v| v.len()).unwrap_or(0);
                let prev_sel = self.batch_hub.as_ref().map(|h| h.selected).unwrap_or(0);
                let selected = if assessments.is_empty() {
                    0
                } else {
                    prev_sel.min(assessments.len() - 1)
                };
                self.batch_hub = Some(BatchHubState {
                    group,
                    assessments,
                    roster_count,
                    section_count,
                    project_group_count,
                    selected,
                    table_state: TableState::default(),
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
        let sel = if n == 0 { 0 } else { hub.selected.min(n - 1) };
        hub.selected = sel;
        let group_id = hub.group.id;
        let selected_exam = hub.assessments.get(sel).cloned();
        let default_students = hub.group.students.max(1);
        let has_roster = hub.roster_count > 0;
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.batch_hub = None;
                self.open_list();
            }
            KeyCode::Up | KeyCode::Char('k') if n > 0 => hub.move_selection(-1),
            KeyCode::Down | KeyCode::Char('j') if n > 0 => hub.move_selection(1),
            KeyCode::Char('g') if n > 0 => hub.select_first(),
            KeyCode::Char('G') if n > 0 => hub.select_last(),
            KeyCode::PageUp if n > 0 => hub.move_selection(-10),
            KeyCode::PageDown if n > 0 => hub.move_selection(10),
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
                    fields: [
                        String::new(),
                        String::new(),
                        "Theory".into(),
                        "5".into(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                    ],
                    focus: 0,
                    error: None,
                });
            }
            KeyCode::Char('c' | 'C') => self.open_consolidated(group_id),
            KeyCode::Char('a' | 'A') => self.open_batch_attainment(group_id, Screen::Batch),
            KeyCode::Char('r' | 'R') => {
                let name = self
                    .batch_hub
                    .as_ref()
                    .map(|h| h.group.name.clone())
                    .unwrap_or_default();
                self.open_section_results(group_id, name);
            }
            KeyCode::Char('u' | 'U') => {
                let name = self
                    .batch_hub
                    .as_ref()
                    .map(|h| h.group.name.clone())
                    .unwrap_or_default();
                self.open_manage_menu(group_id, name);
            }
            KeyCode::Char('x' | 'X') => {
                let mut items = Vec::new();
                if let Some(a) = selected_exam {
                    items.push(ExportItem {
                        label: "Selected Assessment — CSV",
                        desc: ".csv",
                        action: ExportAction::Assessment { id: a.id, order: None, format: ExportFormat::Csv },
                    });
                    items.push(ExportItem {
                        label: "Selected Assessment — Typst",
                        desc: ".typ (+ .pdf)",
                        action: ExportAction::Assessment { id: a.id, order: None, format: ExportFormat::Typst },
                    });
                    items.push(ExportItem {
                        label: "Selected Assessment — JSON",
                        desc: ".json",
                        action: ExportAction::Assessment { id: a.id, order: None, format: ExportFormat::Json },
                    });
                    items.push(ExportItem {
                        label: "Selected Assessment — Excel",
                        desc: ".xlsx",
                        action: ExportAction::Assessment { id: a.id, order: None, format: ExportFormat::Xlsx },
                    });
                    items.push(ExportItem {
                        label: "All Student Marksheets",
                        desc: "one Typst doc (+ .pdf)",
                        action: ExportAction::AllMarksheets { id: a.id },
                    });
                }
                items.extend([
                    ExportItem {
                        label: "Consolidated Marks — CSV",
                        desc: ".csv",
                        action: ExportAction::Consolidated { group_id, format: ExportFormat::Csv },
                    },
                    ExportItem {
                        label: "Consolidated Marks — Typst",
                        desc: ".typ (+ .pdf)",
                        action: ExportAction::Consolidated { group_id, format: ExportFormat::Typst },
                    },
                    ExportItem {
                        label: "Consolidated Marks — JSON",
                        desc: ".json",
                        action: ExportAction::Consolidated { group_id, format: ExportFormat::Json },
                    },
                    ExportItem {
                        label: "Consolidated Marks — Excel",
                        desc: ".xlsx",
                        action: ExportAction::Consolidated { group_id, format: ExportFormat::Xlsx },
                    },
                    ExportItem {
                        label: "Combined CO Attainment — CSV",
                        desc: ".csv",
                        action: ExportAction::CombinedCo { group_id, format: ExportFormat::Csv },
                    },
                    ExportItem {
                        label: "Combined CO Attainment — Typst",
                        desc: ".typ (+ .pdf)",
                        action: ExportAction::CombinedCo { group_id, format: ExportFormat::Typst },
                    },
                    ExportItem {
                        label: "Section Results — CSV",
                        desc: "avg, pass rate, CO attainment",
                        action: ExportAction::SectionResults { group_id, format: ExportFormat::Csv },
                    },
                    ExportItem {
                        label: "Section Results — JSON",
                        desc: ".json",
                        action: ExportAction::SectionResults { group_id, format: ExportFormat::Json },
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
    pub(crate) fn open_consolidated(&mut self, group_id: i64) {
        self.open_consolidated_filtered(group_id, None);
    }

    pub(super) fn open_consolidated_filtered(&mut self, group_id: i64, subject_filter: Option<i64>) {
        match ConsolidatedState::build_filtered(&self.conn, group_id, subject_filter) {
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
            KeyCode::Char('f' | 'F') => {
                let gid = cs.group.id;
                let cur = cs.subject_filter;
                let subjects = db::load_subjects(&self.conn, gid).unwrap_or_default();
                if subjects.is_empty() {
                    self.status = Some((
                        "No subjects defined for this batch (press u in the Batch Hub).".into(),
                        false,
                    ));
                } else {
                    let mut options: Vec<Option<i64>> = vec![None];
                    options.extend(subjects.iter().map(|s| Some(s.id)));
                    let pos = options.iter().position(|o| *o == cur).unwrap_or(0);
                    self.open_consolidated_filtered(gid, options[(pos + 1) % options.len()]);
                }
            }
            KeyCode::Char('a' | 'A') => self.open_batch_attainment(gid, Screen::Consolidated),
            KeyCode::Char('v' | 'V') => self.open_stats(StatsSource::Consolidated),
            KeyCode::Char('e' | 'E') => {
                let name = cs.group.name.clone();
                if let Ok(pid) = db::profile_id_for_group(&self.conn, gid) {
                    self.open_profile_editor(gid, name, Some(pid));
                }
            }
            KeyCode::Char('x' | 'X') => {
                let bname = cs.group.name.clone();
                self.modal = Some(Modal::ExportMenu {
                    title: format!(" Export · {bname} "),
                    items: vec![
                        ExportItem {
                            label: "Consolidated Marks — CSV",
                            desc: ".csv",
                            action: ExportAction::Consolidated { group_id: gid, format: ExportFormat::Csv },
                        },
                        ExportItem {
                            label: "Consolidated Marks — Typst",
                            desc: ".typ (+ .pdf)",
                            action: ExportAction::Consolidated { group_id: gid, format: ExportFormat::Typst },
                        },
                        ExportItem {
                            label: "Consolidated Marks — JSON",
                            desc: ".json",
                            action: ExportAction::Consolidated { group_id: gid, format: ExportFormat::Json },
                        },
                        ExportItem {
                            label: "Consolidated Marks — Excel",
                            desc: ".xlsx",
                            action: ExportAction::Consolidated { group_id: gid, format: ExportFormat::Xlsx },
                        },
                        ExportItem {
                            label: "Combined CO Attainment — CSV",
                            desc: ".csv",
                            action: ExportAction::CombinedCo { group_id: gid, format: ExportFormat::Csv },
                        },
                        ExportItem {
                            label: "Combined CO Attainment — Typst",
                            desc: ".typ (+ .pdf)",
                            action: ExportAction::CombinedCo { group_id: gid, format: ExportFormat::Typst },
                        },
                        ExportItem {
                            label: "Section Results — JSON",
                            desc: "per section & project group",
                            action: ExportAction::SectionResults { group_id: gid, format: ExportFormat::Json },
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
    pub(crate) fn open_view(&mut self, id: i64) {
        match Grid::load(&self.conn, id) {
            Ok(Some(mut g)) => {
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
            KeyCode::Char(',') => {
                g.jump_section(-1);
            }
            KeyCode::Char('.') => {
                g.jump_section(1);
            }
            KeyCode::Char('r' | 'R') => self.toggle_view_sort(SortField::Roll),
            KeyCode::Char('t' | 'T') => self.toggle_view_sort(SortField::Total),
            KeyCode::Char('p' | 'P') => self.open_exam_settings(2),
            KeyCode::Char('m' | 'M') => self.open_exam_settings(0),
            KeyCode::Char('c' | 'C') => self.open_exam_settings(3),
            KeyCode::Char('w' | 'W') => self.open_exam_settings(1),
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
            KeyCode::Enter => {
                g.apply_sort(None);
                self.screen = Screen::Entry;
            }
            KeyCode::Char('s' | 'S') => self.open_student_from_view(),
            KeyCode::Char('e') => self.open_details_inline(),
            KeyCode::Char('x' | 'X') => {
                if let Some(id) = g.id {
                    let order = g.sort.map(|_| g.order.clone());
                    let mut items = vec![
                        ExportItem {
                            label: "Assessment Marks — CSV",
                            desc: ".csv",
                            action: ExportAction::Assessment { id, order: order.clone(), format: ExportFormat::Csv },
                        },
                        ExportItem {
                            label: "Assessment Marks — Typst",
                            desc: ".typ (+ .pdf)",
                            action: ExportAction::Assessment { id, order: order.clone(), format: ExportFormat::Typst },
                        },
                        ExportItem {
                            label: "Assessment Marks — JSON",
                            desc: ".json",
                            action: ExportAction::Assessment { id, order: order.clone(), format: ExportFormat::Json },
                        },
                        ExportItem {
                            label: "Assessment Marks — Excel",
                            desc: ".xlsx",
                            action: ExportAction::Assessment { id, order, format: ExportFormat::Xlsx },
                        },
                        ExportItem {
                            label: "All Student Marksheets",
                            desc: "one Typst doc (+ .pdf)",
                            action: ExportAction::AllMarksheets { id },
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

    // ---- section / project group results ----

    pub(super) fn open_section_results(&mut self, group_id: i64, batch_name: String) {
        match compute_section_results(&self.conn, group_id) {
            Ok(rows) => {
                self.modal = Some(Modal::SectionResults { group_id, batch_name, rows, sel: 0 })
            }
            Err(e) => self.err(format!("Could not compute section results: {e}")),
        }
    }

    pub(super) fn key_section_results(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        rows: Vec<SectionResultRow>,
        sel: usize,
    ) {
        let n = rows.len();
        let sel = if n == 0 { 0 } else { sel.min(n - 1) };
        let reopen = |this: &mut Self, sel: usize| {
            this.modal = Some(Modal::SectionResults {
                group_id,
                batch_name: batch_name.clone(),
                rows: rows.clone(),
                sel,
            });
        };
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Up | KeyCode::Char('k') if n > 0 => reopen(self, sel.saturating_sub(1)),
            KeyCode::Down | KeyCode::Char('j') if n > 0 => reopen(self, (sel + 1).min(n - 1)),
            KeyCode::Char('x' | 'X') => {
                self.modal = Some(Modal::ExportMenu {
                    title: " Export Section Results ".into(),
                    items: vec![
                        ExportItem {
                            label: "Section Results — CSV",
                            desc: ".csv",
                            action: ExportAction::SectionResults { group_id, format: ExportFormat::Csv },
                        },
                        ExportItem {
                            label: "Section Results — JSON",
                            desc: ".json",
                            action: ExportAction::SectionResults { group_id, format: ExportFormat::Json },
                        },
                        ExportItem {
                            label: "Section Results — Excel",
                            desc: ".xlsx",
                            action: ExportAction::SectionResults { group_id, format: ExportFormat::Xlsx },
                        },
                        ExportItem {
                            label: "Section Results — Typst",
                            desc: ".typ (+ .pdf)",
                            action: ExportAction::SectionResults { group_id, format: ExportFormat::Typst },
                        },
                    ],
                    sel: 0,
                });
            }
            KeyCode::Char('e' | 'E') => {
                if let Ok(pid) = db::profile_id_for_group(&self.conn, group_id) {
                    self.open_profile_editor(group_id, batch_name, Some(pid));
                }
            }
            _ => reopen(self, sel),
        }
    }
}
