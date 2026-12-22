use crate::db::{self, BatchInfo, QueryRecord};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::TableState;
use std::cmp::Ordering;
use super::sort::{cmp_roll_blanks_last, SortDir};
use super::*;
#[derive(Default)]
pub struct StudentViewState {
    pub records: Vec<QueryRecord>,
    pub matches: Vec<usize>,
    pub pos: usize,
    pub lookup: String,
    pub typing_lookup: bool,
    pub q_scroll: usize,
    pub return_to: Screen,
}

impl StudentViewState {
    pub fn current(&self) -> Option<&QueryRecord> {
        self.matches.get(self.pos).and_then(|&ri| self.records.get(ri))
    }

    pub(crate) fn apply_lookup(&mut self) -> bool {
        let q = self.lookup.trim().to_ascii_lowercase();
        if q.is_empty() {
            return false;
        }
        let exact: Vec<usize> = self
            .records
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                r.roll_number.trim().eq_ignore_ascii_case(&q)
                    || (!r.prn.is_empty() && r.prn.trim().eq_ignore_ascii_case(&q))
            })
            .map(|(i, _)| i)
            .collect();
        let hits = if !exact.is_empty() {
            exact
        } else {
            self.records
                .iter()
                .enumerate()
                .filter(|(_, r)| {
                    r.roll_number.to_ascii_lowercase().contains(&q)
                        || r.prn.to_ascii_lowercase().contains(&q)
                        || r.name.to_ascii_lowercase().contains(&q)
                })
                .map(|(i, _)| i)
                .collect()
        };
        if hits.is_empty() {
            false
        } else {
            self.matches = hits;
            self.pos = 0;
            self.q_scroll = 0;
            true
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QueryStatus {
    All,
    Passed,
    BelowPass,
    Marked,
    Absent,
    Pending,
}

impl QueryStatus {
    pub fn label(self) -> &'static str {
        match self {
            QueryStatus::All => "All",
            QueryStatus::Passed => "Passed",
            QueryStatus::BelowPass => "Below Pass",
            QueryStatus::Marked => "Marked",
            QueryStatus::Absent => "Absent",
            QueryStatus::Pending => "Pending",
        }
    }

    fn step(self, forward: bool) -> Self {
        let all = [
            QueryStatus::All,
            QueryStatus::Passed,
            QueryStatus::BelowPass,
            QueryStatus::Marked,
            QueryStatus::Absent,
            QueryStatus::Pending,
        ];
        let i = all.iter().position(|&x| x == self).unwrap_or(0);
        if forward {
            all[(i + 1) % all.len()]
        } else {
            all[(i + all.len() - 1) % all.len()]
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QuerySort {
    TotalDesc,
    TotalAsc,
    RollAsc,
    RollDesc,
    Batch,
}

impl QuerySort {
    pub fn label(self) -> &'static str {
        match self {
            QuerySort::TotalDesc => "Total ↓",
            QuerySort::TotalAsc => "Total ↑",
            QuerySort::RollAsc => "Roll ↑",
            QuerySort::RollDesc => "Roll ↓",
            QuerySort::Batch => "Batch",
        }
    }

    fn step(self, forward: bool) -> Self {
        let all = [
            QuerySort::TotalDesc,
            QuerySort::TotalAsc,
            QuerySort::RollAsc,
            QuerySort::RollDesc,
            QuerySort::Batch,
        ];
        let i = all.iter().position(|&x| x == self).unwrap_or(0);
        if forward {
            all[(i + 1) % all.len()]
        } else {
            all[(i + all.len() - 1) % all.len()]
        }
    }
}

pub struct QueryState {
    pub batches: Vec<BatchInfo>,
    pub records: Vec<QueryRecord>,
    pub filtered: Vec<usize>,
    /// 0: Search, 1: Batch, 2: Status, 3: Min total, 4: Max total, 5: Sort, 6: Exam, 7: Subject
    pub focus: usize,
    pub search: String,
    pub batch_id: Option<i64>,
    pub status: QueryStatus,
    pub min_total: String,
    pub max_total: String,
    pub sort: QuerySort,
    pub exam: Option<String>,
    pub subject: Option<String>,
    pub sel: usize,
    pub table_state: TableState,
    pub return_to: Screen,
}

impl Default for QueryState {
    fn default() -> Self {
        QueryState {
            batches: Vec::new(),
            records: Vec::new(),
            filtered: Vec::new(),
            focus: 0,
            search: String::new(),
            batch_id: None,
            status: QueryStatus::All,
            min_total: String::new(),
            max_total: String::new(),
            sort: QuerySort::TotalDesc,
            exam: None,
            subject: None,
            sel: 0,
            table_state: TableState::default(),
            return_to: Screen::Menu,
        }
    }
}

impl QueryState {
    pub fn batch_label(&self) -> String {
        match self.batch_id {
            None => "All batches".into(),
            Some(id) => self
                .batches
                .iter()
                .find(|b| b.id == id)
                .map(|b| format!("#{} {}", b.id, b.name))
                .unwrap_or_else(|| format!("#{id}")),
        }
    }

    pub fn exam_label(&self) -> String {
        self.exam.clone().unwrap_or_else(|| "All exams".into())
    }

    pub fn exam_options(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .records
            .iter()
            .filter(|r| self.batch_id.map_or(true, |bid| r.batch_id == bid))
            .map(|r| r.exam_name.clone())
            .filter(|e| !e.trim().is_empty())
            .collect();
        v.sort();
        v.dedup();
        v
    }

    pub fn subject_label(&self) -> String {
        self.subject.clone().unwrap_or_else(|| "All subjects".into())
    }

    pub fn subject_options(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .records
            .iter()
            .filter(|r| self.batch_id.map_or(true, |bid| r.batch_id == bid))
            .map(|r| db::subject_label(&r.subject, &r.subject_code))
            .filter(|s| !s.trim().is_empty())
            .collect();
        v.sort();
        v.dedup();
        v
    }

    pub fn has_roster(&self) -> bool {
        self.filtered
            .iter()
            .any(|&i| !self.records[i].prn.is_empty() || !self.records[i].name.is_empty())
    }

    /// True when both total bounds parse and the minimum is above the maximum.
    pub fn min_max_inverted(&self) -> bool {
        match (
            self.min_total.trim().parse::<f64>(),
            self.max_total.trim().parse::<f64>(),
        ) {
            (Ok(lo), Ok(hi)) => lo > hi,
            _ => false,
        }
    }

    pub fn apply_filter(&mut self) {
        let terms: Vec<String> = self
            .search
            .split_whitespace()
            .map(|t| t.to_ascii_lowercase())
            .collect();
        let min_v = self.min_total.trim().parse::<f64>().ok();
        let max_v = self.max_total.trim().parse::<f64>().ok();

        let mut matched: Vec<usize> = self
            .records
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                if let Some(bid) = self.batch_id {
                    if r.batch_id != bid {
                        return false;
                    }
                }
                if let Some(ref exam) = self.exam {
                    if &r.exam_name != exam {
                        return false;
                    }
                }
                if let Some(ref subject) = self.subject {
                    if &db::subject_label(&r.subject, &r.subject_code) != subject {
                        return false;
                    }
                }
                if !terms.is_empty() {
                    let haystack = format!(
                        "{} {} {} {} {} {} {}",
                        r.roll_number,
                        r.prn,
                        r.name,
                        r.batch_name,
                        r.exam_name,
                        r.subject,
                        r.exam_type.label()
                    )
                    .to_ascii_lowercase();
                    if !terms.iter().all(|t| haystack.contains(t)) {
                        return false;
                    }
                }
                match self.status {
                    QueryStatus::All => {}
                    QueryStatus::Passed => {
                        if !r.is_passed() {
                            return false;
                        }
                    }
                    QueryStatus::BelowPass => {
                        if !r.is_below_pass() {
                            return false;
                        }
                    }
                    QueryStatus::Marked => {
                        if r.absent || !r.has_marks {
                            return false;
                        }
                    }
                    QueryStatus::Absent => {
                        if !r.absent {
                            return false;
                        }
                    }
                    QueryStatus::Pending => {
                        if r.absent || r.has_marks {
                            return false;
                        }
                    }
                }
                if let Some(lo) = min_v {
                    if r.absent || !r.has_marks || r.total < lo {
                        return false;
                    }
                }
                if let Some(hi) = max_v {
                    if r.absent || !r.has_marks || r.total > hi {
                        return false;
                    }
                }
                true
            })
            .map(|(i, _)| i)
            .collect();

        matched.sort_by(|&a, &b| {
            let ra = &self.records[a];
            let rb = &self.records[b];
            let ord = match self.sort {
                QuerySort::TotalDesc | QuerySort::TotalAsc => {
                    match (ra.absent || !ra.has_marks, rb.absent || !rb.has_marks) {
                        (true, true) => cmp_roll_blanks_last(&ra.roll_number, &rb.roll_number, SortDir::Asc),
                        (true, false) => Ordering::Greater,
                        (false, true) => Ordering::Less,
                        (false, false) => {
                            let c = ra.total.total_cmp(&rb.total);
                            let c = if self.sort == QuerySort::TotalDesc { c.reverse() } else { c };
                            c.then_with(|| cmp_roll_blanks_last(&ra.roll_number, &rb.roll_number, SortDir::Asc))
                        }
                    }
                }
                QuerySort::RollAsc => cmp_roll_blanks_last(&ra.roll_number, &rb.roll_number, SortDir::Asc),
                QuerySort::RollDesc => cmp_roll_blanks_last(&ra.roll_number, &rb.roll_number, SortDir::Desc),
                QuerySort::Batch => rb
                    .batch_id
                    .cmp(&ra.batch_id)
                    .then_with(|| ra.row_idx.cmp(&rb.row_idx)),
            };
            ord.then_with(|| a.cmp(&b))
        });

        self.filtered = matched;
        if self.filtered.is_empty() {
            self.sel = 0;
            self.table_state.select(None);
        } else {
            self.sel = self.sel.min(self.filtered.len() - 1);
            self.table_state.select(Some(self.sel));
        }
    }
}

