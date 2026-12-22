use crate::db::{self, BatchGroupInfo, BatchInfo, Row, StudentInfo};
use ratatui::widgets::TableState;
use rusqlite::Connection;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use super::grid::{co_level, CoReport, CoStat};
use super::model::Screen;
use super::sort::{cmp_roll, cmp_roll_blanks_last, SortDir, SortField, SortOrder};
pub struct BatchHubState {
    pub group: BatchGroupInfo,
    pub assessments: Vec<BatchInfo>,
    pub roster_count: usize,
    pub section_count: usize,
    pub project_group_count: usize,
    /// Selected assessment index (not the rendered row index, which includes subject headers).
    pub selected: usize,
    pub table_state: TableState,
}

impl BatchHubState {
    /// Assessment indices grouped by subject, sorted by subject name (empty subject last).
    pub fn subject_groups(&self) -> Vec<(String, Vec<usize>)> {
        let mut groups: Vec<(Option<i64>, String, Vec<usize>)> = Vec::new();
        for (i, a) in self.assessments.iter().enumerate() {
            let key = a.subject_id;
            if let Some((_, _, list)) = groups.iter_mut().find(|(k, _, _)| *k == key) {
                list.push(i);
            } else {
                groups.push((key, a.subject_label(), vec![i]));
            }
        }
        groups.sort_by(|a, b| match (a.1.trim().is_empty(), b.1.trim().is_empty()) {
            (true, true) => std::cmp::Ordering::Equal,
            (true, false) => std::cmp::Ordering::Greater,
            (false, true) => std::cmp::Ordering::Less,
            _ => db::cmp_roll(&a.1, &b.1),
        });
        groups.into_iter().map(|(_, label, list)| (label, list)).collect()
    }

    /// Assessment indices in the order they are displayed (grouped by subject).
    pub fn ordered_indices(&self) -> Vec<usize> {
        self.subject_groups().into_iter().flat_map(|(_, v)| v).collect()
    }

    /// Moves the selection by `delta` rows in display order.
    pub fn move_selection(&mut self, delta: isize) {
        let order = self.ordered_indices();
        if order.is_empty() {
            self.selected = 0;
            return;
        }
        let pos = order.iter().position(|&i| i == self.selected).unwrap_or(0);
        let next = (pos as isize + delta).clamp(0, order.len() as isize - 1) as usize;
        self.selected = order[next];
    }

    pub fn select_first(&mut self) {
        if let Some(&i) = self.ordered_indices().first() {
            self.selected = i;
        }
    }

    pub fn select_last(&mut self) {
        if let Some(&i) = self.ordered_indices().last() {
            self.selected = i;
        }
    }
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
    /// Grand total split by exam type.
    pub theory_total: f64,
    pub practical_total: f64,
    /// Whether the student has marks of that type (or is absent in all of them).
    pub theory_any: bool,
    pub practical_any: bool,
    pub theory_absent: bool,
    pub practical_absent: bool,
    pub has_any: bool,
    pub all_absent: bool,
    pub section: String,
    pub group_number: String,
    pub project_title: String,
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
    /// Restricts the sheet to one subject (`None` = all subjects).
    pub subject_filter: Option<i64>,
    pub subject_filter_label: String,
}

impl ConsolidatedState {
    pub fn build(conn: &Connection, group_id: i64) -> rusqlite::Result<Option<Self>> {
        Self::build_filtered(conn, group_id, None)
    }

