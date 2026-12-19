use crate::db::{self, BatchInfo, Row, StudentInfo};
use ratatui::layout::Rect;
use ratatui::widgets::TableState;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use super::model::{UndoOp, ABSENT};
use super::sort::{cmp_roll, cmp_roll_blanks_last, SortDir, SortField, SortOrder};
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
    /// Where the table rows/columns were last drawn, for mouse hit-testing.
    pub hit: GridHit,
    /// Rows visible on screen (used by PgUp/PgDn).
    pub page: usize,
}

/// Geometry recorded during drawing so a mouse click maps back to a cell.
#[derive(Clone, Debug, Default)]
pub struct GridHit {
    /// Content area of the table rows (below the header).
    pub rows: Rect,
    /// Index of the first rendered row (ratatui scroll offset).
    pub offset: usize,
    /// Column spans: `(x start, x end, grid column)`.
    pub cols: Vec<(u16, u16, usize)>,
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
    pub(super) fn blank(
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
            hit: GridHit::default(),
            page: 10,
        }
    }

    pub(super) fn new(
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

    pub(super) fn from_rows(info: &BatchInfo, rows: &[Row], roster: Vec<StudentInfo>) -> Self {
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

    pub(super) fn cmp_rows(&self, a: usize, b: usize, sort: SortOrder) -> Ordering {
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

    pub(super) fn ncols(&self) -> usize {
        1 + self.nq
    }

    pub(super) fn advance(&mut self) {
        if self.col + 1 < self.ncols() {
            self.col += 1;
        } else if self.row + 1 < self.cells.len() {
            self.row += 1;
            self.col = 0;
        }
    }

    pub(super) fn retreat(&mut self) {
        if self.col > 0 {
            self.col -= 1;
        } else if self.row > 0 {
            self.row -= 1;
            self.col = self.ncols() - 1;
        }
    }

    pub(super) fn type_char(&mut self, c: char) {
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

    pub(super) fn push_undo(&mut self, op: UndoOp) {
        if self.undo_stack.len() >= 200 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(op);
    }

    pub(super) fn begin_cell_edit(&mut self) {
        if self.edit_origin.as_ref().is_some_and(|(r, c, _)| *r == self.row && *c == self.col) {
            return;
        }
        self.flush_cell_edit();
        if let Some(val) = self.cells.get(self.row).and_then(|r| r.get(self.col)) {
            self.edit_origin = Some((self.row, self.col, val.clone()));
        }
    }

    pub(super) fn flush_cell_edit(&mut self) {
        if let Some((r, c, prev)) = self.edit_origin.take() {
            if self.cells.get(r).and_then(|row| row.get(c)).is_some_and(|cur| cur != &prev) {
                self.push_undo(UndoOp::Cell { row: r, col: c, prev });
            }
        }
    }

    /// Checks that every cell is filled in and within max marks, or returns the offending cell and a message.
    pub(super) fn validate(&self) -> Result<(), (usize, usize, String)> {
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