impl App {
    // ---- marks query ----
    pub fn open_query(&mut self, batch_id: Option<i64>, return_to: Screen) {
        match db::load_all_records(&self.conn) {
            Ok((batches, records)) => {
                let mut q = QueryState {
                    batches,
                    records,
                    batch_id,
                    return_to,
                    ..Default::default()
                };
                q.apply_filter();
                self.query = q;
                self.screen = Screen::Query;
            }
            Err(e) => self.err(format!("Could not load records for query: {e}")),
        }
    }

    pub(super) fn cycle_query_batch(&mut self, forward: bool) {
        let q = &mut self.query;
        if q.batches.is_empty() {
            q.batch_id = None;
            return;
        }
        let mut choices: Vec<Option<i64>> = vec![None];
        choices.extend(q.batches.iter().map(|b| Some(b.id)));
        let i = choices.iter().position(|&c| c == q.batch_id).unwrap_or(0);
        q.batch_id = if forward {
            choices[(i + 1) % choices.len()]
        } else {
            choices[(i + choices.len() - 1) % choices.len()]
        };
        // Drop an exam filter that no longer exists in the chosen batch.
        let exams = q.exam_options();
        if q.exam.as_ref().is_some_and(|e| !exams.contains(e)) {
            q.exam = None;
        }
        let subjects = q.subject_options();
        if q.subject.as_ref().is_some_and(|s| !subjects.contains(s)) {
            q.subject = None;
        }
    }