    pub fn build_filtered(
        conn: &Connection,
        group_id: i64,
        subject_filter: Option<i64>,
    ) -> rusqlite::Result<Option<Self>> {
        let Some((group, mut assessments)) = db::load_group(conn, group_id)? else {
            return Ok(None);
        };
        let subjects = db::load_subjects(conn, group_id)?;
        let subject_filter_label = subject_filter
            .and_then(|sid| subjects.iter().find(|s| s.id == sid))
            .map(|s| s.label())
            .unwrap_or_default();
        if let Some(sid) = subject_filter {
            assessments.retain(|a| a.subject_id == Some(sid));
        }
        let roster = db::load_group_students(conn, group_id)?;
        let has_roster = !roster.is_empty();
        let sections = db::load_sections(conn, group_id)?;
        let project_groups = db::load_project_groups(conn, group_id)?;
        let student_groups = db::load_student_groups(conn, group_id)?;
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
            let mut theory_total = 0.0;
            let mut practical_total = 0.0;
            let mut theory_any = false;
            let mut practical_any = false;
            let mut theory_absent_cnt = 0usize;
            let mut practical_absent_cnt = 0usize;
            let mut has_any = false;
            let mut absent_cnt = 0usize;
            for (a_idx, a) in assessments.iter().enumerate() {
                if let Some((_r, marks, absent)) = by_key_exam[a_idx].get(&key).copied() {
                    if *absent {
                        absent_cnt += 1;
                        match a.exam_type {
                            db::ExamType::Theory => theory_absent_cnt += 1,
                            db::ExamType::Practical => practical_absent_cnt += 1,
                        }
                        cells.push(ConsolidatedCell { scaled: 0.0, absent: true, pending: false });
                    } else if !marks.iter().any(|m| m.is_some()) {
                        cells.push(ConsolidatedCell { scaled: 0.0, absent: false, pending: true });
                    } else {
                        let raw: f64 = marks.iter().flatten().sum();
                        let scaled = raw * a.scale_factor();
                        grand_total += scaled;
                        match a.exam_type {
                            db::ExamType::Theory => {
                                theory_total += scaled;
                                theory_any = true;
                            }
                            db::ExamType::Practical => {
                                practical_total += scaled;
                                practical_any = true;
                            }
                        }
                        has_any = true;
                        cells.push(ConsolidatedCell { scaled, absent: false, pending: false });
                    }
                } else {
                    cells.push(ConsolidatedCell { scaled: 0.0, absent: false, pending: true });
                }
            }
            let all_absent = !assessments.is_empty() && absent_cnt > 0 && !has_any;
            let theory_absent = !theory_any && theory_absent_cnt > 0;
            let practical_absent = !practical_any && practical_absent_cnt > 0;
            let key_l = roll_disp.trim().to_ascii_lowercase();
            let section = db::section_for_roll(&sections, &roll_disp)
                .map(|s| s.label.clone())
                .unwrap_or_default();
            let group_number = student_groups.get(&key_l).cloned().unwrap_or_default();
            let project_title = db::project_title(&project_groups, &group_number).unwrap_or("").to_string();
            out_rows.push(ConsolidatedRow {
                prn: st.map(|s| s.prn.clone()).unwrap_or_default(),
                name: st.map(|s| s.name.clone()).unwrap_or_default(),
                roll_number: roll_disp,
                cells,
                grand_total,
                theory_total,
                practical_total,
                theory_any,
                practical_any,
                theory_absent,
                practical_absent,
                has_any,
                all_absent,
                section,
                group_number,
                project_title,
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
            subject_filter,
            subject_filter_label,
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

    /// True when at least one assessment is a practical, so theory/practical totals are shown.
    pub fn has_practical(&self) -> bool {
        self.assessments.iter().any(|a| a.exam_type == db::ExamType::Practical)
    }

    pub fn has_theory(&self) -> bool {
        self.assessments.iter().any(|a| a.exam_type == db::ExamType::Theory)
    }

    /// Combined maximum of the exams of one type (None if any of them has no max).
    pub fn max_for_type(&self, exam_type: db::ExamType) -> Option<f64> {
        let of_type: Vec<&BatchInfo> = self.assessments.iter().filter(|a| a.exam_type == exam_type).collect();
        if of_type.is_empty() {
            return None;
        }
        of_type
            .iter()
            .map(|a| a.effective_max())
            .collect::<Option<Vec<_>>>()
            .map(|v| v.into_iter().sum())
    }

    pub fn theory_max(&self) -> Option<f64> {
        self.max_for_type(db::ExamType::Theory)
    }

    pub fn practical_max(&self) -> Option<f64> {
        self.max_for_type(db::ExamType::Practical)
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
