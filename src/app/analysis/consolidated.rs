use crate::db::{self, BatchGroupInfo, BatchInfo, Row, StudentInfo};
use ratatui::widgets::TableState;
use rusqlite::Connection;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use super::super::sort::{cmp_roll_blanks_last, SortDir, SortField, SortOrder};

#[derive(Clone, Debug)]
pub struct ConsolidatedCell {
    pub scaled: f64,
    pub absent: bool,
    pub pending: bool,
}#[derive(Clone, Debug, Default)]
pub struct ConsolidatedSubjectRow {
    pub total: f64,
    pub theory_total: f64,
    pub practical_total: f64,
    pub has_any: bool,
    pub all_absent: bool,
    pub theory_any: bool,
    pub practical_any: bool,
}

#[derive(Clone, Debug)]
pub struct ConsolidatedRow {
    pub prn: String,
    pub name: String,
    pub roll_number: String,
    pub cells: Vec<ConsolidatedCell>,
    /// Subject-wise totals, aligned with `ConsolidatedState::subjects`.
    pub subjects: Vec<ConsolidatedSubjectRow>,
    pub has_any: bool,
    pub all_absent: bool,
    pub section: String,
    pub group_number: String,
    pub project_title: String,
}

#[derive(Clone, Debug)]
pub struct ConsolidatedSubject {
    pub label: String,
    pub assessments: Vec<usize>,
    pub max: Option<f64>,
    pub theory_max: Option<f64>,
    pub practical_max: Option<f64>,
}

impl ConsolidatedSubject {
    pub fn display_label(&self) -> String {
        if self.label.trim().is_empty() {
            "No subject".into()
        } else {
            self.label.clone()
        }
    }
}

/// Prepared data for every consolidated export format.
#[derive(Clone, Debug)]
pub struct ConsolidatedExport {
    pub headers: Vec<String>,
    pub subject_headers: Vec<db::ConsolidatedSubjectHeader>,
    pub rows: Vec<db::ConsolidatedCsvRow>,
    pub subtitle: String,
}

pub struct ConsolidatedState {
    pub group: BatchGroupInfo,
    pub assessments: Vec<BatchInfo>,
    pub subjects: Vec<ConsolidatedSubject>,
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
    /// Semester profile (grading bands, component pass marks) of this batch.
    pub profile: Option<db::Profile>,
}

#[derive(Clone, Default)]
struct SubjectAcc {
    total: f64,
    theory_total: f64,
    practical_total: f64,
    has_any: bool,
    theory_any: bool,
    practical_any: bool,
    absent_cnt: usize,
}

fn sum_effective_max<'a>(assessments: impl Iterator<Item = &'a BatchInfo>) -> Option<f64> {
    let items: Vec<&BatchInfo> = assessments.collect();
    if items.is_empty() {
        return None;
    }
    items
        .iter()
        .map(|a| a.effective_max())
        .collect::<Option<Vec<_>>>()
        .map(|v| v.into_iter().sum())
}