    pub(super) fn cycle_query_exam(&mut self, forward: bool) {
        let q = &mut self.query;
        let options = q.exam_options();
        if options.is_empty() {
            q.exam = None;
            return;
        }
        let mut choices: Vec<Option<String>> = vec![None];
        choices.extend(options.into_iter().map(Some));
        let i = choices.iter().position(|c| *c == q.exam).unwrap_or(0);
        q.exam = if forward {
            choices[(i + 1) % choices.len()].clone()
        } else {
            choices[(i + choices.len() - 1) % choices.len()].clone()
        };
    }

    pub(super) fn cycle_query_subject(&mut self, forward: bool) {
        let q = &mut self.query;
        let options = q.subject_options();
        if options.is_empty() {
            q.subject = None;
            return;
        }
        let mut choices: Vec<Option<String>> = vec![None];
        choices.extend(options.into_iter().map(Some));
        let i = choices.iter().position(|c| *c == q.subject).unwrap_or(0);
        q.subject = if forward {
            choices[(i + 1) % choices.len()].clone()
        } else {
            choices[(i + choices.len() - 1) % choices.len()].clone()
        };
    }

    pub(super) fn key_query(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('r') {
            let return_to = self.query.return_to;
            let batches = std::mem::take(&mut self.query.batches);
            let records = std::mem::take(&mut self.query.records);
            self.query = QueryState { batches, records, return_to, ..Default::default() };
            self.query.apply_filter();
            self.status = Some(("Cleared query filters.".into(), true));
            return;
        }
        if ctrl && key.code == KeyCode::Char('x') {
            self.modal = Some(Modal::ExportMenu {
                title: format!(" Export Query Results · {} matches ", self.query.filtered.len()),
                items: vec![
                    ExportItem {
                        label: "Query Matches — CSV",
                        desc: "marks_query.csv",
                        action: ExportAction::Query { format: ExportFormat::Csv },
                    },
                    ExportItem {
                        label: "Query Matches — Typst",
                        desc: "marks_query.typ (+ .pdf)",
                        action: ExportAction::Query { format: ExportFormat::Typst },
                    },
                    ExportItem {
                        label: "Query Matches — JSON",
                        desc: "marks_query.json",
                        action: ExportAction::Query { format: ExportFormat::Json },
                    },
                    ExportItem {
                        label: "Query Matches — Excel",
                        desc: "marks_query.xlsx",
                        action: ExportAction::Query { format: ExportFormat::Xlsx },
                    },
                ],
                sel: 0,
            });
            return;
        }

        // Letters are only shortcuts when no text field has focus.
        let text_focus = matches!(self.query.focus, 0 | 3 | 4);
        if !ctrl && !text_focus && key.code == KeyCode::Char('s') {
            self.open_student_from_query();
            return;
        }

        match key.code {
            KeyCode::Esc => match self.query.return_to {
                Screen::List => self.open_list(),
                Screen::View if self.grid.is_some() => self.screen = Screen::View,
                _ => self.open_menu(),
            },
            KeyCode::Tab => self.query.focus = (self.query.focus + 1) % 8,
            KeyCode::BackTab => self.query.focus = (self.query.focus + 7) % 8,
            KeyCode::Home if !self.query.filtered.is_empty() => {
                self.query.sel = 0;
                self.query.table_state.select(Some(0));
            }
            KeyCode::End if !self.query.filtered.is_empty() => {
                self.query.sel = self.query.filtered.len() - 1;
                self.query.table_state.select(Some(self.query.sel));
            }
            KeyCode::Up if !self.query.filtered.is_empty() => {
                self.query.sel = self.query.sel.saturating_sub(1);
                self.query.table_state.select(Some(self.query.sel));
            }
            KeyCode::Down if !self.query.filtered.is_empty() => {
                self.query.sel = (self.query.sel + 1).min(self.query.filtered.len() - 1);
                self.query.table_state.select(Some(self.query.sel));
            }
            KeyCode::PageUp if !self.query.filtered.is_empty() => {
                self.query.sel = self.query.sel.saturating_sub(10);
                self.query.table_state.select(Some(self.query.sel));
            }
            KeyCode::PageDown if !self.query.filtered.is_empty() => {
                self.query.sel = (self.query.sel + 10).min(self.query.filtered.len() - 1);
                self.query.table_state.select(Some(self.query.sel));
            }
            KeyCode::Enter => {
                if let Some(&ri) = self.query.filtered.get(self.query.sel) {
                    let rec = &self.query.records[ri];
                    let (bid, target_row) = (rec.batch_id, rec.row_idx);
                    self.view_sort = None;
                    self.open_view(bid);
                    if let Some(g) = self.grid.as_mut() {
                        if let Some(pos) = g.order.iter().position(|&r| r == target_row) {
                            g.row = pos;
                            g.state.select(Some(pos));
                        }
                    }
                }
            }
            _ => match self.query.focus {
                0 => match key.code {
                    KeyCode::Backspace => {
                        self.query.search.pop();
                        self.query.apply_filter();
                    }
                    KeyCode::Delete => {
                        self.query.search.clear();
                        self.query.apply_filter();
                    }
                    KeyCode::Char(c) if !ctrl && !c.is_control() && self.query.search.chars().count() < 40 => {
                        self.query.search.push(c);
                        self.query.apply_filter();
                    }
                    _ => {}
                },
                1 => match key.code {
                    KeyCode::Right | KeyCode::Char(' ') => {
                        self.cycle_query_batch(true);
                        self.query.apply_filter();
                    }
                    KeyCode::Left => {
                        self.cycle_query_batch(false);
                        self.query.apply_filter();
                    }
                    KeyCode::Delete => {
                        self.query.batch_id = None;
                        self.query.apply_filter();
                    }
                    _ => {}
                },
                2 => match key.code {
                    KeyCode::Right | KeyCode::Char(' ') => {
                        self.query.status = self.query.status.step(true);
                        self.query.apply_filter();
                    }
                    KeyCode::Left => {
                        self.query.status = self.query.status.step(false);
                        self.query.apply_filter();
                    }
                    KeyCode::Delete => {
                        self.query.status = QueryStatus::All;
                        self.query.apply_filter();
                    }
                    _ => {}
                },
                3 | 4 => {
                    let target = if self.query.focus == 3 {
                        &mut self.query.min_total
                    } else {
                        &mut self.query.max_total
                    };
                    match key.code {
                        KeyCode::Backspace => {
                            target.pop();
                            self.query.apply_filter();
                        }
                        KeyCode::Delete => {
                            target.clear();
                            self.query.apply_filter();
                        }
                        KeyCode::Char(c)
                            if !ctrl && target.len() < 8 && (c.is_ascii_digit() || (c == '.' && !target.contains('.'))) =>
                        {
                            target.push(c);
                            self.query.apply_filter();
                        }
                        _ => {}
                    }
                }
                5 => match key.code {
                    KeyCode::Right | KeyCode::Char(' ') => {
                        self.query.sort = self.query.sort.step(true);
                        self.query.apply_filter();
                    }
                    KeyCode::Left => {
                        self.query.sort = self.query.sort.step(false);
                        self.query.apply_filter();
                    }
                    KeyCode::Delete => {
                        self.query.sort = QuerySort::TotalDesc;
                        self.query.apply_filter();
                    }
                    _ => {}
                },
                6 => match key.code {
                    KeyCode::Right | KeyCode::Char(' ') => {
                        self.cycle_query_exam(true);
                        self.query.apply_filter();
                    }
                    KeyCode::Left => {
                        self.cycle_query_exam(false);
                        self.query.apply_filter();
                    }
                    KeyCode::Delete => {
                        self.query.exam = None;
                        self.query.apply_filter();
                    }
                    _ => {}
                },
                7 => match key.code {
                    KeyCode::Right | KeyCode::Char(' ') => {
                        self.cycle_query_subject(true);
                        self.query.apply_filter();
                    }
                    KeyCode::Left => {
                        self.cycle_query_subject(false);
                        self.query.apply_filter();
                    }
                    KeyCode::Delete => {
                        self.query.subject = None;
                        self.query.apply_filter();
                    }
                    _ => {}
                },
                _ => {}
            },
        }
    }

