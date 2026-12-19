use crate::db::{self, BatchGroupInfo, BatchInfo, QueryRecord, Row, StudentInfo};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::TableState;
use rusqlite::Connection;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Screen {
    #[default]
    Menu,
    Setup,
    Entry,
    List,
    Batch,
    View,
    Consolidated,
    Attainment,
    Query,
    Student,
}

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

    fn apply_lookup(&mut self) -> bool {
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
    Absent,
    Pending,
}

impl QueryStatus {
    pub fn label(self) -> &'static str {
        match self {
            QueryStatus::All => "All",
            QueryStatus::Passed => "Passed",
            QueryStatus::BelowPass => "Below Pass",
            QueryStatus::Absent => "Absent",
            QueryStatus::Pending => "Pending",
        }
    }

    fn step(self, forward: bool) -> Self {
        let all = [
            QueryStatus::All,
            QueryStatus::Passed,
            QueryStatus::BelowPass,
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
    /// 0: Search, 1: Batch, 2: Status, 3: Min total, 4: Max total, 5: Sort
    pub focus: usize,
    pub search: String,
    pub batch_id: Option<i64>,
    pub status: QueryStatus,
    pub min_total: String,
    pub max_total: String,
    pub sort: QuerySort,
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

    pub fn has_roster(&self) -> bool {
        self.filtered
            .iter()
            .any(|&i| !self.records[i].prn.is_empty() || !self.records[i].name.is_empty())
    }

    pub fn apply_filter(&mut self) {
        let q = self.search.trim().to_ascii_lowercase();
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
                if !q.is_empty() {
                    let hit = r.roll_number.to_ascii_lowercase().contains(&q)
                        || r.prn.to_ascii_lowercase().contains(&q)
                        || r.name.to_ascii_lowercase().contains(&q)
                        || r.batch_name.to_ascii_lowercase().contains(&q);
                    if !hit {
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

pub enum Action {
    Delete(i64),
    DeleteGroup(i64),
}

#[derive(Clone, Debug)]
pub enum ExportAction {
    GroupMarks { group_id: i64, typst: bool },
    Assessment { id: i64, order: Option<Vec<usize>>, typst: bool },
    Consolidated { group_id: i64, typst: bool },
    CombinedCo { group_id: i64, typst: bool },
    CurrentCo { typst: bool },
    Query { typst: bool },
    StudentTypst,
    Ff876Form(i64),
}

#[derive(Clone, Debug)]
pub struct ExportItem {
    pub label: &'static str,
    pub desc: &'static str,
    pub action: ExportAction,
}

pub enum Modal {
    Message(String),
    Confirm(String, Action),
    ExportMenu { title: String, items: Vec<ExportItem>, sel: usize },
    PassInput(String, Option<String>),
    MaxMarks { target_id: Option<i64>, fields: Vec<String>, focus: usize, error: Option<String> },
    CoMap { fields: Vec<String>, focus: usize, error: Option<String> },
    CoTargetInput(String, Option<String>),
    ImportInput(i64, String, Option<String>),
    ImportGroupInput(i64, String, Option<String>),
    AddAssessment {
        group_id: i64,
        default_students: usize,
        has_roster: bool,
        fields: [String; 5],
        focus: usize,
        error: Option<String>,
    },
    WeightInput(i64, String, Option<String>),
    RenameAssessment(i64, String, Option<String>),
    AckForm {
        group_id: i64,
        batch_name: String,
        fields: [String; 6],
        focus: usize,
        error: Option<String>,
    },
    Ff876Identifiers {
        group_id: i64,
        batch_name: String,
        meta: db::AckFormMeta,
        options: db::Ff876IdentifierOptions,
        focus: usize,
    },
}

pub struct Setup {
    pub fields: [String; 6],
    pub focus: usize,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub enum UndoOp {
    Cell { row: usize, col: usize, prev: String },
    Absent { row: usize, prev_marks: Vec<String>, was_absent: bool },
    InsertRow { at: usize },
    DeleteRow { at: usize, row_data: Vec<String>, was_absent: bool },
}

/// What an absent student shows in every marks cell.
pub const ABSENT: &str = "A";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortField {
    Roll,
    Total,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortDir {
    Asc,
    Desc,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SortOrder {
    pub field: SortField,
    pub dir: SortDir,
}

impl SortOrder {
    pub fn cycle(current: Option<SortOrder>, field: SortField) -> Option<SortOrder> {
        match current {
            Some(SortOrder { field: f, dir: SortDir::Asc }) if f == field => {
                Some(SortOrder { field, dir: SortDir::Desc })
            }
            Some(SortOrder { field: f, dir: SortDir::Desc }) if f == field => None,
            _ => Some(SortOrder { field, dir: SortDir::Asc }),
        }
    }
}

/// Compares two roll numbers using case-insensitive natural ordering (numeric chunks by value).
fn cmp_roll(a: &str, b: &str) -> Ordering {
    let (ta, tb) = (a.trim(), b.trim());
    let mut ia = ta.chars().peekable();
    let mut ib = tb.chars().peekable();
    loop {
        match (ia.peek().copied(), ib.peek().copied()) {
            (None, None) => return ta.cmp(tb),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ca), Some(cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let (mut na, mut nb) = (String::new(), String::new());
                while let Some(&c) = ia.peek() {
                    if !c.is_ascii_digit() {
                        break;
                    }
                    na.push(c);
                    ia.next();
                }
                while let Some(&c) = ib.peek() {
                    if !c.is_ascii_digit() {
                        break;
                    }
                    nb.push(c);
                    ib.next();
                }
                let za = na.trim_start_matches('0');
                let zb = nb.trim_start_matches('0');
                let ord = za.len().cmp(&zb.len()).then_with(|| za.cmp(zb));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(ca), Some(cb)) => {
                let ord = ca.to_ascii_lowercase().cmp(&cb.to_ascii_lowercase());
                if ord != Ordering::Equal {
                    return ord;
                }
                ia.next();
                ib.next();
            }
        }
    }
}

/// Compares roll numbers while keeping blank roll numbers last.
fn cmp_roll_blanks_last(a: &str, b: &str, dir: SortDir) -> Ordering {
    match (a.trim().is_empty(), b.trim().is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            let c = cmp_roll(a, b);
            if dir == SortDir::Desc { c.reverse() } else { c }
        }
    }
}

/// A spreadsheet-like table: column 0 is the roll number, then one column per question.
pub struct Grid {
    pub id: Option<i64>,
    pub group_id: Option<i64>,
    pub name: String,
    pub exam_name: String,
    pub nq: usize,
    pub cells: Vec<Vec<String>>,
    pub row: usize,
    pub col: usize,
    pub col_off: usize,
    /// Created in this session (so an untouched one can be dropped again).
    pub fresh: bool,
    pub state: TableState,
    pub sort: Option<SortOrder>,
    /// Display row index -> underlying `cells` / DB `row_idx`.
    pub order: Vec<usize>,
    pub pass_marks: Option<f64>,
    pub max_marks: Vec<Option<f64>>,
    pub co_map: Vec<Option<String>>,
    pub co_target: f64,
    pub weight_marks: Option<f64>,
    /// Imported student metadata keyed by lowercased trimmed roll number.
    pub students: HashMap<String, StudentInfo>,
    pub undo_stack: Vec<UndoOp>,
    pub edit_origin: Option<(usize, usize, String)>,
}

#[derive(Clone, Debug)]
pub struct CoStat {
    pub co: String,
    pub question_labels: Vec<String>,
    pub max_marks: Option<f64>,
    pub present: usize,
    pub absent: usize,
    pub avg_marks: Option<f64>,
    pub avg_pct: Option<f64>,
    pub attained_count: usize,
    pub attainment_pct: Option<f64>,
    pub level: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct CoReport {
    pub stats: Vec<CoStat>,
    pub present: usize,
    pub absent: usize,
    pub pending: usize,
    pub unmapped_questions: usize,
    pub overall_attainment_pct: Option<f64>,
    pub mean_level: Option<f64>,
}

pub fn co_level(pct: f64) -> u8 {
    let p = pct + 1e-9;
    if p >= 70.0 {
        3
    } else if p >= 60.0 {
        2
    } else if p >= 50.0 {
        1
    } else {
        0
    }
}

impl Grid {
    fn blank(
        id: Option<i64>,
        name: String,
        nq: usize,
        cells: Vec<Vec<String>>,
        pass_marks: Option<f64>,
        max_marks: Vec<Option<f64>>,
    ) -> Self {
        let order = (0..cells.len()).collect();
        let mut mm = max_marks;
        mm.resize(nq, None);
        Grid {
            id,
            group_id: None,
            name,
            exam_name: db::DEFAULT_EXAM_NAME.into(),
            nq,
            cells,
            row: 0,
            col: 0,
            col_off: 0,
            fresh: false,
            state: TableState::default().with_selected(Some(0)),
            sort: None,
            order,
            pass_marks,
            max_marks: mm,
            co_map: vec![None; nq],
            co_target: db::DEFAULT_CO_TARGET,
            weight_marks: None,
            students: HashMap::new(),
            undo_stack: Vec::new(),
            edit_origin: None,
        }
    }

    fn new(
        id: i64,
        name: String,
        nq: usize,
        students: usize,
        pass_marks: Option<f64>,
        max_marks: Vec<Option<f64>>,
    ) -> Self {
        let mut g = Self::blank(Some(id), name, nq, vec![vec![String::new(); 1 + nq]; students], pass_marks, max_marks);
        g.fresh = true;
        g
    }

    fn from_rows(info: &BatchInfo, rows: &[Row], roster: Vec<StudentInfo>) -> Self {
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
        let mut g = Self::blank(
            Some(info.id),
            info.name.clone(),
            info.questions,
            cells,
            info.pass_marks,
            info.max_marks.clone(),
        );
        let mut co_map = info.co_map.clone();
        co_map.resize(info.questions, None);
        g.group_id = (info.group_id > 0).then_some(info.group_id);
        g.exam_name = info.exam_name.clone();
        g.co_map = co_map;
        g.co_target = info.co_target;
        g.weight_marks = info.weight_marks;
        g.set_roster(roster);
        g
    }

    pub fn set_roster(&mut self, roster: Vec<StudentInfo>) {
        self.students = roster
            .into_iter()
            .map(|s| (s.roll_number.trim().to_ascii_lowercase(), s))
            .collect();
    }

    pub fn student_for(&self, row: usize) -> Option<&StudentInfo> {
        let key = self.cells[row][0].trim().to_ascii_lowercase();
        if key.is_empty() { None } else { self.students.get(&key) }
    }

    pub fn has_roster(&self) -> bool {
        !self.students.is_empty()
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

    pub fn row_total(&self, row: usize) -> f64 {
        self.cells[row][1..].iter().filter_map(|s| s.trim().parse::<f64>().ok()).sum()
    }

    pub fn has_any_mark(&self, row: usize) -> bool {
        self.cells[row][1..].iter().any(|c| !c.trim().is_empty())
    }

    pub fn is_below_pass(&self, row: usize) -> bool {
        self.pass_marks.is_some_and(|p| !self.is_absent(row) && self.has_any_mark(row) && self.row_total(row) < p)
    }

    /// Average mark for 0-based question index `q` across non-absent students with an entered mark.
    pub fn question_avg(&self, q: usize) -> Option<f64> {
        let mut sum = 0.0;
        let mut count = 0usize;
        for ri in 0..self.cells.len() {
            if self.is_absent(ri) {
                continue;
            }
            if let Some(v) = self.cells[ri].get(1 + q).and_then(|s| s.trim().parse::<f64>().ok()) {
                sum += v;
                count += 1;
            }
        }
        (count > 0).then(|| sum / count as f64)
    }

    /// Average total marks across non-absent students with at least one entered mark.
    pub fn total_avg(&self) -> Option<f64> {
        let mut sum = 0.0;
        let mut count = 0usize;
        for ri in 0..self.cells.len() {
            if !self.is_absent(ri) && self.has_any_mark(ri) {
                sum += self.row_total(ri);
                count += 1;
            }
        }
        (count > 0).then(|| sum / count as f64)
    }

    /// Recomputes `order` for `sort` while keeping the cursor on the same student row.
    pub fn apply_sort(&mut self, sort: Option<SortOrder>) {
        let cur = self.order.get(self.row).copied().unwrap_or(0);
        self.sort = sort;
        let mut order: Vec<usize> = (0..self.cells.len()).collect();
        if let Some(so) = sort {
            order.sort_by(|&a, &b| self.cmp_rows(a, b, so));
        }
        self.order = order;
        self.row = self.order.iter().position(|&ri| ri == cur).unwrap_or(0);
        self.state.select(if self.order.is_empty() { None } else { Some(self.row) });
    }

    fn cmp_rows(&self, a: usize, b: usize, sort: SortOrder) -> Ordering {
        let (ra, rb) = (self.cells[a][0].as_str(), self.cells[b][0].as_str());
        let ord = match sort.field {
            SortField::Roll => cmp_roll_blanks_last(ra, rb, sort.dir),
            SortField::Total => match (self.is_absent(a), self.is_absent(b)) {
                (true, true) => cmp_roll_blanks_last(ra, rb, SortDir::Asc),
                (true, false) => return Ordering::Greater,
                (false, true) => return Ordering::Less,
                (false, false) => {
                    let c = self.row_total(a).total_cmp(&self.row_total(b));
                    let c = if sort.dir == SortDir::Desc { c.reverse() } else { c };
                    c.then_with(|| cmp_roll_blanks_last(ra, rb, SortDir::Asc))
                }
            },
        };
        ord.then_with(|| a.cmp(&b))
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

    pub fn max_for(&self, q: usize) -> Option<f64> {
        self.max_marks.get(q).copied().flatten()
    }

    pub fn has_max_marks(&self) -> bool {
        self.max_marks.iter().any(|m| m.is_some())
    }

    pub fn co_for(&self, q: usize) -> Option<&str> {
        self.co_map.get(q).and_then(|c| c.as_deref())
    }

    pub fn has_cos(&self) -> bool {
        self.co_map.iter().any(|c| c.is_some())
    }

    /// Computes per-CO attainment across present marked students (absent rows excluded).
    pub fn co_report(&self) -> CoReport {
        let mut present_rows = Vec::new();
        let mut absent = 0usize;
        let mut pending = 0usize;
        for ri in 0..self.cells.len() {
            if self.is_absent(ri) {
                absent += 1;
            } else if !self.has_any_mark(ri) {
                pending += 1;
            } else {
                present_rows.push(ri);
            }
        }
        let present = present_rows.len();

        let mut grouped: HashMap<String, Vec<usize>> = HashMap::new();
        let mut unmapped_questions = 0usize;
        for q in 0..self.nq {
            if let Some(co) = self.co_for(q) {
                grouped.entry(co.to_string()).or_default().push(q);
            } else {
                unmapped_questions += 1;
            }
        }
        let mut cos: Vec<String> = grouped.keys().cloned().collect();
        cos.sort_by(|a, b| cmp_roll(a, b));

        let mut stats = Vec::with_capacity(cos.len());
        let mut valid_pcts = Vec::new();
        let mut valid_levels = Vec::new();

        for co in cos {
            let questions = grouped.remove(&co).unwrap_or_default();
            let max_marks = if questions.iter().all(|&q| self.max_for(q).is_some()) {
                Some(questions.iter().filter_map(|&q| self.max_for(q)).sum::<f64>())
            } else {
                None
            };
            let mut sum_scored = 0.0;
            let mut attained_count = 0usize;
            for &ri in &present_rows {
                let scored: f64 = questions
                    .iter()
                    .filter_map(|&q| self.cells[ri].get(1 + q).and_then(|s| s.trim().parse::<f64>().ok()))
                    .sum();
                sum_scored += scored;
                if let Some(mx) = max_marks.filter(|&m| m > 0.0) {
                    if (scored / mx) * 100.0 + 1e-9 >= self.co_target {
                        attained_count += 1;
                    }
                }
            }
            let avg_marks = (present > 0).then(|| sum_scored / present as f64);
            let avg_pct = avg_marks.zip(max_marks).and_then(|(a, m)| (m > 0.0).then(|| (a / m) * 100.0));
            let attainment_pct = (present > 0 && max_marks.is_some_and(|m| m > 0.0))
                .then(|| (attained_count as f64 / present as f64) * 100.0);
            let level = attainment_pct.map(co_level);
            if let Some(pct) = attainment_pct {
                valid_pcts.push(pct);
            }
            if let Some(lvl) = level {
                valid_levels.push(lvl as f64);
            }
            let question_labels = questions.iter().map(|q| format!("Q{}", q + 1)).collect();
            stats.push(CoStat {
                co,
                question_labels,
                max_marks,
                present,
                absent,
                avg_marks,
                avg_pct,
                attained_count,
                attainment_pct,
                level,
            });
        }

        let overall_attainment_pct =
            (!valid_pcts.is_empty()).then(|| valid_pcts.iter().sum::<f64>() / valid_pcts.len() as f64);
        let mean_level =
            (!valid_levels.is_empty()).then(|| valid_levels.iter().sum::<f64>() / valid_levels.len() as f64);

        CoReport {
            stats,
            present,
            absent,
            pending,
            unmapped_questions,
            overall_attainment_pct,
            mean_level,
        }
    }

    pub fn is_over_max(&self, row: usize, q: usize) -> bool {
        let Some(max) = self.max_for(q) else { return false };
        if self.is_absent(row) {
            return false;
        }
        self.cells
            .get(row)
            .and_then(|r| r.get(1 + q))
            .and_then(|s| s.trim().parse::<f64>().ok())
            .is_some_and(|v| v > max)
    }

    fn push_undo(&mut self, op: UndoOp) {
        if self.undo_stack.len() >= 200 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(op);
    }

    fn begin_cell_edit(&mut self) {
        if self.edit_origin.as_ref().is_some_and(|(r, c, _)| *r == self.row && *c == self.col) {
            return;
        }
        self.flush_cell_edit();
        if let Some(val) = self.cells.get(self.row).and_then(|r| r.get(self.col)) {
            self.edit_origin = Some((self.row, self.col, val.clone()));
        }
    }

    fn flush_cell_edit(&mut self) {
        if let Some((r, c, prev)) = self.edit_origin.take() {
            if self.cells.get(r).and_then(|row| row.get(c)).is_some_and(|cur| cur != &prev) {
                self.push_undo(UndoOp::Cell { row: r, col: c, prev });
            }
        }
    }

    /// Checks that every cell is filled in and within max marks, or returns the offending cell and a message.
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
                    Ok(v) if v >= 0.0 && v.is_finite() => {
                        if let Some(max) = self.max_for(q) {
                            if v > max {
                                return Err((
                                    i,
                                    1 + q,
                                    format!(
                                        "Row {} (roll {roll}): Q{} mark {} exceeds max ({}).",
                                        i + 1,
                                        q + 1,
                                        db::fmt(v),
                                        db::fmt(max)
                                    ),
                                ));
                            }
                        }
                    }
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

pub struct BatchHubState {
    pub group: BatchGroupInfo,
    pub assessments: Vec<BatchInfo>,
    pub roster_count: usize,
    pub table_state: TableState,
}

#[derive(Clone, Debug)]
pub struct ConsolidatedCell {
    pub scaled: f64,
    pub absent: bool,
    pub pending: bool,
}

#[derive(Clone, Debug)]
pub struct ConsolidatedRow {
    pub prn: String,
    pub name: String,
    pub roll_number: String,
    pub cells: Vec<ConsolidatedCell>,
    pub grand_total: f64,
    pub has_any: bool,
    pub all_absent: bool,
}

pub struct ConsolidatedState {
    pub group: BatchGroupInfo,
    pub assessments: Vec<BatchInfo>,
    pub rows: Vec<ConsolidatedRow>,
    pub order: Vec<usize>,
    pub sort: Option<SortOrder>,
    pub row: usize,
    pub col_off: usize,
    pub table_state: TableState,
    pub has_roster: bool,
    pub unscaled_weights: bool,
}

impl ConsolidatedState {
    pub fn build(conn: &Connection, group_id: i64) -> rusqlite::Result<Option<Self>> {
        let Some((group, assessments)) = db::load_group(conn, group_id)? else {
            return Ok(None);
        };
        let roster = db::load_group_students(conn, group_id)?;
        let has_roster = !roster.is_empty();
        let roster_map: HashMap<String, StudentInfo> = roster
            .iter()
            .map(|s| (s.roll_number.trim().to_ascii_lowercase(), s.clone()))
            .collect();

        let mut per_exam_rows: Vec<Vec<Row>> = Vec::with_capacity(assessments.len());
        let mut by_key_exam: Vec<HashMap<String, &Row>> = Vec::with_capacity(assessments.len());
        for a in &assessments {
            let rows = db::load(conn, a.id)?.map(|(_, r)| r).unwrap_or_default();
            per_exam_rows.push(rows);
        }

        // Collect canonical student keys (preserving roster order first, then first-seen rolls).
        let mut ordered_keys: Vec<(String, String)> = Vec::new(); // (key, display_roll)
        let mut seen = HashSet::new();
        for s in &roster {
            let key = s.roll_number.trim().to_ascii_lowercase();
            if !key.is_empty() && seen.insert(key.clone()) {
                ordered_keys.push((key, s.roll_number.clone()));
            }
        }
        for (a_idx, rows) in per_exam_rows.iter().enumerate() {
            for (ri, (roll, marks, absent)) in rows.iter().enumerate() {
                let t = roll.trim();
                let has_m = marks.iter().any(|m| m.is_some());
                if t.is_empty() && !has_m && !absent {
                    continue;
                }
                let key = if t.is_empty() {
                    format!("__row_{a_idx}_{ri}")
                } else {
                    t.to_ascii_lowercase()
                };
                if seen.insert(key.clone()) {
                    ordered_keys.push((key, roll.clone()));
                }
            }
        }

        for rows in &per_exam_rows {
            let mut m = HashMap::new();
            for (ri, r) in rows.iter().enumerate() {
                let t = r.0.trim();
                let key = if t.is_empty() {
                    format!("__row_{}_{ri}", by_key_exam.len())
                } else {
                    t.to_ascii_lowercase()
                };
                m.entry(key).or_insert(r);
            }
            by_key_exam.push(m);
        }

        let unscaled_weights = assessments
            .iter()
            .any(|a| a.weight_marks.is_some() && a.raw_max_total().is_none());

        let mut out_rows = Vec::with_capacity(ordered_keys.len());
        for (key, roll_disp) in ordered_keys {
            let st = roster_map.get(&key);
            let mut cells = Vec::with_capacity(assessments.len());
            let mut grand_total = 0.0;
            let mut has_any = false;
            let mut absent_cnt = 0usize;
            for (a_idx, a) in assessments.iter().enumerate() {
                if let Some((_r, marks, absent)) = by_key_exam[a_idx].get(&key).copied() {
                    if *absent {
                        absent_cnt += 1;
                        cells.push(ConsolidatedCell { scaled: 0.0, absent: true, pending: false });
                    } else if !marks.iter().any(|m| m.is_some()) {
                        cells.push(ConsolidatedCell { scaled: 0.0, absent: false, pending: true });
                    } else {
                        let raw: f64 = marks.iter().flatten().sum();
                        let scaled = raw * a.scale_factor();
                        grand_total += scaled;
                        has_any = true;
                        cells.push(ConsolidatedCell { scaled, absent: false, pending: false });
                    }
                } else {
                    cells.push(ConsolidatedCell { scaled: 0.0, absent: false, pending: true });
                }
            }
            let all_absent = !assessments.is_empty() && absent_cnt > 0 && !has_any;
            out_rows.push(ConsolidatedRow {
                prn: st.map(|s| s.prn.clone()).unwrap_or_default(),
                name: st.map(|s| s.name.clone()).unwrap_or_default(),
                roll_number: roll_disp,
                cells,
                grand_total,
                has_any,
                all_absent,
            });
        }

        let order: Vec<usize> = (0..out_rows.len()).collect();
        let sel = if order.is_empty() { None } else { Some(0) };
        Ok(Some(ConsolidatedState {
            group,
            assessments,
            rows: out_rows,
            order,
            sort: None,
            row: 0,
            col_off: 0,
            table_state: TableState::default().with_selected(sel),
            has_roster,
            unscaled_weights,
        }))
    }

    pub fn grand_max(&self) -> Option<f64> {
        if self.assessments.is_empty() {
            return None;
        }
        self.assessments
            .iter()
            .map(|a| a.effective_max())
            .collect::<Option<Vec<_>>>()
            .map(|v| v.into_iter().sum())
    }

    pub fn is_below_pass(&self, ri: usize) -> bool {
        let Some(r) = self.rows.get(ri) else { return false };
        self.group.pass_marks.is_some_and(|p| !r.all_absent && r.has_any && r.grand_total < p)
    }

    pub fn apply_sort(&mut self, sort: Option<SortOrder>) {
        let cur = self.order.get(self.row).copied().unwrap_or(0);
        self.sort = sort;
        let mut order: Vec<usize> = (0..self.rows.len()).collect();
        if let Some(so) = sort {
            order.sort_by(|&a, &b| {
                let (ra, rb) = (&self.rows[a], &self.rows[b]);
                let ord = match so.field {
                    SortField::Roll => cmp_roll_blanks_last(&ra.roll_number, &rb.roll_number, so.dir),
                    SortField::Total => match (ra.all_absent, rb.all_absent) {
                        (true, true) => cmp_roll_blanks_last(&ra.roll_number, &rb.roll_number, SortDir::Asc),
                        (true, false) => Ordering::Greater,
                        (false, true) => Ordering::Less,
                        (false, false) => {
                            let c = ra.grand_total.total_cmp(&rb.grand_total);
                            let c = if so.dir == SortDir::Desc { c.reverse() } else { c };
                            c.then_with(|| cmp_roll_blanks_last(&ra.roll_number, &rb.roll_number, SortDir::Asc))
                        }
                    },
                };
                ord.then_with(|| a.cmp(&b))
            });
        }
        self.order = order;
        self.row = self.order.iter().position(|&ri| ri == cur).unwrap_or(0);
        self.table_state
            .select(if self.order.is_empty() { None } else { Some(self.row) });
    }
}

pub enum AttainMode {
    Assessment,
    Combined {
        group: BatchGroupInfo,
        assessments: Vec<BatchInfo>,
        report: CoReport,
        return_to: Screen,
    },
}

/// Aggregates CO attainment across all assessments in a batch group (using assessment scaling if set, present only).
pub fn compute_batch_co_report(
    conn: &Connection,
    group_id: i64,
) -> rusqlite::Result<Option<(BatchGroupInfo, Vec<BatchInfo>, CoReport)>> {
    let Some((group, assessments)) = db::load_group(conn, group_id)? else {
        return Ok(None);
    };
    let roster = db::load_group_students(conn, group_id)?;

    let mut per_exam_rows: Vec<Vec<Row>> = Vec::with_capacity(assessments.len());
    for a in &assessments {
        per_exam_rows.push(db::load(conn, a.id)?.map(|(_, r)| r).unwrap_or_default());
    }

    let mut ordered_keys: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    for s in &roster {
        let key = s.roll_number.trim().to_ascii_lowercase();
        if !key.is_empty() && seen.insert(key.clone()) {
            ordered_keys.push(key);
        }
    }
    for (a_idx, rows) in per_exam_rows.iter().enumerate() {
        for (ri, (roll, marks, absent)) in rows.iter().enumerate() {
            let t = roll.trim();
            let has_m = marks.iter().any(|m| m.is_some());
            if t.is_empty() && !has_m && !absent {
                continue;
            }
            let key = if t.is_empty() {
                format!("__row_{a_idx}_{ri}")
            } else {
                t.to_ascii_lowercase()
            };
            if seen.insert(key.clone()) {
                ordered_keys.push(key);
            }
        }
    }

    let mut by_exam_key: Vec<HashMap<String, &Row>> = Vec::with_capacity(assessments.len());
    for (a_idx, rows) in per_exam_rows.iter().enumerate() {
        let mut m = HashMap::new();
        for (ri, r) in rows.iter().enumerate() {
            let t = r.0.trim();
            let key = if t.is_empty() {
                format!("__row_{a_idx}_{ri}")
            } else {
                t.to_ascii_lowercase()
            };
            m.entry(key).or_insert(r);
        }
        by_exam_key.push(m);
    }

    let scales: Vec<f64> = assessments.iter().map(|a| a.scale_factor()).collect();

    let mut grouped: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
    let mut unmapped_questions = 0usize;
    for (a_idx, a) in assessments.iter().enumerate() {
        for q in 0..a.questions {
            if let Some(co) = a.co_map.get(q).and_then(|c| c.as_deref()) {
                grouped.entry(co.to_string()).or_default().push((a_idx, q));
            } else {
                unmapped_questions += 1;
            }
        }
    }
    let mut cos: Vec<String> = grouped.keys().cloned().collect();
    cos.sort_by(|a, b| cmp_roll(a, b));

    let mut batch_present = 0usize;
    let mut batch_absent = 0usize;
    let mut batch_pending = 0usize;
    for key in &ordered_keys {
        let any_m = (0..assessments.len()).any(|ai| {
            by_exam_key[ai]
                .get(key)
                .is_some_and(|(_, m, ab)| !ab && m.iter().any(|x| x.is_some()))
        });
        let any_ab = (0..assessments.len()).any(|ai| by_exam_key[ai].get(key).is_some_and(|(_, _, ab)| *ab));
        if any_m {
            batch_present += 1;
        } else if any_ab {
            batch_absent += 1;
        } else {
            batch_pending += 1;
        }
    }

    let mut stats = Vec::with_capacity(cos.len());
    let mut valid_pcts = Vec::new();
    let mut valid_levels = Vec::new();

    for co in cos {
        let items = grouped.remove(&co).unwrap_or_default();
        let all_have_max = items
            .iter()
            .all(|&(ai, q)| assessments[ai].max_marks.get(q).copied().flatten().is_some());
        let max_marks = if all_have_max {
            Some(
                items
                    .iter()
                    .filter_map(|&(ai, q)| assessments[ai].max_marks.get(q).copied().flatten().map(|m| m * scales[ai]))
                    .sum::<f64>(),
            )
        } else {
            None
        };

        let mut covering_exams: Vec<usize> = items.iter().map(|&(ai, _)| ai).collect();
        covering_exams.sort_unstable();
        covering_exams.dedup();

        let mut present = 0usize;
        let mut absent = 0usize;
        let mut sum_scored = 0.0;
        let mut attained_count = 0usize;

        for key in &ordered_keys {
            let any_m = covering_exams.iter().any(|&ai| {
                by_exam_key[ai]
                    .get(key)
                    .is_some_and(|(_, m, ab)| !ab && m.iter().any(|x| x.is_some()))
            });
            let any_ab = covering_exams
                .iter()
                .any(|&ai| by_exam_key[ai].get(key).is_some_and(|(_, _, ab)| *ab));
            if !any_m {
                if any_ab {
                    absent += 1;
                }
                continue;
            }
            present += 1;
            let scored: f64 = items
                .iter()
                .filter_map(|&(ai, q)| {
                    by_exam_key[ai]
                        .get(key)
                        .and_then(|(_, m, ab)| if *ab { None } else { m.get(q).copied().flatten() })
                        .map(|v| v * scales[ai])
                })
                .sum();
            sum_scored += scored;
            if let Some(mx) = max_marks.filter(|&m| m > 0.0) {
                if (scored / mx) * 100.0 + 1e-9 >= group.co_target {
                    attained_count += 1;
                }
            }
        }

        let avg_marks = (present > 0).then(|| sum_scored / present as f64);
        let avg_pct = avg_marks.zip(max_marks).and_then(|(a, m)| (m > 0.0).then(|| (a / m) * 100.0));
        let attainment_pct = (present > 0 && max_marks.is_some_and(|m| m > 0.0))
            .then(|| (attained_count as f64 / present as f64) * 100.0);
        let level = attainment_pct.map(co_level);
        if let Some(pct) = attainment_pct {
            valid_pcts.push(pct);
        }
        if let Some(lvl) = level {
            valid_levels.push(lvl as f64);
        }
        let question_labels = items
            .iter()
            .map(|&(ai, q)| format!("{}: Q{}", assessments[ai].exam_name, q + 1))
            .collect();
        stats.push(CoStat {
            co,
            question_labels,
            max_marks,
            present,
            absent,
            avg_marks,
            avg_pct,
            attained_count,
            attainment_pct,
            level,
        });
    }

    let overall_attainment_pct =
        (!valid_pcts.is_empty()).then(|| valid_pcts.iter().sum::<f64>() / valid_pcts.len() as f64);
    let mean_level =
        (!valid_levels.is_empty()).then(|| valid_levels.iter().sum::<f64>() / valid_levels.len() as f64);

    Ok(Some((
        group,
        assessments,
        CoReport {
            stats,
            present: batch_present,
            absent: batch_absent,
            pending: batch_pending,
            unmapped_questions,
            overall_attainment_pct,
            mean_level,
        },
    )))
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
    pub query: QueryState,
    pub student_view: StudentViewState,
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
            query: QueryState::default(),
            student_view: StudentViewState { return_to: Screen::Menu, ..Default::default() },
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
                Modal::WeightInput(id, buf, err) => self.key_weight_modal(key, id, buf, err),
                Modal::RenameAssessment(id, buf, err) => self.key_rename_modal(key, id, buf, err),
                Modal::AckForm { group_id, batch_name, fields, focus, error } => {
                    self.key_ack_form_modal(key, group_id, batch_name, fields, focus, error)
                }
                Modal::Ff876Identifiers { group_id, batch_name, meta, options, focus } => {
                    self.key_ff876_identifiers_modal(
                        key, group_id, batch_name, meta, options, focus,
                    )
                }
            }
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
        }
    }

    fn run_action(&mut self, action: Action) {
        match action {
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
        }
    }

    // ---- menu ----
    fn key_menu(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => self.menu_sel = self.menu_sel.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => self.menu_sel = (self.menu_sel + 1).min(4),
            KeyCode::Char('n') => self.menu_sel = 0,
            KeyCode::Char('v') => self.menu_sel = 1,
            KeyCode::Char('m' | '/') => self.menu_sel = 2,
            KeyCode::Char('s') => self.menu_sel = 3,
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

    fn start_setup(&mut self) {
        self.setup = Setup { fields: Default::default(), focus: 0, error: None };
        self.screen = Screen::Setup;
    }

    // ---- setup form ----
    fn key_setup(&mut self, key: KeyEvent) {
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

    fn submit_setup(&mut self) {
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
                    if let Ok(Some((info, rows))) = db::load(&self.conn, id) {
                        let stored_roster = db::load_students(&self.conn, id).unwrap_or_default();
                        let mut g = Grid::from_rows(&info, &rows, stored_roster);
                        g.col = 1.min(g.ncols().saturating_sub(1));
                        self.grid = Some(g);
                        self.screen = Screen::Entry;
                        self.status = Some((format!("Pre-filled {} roll numbers from file.", info.students), true));
                        if want_per_q_max {
                            self.open_max_modal();
                        }
                        return;
                    }
                }
                if let Ok(Some((info, rows))) = db::load(&self.conn, id) {
                    let stored_roster = db::load_students(&self.conn, id).unwrap_or_default();
                    self.grid = Some(Grid::from_rows(&info, &rows, stored_roster));
                } else {
                    self.grid = Some(Grid::new(id, name, questions, students, pass_marks, max_marks));
                }
                self.screen = Screen::Entry;
                if want_per_q_max {
                    self.open_max_modal();
                }
            }
            Err(e) => self.err(format!("Could not create the batch: {e}")),
        }
    }

    // ---- entry grid ----
    fn key_entry(&mut self, key: KeyEvent) {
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
            self.open_max_modal();
            return;
        }
        if ctrl && key.code == KeyCode::Char('o') {
            if let Some(g) = self.grid.as_mut() {
                g.flush_cell_edit();
            }
            self.commit_current();
            self.open_co_modal();
            return;
        }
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
        // A repeated roll number or out-of-range mark must be fixed before the cursor can leave the cell.
        let navigates = matches!(
            key.code,
            KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right | KeyCode::PageUp
                | KeyCode::PageDown | KeyCode::Home | KeyCode::End | KeyCode::Tab | KeyCode::BackTab | KeyCode::Enter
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
        if navigates && g.col >= 1 {
            let q = g.col - 1;
            if g.is_over_max(g.row, q) {
                let max = g.max_for(q).unwrap_or(0.0);
                self.status = Some((
                    format!(
                        "Row {}: Q{} mark {} exceeds max ({}). Fix or Ctrl+Z to undo.",
                        g.row + 1,
                        q + 1,
                        g.cells[g.row][g.col].trim(),
                        db::fmt(max)
                    ),
                    false,
                ));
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
                g.begin_cell_edit();
                g.cells[g.row][g.col].pop();
            }
            KeyCode::Delete => {
                g.begin_cell_edit();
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

    fn undo_entry(&mut self) {
        let Some(g) = self.grid.as_mut() else { return };
        // If actively editing the current cell and it changed, restore it directly first.
        if let Some((r, c, prev)) = g.edit_origin.take() {
            if r < g.cells.len() && c < g.ncols() && g.cells[r][c] != prev {
                g.cells[r][c] = prev;
                g.row = r;
                g.col = c;
                let col_name = if c == 0 { "Roll".to_string() } else { format!("Q{c}") };
                self.commit_cell(r, c);
                self.status = Some((format!("Undid edit in row {}, {col_name}.", r + 1), true));
                return;
            }
        }
        let Some(op) = g.undo_stack.pop() else {
            self.status = Some(("Nothing to undo.".into(), false));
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
                    self.status = Some((format!("Undid edit in row {}, {col_name}.", row + 1), true));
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
                    self.status = Some((format!("Undid absent change in row {}.", row + 1), true));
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
                    self.status = Some((format!("Undid row {} insertion.", at + 1), true));
                }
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
                self.status = Some((format!("Restored deleted row {}.", at + 1), true));
            }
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
        g.flush_cell_edit();
        let prev_marks = g.cells[row][1..].to_vec();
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

    fn delete_current_row(&mut self) {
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
                self.status = Some(("Progress is saved in the database. Press e to keep editing.".into(), true));
            }
            None => {
                self.grid = None;
                self.view_sort = None;
                self.open_menu();
            }
        }
    }

    // ---- batch list ----
    fn open_list(&mut self) {
        self.refresh_list();
        self.screen = Screen::List;
    }

    fn refresh_list(&mut self) {
        self.batches = db::list_groups(&self.conn).unwrap_or_default();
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
            KeyCode::Esc | KeyCode::Char('q') => self.open_menu(),
            KeyCode::Up | KeyCode::Char('k') if n > 0 => self.list_state.select(Some(sel.saturating_sub(1))),
            KeyCode::Down | KeyCode::Char('j') if n > 0 => self.list_state.select(Some((sel + 1).min(n - 1))),
            KeyCode::Home if n > 0 => self.list_state.select(Some(0)),
            KeyCode::End if n > 0 => self.list_state.select(Some(n - 1)),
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
    fn open_batch(&mut self, group_id: i64) {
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

    fn key_batch(&mut self, key: KeyEvent) {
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

    fn key_add_assessment_modal(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        default_students: usize,
        has_roster: bool,
        mut fields: [String; 5],
        mut focus: usize,
        _err: Option<String>,
    ) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Tab | KeyCode::Down => {
                focus = (focus + 1) % 5;
                self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
            }
            KeyCode::BackTab | KeyCode::Up => {
                focus = (focus + 4) % 5;
                self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
            }
            KeyCode::Backspace => {
                if focus == 4 {
                    fields[4].clear();
                } else {
                    fields[focus].pop();
                }
                self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
            }
            KeyCode::Delete => {
                fields[focus].clear();
                self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                let f = &mut fields[focus];
                match focus {
                    0 => {
                        if f.chars().count() < 32 {
                            f.push(c);
                        }
                    }
                    1 | 2 => {
                        if c.is_ascii_digit() && f.len() < 4 {
                            f.push(c);
                        }
                    }
                    3 => {
                        if f.len() < 8 && (c.is_ascii_digit() || (c == '.' && !f.contains('.'))) {
                            f.push(c);
                        }
                    }
                    _ => match c {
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
                }
                self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
            }
            KeyCode::Enter => {
                if focus < 4 && fields[0].trim().is_empty() {
                    self.modal = Some(Modal::AddAssessment {
                        group_id,
                        default_students,
                        has_roster,
                        fields,
                        focus: 0,
                        error: Some("Enter an assessment name (e.g. Mid Sem, Practicals, End Sem).".into()),
                    });
                    return;
                }
                if focus < 4 {
                    focus += 1;
                    self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
                    return;
                }
                let exam_name = fields[0].trim().to_string();
                let questions = fields[1].trim().parse::<usize>().unwrap_or(0);
                let students_override = if fields[2].trim().is_empty() {
                    Ok(None)
                } else {
                    match fields[2].trim().parse::<usize>() {
                        Ok(n) if (1..=1000).contains(&n) => Ok(Some(n)),
                        _ => Err(()),
                    }
                };
                let weight_marks = if fields[3].trim().is_empty() {
                    Ok(None)
                } else {
                    match fields[3].trim().parse::<f64>() {
                        Ok(v) if v > 0.0 && v.is_finite() => Ok(Some(v)),
                        _ => Err(()),
                    }
                };
                let want_per_q_max = fields[4] == "y";
                let problem = if exam_name.is_empty() {
                    Some((0, "Enter an assessment name (e.g. Mid Sem, Practicals).".into()))
                } else if !(1..=50).contains(&questions) {
                    Some((1, "Questions must be between 1 and 50.".into()))
                } else if students_override.is_err() {
                    Some((2, "Students must be 1–1000 or blank (uses batch roster).".into()))
                } else if weight_marks.is_err() {
                    Some((3, "Weight/scale marks must be positive or blank.".into()))
                } else {
                    None
                };
                if let Some((err_focus, msg)) = problem {
                    self.modal = Some(Modal::AddAssessment {
                        group_id,
                        default_students,
                        has_roster,
                        fields,
                        focus: err_focus,
                        error: Some(msg),
                    });
                    return;
                }
                let max_marks = vec![None; questions];
                match db::create_assessment(
                    &self.conn,
                    group_id,
                    &exam_name,
                    questions,
                    students_override.unwrap_or(None),
                    None,
                    &max_marks,
                    weight_marks.unwrap_or(None),
                ) {
                    Ok(id) => {
                        if let Ok(Some((info, rows))) = db::load(&self.conn, id) {
                            let roster = db::load_students(&self.conn, id).unwrap_or_default();
                            let mut g = Grid::from_rows(&info, &rows, roster);
                            // If roll numbers are already pre-filled from batch, start cursor on Q1.
                            if g.cells.first().is_some_and(|r| !r[0].trim().is_empty()) {
                                g.col = 1.min(g.ncols().saturating_sub(1));
                            }
                            self.grid = Some(g);
                            self.screen = Screen::Entry;
                            self.status = Some((format!("Created assessment \"{exam_name}\" with shared roster."), true));
                            if want_per_q_max {
                                self.open_max_modal();
                            }
                        }
                    }
                    Err(e) => self.err(format!("Could not create assessment: {e}")),
                }
            }
            _ => self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None }),
        }
    }

    fn key_weight_modal(&mut self, key: KeyEvent, id: i64, mut buf: String, _err: Option<String>) {
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Backspace => {
                buf.pop();
                self.modal = Some(Modal::WeightInput(id, buf, None));
            }
            KeyCode::Delete => {
                buf.clear();
                self.modal = Some(Modal::WeightInput(id, buf, None));
            }
            KeyCode::Char(c)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && buf.len() < 8
                    && (c.is_ascii_digit() || (c == '.' && !buf.contains('.'))) =>
            {
                buf.push(c);
                self.modal = Some(Modal::WeightInput(id, buf, None));
            }
            KeyCode::Enter => {
                let raw = buf.trim();
                let val = if raw.is_empty() {
                    None
                } else {
                    match raw.parse::<f64>() {
                        Ok(v) if v > 0.0 && v.is_finite() => Some(v),
                        _ => {
                            self.modal = Some(Modal::WeightInput(
                                id,
                                buf,
                                Some("Enter a positive number (or leave blank for raw total).".into()),
                            ));
                            return;
                        }
                    }
                };
                if let Err(e) = db::set_weight_marks(&self.conn, id, val) {
                    return self.err(format!("Could not save weightage: {e}"));
                }
                if let Some(g) = self.grid.as_mut().filter(|g| g.id == Some(id)) {
                    g.weight_marks = val;
                }
                if let Some(gid) = self.batch_hub.as_ref().map(|h| h.group.id) {
                    if self.screen == Screen::Batch {
                        self.open_batch(gid);
                    }
                }
                self.status = Some((
                    match val {
                        Some(w) => format!("Assessment scaled to {} marks for consolidated total.", db::fmt(w)),
                        None => "Cleared scaling (using raw total).".into(),
                    },
                    true,
                ));
            }
            _ => self.modal = Some(Modal::WeightInput(id, buf, None)),
        }
    }

    fn key_rename_modal(&mut self, key: KeyEvent, id: i64, mut buf: String, _err: Option<String>) {
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Backspace => {
                buf.pop();
                self.modal = Some(Modal::RenameAssessment(id, buf, None));
            }
            KeyCode::Delete => {
                buf.clear();
                self.modal = Some(Modal::RenameAssessment(id, buf, None));
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) && !c.is_control() && buf.chars().count() < 32 => {
                buf.push(c);
                self.modal = Some(Modal::RenameAssessment(id, buf, None));
            }
            KeyCode::Enter => {
                let name = buf.trim().to_string();
                if name.is_empty() {
                    self.modal = Some(Modal::RenameAssessment(id, buf, Some("Assessment name cannot be empty.".into())));
                    return;
                }
                if let Err(e) = db::rename_assessment(&self.conn, id, &name) {
                    return self.err(format!("Could not rename assessment: {e}"));
                }
                if let Some(g) = self.grid.as_mut().filter(|g| g.id == Some(id)) {
                    g.exam_name = name.clone();
                }
                if let Some(gid) = self.batch_hub.as_ref().map(|h| h.group.id) {
                    if self.screen == Screen::Batch {
                        self.open_batch(gid);
                    }
                }
                self.status = Some((format!("Renamed assessment to \"{name}\"."), true));
            }
            _ => self.modal = Some(Modal::RenameAssessment(id, buf, None)),
        }
    }

    // ---- consolidated batch sheet ----
    fn open_consolidated(&mut self, group_id: i64) {
        match ConsolidatedState::build(&self.conn, group_id) {
            Ok(Some(cs)) => {
                self.consolidated = Some(cs);
                self.screen = Screen::Consolidated;
            }
            Ok(None) => self.open_list(),
            Err(e) => self.err(format!("Could not load consolidated marks: {e}")),
        }
    }

    fn key_consolidated(&mut self, key: KeyEvent) {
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

    fn export_consolidated_for(&mut self, cs: &ConsolidatedState, typst: bool) {
        let headers: Vec<String> = cs
            .assessments
            .iter()
            .map(|a| match a.effective_max() {
                Some(m) => format!("{} (/{})", a.exam_name, db::fmt(m)),
                None => a.exam_name.clone(),
            })
            .collect();
        let rows: Vec<db::ConsolidatedCsvRow> = cs
            .order
            .iter()
            .map(|&ri| {
                let r = &cs.rows[ri];
                let scores = r
                    .cells
                    .iter()
                    .map(|c| {
                        if c.absent {
                            "A".into()
                        } else if c.pending {
                            String::new()
                        } else {
                            db::fmt((c.scaled * 100.0).round() / 100.0)
                        }
                    })
                    .collect();
                let grand_total = if r.all_absent {
                    "A".into()
                } else if r.has_any {
                    db::fmt((r.grand_total * 100.0).round() / 100.0)
                } else {
                    String::new()
                };
                let status = if r.all_absent {
                    "Absent"
                } else if cs.is_below_pass(ri) {
                    "Below Pass"
                } else if cs.group.pass_marks.is_some() && r.has_any {
                    "Pass"
                } else if r.has_any {
                    "Marked"
                } else {
                    "Pending"
                };
                db::ConsolidatedCsvRow {
                    prn: r.prn.clone(),
                    name: r.name.clone(),
                    roll_number: r.roll_number.clone(),
                    scores,
                    grand_total,
                    status: status.into(),
                }
            })
            .collect();
        let res = if typst {
            let grand_hdr = match cs.grand_max() {
                Some(gm) => format!("Grand (/{})", db::fmt(gm)),
                None => "Grand Total".into(),
            };
            let pass_part = cs
                .group
                .pass_marks
                .map(|p| format!(" · Pass ≥ {}", db::fmt(p)))
                .unwrap_or_default();
            let sub = format!(
                "Students: {} · Assessments: {}{pass_part}",
                cs.rows.len(),
                cs.assessments.len()
            );
            db::export_consolidated_typst(
                &cs.group.name,
                cs.group.id,
                cs.has_roster,
                &headers,
                &grand_hdr,
                &rows,
                &sub,
            )
        } else {
            db::export_consolidated_csv(&cs.group.name, cs.group.id, cs.has_roster, &headers, &rows)
        };
        match res {
            Ok(p) => self.status = Some((format!("Exported {p}"), true)),
            Err(e) => self.err(format!("Export failed: {e}")),
        }
    }

    fn export_consolidated_group(&mut self, group_id: i64, typst: bool) {
        match ConsolidatedState::build(&self.conn, group_id) {
            Ok(Some(cs)) => self.export_consolidated_for(&cs, typst),
            Ok(None) => self.err("That batch no longer exists.".into()),
            Err(e) => self.err(format!("Export failed: {e}")),
        }
    }

    fn key_export_menu(&mut self, key: KeyEvent, title: String, items: Vec<ExportItem>, mut sel: usize) {
        if items.is_empty() {
            return;
        }
        let n = items.len();
        sel = sel.min(n - 1);
        match key.code {
            KeyCode::Esc | KeyCode::Char('q' | 'Q') => {}
            KeyCode::Up | KeyCode::Char('k') => {
                sel = (sel + n - 1) % n;
                self.modal = Some(Modal::ExportMenu { title, items, sel });
            }
            KeyCode::Down | KeyCode::Char('j') => {
                sel = (sel + 1) % n;
                self.modal = Some(Modal::ExportMenu { title, items, sel });
            }
            KeyCode::Home => {
                self.modal = Some(Modal::ExportMenu { title, items, sel: 0 });
            }
            KeyCode::End => {
                self.modal = Some(Modal::ExportMenu { title, items, sel: n - 1 });
            }
            KeyCode::Enter => {
                let action = items[sel].action.clone();
                self.run_export_action(action);
            }
            KeyCode::Char(c) if ('1'..='9').contains(&c) => {
                let idx = (c as usize) - ('1' as usize);
                if idx < n {
                    let action = items[idx].action.clone();
                    self.run_export_action(action);
                } else {
                    self.modal = Some(Modal::ExportMenu { title, items, sel });
                }
            }
            _ => self.modal = Some(Modal::ExportMenu { title, items, sel }),
        }
    }

    fn run_export_action(&mut self, action: ExportAction) {
        match action {
            ExportAction::GroupMarks { group_id, typst } => self.export_group(group_id, typst),
            ExportAction::Assessment { id, order, typst } => {
                if typst {
                    self.export_typst(id, order.as_deref());
                } else {
                    self.export(id, order.as_deref());
                }
            }
            ExportAction::Consolidated { group_id, typst } => {
                self.export_consolidated_group(group_id, typst);
            }
            ExportAction::CombinedCo { group_id, typst } => {
                match compute_batch_co_report(&self.conn, group_id) {
                    Ok(Some((group, _, report))) => {
                        self.write_co_export(&group.name, group.id, group.co_target, &report, true, typst);
                    }
                    Ok(None) => self.err("That batch no longer exists.".into()),
                    Err(e) => self.err(format!("CO export failed: {e}")),
                }
            }
            ExportAction::CurrentCo { typst } => self.export_attainment(typst),
            ExportAction::Query { typst } => {
                let recs: Vec<&QueryRecord> = self
                    .query
                    .filtered
                    .iter()
                    .map(|&i| &self.query.records[i])
                    .collect();
                let res = if typst {
                    db::export_query_typst(&recs)
                } else {
                    db::export_query_csv(&recs)
                };
                self.status = Some(match res {
                    Ok(path) => (format!("Exported {} matches to {path}", recs.len()), true),
                    Err(e) => (format!("Export failed: {e}"), false),
                });
            }
            ExportAction::StudentTypst => {
                if let Some(rec) = self.student_view.current() {
                    self.status = Some(match db::export_student_typst(rec) {
                        Ok(path) => (format!("Exported {path}"), true),
                        Err(e) => (format!("Export failed: {e}"), false),
                    });
                }
            }
            ExportAction::Ff876Form(gid) => self.open_ack_form_modal(gid),
        }
    }

    fn open_batch_attainment(&mut self, group_id: i64, return_to: Screen) {
        match compute_batch_co_report(&self.conn, group_id) {
            Ok(Some((group, assessments, report))) => {
                self.attain_sel = 0;
                self.attain_mode = AttainMode::Combined { group, assessments, report, return_to };
                self.screen = Screen::Attainment;
            }
            Ok(None) => self.open_list(),
            Err(e) => self.err(format!("Could not compute CO attainment: {e}")),
        }
    }

    fn open_ack_form_modal(&mut self, group_id: i64) {
        let batch_name = db::load_group(&self.conn, group_id)
            .ok()
            .flatten()
            .map(|(g, _)| g.name)
            .unwrap_or_default();
        let meta = db::load_ack_meta(&self.conn, group_id).unwrap_or_default();
        let year_div_branch = if meta.year_div_branch.trim().is_empty() {
            batch_name.clone()
        } else {
            meta.year_div_branch
        };
        let fields = [
            meta.department,
            meta.course_name,
            meta.course_code,
            year_div_branch,
            meta.faculty_name,
            meta.viewing_slot,
        ];
        self.modal = Some(Modal::AckForm {
            group_id,
            batch_name,
            fields,
            focus: 0,
            error: None,
        });
    }

    fn key_ack_form_modal(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        mut fields: [String; 6],
        mut focus: usize,
        _err: Option<String>,
    ) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Tab | KeyCode::Down => {
                focus = (focus + 1) % 6;
                self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus, error: None });
            }
            KeyCode::BackTab | KeyCode::Up => {
                focus = (focus + 5) % 6;
                self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus, error: None });
            }
            KeyCode::Backspace => {
                fields[focus].pop();
                self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus, error: None });
            }
            KeyCode::Delete => {
                fields[focus].clear();
                self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus, error: None });
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                if fields[focus].chars().count() < 80 {
                    fields[focus].push(c);
                }
                self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus, error: None });
            }
            KeyCode::Enter => {
                if focus < 5 {
                    focus += 1;
                    self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus, error: None });
                    return;
                }
                let meta = db::AckFormMeta {
                    department: fields[0].trim().to_string(),
                    course_name: fields[1].trim().to_string(),
                    course_code: fields[2].trim().to_string(),
                    year_div_branch: fields[3].trim().to_string(),
                    faculty_name: fields[4].trim().to_string(),
                    viewing_slot: fields[5].trim().to_string(),
                };
                if let Err(e) = db::save_ack_meta(&self.conn, group_id, &meta) {
                    return self.err(format!("Could not save FF:876 details: {e}"));
                }
                self.modal = Some(Modal::Ff876Identifiers {
                    group_id,
                    batch_name,
                    meta,
                    options: db::Ff876IdentifierOptions::default(),
                    focus: 0,
                });
            }
            _ => self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus, error: None }),
        }
    }

    fn key_ff876_identifiers_modal(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        meta: db::AckFormMeta,
        mut options: db::Ff876IdentifierOptions,
        mut focus: usize,
    ) {
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Tab | KeyCode::Down | KeyCode::Right
            | KeyCode::BackTab | KeyCode::Up | KeyCode::Left => {
                focus = (focus + 1) % 2;
                self.modal = Some(Modal::Ff876Identifiers {
                    group_id, batch_name, meta, options, focus,
                });
            }
            KeyCode::Char(' ') => {
                if focus == 0 {
                    options.include_roll = !options.include_roll;
                } else {
                    options.include_prn = !options.include_prn;
                }
                self.modal = Some(Modal::Ff876Identifiers {
                    group_id, batch_name, meta, options, focus,
                });
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                options.include_roll = !options.include_roll;
                self.modal = Some(Modal::Ff876Identifiers {
                    group_id, batch_name, meta, options, focus,
                });
            }
            KeyCode::Char('p') | KeyCode::Char('P') => {
                options.include_prn = !options.include_prn;
                self.modal = Some(Modal::Ff876Identifiers {
                    group_id, batch_name, meta, options, focus,
                });
            }
            KeyCode::Enter => {
                match db::export_ff876_typst_with_options(
                    &self.conn,
                    group_id,
                    &batch_name,
                    &meta,
                    options,
                ) {
                    Ok(out) => self.status = Some((format!("Exported FF:876 form to {out}"), true)),
                    Err(e) => self.err(format!("FF:876 export failed: {e}")),
                }
            }
            _ => {
                self.modal = Some(Modal::Ff876Identifiers {
                    group_id, batch_name, meta, options, focus,
                });
            }
        }
    }

    fn export_group(&mut self, gid: i64, typst: bool) {
        if let Ok(Some((_, assessments))) = db::load_group(&self.conn, gid) {
            if assessments.len() == 1 {
                if typst {
                    self.export_typst(assessments[0].id, None);
                } else {
                    self.export(assessments[0].id, None);
                }
            } else {
                self.export_consolidated_group(gid, typst);
            }
        }
    }

    fn export(&mut self, id: i64, order: Option<&[usize]>) {
        self.status = Some(match db::export_csv_ordered(&self.conn, id, order) {
            Ok(path) => (format!("Exported {path}"), true),
            Err(e) => (format!("Export failed: {e}"), false),
        });
    }

    fn export_typst(&mut self, id: i64, order: Option<&[usize]>) {
        self.status = Some(match db::export_typst_ordered(&self.conn, id, order) {
            Ok(path) => (format!("Exported Typst to {path}"), true),
            Err(e) => (format!("Typst export failed: {e}"), false),
        });
    }

    // ---- batch view ----
    fn open_view(&mut self, id: i64) {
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

    fn key_import_modal(&mut self, key: KeyEvent, id: i64, is_group: bool, mut buf: String, _err: Option<String>) {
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

    fn toggle_view_sort(&mut self, field: SortField) {
        let Some(g) = self.grid.as_mut() else { return };
        let next = SortOrder::cycle(g.sort, field);
        g.apply_sort(next);
        self.view_sort = next;
    }

    fn open_pass_modal(&mut self) {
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

    fn key_pass_modal(&mut self, key: KeyEvent, mut buf: String, _err: Option<String>) {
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

    /// Handles shared navigation and clearing keys in per-question modals (`MaxMarks`, `CoMap`).
    fn handle_per_q_nav(key: KeyEvent, fields: &mut [String], focus: &mut usize) -> bool {
        let nq = fields.len();
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Up | KeyCode::BackTab => *focus = (*focus + nq - 1) % nq,
            KeyCode::Down | KeyCode::Tab => *focus = (*focus + 1) % nq,
            KeyCode::PageUp => *focus = focus.saturating_sub(5),
            KeyCode::PageDown => *focus = (*focus + 5).min(nq - 1),
            KeyCode::Backspace => {
                fields[*focus].pop();
            }
            KeyCode::Delete => fields[*focus].clear(),
            KeyCode::Char('a') if ctrl => {
                let val = fields[*focus].clone();
                for f in fields.iter_mut() {
                    *f = val.clone();
                }
            }
            _ => return false,
        }
        true
    }

    fn open_max_modal(&mut self) {
        let Some(g) = self.grid.as_ref() else { return };
        let fields = (0..g.nq)
            .map(|q| g.max_for(q).map(db::fmt).unwrap_or_default())
            .collect();
        let focus = g.col.saturating_sub(1).min(g.nq.saturating_sub(1));
        self.modal = Some(Modal::MaxMarks { target_id: None, fields, focus, error: None });
    }

    fn open_max_modal_for(&mut self, a: &BatchInfo) {
        let fields = (0..a.questions)
            .map(|q| a.max_marks.get(q).copied().flatten().map(db::fmt).unwrap_or_default())
            .collect();
        self.modal = Some(Modal::MaxMarks { target_id: Some(a.id), fields, focus: 0, error: None });
    }

    fn key_max_modal(
        &mut self,
        key: KeyEvent,
        target_id: Option<i64>,
        mut fields: Vec<String>,
        mut focus: usize,
        _err: Option<String>,
    ) {
        if fields.is_empty() {
            return;
        }
        let nq = fields.len();
        focus = focus.min(nq - 1);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if key.code == KeyCode::Esc {
            return;
        }
        if Self::handle_per_q_nav(key, &mut fields, &mut focus) {
            self.modal = Some(Modal::MaxMarks { target_id, fields, focus, error: None });
            return;
        }
        match key.code {
            KeyCode::Char(c)
                if !ctrl
                    && fields[focus].len() < 8
                    && (c.is_ascii_digit() || (c == '.' && !fields[focus].contains('.'))) =>
            {
                fields[focus].push(c);
                self.modal = Some(Modal::MaxMarks { target_id, fields, focus, error: None });
            }
            KeyCode::Enter => {
                let mut vals = Vec::with_capacity(nq);
                for (q, raw) in fields.iter().enumerate() {
                    let t = raw.trim();
                    if t.is_empty() {
                        vals.push(None);
                    } else {
                        match t.parse::<f64>() {
                            Ok(v) if v > 0.0 && v.is_finite() => vals.push(Some(v)),
                            _ => {
                                self.modal = Some(Modal::MaxMarks {
                                    target_id,
                                    fields,
                                    focus: q,
                                    error: Some(format!("Q{}: enter a positive number or leave blank.", q + 1)),
                                });
                                return;
                            }
                        }
                    }
                }
                if let Some(id) = target_id {
                    if let Err(e) = db::set_max_marks(&self.conn, id, &vals) {
                        return self.err(format!("Could not save to the database: {e}"));
                    }
                    if let Some(g) = self.grid.as_mut().filter(|g| g.id == Some(id)) {
                        g.max_marks = vals.clone();
                    }
                    if self.screen == Screen::Batch {
                        if let Some(gid) = self.batch_hub.as_ref().map(|h| h.group.id) {
                            self.open_batch(gid);
                        }
                    }
                } else if let Some(g) = self.grid.as_mut() {
                    if let Some(id) = g.id {
                        if let Err(e) = db::set_max_marks(&self.conn, id, &vals) {
                            return self.err(format!("Could not save to the database: {e}"));
                        }
                    }
                    g.max_marks = vals.clone();
                }
                self.status = Some((
                    if vals.iter().all(|m| m.is_none()) {
                        "Cleared per-question max marks.".into()
                    } else {
                        "Saved per-question max marks.".into()
                    },
                    true,
                ));
            }
            _ => self.modal = Some(Modal::MaxMarks { target_id, fields, focus, error: None }),
        }
    }

    fn open_co_modal(&mut self) {
        let Some(g) = self.grid.as_ref() else { return };
        let fields = (0..g.nq)
            .map(|q| g.co_for(q).unwrap_or("").to_string())
            .collect();
        let focus = g.col.saturating_sub(1).min(g.nq.saturating_sub(1));
        self.modal = Some(Modal::CoMap { fields, focus, error: None });
    }

    fn key_co_modal(&mut self, key: KeyEvent, mut fields: Vec<String>, mut focus: usize, _err: Option<String>) {
        if fields.is_empty() {
            return;
        }
        let nq = fields.len();
        focus = focus.min(nq - 1);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if key.code == KeyCode::Esc {
            return;
        }
        if Self::handle_per_q_nav(key, &mut fields, &mut focus) {
            self.modal = Some(Modal::CoMap { fields, focus, error: None });
            return;
        }
        match key.code {
            KeyCode::Char(c)
                if !ctrl
                    && fields[focus].len() < 10
                    && (c.is_ascii_alphanumeric() || c == '-' || c == '_') =>
            {
                fields[focus].push(c.to_ascii_uppercase());
                self.modal = Some(Modal::CoMap { fields, focus, error: None });
            }
            KeyCode::Enter => {
                let mut vals = Vec::with_capacity(nq);
                for (q, raw) in fields.iter().enumerate() {
                    match db::normalize_co(raw) {
                        Ok(v) => vals.push(v),
                        Err(msg) => {
                            self.modal = Some(Modal::CoMap {
                                fields,
                                focus: q,
                                error: Some(format!("Q{}: {msg}", q + 1)),
                            });
                            return;
                        }
                    }
                }
                if let Some(g) = self.grid.as_mut() {
                    if let Some(id) = g.id {
                        if let Err(e) = db::set_co_map(&self.conn, id, &vals) {
                            return self.err(format!("Could not save to the database: {e}"));
                        }
                    }
                    g.co_map = vals.clone();
                }
                self.status = Some((
                    if vals.iter().all(|c| c.is_none()) {
                        "Cleared CO mapping.".into()
                    } else {
                        "Saved CO mapping per question.".into()
                    },
                    true,
                ));
            }
            _ => self.modal = Some(Modal::CoMap { fields, focus, error: None }),
        }
    }

    fn open_co_target_modal(&mut self) {
        let initial = match &self.attain_mode {
            AttainMode::Combined { group, .. } => db::fmt(group.co_target),
            AttainMode::Assessment => self.grid.as_ref().map(|g| db::fmt(g.co_target)).unwrap_or_else(|| "50".into()),
        };
        self.modal = Some(Modal::CoTargetInput(initial, None));
    }

    fn apply_co_target(&mut self, val: f64) {
        match &mut self.attain_mode {
            AttainMode::Combined { group, return_to, .. } => {
                let gid = group.id;
                let ret = *return_to;
                if let Err(e) = db::set_group_co_target(&self.conn, gid, val) {
                    return self.err(format!("Could not save to the database: {e}"));
                }
                if let Ok(Some((g_new, assessments, report))) = compute_batch_co_report(&self.conn, gid) {
                    self.attain_mode = AttainMode::Combined {
                        group: g_new,
                        assessments,
                        report,
                        return_to: ret,
                    };
                }
            }
            AttainMode::Assessment => {
                if let Some(g) = self.grid.as_mut() {
                    if let Some(id) = g.id {
                        if let Err(e) = db::set_co_target(&self.conn, id, val) {
                            return self.err(format!("Could not save to the database: {e}"));
                        }
                    }
                    g.co_target = val;
                }
            }
        }
        self.status = Some((format!("CO attainment target set to ≥ {}%.", db::fmt(val)), true));
    }

    fn key_co_target_modal(&mut self, key: KeyEvent, mut buf: String, _err: Option<String>) {
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Backspace => {
                buf.pop();
                self.modal = Some(Modal::CoTargetInput(buf, None));
            }
            KeyCode::Delete => {
                buf.clear();
                self.modal = Some(Modal::CoTargetInput(buf, None));
            }
            KeyCode::Char(c) if buf.len() < 6 && (c.is_ascii_digit() || (c == '.' && !buf.contains('.'))) => {
                buf.push(c);
                self.modal = Some(Modal::CoTargetInput(buf, None));
            }
            KeyCode::Enter => {
                let val = match buf.trim().parse::<f64>() {
                    Ok(v) if v.is_finite() && (1.0..=100.0).contains(&v) => v,
                    _ => {
                        self.modal = Some(Modal::CoTargetInput(
                            buf,
                            Some("Enter a target percentage between 1 and 100.".into()),
                        ));
                        return;
                    }
                };
                self.apply_co_target(val);
            }
            _ => self.modal = Some(Modal::CoTargetInput(buf, None)),
        }
    }

    fn adjust_co_target(&mut self, delta: f64) {
        let cur = match &self.attain_mode {
            AttainMode::Combined { group, .. } => group.co_target,
            AttainMode::Assessment => self.grid.as_ref().map(|g| g.co_target).unwrap_or(50.0),
        };
        let next = ((cur + delta).round()).clamp(5.0, 100.0);
        if (next - cur).abs() < 1e-6 {
            return;
        }
        self.apply_co_target(next);
    }

    fn switch_sibling_assessment(&mut self, step: isize) {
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

    fn key_view(&mut self, key: KeyEvent) {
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
            KeyCode::PageUp => g.row = g.row.saturating_sub(10),
            KeyCode::PageDown => g.row = (g.row + 10).min(g.order.len().saturating_sub(1)),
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

    fn key_attainment(&mut self, key: KeyEvent) {
        let is_combined = matches!(self.attain_mode, AttainMode::Combined { .. });
        let n_cos = match &self.attain_mode {
            AttainMode::Combined { report, .. } => report.stats.len(),
            AttainMode::Assessment => match self.grid.as_ref() {
                Some(g) => g.co_report().stats.len(),
                None => {
                    self.screen = Screen::Menu;
                    return;
                }
            },
        };
        match key.code {
            KeyCode::Esc | KeyCode::Char('q' | 'Q') => match &self.attain_mode {
                AttainMode::Combined { group, return_to, .. } => {
                    let gid = group.id;
                    let ret = *return_to;
                    self.attain_mode = AttainMode::Assessment;
                    match ret {
                        Screen::Consolidated => self.open_consolidated(gid),
                        _ => self.open_batch(gid),
                    }
                }
                AttainMode::Assessment => self.screen = Screen::View,
            },
            KeyCode::Up | KeyCode::Char('k') => self.attain_sel = self.attain_sel.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => {
                if n_cos > 0 {
                    self.attain_sel = (self.attain_sel + 1).min(n_cos - 1);
                }
            }
            KeyCode::Left | KeyCode::Char('-') => self.adjust_co_target(-5.0),
            KeyCode::Right | KeyCode::Char('+' | '=') => self.adjust_co_target(5.0),
            KeyCode::Char('t' | 'T' | 'p' | 'P') => self.open_co_target_modal(),
            KeyCode::Char('c' | 'C') if !is_combined => self.open_co_modal(),
            KeyCode::Char('m' | 'M') if !is_combined => self.open_max_modal(),
            KeyCode::Char('x' | 'X') => {
                self.modal = Some(Modal::ExportMenu {
                    title: " Export CO Attainment ".into(),
                    items: vec![
                        ExportItem {
                            label: "CO Attainment — CSV",
                            desc: ".csv",
                            action: ExportAction::CurrentCo { typst: false },
                        },
                        ExportItem {
                            label: "CO Attainment — Typst",
                            desc: ".typ (+ .pdf)",
                            action: ExportAction::CurrentCo { typst: true },
                        },
                    ],
                    sel: 0,
                });
            }
            _ => {}
        }
    }

    fn export_attainment(&mut self, typst: bool) {
        let (batch_name, id, target_pct, rep, combined) = match &self.attain_mode {
            AttainMode::Combined { group, report, .. } => {
                (group.name.clone(), group.id, group.co_target, report.clone(), true)
            }
            AttainMode::Assessment => {
                let Some(g) = self.grid.as_ref() else { return };
                let Some(id) = g.id else { return };
                (format!("{} ({})", g.name, g.exam_name), id, g.co_target, g.co_report(), false)
            }
        };
        self.write_co_export(&batch_name, id, target_pct, &rep, combined, typst);
    }

    fn write_co_export(
        &mut self,
        batch_name: &str,
        id: i64,
        target_pct: f64,
        rep: &CoReport,
        combined: bool,
        typst: bool,
    ) {
        if rep.stats.is_empty() {
            self.status = Some(("No COs mapped yet. Attach COs on assessments first.".into(), false));
            return;
        }
        let csv_rows: Vec<db::CoCsvRow> = rep
            .stats
            .iter()
            .map(|s| db::CoCsvRow {
                co: s.co.clone(),
                questions: s.question_labels.join(", "),
                max_marks: s.max_marks,
                present: s.present,
                absent: s.absent,
                avg_marks: s.avg_marks,
                avg_pct: s.avg_pct,
                attained_count: s.attained_count,
                attainment_pct: s.attainment_pct,
                level: s.level,
            })
            .collect();
        let res = if typst {
            let ov_pct = rep
                .overall_attainment_pct
                .map(|v| format!("{v:.1}%"))
                .unwrap_or_else(|| "—".into());
            let ov_lvl = rep
                .mean_level
                .map(|v| format!("{v:.2} / 3"))
                .unwrap_or_else(|| "—".into());
            let sub = format!(
                "Target: ≥ {}% · Present: {} · Absent (excl.): {} · Avg Attainment: {} · Mean Level: {}",
                db::fmt(target_pct),
                rep.present,
                rep.absent,
                ov_pct,
                ov_lvl
            );
            db::export_co_attainment_typst(batch_name, id, combined, target_pct, &csv_rows, &sub)
        } else if combined {
            db::export_combined_co_attainment_csv(batch_name, id, target_pct, &csv_rows)
        } else {
            db::export_co_attainment_csv(batch_name, id, target_pct, &csv_rows)
        };
        match res {
            Ok(p) => self.status = Some((format!("Saved {p}"), true)),
            Err(e) => self.err(format!("CO export failed: {e}")),
        }
    }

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

    fn cycle_query_batch(&mut self, forward: bool) {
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
    }

    fn key_query(&mut self, key: KeyEvent) {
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
                title: " Export Query Results ".into(),
                items: vec![
                    ExportItem {
                        label: "Query Matches — CSV",
                        desc: "marks_query.csv",
                        action: ExportAction::Query { typst: false },
                    },
                    ExportItem {
                        label: "Query Matches — Typst",
                        desc: "marks_query.typ (+ .pdf)",
                        action: ExportAction::Query { typst: true },
                    },
                ],
                sel: 0,
            });
            return;
        }

        match key.code {
            KeyCode::Esc => match self.query.return_to {
                Screen::List => self.open_list(),
                Screen::View if self.grid.is_some() => self.screen = Screen::View,
                _ => self.open_menu(),
            },
            KeyCode::Tab => self.query.focus = (self.query.focus + 1) % 6,
            KeyCode::BackTab => self.query.focus = (self.query.focus + 5) % 6,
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

    fn exit_student_view(&mut self) {
        match self.student_view.return_to {
            Screen::View if self.grid.is_some() => self.screen = Screen::View,
            _ => self.open_menu(),
        }
    }

    fn key_student(&mut self, key: KeyEvent) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyModifiers;

    fn sample_grid() -> Grid {
        let cells = vec![
            vec!["23BCE10".into(), "4".into(), "6".into()],      // total 10
            vec!["23bce2".into(), "8".into(), "7.5".into()],     // total 15.5
            vec!["23BCE01".into(), ABSENT.into(), ABSENT.into()], // absent
            vec!["".into(), "5".into(), "5".into()],             // blank roll, total 10
            vec!["23BCE3".into(), "2".into(), "3".into()],       // total 5
        ];
        Grid::blank(Some(1), "Test".into(), 2, cells, None, vec![None; 2])
    }

    fn rolls_in_order(g: &Grid) -> Vec<&str> {
        g.order.iter().map(|&ri| g.cells[ri][0].as_str()).collect()
    }

    #[test]
    fn sort_by_roll_asc_and_desc_keeps_blanks_last() {
        let mut g = sample_grid();
        g.apply_sort(Some(SortOrder { field: SortField::Roll, dir: SortDir::Asc }));
        assert_eq!(rolls_in_order(&g), vec!["23BCE01", "23bce2", "23BCE3", "23BCE10", ""]);

        g.apply_sort(Some(SortOrder { field: SortField::Roll, dir: SortDir::Desc }));
        assert_eq!(rolls_in_order(&g), vec!["23BCE10", "23BCE3", "23bce2", "23BCE01", ""]);

        g.apply_sort(None);
        assert_eq!(g.order, vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn sort_by_total_asc_and_desc_keeps_absent_last() {
        let mut g = sample_grid();
        g.apply_sort(Some(SortOrder { field: SortField::Total, dir: SortDir::Asc }));
        // Totals: 5 ("23BCE3"), 10 ("23BCE10"), 10 (""), 15.5 ("23bce2"), Absent ("23BCE01")
        assert_eq!(rolls_in_order(&g), vec!["23BCE3", "23BCE10", "", "23bce2", "23BCE01"]);

        g.apply_sort(Some(SortOrder { field: SortField::Total, dir: SortDir::Desc }));
        // Totals: 15.5 ("23bce2"), 10 ("23BCE10"), 10 (""), 5 ("23BCE3"), Absent ("23BCE01")
        assert_eq!(rolls_in_order(&g), vec!["23bce2", "23BCE10", "", "23BCE3", "23BCE01"]);
    }

    #[test]
    fn sorting_keeps_cursor_on_selected_student_and_restores_on_edit() {
        let conn = Connection::open_in_memory().unwrap();
        let mut app = App::new(conn);
        app.grid = Some(sample_grid());
        app.screen = Screen::View;

        // Start on row 4 ("23BCE3", actual index 4).
        app.grid.as_mut().unwrap().row = 4;

        // Press 'r' -> Roll Asc: ["23BCE01", "23bce2", "23BCE3", "23BCE10", ""]
        app.on_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));
        let g = app.grid.as_ref().unwrap();
        assert_eq!(g.sort, Some(SortOrder { field: SortField::Roll, dir: SortDir::Asc }));
        assert_eq!(g.order[g.row], 4);
        assert_eq!(g.row, 2);

        // Press 'r' -> Roll Desc: ["23BCE10", "23BCE3", "23bce2", "23BCE01", ""]
        app.on_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));
        let g = app.grid.as_ref().unwrap();
        assert_eq!(g.sort, Some(SortOrder { field: SortField::Roll, dir: SortDir::Desc }));
        assert_eq!(g.order[g.row], 4);
        assert_eq!(g.row, 1);

        // Press 't' -> switches to Total Asc: ["23BCE3", "23BCE10", "", "23bce2", "23BCE01"]
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        let g = app.grid.as_ref().unwrap();
        assert_eq!(g.sort, Some(SortOrder { field: SortField::Total, dir: SortDir::Asc }));
        assert_eq!(g.order[g.row], 4);
        assert_eq!(g.row, 0);

        // Press 'e' -> enters Entry in DB row order, keeping cursor on actual index 4.
        app.on_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Entry);
        let g = app.grid.as_ref().unwrap();
        assert_eq!(g.sort, None);
        assert_eq!(g.row, 4);
    }

    #[test]
    fn key_view_cycles_sort_off_and_clears_on_back() {
        let conn = Connection::open_in_memory().unwrap();
        let mut app = App::new(conn);
        app.grid = Some(sample_grid());
        app.screen = Screen::View;

        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(app.view_sort, Some(SortOrder { field: SortField::Total, dir: SortDir::Asc }));
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(app.view_sort, Some(SortOrder { field: SortField::Total, dir: SortDir::Desc }));
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(app.view_sort, None);

        app.on_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));
        assert_eq!(app.view_sort, Some(SortOrder { field: SortField::Roll, dir: SortDir::Asc }));
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::List);
        assert_eq!(app.view_sort, None);
    }

    #[test]
    fn below_pass_highlights_only_non_absent_rows_with_marks() {
        let mut g = sample_grid();
        // Add a row with no marks entered yet (blank marks, not absent).
        g.cells.push(vec!["23BCE99".into(), String::new(), String::new()]);
        g.apply_sort(None);

        assert!(!g.is_below_pass(4));
        g.pass_marks = Some(10.0);

        // Totals: row 0 = 10 (>= 10), row 1 = 15.5, row 2 = Absent, row 3 = 10, row 4 = 5 (< 10), row 5 = blank
        assert!(!g.is_below_pass(0));
        assert!(!g.is_below_pass(1));
        assert!(!g.is_below_pass(2));
        assert!(!g.is_below_pass(3));
        assert!(g.is_below_pass(4));
        assert!(!g.is_below_pass(5));
    }

    #[test]
    fn pass_modal_updates_and_clears_threshold() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "Test", 2, 5, None, &[]).unwrap();
        let mut app = App::new(conn);
        let mut g = sample_grid();
        g.id = Some(id);
        app.grid = Some(g);
        app.screen = Screen::View;

        app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
        assert!(matches!(app.modal, Some(Modal::PassInput(ref s, None)) if s.is_empty()));

        for c in "12.5".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.modal.is_none());
        assert_eq!(app.grid.as_ref().unwrap().pass_marks, Some(12.5));
        assert_eq!(db::load(&app.conn, id).unwrap().unwrap().0.pass_marks, Some(12.5));
        assert!(app.grid.as_ref().unwrap().is_below_pass(0)); // 10 < 12.5
        assert!(!app.grid.as_ref().unwrap().is_below_pass(1)); // 15.5 >= 12.5

        // Re-open modal and clear with Delete + Enter.
        app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
        assert!(matches!(app.modal, Some(Modal::PassInput(ref s, None)) if s == "12.5"));
        app.on_key(KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.grid.as_ref().unwrap().pass_marks, None);
        assert_eq!(db::load(&app.conn, id).unwrap().unwrap().0.pass_marks, None);
        assert!(!app.grid.as_ref().unwrap().is_below_pass(0));
    }

    #[test]
    fn import_modal_loads_roster_and_joins_in_view() {
        let dir = std::env::temp_dir();
        let csv_path = dir.join(format!("marks_entry_app_roster_{}.csv", std::process::id()));
        std::fs::write(
            &csv_path,
            "PRN,Name,Roll Number\n231001,Aarav Sharma,23BCE10\n231002,Diya Patel,23bce2\n",
        )
        .unwrap();

        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "Quiz", 2, 2, None, &[]).unwrap();
        db::set_roll(&conn, id, 0, "23BCE10").unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_roll(&conn, id, 1, "23bce2").unwrap();
        db::set_mark(&conn, id, 1, 1, Some(9.0)).unwrap();

        let mut app = App::new(conn);
        app.open_view(id);
        assert!(!app.grid.as_ref().unwrap().has_roster());

        app.on_key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE));
        assert!(matches!(app.modal, Some(Modal::ImportInput(bid, _, None)) if bid == id));

        for c in csv_path.to_str().unwrap().chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        let _ = std::fs::remove_file(&csv_path);

        assert!(app.modal.is_none());
        let g = app.grid.as_ref().unwrap();
        assert!(g.has_roster());
        assert_eq!(g.student_for(0).unwrap().prn, "231001");
        assert_eq!(g.student_for(1).unwrap().name, "Diya Patel");
    }

    #[test]
    fn question_avg_and_total_avg_exclude_absent_and_blank_cells() {
        let mut g = sample_grid();
        // Present rows:
        // row 0: [4, 6] => 10
        // row 1: [8, 7.5] => 15.5
        // row 2: Absent
        // row 3: [5, 5] => 10
        // row 4: [2, 3] => 5
        // Q1 avg = (4 + 8 + 5 + 2) / 4 = 4.75
        // Q2 avg = (6 + 7.5 + 5 + 3) / 4 = 5.375
        // Total avg = (10 + 15.5 + 10 + 5) / 4 = 10.125
        assert!((g.question_avg(0).unwrap() - 4.75).abs() < 1e-9);
        assert!((g.question_avg(1).unwrap() - 5.375).abs() < 1e-9);
        assert!((g.total_avg().unwrap() - 10.125).abs() < 1e-9);

        // A blank cell in Q2 on a new row should not drag down Q2's average.
        g.cells.push(vec!["23BCE99".into(), "1".into(), String::new()]);
        assert!((g.question_avg(0).unwrap() - 4.0).abs() < 1e-9);
        assert!((g.question_avg(1).unwrap() - 5.375).abs() < 1e-9);
    }

    #[test]
    fn max_marks_blocks_over_max_navigation_and_validate_catches_it() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "Quiz", 2, 2, None, &[Some(10.0), Some(15.0)]).unwrap();
        let mut app = App::new(conn);
        app.open_view(id);
        app.on_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));

        // Enter roll "101", move to Q1, type "75" (exceeds max 10).
        for c in "101".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('7'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::NONE));

        assert!(app.grid.as_ref().unwrap().is_over_max(0, 0));
        assert!(app.grid.as_ref().unwrap().validate().is_err());

        // Trying to Tab off Q1 should be blocked with a status message.
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert_eq!(app.grid.as_ref().unwrap().col, 1);
        assert!(app.status.as_ref().unwrap().0.contains("exceeds max"));

        // Fix with Backspace -> "7", Tab succeeds!
        app.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
        assert!(!app.grid.as_ref().unwrap().is_over_max(0, 0));
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert_eq!(app.grid.as_ref().unwrap().col, 2);
    }

    #[test]
    fn setup_imports_txt_roll_list_into_entry_grid() {
        let dir = std::env::temp_dir();
        let txt = dir.join(format!("marks_entry_setup_rolls_{}.txt", std::process::id()));
        std::fs::write(&txt, "24BCE01\n24BCE02\n").unwrap();

        let conn = db::open_in_memory().unwrap();
        let mut app = App::new(conn);
        app.setup.fields[0] = "CAT-1".into();
        app.setup.fields[2] = "3".into();
        app.setup.fields[3] = "y".into();
        app.setup.fields[5] = txt.to_str().unwrap().into();
        app.submit_setup();
        let _ = std::fs::remove_file(&txt);

        assert_eq!(app.screen, Screen::Entry);
        // Should open the per-question max marks modal immediately when 'y' was selected in Setup.
        assert!(matches!(app.modal, Some(Modal::MaxMarks { ref fields, focus: 0, .. }) if fields.len() == 3));

        // Enter Q1=10, Tab -> Q2=15, Tab -> Q3=20, Enter to save.
        for c in "10".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        for c in "15".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        for c in "20".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));

        assert!(app.modal.is_none());
        let g = app.grid.as_ref().unwrap();
        assert_eq!(g.cells.len(), 2);
        assert_eq!(g.cells[0][0], "24BCE01");
        assert_eq!(g.cells[1][0], "24BCE02");
        assert_eq!(g.col, 1);
        assert_eq!(g.max_marks, vec![Some(10.0), Some(15.0), Some(20.0)]);
        let id = g.id.unwrap();
        assert_eq!(db::load(&app.conn, id).unwrap().unwrap().0.max_marks, vec![Some(10.0), Some(15.0), Some(20.0)]);
    }

    #[test]
    fn ctrl_z_undoes_cell_absent_and_row_edits_and_syncs_db() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "UndoTest", 2, 2, None, &[]).unwrap();
        db::set_roll(&conn, id, 0, "101").unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(7.0)).unwrap();
        db::set_roll(&conn, id, 1, "102").unwrap();

        let mut app = App::new(conn);
        app.open_view(id);
        app.on_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));

        // Move to (0, 1) ("8"), clear with Delete, move away (autosaved ""), then Ctrl+Z restores "8" in grid & DB.
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert_eq!(db::load(&app.conn, id).unwrap().unwrap().1[0].1[0], None);

        app.on_key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL));
        assert_eq!(app.grid.as_ref().unwrap().cells[0][1], "8");
        assert_eq!((app.grid.as_ref().unwrap().row, app.grid.as_ref().unwrap().col), (0, 1));
        assert_eq!(db::load(&app.conn, id).unwrap().unwrap().1[0].1[0], Some(8.0));

        // Mark row 0 absent with 'A', then Ctrl+Z restores [8, 7] in grid & DB.
        app.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
        assert!(app.grid.as_ref().unwrap().is_absent(0));
        app.on_key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL));
        assert!(!app.grid.as_ref().unwrap().is_absent(0));
        assert_eq!(app.grid.as_ref().unwrap().cells[0][1], "8");
        assert_eq!(app.grid.as_ref().unwrap().cells[0][2], "7");
        let (_, db_rows) = db::load(&app.conn, id).unwrap().unwrap();
        assert!(!db_rows[0].2);
        assert_eq!(db_rows[0].1, vec![Some(8.0), Some(7.0)]);

        // Delete row 0 with Ctrl+D, then Ctrl+Z restores it in grid & DB.
        app.on_key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL));
        assert_eq!(app.grid.as_ref().unwrap().cells.len(), 1);
        app.on_key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL));
        assert_eq!(app.grid.as_ref().unwrap().cells.len(), 2);
        assert_eq!(app.grid.as_ref().unwrap().cells[0][0], "101");
        assert_eq!(db::load(&app.conn, id).unwrap().unwrap().1[0].0, "101");
    }

    #[test]
    fn query_filters_by_search_batch_status_and_range_and_jumps_to_view() {
        let conn = db::open_in_memory().unwrap();
        let b1 = db::create_batch(&conn, "CSDS-A", 2, 2, Some(10.0), &[]).unwrap();
        db::import_students(
            &conn,
            b1,
            &[
                db::StudentInfo { prn: "231001".into(), name: "Aarav".into(), roll_number: "101".into() },
                db::StudentInfo { prn: "231002".into(), name: "Diya".into(), roll_number: "102".into() },
            ],
        )
        .unwrap();
        db::set_mark(&conn, b1, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, b1, 0, 2, Some(6.0)).unwrap(); // 14 (Pass)
        db::set_mark(&conn, b1, 1, 1, Some(3.0)).unwrap();
        db::set_mark(&conn, b1, 1, 2, Some(4.0)).unwrap(); // 7 (Below Pass)

        let b2 = db::create_batch(&conn, "ECE-B", 2, 1, Some(10.0), &[]).unwrap();
        db::set_roll(&conn, b2, 0, "201").unwrap();
        db::set_absent(&conn, b2, 0, true).unwrap();

        let mut app = App::new(conn);
        // Open Marks query from Main Menu via 'm'.
        app.on_key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Query);
        assert_eq!(app.query.filtered.len(), 3);

        // Search by name "diya" -> narrows to row 102.
        for c in "diya".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        assert_eq!(app.query.filtered.len(), 1);
        assert_eq!(app.query.records[app.query.filtered[0]].roll_number, "102");

        // Ctrl+R resets filters.
        app.on_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
        assert_eq!(app.query.filtered.len(), 3);

        // Tab to Batch (1) -> Tab to Status (2), Right -> Passed, Right -> BelowPass.
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE)); // Passed
        assert_eq!(app.query.filtered.len(), 1);
        assert_eq!(app.query.records[app.query.filtered[0]].roll_number, "101");

        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE)); // BelowPass
        assert_eq!(app.query.filtered.len(), 1);
        assert_eq!(app.query.records[app.query.filtered[0]].roll_number, "102");

        // Enter jumps directly to batch b1's View on row 1 ("102").
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::View);
        let g = app.grid.as_ref().unwrap();
        assert_eq!(g.id, Some(b1));
        assert_eq!(g.cells[g.order[g.row]][0], "102");
    }

    #[test]
    fn student_marksheet_opens_from_menu_and_from_view() {
        let conn = db::open_in_memory().unwrap();
        let b1 = db::create_batch(&conn, "CSDS-A", 2, 2, Some(10.0), &[Some(10.0), Some(10.0)]).unwrap();
        db::import_students(
            &conn,
            b1,
            &[
                db::StudentInfo { prn: "231001".into(), name: "Aarav".into(), roll_number: "101".into() },
                db::StudentInfo { prn: "231002".into(), name: "Diya".into(), roll_number: "102".into() },
            ],
        )
        .unwrap();
        db::set_mark(&conn, b1, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, b1, 0, 2, Some(6.0)).unwrap();
        db::set_mark(&conn, b1, 1, 1, Some(3.0)).unwrap();
        db::set_mark(&conn, b1, 1, 2, Some(4.0)).unwrap();

        let mut app = App::new(conn);
        // Open from Main Menu via 's': starts in lookup mode with no other student visible.
        app.on_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Student);
        assert!(app.student_view.typing_lookup);
        assert!(app.student_view.current().is_none());

        for c in "102".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(!app.student_view.typing_lookup);
        assert_eq!(app.student_view.current().unwrap().name, "Diya");
        assert_eq!(app.student_view.matches.len(), 1);

        // Esc returns to Main Menu.
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Menu);

        // Open batch view, press Enter on row 0 ("101") -> opens Student Marksheet for Aarav, Right steps to Diya.
        app.open_view(b1);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Student);
        assert_eq!(app.student_view.current().unwrap().name, "Aarav");
        app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert_eq!(app.student_view.current().unwrap().name, "Diya");
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::View);
    }

    #[test]
    fn co_mapping_and_attainment_exclude_absent_and_persist() {
        let conn = db::open_in_memory().unwrap();
        // 4 students, 3 questions (10, 10, 20 max)
        let id = db::create_batch(&conn, "OS-A", 3, 4, None, &[Some(10.0), Some(10.0), Some(20.0)]).unwrap();
        // Student 1 (present): Q1=8, Q2=6 (CO1: 14/20 = 70%), Q3=12 (CO2: 12/20 = 60%)
        db::set_roll(&conn, id, 0, "101").unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(6.0)).unwrap();
        db::set_mark(&conn, id, 0, 3, Some(12.0)).unwrap();
        // Student 2 (present): Q1=4, Q2=4 (CO1: 8/20 = 40%), Q3=8 (CO2: 8/20 = 40%)
        db::set_roll(&conn, id, 1, "102").unwrap();
        db::set_mark(&conn, id, 1, 1, Some(4.0)).unwrap();
        db::set_mark(&conn, id, 1, 2, Some(4.0)).unwrap();
        db::set_mark(&conn, id, 1, 3, Some(8.0)).unwrap();
        // Student 3 (absent): must be excluded from denominator!
        db::set_roll(&conn, id, 2, "103").unwrap();
        db::set_absent(&conn, id, 2, true).unwrap();
        // Student 4 (pending/no marks): excluded as pending!
        db::set_roll(&conn, id, 3, "104").unwrap();

        let mut app = App::new(conn);
        app.open_view(id);
        // Open CO modal via 'c', map Q1->1 (->CO1), Q2->1 (->CO1), Q3->2 (->CO2).
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('1'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('1'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('2'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));

        let g = app.grid.as_ref().unwrap();
        assert_eq!(g.co_map, vec![Some("CO1".into()), Some("CO1".into()), Some("CO2".into())]);

        // Open Attainment screen via 'a'
        app.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Attainment);

        let rep = app.grid.as_ref().unwrap().co_report();
        assert_eq!(rep.present, 2);
        assert_eq!(rep.absent, 1);
        assert_eq!(rep.pending, 1);
        assert_eq!(rep.stats.len(), 2);
        // Default target 50%: 1/2 attained CO1 -> 50% (Level 1), 1/2 attained CO2 -> 50% (Level 1)
        assert_eq!(rep.stats[0].co, "CO1");
        assert_eq!(rep.stats[0].max_marks, Some(20.0));
        assert_eq!(rep.stats[0].attained_count, 1);
        assert!((rep.stats[0].attainment_pct.unwrap() - 50.0).abs() < 1e-6);
        assert_eq!(rep.stats[0].level, Some(1));

        // Step target up by +10% (two '+' presses -> 60%): CO1 keeps 70% (>=60%, 1/2), CO2 keeps 60% (>=60%, 1/2)
        // Step another +5% -> 65%: CO2 drops to 0/2 (0%, Level 0)
        app.on_key(KeyEvent::new(KeyCode::Char('+'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('+'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('+'), KeyModifiers::NONE));
        let rep2 = app.grid.as_ref().unwrap().co_report();
        assert_eq!(app.grid.as_ref().unwrap().co_target, 65.0);
        assert_eq!(rep2.stats[0].attained_count, 1);
        assert_eq!(rep2.stats[1].attained_count, 0);
        assert_eq!(rep2.stats[1].level, Some(0));

        // Esc returns to View
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::View);
    }

    #[test]
    fn multi_assessment_scaling_consolidated_and_combined_co_attainment() {
        let conn = db::open_in_memory().unwrap();
        // Batch CSDS-A: Mid Sem (2 Qs, 15+15=30 raw, scaled to 20; Q1->CO1, Q2->CO2)
        let mse = db::create_batch_with_exam(
            &conn,
            "CSDS-A",
            "Mid Sem",
            2,
            3,
            None,
            &[Some(15.0), Some(15.0)],
        )
        .unwrap();
        db::set_co_map(&conn, mse, &[Some("CO1".into()), Some("CO2".into())]).unwrap();
        db::set_weight_marks(&conn, mse, Some(20.0)).unwrap();
        db::import_students(
            &conn,
            mse,
            &[
                db::StudentInfo { prn: "231001".into(), name: "Aarav".into(), roll_number: "101".into() },
                db::StudentInfo { prn: "231002".into(), name: "Diya".into(), roll_number: "102".into() },
                db::StudentInfo { prn: "231003".into(), name: "Rohan".into(), roll_number: "103".into() },
            ],
        )
        .unwrap();
        // 101: Q1=15, Q2=9 => 24/30 * 20 = 16.0
        db::set_mark(&conn, mse, 0, 1, Some(15.0)).unwrap();
        db::set_mark(&conn, mse, 0, 2, Some(9.0)).unwrap();
        // 102: Q1=6, Q2=9 => 15/30 * 20 = 10.0
        db::set_mark(&conn, mse, 1, 1, Some(6.0)).unwrap();
        db::set_mark(&conn, mse, 1, 2, Some(9.0)).unwrap();
        // 103: Absent in MSE
        db::set_absent(&conn, mse, 2, true).unwrap();

        let gid = db::load(&conn, mse).unwrap().unwrap().0.group_id;

        // Add Practicals via UI Modal ('n' in Batch Hub): 1 Q out of 20, mapped to CO1
        let mut app = App::new(conn);
        app.open_batch(gid);
        assert_eq!(app.screen, Screen::Batch);
        app.on_key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE));
        for c in "Practicals".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('1'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // -> students
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // -> weight
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // -> set max marks per Q?
        app.on_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // submit -> Entry + MaxMarks modal!
        assert_eq!(app.screen, Screen::Entry);
        assert!(matches!(app.modal, Some(Modal::MaxMarks { .. })));
        for c in "20".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // saves Q1 max = 20
        assert!(app.modal.is_none());

        let prac_id = app.grid.as_ref().unwrap().id.unwrap();
        assert_eq!(app.grid.as_ref().unwrap().max_marks, vec![Some(20.0)]);
        db::set_co_map(&app.conn, prac_id, &[Some("CO1".into())]).unwrap();
        db::set_mark(&app.conn, prac_id, 0, 1, Some(15.0)).unwrap(); // 101: 15/20 -> CO1 = 10 + 15 = 25 / 30 = 83.3%
        db::set_mark(&app.conn, prac_id, 1, 1, Some(5.0)).unwrap();  // 102: 5/20  -> CO1 = 4 + 5 = 9 / 30 = 30.0%
        db::set_absent(&app.conn, prac_id, 2, true).unwrap();        // 103: Absent in both

        // Consolidated check
        app.open_consolidated(gid);
        let cs = app.consolidated.as_ref().unwrap();
        assert_eq!(cs.grand_max(), Some(40.0)); // 20 (scaled MSE) + 20 (Practicals)
        assert!((cs.rows[0].grand_total - 31.0).abs() < 1e-6); // 16 + 15
        assert!((cs.rows[1].grand_total - 15.0).abs() < 1e-6); // 10 + 5
        assert!(cs.rows[2].all_absent);

        // Combined CO attainment check (absent student 103 excluded -> present = 2)
        app.open_batch_attainment(gid, Screen::Batch);
        let AttainMode::Combined { report, .. } = &app.attain_mode else {
            panic!("expected combined attainment mode");
        };
        assert_eq!(report.present, 2);
        assert_eq!(report.absent, 1);
        assert_eq!(report.stats.len(), 2);
        // CO1: MSE Q1 scaled (15 * 20/30 = 10) + Practicals Q1 (20) => max = 30
        assert_eq!(report.stats[0].co, "CO1");
        assert!((report.stats[0].max_marks.unwrap() - 30.0).abs() < 1e-6);
        assert_eq!(report.stats[0].attained_count, 1); // 101 passed (>=50%), 102 failed (30%)
        assert!((report.stats[0].attainment_pct.unwrap() - 50.0).abs() < 1e-6);
        // CO2: MSE Q2 scaled (15 * 20/30 = 10) => 101 has 6/10 (60%), 102 has 6/10 (60%) -> both attained (100%)
        assert_eq!(report.stats[1].co, "CO2");
        assert!((report.stats[1].max_marks.unwrap() - 10.0).abs() < 1e-6);
        assert_eq!(report.stats[1].attained_count, 2);
        assert!((report.stats[1].attainment_pct.unwrap() - 100.0).abs() < 1e-6);
        assert_eq!(report.stats[1].level, Some(3));
    }

    #[test]
    fn ack_form_modal_prefills_saves_and_reloads_metadata() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch_with_exam(&conn, "CSDS-A", "End Sem", 2, 1, None, &[]).unwrap();
        let gid = db::load(&conn, id).unwrap().unwrap().0.group_id;

        let mut app = App::new(conn);
        app.open_batch(gid);
        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        assert!(matches!(&app.modal, Some(Modal::ExportMenu { items, .. }) if items.len() == 7));
        // Select option 7: VIT Form FF: 876
        app.on_key(KeyEvent::new(KeyCode::Char('7'), KeyModifiers::NONE));
        assert!(matches!(&app.modal, Some(Modal::AckForm { fields, .. }) if fields[3] == "CSDS-A"));

        for c in "CS".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // -> course name
        for c in "DBMS".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // -> course code
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // -> year/div/branch
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // -> faculty
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // -> viewing slot
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // save metadata, then choose identifiers
        assert!(matches!(
            &app.modal,
            Some(Modal::Ff876Identifiers {
                options: db::Ff876IdentifierOptions {
                    include_roll: true,
                    include_prn: true
                },
                ..
            })
        ));
        app.on_key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));

        let saved = db::load_ack_meta(&app.conn, gid).unwrap();
        assert_eq!(saved.department, "CS");
        assert_eq!(saved.course_name, "DBMS");
        assert_eq!(saved.year_div_branch, "CSDS-A");

        let typ_path = format!("CSDS-A_{gid}_FF876_acknowledgement.typ");
        let typ = std::fs::read_to_string(&typ_path).unwrap();
        assert!(typ.contains("Name of Student"));
        assert!(!typ.contains("Roll no"));
        assert!(!typ.contains("PRN]"));

        // Clean up generated test artifact files in cwd.
        let _ = std::fs::remove_file(typ_path);
        let _ = std::fs::remove_file(format!("CSDS-A_{gid}_FF876_acknowledgement.pdf"));
    }
}