/// Groups assessments by subject (empty subject last), matching the Batch Hub order.
fn build_consolidated_subjects(assessments: &[BatchInfo]) -> Vec<ConsolidatedSubject> {
    let mut groups: Vec<(Option<i64>, ConsolidatedSubject)> = Vec::new();
    for (i, a) in assessments.iter().enumerate() {
        let key = a.subject_id;
        if let Some((_, subject)) = groups.iter_mut().find(|(k, _)| *k == key) {
            subject.assessments.push(i);
        } else {
            groups.push((
                key,
                ConsolidatedSubject {
                    label: a.subject_label(),
                    assessments: vec![i],
                    max: None,
                    theory_max: None,
                    practical_max: None,
                },
            ));
        }
    }
    groups.sort_by(|a, b| match (a.1.label.trim().is_empty(), b.1.label.trim().is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        _ => db::cmp_roll(&a.1.label, &b.1.label),
    });
    let mut out: Vec<ConsolidatedSubject> = groups.into_iter().map(|(_, s)| s).collect();
    for subject in &mut out {
        let list: Vec<&BatchInfo> = subject.assessments.iter().map(|&i| &assessments[i]).collect();
        subject.max = sum_effective_max(list.iter().copied());
        subject.theory_max = sum_effective_max(
            list.iter().copied().filter(|a| a.exam_type == db::ExamType::Theory),
        );
        subject.practical_max = sum_effective_max(
            list.iter().copied().filter(|a| a.exam_type == db::ExamType::Practical),
        );
    }
    out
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
        let subject_groups = build_consolidated_subjects(&assessments);
        let mut subject_of_exam = vec![0usize; assessments.len()];
        for (si, subject) in subject_groups.iter().enumerate() {
            for &ai in &subject.assessments {
                subject_of_exam[ai] = si;
            }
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
            let mut accs = vec![SubjectAcc::default(); subject_groups.len()];
            for (a_idx, a) in assessments.iter().enumerate() {
                let si = subject_of_exam[a_idx];
                if let Some((_r, marks, absent)) = by_key_exam[a_idx].get(&key).copied() {
                    if *absent {
                        let acc = &mut accs[si];
                        acc.absent_cnt += 1;
                        cells.push(ConsolidatedCell { scaled: 0.0, absent: true, pending: false });
                    } else if !marks.iter().any(|m| m.is_some()) {
                        cells.push(ConsolidatedCell { scaled: 0.0, absent: false, pending: true });
                    } else {
                        let raw: f64 = marks.iter().flatten().sum();
                        let scaled = raw * a.scale_factor();
                        let acc = &mut accs[si];
                        acc.total += scaled;
                        match a.exam_type {
                            db::ExamType::Theory => {
                                acc.theory_total += scaled;
                                acc.theory_any = true;
                            }
                            db::ExamType::Practical => {
                                acc.practical_total += scaled;
                                acc.practical_any = true;
                            }
                        }
                        acc.has_any = true;
                        cells.push(ConsolidatedCell { scaled, absent: false, pending: false });
                    }
                } else {
                    cells.push(ConsolidatedCell { scaled: 0.0, absent: false, pending: true });
                }
            }
            let subject_rows: Vec<ConsolidatedSubjectRow> = accs
                .into_iter()
                .enumerate()
                .map(|(si, acc)| {
                    let count = subject_groups[si].assessments.len();
                    ConsolidatedSubjectRow {
                        total: acc.total,
                        theory_total: acc.theory_total,
                        practical_total: acc.practical_total,
                        has_any: acc.has_any,
                        all_absent: count > 0 && acc.absent_cnt > 0 && !acc.has_any,
                        theory_any: acc.theory_any,
                        practical_any: acc.practical_any,
                    }
                })
                .collect();
            let has_any = subject_rows.iter().any(|s| s.has_any);
            let all_absent =
                !assessments.is_empty() && subject_rows.iter().any(|s| s.all_absent) && !has_any;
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
                subjects: subject_rows,
                has_any,
                all_absent,
                section,
                group_number,
                project_title,
            });
        }

        let order: Vec<usize> = (0..out_rows.len()).collect();
        let sel = if order.is_empty() { None } else { Some(0) };
        let profile = db::profile_for_group(conn, group_id).ok().flatten();
        Ok(Some(ConsolidatedState {
            group,
            assessments,
            subjects: subject_groups,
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
            profile,
        }))
    }

    /// Sum of all subject totals (used by row-level summaries and statistics).
    pub fn combined_total(&self, ri: usize) -> f64 {
        self.rows
            .get(ri)
            .map(|r| r.subjects.iter().map(|s| s.total).sum())
            .unwrap_or(0.0)
    }

    pub fn combined_max(&self) -> Option<f64> {
        let maxes: Option<Vec<f64>> = self.subjects.iter().map(|s| s.max).collect();
        maxes.map(|v| v.into_iter().sum())
    }

    pub fn subject_max(&self, si: usize) -> Option<f64> {
        self.subjects.get(si).and_then(|s| s.max)
    }

    /// Pass threshold (marks) of a subject's component, from the profile's percentage.
    pub fn subject_component_pass_marks(&self, si: usize, exam_type: db::ExamType) -> Option<f64> {
        let pct = match exam_type {
            db::ExamType::Theory => self.profile.as_ref().and_then(|p| p.theory_pass),
            db::ExamType::Practical => self.profile.as_ref().and_then(|p| p.practical_pass),
        }?;
        let max = match exam_type {
            db::ExamType::Theory => self.subjects.get(si).and_then(|s| s.theory_max),
            db::ExamType::Practical => self.subjects.get(si).and_then(|s| s.practical_max),
        }?;
        Some(pct / 100.0 * max)
    }

    /// Whether a student passes one subject: every component of that subject that
    /// has marks must clear its threshold; otherwise the batch pass total applies.
    pub fn subject_passed(&self, ri: usize, si: usize) -> Option<bool> {
        let r = self.rows.get(ri)?.subjects.get(si)?;
        if r.all_absent || !r.has_any {
            return None;
        }
        let theory = self.subject_component_pass_marks(si, db::ExamType::Theory);
        let practical = self.subject_component_pass_marks(si, db::ExamType::Practical);
        if theory.is_none() && practical.is_none() {
            return self.group.pass_marks.map(|p| r.total + 1e-9 >= p);
        }
        let mut checked = false;
        let mut ok = true;
        if let (Some(limit), true) = (theory, r.theory_any) {
            checked = true;
            ok &= r.theory_total + 1e-9 >= limit;
        }
        if let (Some(limit), true) = (practical, r.practical_any) {
            checked = true;
            ok &= r.practical_total + 1e-9 >= limit;
        }
        if checked {
            Some(ok)
        } else {
            self.group.pass_marks.map(|p| r.total + 1e-9 >= p)
        }
    }

    pub fn subject_status(&self, ri: usize, si: usize) -> &'static str {
        let Some(r) = self.rows.get(ri).and_then(|r| r.subjects.get(si)) else { return "Pending" };
        if r.all_absent {
            "Absent"
        } else {
            match self.subject_passed(ri, si) {
                Some(false) => "Below Pass",
                Some(true) => "Pass",
                None if r.has_any => "Marked",
                None => "Pending",
            }
        }
    }

    /// Grade bands of the batch's profile (defaults when none is configured).
    pub fn grade_bands(&self) -> Vec<db::GradeBand> {
        match &self.profile {
            Some(p) if !p.grade_bands.is_empty() => p.grade_bands.clone(),
            _ => db::default_grade_bands(),
        }
    }

    fn grade_for_pct(&self, pct: f64) -> String {
        match self.profile.as_ref().filter(|p| !p.grade_bands.is_empty()) {
            Some(p) => p.grade_for(pct),
            None => db::grade_for_pct(&self.grade_bands(), pct),
        }
    }

    /// Letter grade for one subject, relative to that subject's maximum.
    pub fn subject_grade(&self, ri: usize, si: usize) -> String {
        let Some(r) = self.rows.get(ri).and_then(|r| r.subjects.get(si)) else { return String::new() };
        if r.all_absent || !r.has_any {
            return String::new();
        }
        let Some(max) = self.subject_max(si).filter(|m| *m > 0.0) else { return String::new() };
        self.grade_for_pct(r.total / max * 100.0)
    }

    /// Average percentage across the subjects a student has marks in.
    pub fn row_pct(&self, ri: usize) -> Option<f64> {
        let r = self.rows.get(ri)?;
        let mut pcts = Vec::new();
        for (si, sr) in r.subjects.iter().enumerate() {
            if !sr.has_any {
                continue;
            }
            if let Some(max) = self.subject_max(si).filter(|m| *m > 0.0) {
                pcts.push(sr.total / max * 100.0);
            }
        }
        (!pcts.is_empty()).then(|| pcts.iter().sum::<f64>() / pcts.len() as f64)
    }

    /// A student passes overall when every subject they have marks in passes.
    pub fn row_passed(&self, ri: usize) -> Option<bool> {
        let r = self.rows.get(ri)?;
        if r.all_absent || !r.has_any {
            return None;
        }
        let mut marked = false;
        let mut unknown = false;
        for si in 0..r.subjects.len() {
            if !r.subjects[si].has_any {
                continue;
            }
            marked = true;
            match self.subject_passed(ri, si) {
                Some(false) => return Some(false),
                Some(true) => {}
                None => unknown = true,
            }
        }
        if marked && !unknown {
            Some(true)
        } else {
            None
        }
    }

    pub fn is_below_pass(&self, ri: usize) -> bool {
        self.row_passed(ri) == Some(false)
    }

    /// Everything the consolidated exports (CSV/Typst/JSON/XLSX) need.
    pub fn export_payload(&self) -> ConsolidatedExport {
        let headers: Vec<String> = self
            .assessments
            .iter()
            .map(|a| {
                let mut label = String::new();
                let subject = a.subject_label();
                if !subject.is_empty() {
                    label.push_str(&subject);
                    label.push_str(" · ");
                }
                label.push_str(&a.exam_name);
                label.push_str(&format!(" [{}]", a.exam_type.short()));
                match a.effective_max() {
                    Some(m) => format!("{label} (/{})", db::fmt(m)),
                    None => label,
                }
            })
            .collect();
        let subject_headers: Vec<db::ConsolidatedSubjectHeader> = self
            .subjects
            .iter()
            .map(|s| {
                let label = s.display_label();
                let total_hdr = match s.max {
                    Some(m) => format!("{label} (/{})", db::fmt(m)),
                    None => label.clone(),
                };
                db::ConsolidatedSubjectHeader { label, total_hdr }
            })
            .collect();
        let rows: Vec<db::ConsolidatedCsvRow> = self
            .order
            .iter()
            .map(|&ri| {
                let r = &self.rows[ri];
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
                let subjects = (0..r.subjects.len())
                    .map(|si| {
                        let sr = &r.subjects[si];
                        let total = if sr.all_absent {
                            "A".into()
                        } else if sr.has_any {
                            db::fmt((sr.total * 100.0).round() / 100.0)
                        } else {
                            String::new()
                        };
                        db::ConsolidatedCsvSubject {
                            total,
                            status: self.subject_status(ri, si).into(),
                            grade: self.subject_grade(ri, si),
                        }
                    })
                    .collect();
                db::ConsolidatedCsvRow {
                    prn: r.prn.clone(),
                    name: r.name.clone(),
                    roll_number: r.roll_number.clone(),
                    scores,
                    subjects,
                    section: r.section.clone(),
                    group_number: r.group_number.clone(),
                    project_title: r.project_title.clone(),
                }
            })
            .collect();
        let pass_part = self
            .group
            .pass_marks
            .map(|p| format!(" · Pass ≥ {}", db::fmt(p)))
            .unwrap_or_default();
        let subtitle = format!(
            "Students: {} · Assessments: {}{pass_part}",
            self.rows.len(),
            self.assessments.len()
        );
        ConsolidatedExport { headers, subject_headers, rows, subtitle }
    }

    pub fn apply_sort(&mut self, sort: Option<SortOrder>) {
        let cur = self.order.get(self.row).copied().unwrap_or(0);
        let pcts: Vec<Option<f64>> = (0..self.rows.len()).map(|i| self.row_pct(i)).collect();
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
                            let c = match (pcts[a], pcts[b]) {
                                (None, None) => Ordering::Equal,
                                (None, Some(_)) => Ordering::Greater,
                                (Some(_), None) => Ordering::Less,
                                (Some(x), Some(y)) => {
                                    let c = x.total_cmp(&y);
                                    if so.dir == SortDir::Desc { c.reverse() } else { c }
                                }
                            };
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