    // ---- individual student marksheet ----
    pub fn open_student_lookup(&mut self) {
        match db::load_all_records(&self.conn) {
            Ok((_, records)) => {
                self.student_view = StudentViewState {
                    records,
                    matches: Vec::new(),
                    pos: 0,
                    lookup: String::new(),
                    typing_lookup: true,
                    q_scroll: 0,
                    return_to: Screen::Menu,
                };
                self.screen = Screen::Student;
            }
            Err(e) => self.err(format!("Could not load student records: {e}")),
        }
    }

    pub fn open_student_from_view(&mut self) {
        let Some(g) = self.grid.as_ref() else { return };
        let batch_id = g.id.unwrap_or(0);
        let records: Vec<QueryRecord> = g
            .order
            .iter()
            .map(|&ri| {
                let r = &g.cells[ri];
                let st = g.student_for(ri);
                let absent = g.is_absent(ri);
                let marks: Vec<Option<f64>> = (0..g.nq)
                    .map(|q| {
                        if absent {
                            None
                        } else {
                            r.get(1 + q).and_then(|s| s.trim().parse::<f64>().ok())
                        }
                    })
                    .collect();
                let has_marks = marks.iter().any(|m| m.is_some());
                let total: f64 = marks.iter().flatten().sum();
                QueryRecord {
                    batch_id,
                    batch_name: g.name.clone(),
                    exam_name: g.exam_name.clone(),
                    row_idx: ri,
                    prn: st.map(|s| s.prn.clone()).unwrap_or_default(),
                    name: st.map(|s| s.name.clone()).unwrap_or_default(),
                    roll_number: r[0].clone(),
                    marks,
                    absent,
                    total,
                    has_marks,
                    pass_marks: g.pass_marks,
                    max_marks: g.max_marks.clone(),
                    co_map: g.co_map.clone(),
                    section: g.section_for_row(ri).map(|s| s.label.clone()).unwrap_or_default(),
                    group_number: g.group_for_row(ri).unwrap_or("").to_string(),
                    project_title: g.project_title_for_row(ri).unwrap_or("").to_string(),
                    subject: g.subject.clone(),
                    subject_code: g.subject_code.clone(),
                    exam_type: g.exam_type,
                }
            })
            .collect();
        let matches: Vec<usize> = (0..records.len()).collect();
        let pos = g.row.min(matches.len().saturating_sub(1));
        self.student_view = StudentViewState {
            records,
            matches,
            pos,
            lookup: String::new(),
            typing_lookup: false,
            q_scroll: 0,
            return_to: Screen::View,
        };
        self.screen = Screen::Student;
    }

