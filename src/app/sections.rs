use crate::db;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::collections::HashSet;
use super::*;

impl App {
    // ---- sections (roll ranges inside a batch) ----

    /// Refreshes the Batch Hub (counts) after sections or groups change.
    pub(super) fn refresh_batch_hub(&mut self, group_id: i64) {
        if self.screen == Screen::Batch && self.batch_hub.as_ref().is_some_and(|h| h.group.id == group_id) {
            self.open_batch(group_id);
        }
    }

    // ---- one "manage" menu for batch-wide setup ----

    pub(super) fn open_manage_menu(&mut self, group_id: i64, batch_name: String) {
        self.modal = Some(Modal::ManageMenu { group_id, batch_name, sel: 0 });
    }

    pub(super) fn key_manage_menu(&mut self, key: KeyEvent, group_id: i64, batch_name: String, sel: usize) {
        const N: usize = 6;
        let sel = sel.min(N - 1);
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Up | KeyCode::Char('k') => {
                self.modal = Some(Modal::ManageMenu { group_id, batch_name, sel: sel.saturating_sub(1) });
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.modal = Some(Modal::ManageMenu { group_id, batch_name, sel: (sel + 1).min(N - 1) });
            }
            KeyCode::Char(c @ '1'..='6') => {
                self.open_manage_item(group_id, batch_name, (c as usize) - ('1' as usize));
            }
            KeyCode::Enter => self.open_manage_item(group_id, batch_name, sel),
            _ => {
                self.modal = Some(Modal::ManageMenu { group_id, batch_name, sel });
            }
        }
    }

    fn open_manage_item(&mut self, group_id: i64, batch_name: String, idx: usize) {
        match idx {
            0 => self.modal = Some(Modal::ImportGroupInput(group_id, String::new(), None)),
            1 => self.open_section_list(group_id, batch_name),
            2 => self.open_subject_list(group_id, batch_name),
            3 => self.open_project_group_list(group_id, batch_name),
            4 => self.open_student_list(group_id, batch_name),
            _ => self.open_profile_list(group_id, batch_name),
        }
    }

    pub(super) fn open_section_list(&mut self, group_id: i64, batch_name: String) {
        let sections = db::load_sections(&self.conn, group_id).unwrap_or_default();
        let (counts, overlaps) = self.section_stats(group_id, &sections);
        self.modal = Some(Modal::SectionList { group_id, batch_name, sections, counts, overlaps, sel: 0 });
    }

    /// Student counts per section, and how many of them fall in more than one range.
    fn section_stats(&self, group_id: i64, sections: &[db::Section]) -> (Vec<usize>, Vec<usize>) {
        let rolls = db::load_group_rolls(&self.conn, group_id).unwrap_or_default();
        let mut counts = vec![0usize; sections.len()];
        let mut overlaps = vec![0usize; sections.len()];
        for roll in &rolls {
            let hits: Vec<usize> = sections
                .iter()
                .enumerate()
                .filter(|(_, s)| s.contains(roll))
                .map(|(i, _)| i)
                .collect();
            for &i in &hits {
                counts[i] += 1;
            }
            if hits.len() > 1 {
                for &i in &hits {
                    overlaps[i] += 1;
                }
            }
        }
        (counts, overlaps)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn key_section_list(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        sections: Vec<db::Section>,
        counts: Vec<usize>,
        overlaps: Vec<usize>,
        sel: usize,
    ) {
        let n = sections.len();
        let sel = if n == 0 { 0 } else { sel.min(n - 1) };
        let reopen = |this: &mut Self, sel: usize| {
            this.modal = Some(Modal::SectionList {
                group_id,
                batch_name: batch_name.clone(),
                sections: sections.clone(),
                counts: counts.clone(),
                overlaps: overlaps.clone(),
                sel,
            });
        };
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Up | KeyCode::Char('k') if n > 0 => reopen(self, sel.saturating_sub(1)),
            KeyCode::Down | KeyCode::Char('j') if n > 0 => reopen(self, (sel + 1).min(n - 1)),
            KeyCode::Char('a' | 'A') => {
                self.modal = Some(Modal::SectionInput {
                    group_id,
                    batch_name,
                    edit_id: None,
                    fields: Default::default(),
                    focus: 0,
                    error: None,
                });
            }
            KeyCode::Enter | KeyCode::Char('e' | 'E') if n > 0 => {
                let s = &sections[sel];
                self.modal = Some(Modal::SectionInput {
                    group_id,
                    batch_name,
                    edit_id: Some(s.id),
                    fields: [s.label.clone(), s.start_roll.clone(), s.end_roll.clone()],
                    focus: 0,
                    error: None,
                });
            }
            KeyCode::Char('d') if n > 0 => {
                let s = &sections[sel];
                let label = if s.label.trim().is_empty() { format!("#{}", s.id) } else { s.label.clone() };
                self.modal = Some(Modal::Confirm(
                    format!("Delete section {label} ({} – {})?", s.start_roll, s.end_roll),
                    Action::DeleteSection { group_id, batch_name, id: s.id },
                ));
            }
            _ => reopen(self, sel),
        }
    }

    pub(super) fn key_section_input(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        edit_id: Option<i64>,
        mut fields: [String; 3],
        mut focus: usize,
        _err: Option<String>,
    ) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => self.open_section_list(group_id, batch_name),
            KeyCode::Tab | KeyCode::Down => {
                focus = (focus + 1) % 3;
                self.modal = Some(Modal::SectionInput { group_id, batch_name, edit_id, fields, focus, error: None });
            }
            KeyCode::BackTab | KeyCode::Up => {
                focus = (focus + 2) % 3;
                self.modal = Some(Modal::SectionInput { group_id, batch_name, edit_id, fields, focus, error: None });
            }
            KeyCode::Backspace => {
                fields[focus].pop();
                self.modal = Some(Modal::SectionInput { group_id, batch_name, edit_id, fields, focus, error: None });
            }
            KeyCode::Delete => {
                fields[focus].clear();
                self.modal = Some(Modal::SectionInput { group_id, batch_name, edit_id, fields, focus, error: None });
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                let limit = if focus == 0 { 16 } else { 20 };
                if fields[focus].chars().count() < limit {
                    fields[focus].push(c);
                }
                self.modal = Some(Modal::SectionInput { group_id, batch_name, edit_id, fields, focus, error: None });
            }
            KeyCode::Enter => {
                if focus < 2 {
                    focus += 1;
                    self.modal = Some(Modal::SectionInput { group_id, batch_name, edit_id, fields, focus, error: None });
                    return;
                }
                let start = fields[1].trim().to_string();
                let end = fields[2].trim().to_string();
                let problem = if start.is_empty() || end.is_empty() {
                    Some((1, "Enter both a starting and an ending roll number.".to_string()))
                } else if db::cmp_roll(&start, &end) == std::cmp::Ordering::Greater {
                    Some((1, "Start roll number must not be after the end roll number.".to_string()))
                } else {
                    None
                };
                if let Some((f, msg)) = problem {
                    self.modal = Some(Modal::SectionInput { group_id, batch_name, edit_id, fields, focus: f, error: Some(msg) });
                    return;
                }
                let mut label = fields[0].trim().to_string();
                if label.is_empty() {
                    let count = db::load_sections(&self.conn, group_id).map(|v| v.len()).unwrap_or(0);
                    label = format!("S{}", if edit_id.is_some() { count.max(1) } else { count + 1 });
                }
                if let Err(e) = db::save_section(&self.conn, group_id, edit_id, &label, &start, &end) {
                    self.modal = Some(Modal::SectionInput {
                        group_id,
                        batch_name,
                        edit_id,
                        fields,
                        focus: 0,
                        error: Some(format!("Could not save section: {e}")),
                    });
                    return;
                }
                if let Some(g) = self.grid.as_mut().filter(|g| g.group_id == Some(group_id)) {
                    g.reload_meta(&self.conn);
                }
                self.refresh_batch_hub(group_id);
                self.set_status(format!("Saved section {label} ({start} – {end})."), true);
                self.open_section_list(group_id, batch_name);
            }
            _ => {
                self.modal = Some(Modal::SectionInput { group_id, batch_name, edit_id, fields, focus, error: None });
            }
        }
    }

    // ---- project groups (group subjects) ----

    pub(super) fn open_project_group_list(&mut self, group_id: i64, batch_name: String) {
        let groups = db::load_project_groups(&self.conn, group_id).unwrap_or_default();
        self.modal = Some(Modal::ProjectGroupList { group_id, batch_name, groups, sel: 0 });
    }

    pub(super) fn key_project_group_list(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        groups: Vec<db::ProjectGroup>,
        sel: usize,
    ) {
        let n = groups.len();
        let sel = if n == 0 { 0 } else { sel.min(n - 1) };
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Up | KeyCode::Char('k') if n > 0 => {
                self.modal = Some(Modal::ProjectGroupList { group_id, batch_name, groups, sel: sel.saturating_sub(1) });
            }
            KeyCode::Down | KeyCode::Char('j') if n > 0 => {
                self.modal = Some(Modal::ProjectGroupList { group_id, batch_name, groups, sel: (sel + 1).min(n - 1) });
            }
            KeyCode::Char('a') => {
                self.modal = Some(Modal::ProjectGroupInput {
                    group_id,
                    batch_name,
                    edit_number: None,
                    fields: Default::default(),
                    focus: 0,
                    error: None,
                });
            }
            KeyCode::Enter | KeyCode::Char('e' | 'E') if n > 0 => {
                let g = &groups[sel];
                self.modal = Some(Modal::ProjectGroupInput {
                    group_id,
                    batch_name,
                    edit_number: Some(g.number.clone()),
                    fields: [g.number.clone(), g.title.clone()],
                    focus: 0,
                    error: None,
                });
            }
            KeyCode::Char('A') if n > 0 => {
                let number = groups[sel].number.clone();
                self.open_group_assign(group_id, batch_name, number);
            }
            KeyCode::Char('d') if n > 0 => {
                let g = &groups[sel];
                let label = if g.number.trim().is_empty() { format!("#{}", g.id) } else { g.number.clone() };
                self.modal = Some(Modal::Confirm(
                    format!("Delete project group {label}{}? Its students become ungrouped.", match_title(&g.title)),
                    Action::DeleteProjectGroup { group_id, batch_name, number: g.number.clone() },
                ));
            }
            _ => {
                self.modal = Some(Modal::ProjectGroupList { group_id, batch_name, groups, sel });
            }
        }
    }

    pub(super) fn key_project_group_input(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        edit_number: Option<String>,
        mut fields: [String; 2],
        mut focus: usize,
        _err: Option<String>,
    ) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => self.open_project_group_list(group_id, batch_name),
            KeyCode::Tab | KeyCode::Down => {
                focus = (focus + 1) % 2;
                self.modal = Some(Modal::ProjectGroupInput { group_id, batch_name, edit_number, fields, focus, error: None });
            }
            KeyCode::BackTab | KeyCode::Up => {
                focus = (focus + 1) % 2;
                self.modal = Some(Modal::ProjectGroupInput { group_id, batch_name, edit_number, fields, focus, error: None });
            }
            KeyCode::Backspace => {
                fields[focus].pop();
                self.modal = Some(Modal::ProjectGroupInput { group_id, batch_name, edit_number, fields, focus, error: None });
            }
            KeyCode::Delete => {
                fields[focus].clear();
                self.modal = Some(Modal::ProjectGroupInput { group_id, batch_name, edit_number, fields, focus, error: None });
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                let limit = if focus == 0 { 8 } else { 60 };
                if fields[focus].chars().count() < limit {
                    fields[focus].push(c);
                }
                self.modal = Some(Modal::ProjectGroupInput { group_id, batch_name, edit_number, fields, focus, error: None });
            }
            KeyCode::Enter => {
                if focus < 1 {
                    focus += 1;
                    self.modal = Some(Modal::ProjectGroupInput { group_id, batch_name, edit_number, fields, focus, error: None });
                    return;
                }
                let number = fields[0].trim().to_string();
                if number.is_empty() {
                    self.modal = Some(Modal::ProjectGroupInput {
                        group_id,
                        batch_name,
                        edit_number,
                        fields,
                        focus: 0,
                        error: Some("Enter a group number (e.g. 1 or G1).".into()),
                    });
                    return;
                }
                let title = fields[1].trim().to_string();
                if let Err(e) = db::save_project_group(&self.conn, group_id, edit_number.as_deref(), &number, &title) {
                    self.modal = Some(Modal::ProjectGroupInput {
                        group_id,
                        batch_name,
                        edit_number,
                        fields,
                        focus: 0,
                        error: Some(format!("Could not save group (is group {number} already used?): {e}")),
                    });
                    return;
                }
                if let Some(g) = self.grid.as_mut().filter(|g| g.group_id == Some(group_id)) {
                    g.reload_meta(&self.conn);
                }
                self.refresh_batch_hub(group_id);
                self.set_status(format!("Saved project group {number}."), true);
                self.open_project_group_list(group_id, batch_name);
            }
            _ => {
                self.modal = Some(Modal::ProjectGroupInput { group_id, batch_name, edit_number, fields, focus, error: None });
            }
        }
    }

    // ---- bulk group assignment ----

    pub(super) fn open_group_assign(&mut self, group_id: i64, batch_name: String, group_number: String) {
        let roster = db::load_group_students(&self.conn, group_id).unwrap_or_default();
        let students = if !roster.is_empty() {
            roster
        } else {
            db::load_group_rolls(&self.conn, group_id)
                .unwrap_or_default()
                .into_iter()
                .map(|roll| db::StudentInfo { prn: String::new(), name: String::new(), roll_number: roll })
                .collect()
        };
        let current = db::load_student_groups(&self.conn, group_id).unwrap_or_default();
        let marked: HashSet<String> = students
            .iter()
            .map(|s| s.roll_number.trim().to_ascii_lowercase())
            .filter(|k| current.get(k) == Some(&group_number))
            .collect();
        self.modal = Some(Modal::GroupAssign {
            group_id,
            batch_name,
            group_number,
            students,
            current,
            marked,
            sel: 0,
            filter: String::new(),
            filtering: false,
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn key_group_assign(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        group_number: String,
        students: Vec<db::StudentInfo>,
        current: std::collections::HashMap<String, String>,
        mut marked: HashSet<String>,
        mut sel: usize,
        mut filter: String,
        filtering: bool,
    ) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let visible = student_matches(&students, &filter);
        let nv = visible.len();
        if nv > 0 {
            sel = sel.min(nv - 1);
        } else {
            sel = 0;
        }
        let key_of = |i: usize| students[i].roll_number.trim().to_ascii_lowercase();
        let reopen = |this: &mut Self, marked: HashSet<String>, sel: usize, filter: String, filtering: bool| {
            this.modal = Some(Modal::GroupAssign {
                group_id,
                batch_name: batch_name.clone(),
                group_number: group_number.clone(),
                students: students.clone(),
                current: current.clone(),
                marked,
                sel,
                filter,
                filtering,
            });
        };
        if filtering {
            match key.code {
                KeyCode::Esc => reopen(self, marked, 0, String::new(), false),
                KeyCode::Enter => reopen(self, marked, sel, filter, false),
                KeyCode::Up | KeyCode::BackTab => reopen(self, marked, sel.saturating_sub(1), filter, true),
                KeyCode::Down | KeyCode::Tab if nv > 0 => reopen(self, marked, (sel + 1).min(nv - 1), filter, true),
                KeyCode::Backspace => {
                    filter.pop();
                    reopen(self, marked, 0, filter, true);
                }
                KeyCode::Delete => {
                    filter.clear();
                    reopen(self, marked, 0, filter, true);
                }
                KeyCode::Char(c) if !ctrl && !c.is_control() => {
                    filter.push(c);
                    reopen(self, marked, 0, filter, true);
                }
                _ => reopen(self, marked, sel, filter, true),
            }
            return;
        }
        match key.code {
            KeyCode::Esc if !filter.is_empty() => reopen(self, marked, 0, String::new(), false),
            KeyCode::Esc => {}
            KeyCode::Char('/' | 'f' | 'F') => reopen(self, marked, sel, filter, true),
            KeyCode::Up | KeyCode::Char('k') if nv > 0 => reopen(self, marked, sel.saturating_sub(1), filter, false),
            KeyCode::Down | KeyCode::Char('j') if nv > 0 => reopen(self, marked, (sel + 1).min(nv - 1), filter, false),
            KeyCode::Char('g') if nv > 0 => reopen(self, marked, 0, filter, false),
            KeyCode::Char('G') if nv > 0 => reopen(self, marked, nv - 1, filter, false),
            KeyCode::PageUp if nv > 0 => reopen(self, marked, sel.saturating_sub(10), filter, false),
            KeyCode::PageDown if nv > 0 => reopen(self, marked, (sel + 10).min(nv - 1), filter, false),
            KeyCode::Char(' ') if nv > 0 => {
                let k = key_of(visible[sel]);
                if !marked.remove(&k) {
                    marked.insert(k);
                }
                reopen(self, marked, sel, filter, false);
            }
            KeyCode::Char('a' | 'A') if nv > 0 => {
                for &i in &visible {
                    marked.insert(key_of(i));
                }
                reopen(self, marked, sel, filter, false);
            }
            KeyCode::Char('n' | 'N') if !students.is_empty() => {
                marked.clear();
                reopen(self, marked, sel, filter, false);
            }
            KeyCode::Enter => {
                for s in &students {
                    let k = s.roll_number.trim().to_ascii_lowercase();
                    let res = if marked.contains(&k) {
                        db::set_student_group(&self.conn, group_id, &s.roll_number, &group_number)
                    } else if current.get(&k) == Some(&group_number) {
                        db::set_student_group(&self.conn, group_id, &s.roll_number, "")
                    } else {
                        continue;
                    };
                    if let Err(e) = res {
                        return self.err(format!("Could not assign groups: {e}"));
                    }
                }
                self.set_status(
                    format!("Group {group_number}: {} student(s) selected.", marked.len()),
                    true,
                );
                self.open_project_group_list(group_id, batch_name);
            }
            _ => reopen(self, marked, sel, filter, false),
        }
    }
}

fn match_title(title: &str) -> String {
    if title.trim().is_empty() {
        String::new()
    } else {
        format!(" (\"{}\")", title.trim())
    }
}