    /// Opens the marksheet for the selected Marks Query row, keeping the query's
    /// result order so ←/→ can step through the other matches.
    pub fn open_student_from_query(&mut self) {
        let Some(&ri) = self.query.filtered.get(self.query.sel) else { return };
        if self.query.records.get(ri).is_none() {
            return;
        }
        self.student_view = StudentViewState {
            records: self.query.records.clone(),
            matches: self.query.filtered.clone(),
            pos: self.query.sel,
            lookup: String::new(),
            typing_lookup: false,
            q_scroll: 0,
            return_to: Screen::Query,
        };
        self.screen = Screen::Student;
    }

    pub(super) fn exit_student_view(&mut self) {
        match self.student_view.return_to {
            Screen::View if self.grid.is_some() => self.screen = Screen::View,
            Screen::Query => self.screen = Screen::Query,
            _ => self.open_menu(),
        }
    }

    pub(super) fn key_student(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if self.student_view.typing_lookup {
            match key.code {
                KeyCode::Esc => {
                    if self.student_view.current().is_some() {
                        self.student_view.typing_lookup = false;
                    } else {
                        self.exit_student_view();
                    }
                }
                KeyCode::Backspace => {
                    self.student_view.lookup.pop();
                }
                KeyCode::Delete => {
                    self.student_view.lookup.clear();
                }
                KeyCode::Enter => {
                    if self.student_view.apply_lookup() {
                        self.student_view.typing_lookup = false;
                    } else {
                        let q = self.student_view.lookup.trim();
                        let msg = if q.is_empty() {
                            "Enter a Roll Number, PRN, or Name.".into()
                        } else {
                            format!("No student found matching \"{q}\".")
                        };
                        self.status = Some((msg, false));
                    }
                }
                KeyCode::Char(c) if !ctrl && !c.is_control() && self.student_view.lookup.chars().count() < 40 => {
                    self.student_view.lookup.push(c);
                }
                _ => {}
            }
            return;
        }

        let nq = self.student_view.current().map(|r| r.marks.len()).unwrap_or(0);
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.exit_student_view(),
            KeyCode::Char('/' | 'f' | 'F') => {
                self.student_view.lookup.clear();
                self.student_view.typing_lookup = true;
            }
            KeyCode::Left | KeyCode::Char('h' | 'p') if !self.student_view.matches.is_empty() => {
                self.student_view.pos = self.student_view.pos.saturating_sub(1);
                self.student_view.q_scroll = 0;
            }
            KeyCode::Right | KeyCode::Char('l' | 'n') if !self.student_view.matches.is_empty() => {
                self.student_view.pos = (self.student_view.pos + 1).min(self.student_view.matches.len() - 1);
                self.student_view.q_scroll = 0;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.student_view.q_scroll = self.student_view.q_scroll.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if nq > 0 {
                    self.student_view.q_scroll = (self.student_view.q_scroll + 1).min(nq - 1);
                }
            }
            KeyCode::Char('g') => self.student_view.q_scroll = 0,
            KeyCode::Char('G') => self.student_view.q_scroll = nq.saturating_sub(1),
            KeyCode::PageUp => self.student_view.q_scroll = self.student_view.q_scroll.saturating_sub(10),
            KeyCode::PageDown => {
                self.student_view.q_scroll = (self.student_view.q_scroll + 10).min(nq.saturating_sub(1))
            }
            KeyCode::Char('x' | 'X') => {
                if self.student_view.current().is_some() {
                    self.modal = Some(Modal::ExportMenu {
                        title: " Export Student Marksheet ".into(),
                        items: vec![ExportItem {
                            label: "Student Marksheet — Typst",
                            desc: ".typ (+ .pdf)",
                            action: ExportAction::StudentTypst,
                        }],
                        sel: 0,
                    });
                }
            }
            _ => {}
        }
    }
}
