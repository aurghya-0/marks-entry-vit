use crate::db::{self, Row};
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use super::consolidated::ConsolidatedState;
use super::super::sort::cmp_roll;

/// One line of the section / project-group summary.
#[derive(Clone, Debug)]
pub struct SectionResultRow {
    /// "Section" or "Project group".
    pub scope: String,
    pub label: String,
    pub students: usize,
    pub marked: usize,
    pub avg_total: Option<f64>,
    pub avg_pct: Option<f64>,
    pub pass_rate: Option<f64>,
    /// Attainment percentage per CO (None when the group has no marks for it).
    pub co: Vec<(String, Option<f64>)>,
}

/// Per-student CO percentages across every assessment of a batch, plus the CO
/// labels and the batch target. Students without marks have `None`.
fn co_pcts_by_student(
    conn: &Connection,
    group_id: i64,
) -> rusqlite::Result<(Vec<String>, HashMap<String, Vec<Option<f64>>>, f64)> {
    let Some((group, assessments)) = db::load_group(conn, group_id)? else {
        return Ok((Vec::new(), HashMap::new(), db::DEFAULT_CO_TARGET));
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
    for (a_idx, a) in assessments.iter().enumerate() {
        for q in 0..a.questions {
            if let Some(co) = a.co_map.get(q).and_then(|c| c.as_deref()) {
                grouped.entry(co.to_string()).or_default().push((a_idx, q));
            }
        }
    }
    let mut cos: Vec<String> = grouped.keys().cloned().collect();
    cos.sort_by(|a, b| cmp_roll(a, b));

    let mut pcts: HashMap<String, Vec<Option<f64>>> =
        ordered_keys.iter().map(|k| (k.clone(), Vec::with_capacity(cos.len()))).collect();
    for co in &cos {
        let items = grouped.get(co).cloned().unwrap_or_default();
        let all_have_max = items
            .iter()
            .all(|&(ai, q)| assessments[ai].max_marks.get(q).copied().flatten().is_some());
        let max_marks: Option<f64> = all_have_max.then(|| {
            items
                .iter()
                .filter_map(|&(ai, q)| assessments[ai].max_marks.get(q).copied().flatten().map(|m| m * scales[ai]))
                .sum()
        });
        let covering: Vec<usize> = {
            let mut v: Vec<usize> = items.iter().map(|&(ai, _)| ai).collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        for key in &ordered_keys {
            let any_m = covering.iter().any(|&ai| {
                by_exam_key[ai]
                    .get(key)
                    .is_some_and(|(_, m, ab)| !ab && m.iter().any(|x| x.is_some()))
            });
            let pct = if !any_m {
                None
            } else {
                let scored: f64 = items
                    .iter()
                    .filter_map(|&(ai, q)| {
                        by_exam_key[ai]
                            .get(key)
                            .and_then(|(_, m, ab)| if *ab { None } else { m.get(q).copied().flatten() })
                            .map(|v| v * scales[ai])
                    })
                    .sum();
                max_marks.filter(|&m| m > 0.0).map(|m| (scored / m) * 100.0)
            };
            if let Some(list) = pcts.get_mut(key) {
                list.push(pct);
            }
        }
    }
    Ok((cos, pcts, group.co_target))
}

/// Averages, pass rates and CO attainment for every section and project group.
pub fn compute_section_results(
    conn: &Connection,
    group_id: i64,
) -> rusqlite::Result<Vec<SectionResultRow>> {
    let Some(cs) = ConsolidatedState::build(conn, group_id)? else {
        return Ok(Vec::new());
    };
    let (cos, co_pct, target) = co_pcts_by_student(conn, group_id)?;
    let grand_max = cs.combined_max();
    let has_projects = cs.rows.iter().any(|r| !r.group_number.is_empty());

    // (scope order, scope label, group label, row indices)
    let mut buckets: Vec<(usize, &'static str, String, Vec<usize>)> = Vec::new();
    let mut add = |scope: usize, label: String, i: usize| {
        if let Some(b) = buckets.iter_mut().find(|(s, _, l, _)| *s == scope && *l == label) {
            b.3.push(i);
        } else {
            buckets.push((scope, if scope == 0 { "Section" } else { "Project group" }, label, vec![i]));
        }
    };
    for (i, r) in cs.rows.iter().enumerate() {
        add(0, if r.section.trim().is_empty() { "Unassigned".into() } else { r.section.clone() }, i);
        if has_projects {
            add(
                1,
                if r.group_number.trim().is_empty() { "No group".into() } else { r.group_number.clone() },
                i,
            );
        }
    }
    buckets.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| cmp_roll(&a.2, &b.2)));

    let mut out = Vec::with_capacity(buckets.len());
    for (_, scope, label, indices) in buckets {
        let marked: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|&i| cs.rows[i].has_any && !cs.rows[i].all_absent)
            .collect();
        let avg_total = (!marked.is_empty())
            .then(|| marked.iter().map(|&i| cs.combined_total(i)).sum::<f64>() / marked.len() as f64);
        let avg_pct = avg_total.zip(grand_max).and_then(|(a, m)| (m > 0.0).then(|| a / m * 100.0));
        let pass_rate = (!marked.is_empty()).then(|| {
            let passed = marked.iter().filter(|&&i| cs.row_passed(i) == Some(true)).count();
            passed as f64 / marked.len() as f64 * 100.0
        });
        let co = cos
            .iter()
            .enumerate()
            .map(|(ci, co)| {
                let mut present = 0usize;
                let mut attained = 0usize;
                for &i in &indices {
                    let key = cs.rows[i].roll_number.trim().to_ascii_lowercase();
                    if let Some(Some(pct)) = co_pct.get(&key).and_then(|v| v.get(ci)) {
                        present += 1;
                        if *pct + 1e-9 >= target {
                            attained += 1;
                        }
                    }
                }
                (
                    co.clone(),
                    (present > 0).then(|| attained as f64 / present as f64 * 100.0),
                )
            })
            .collect();
        out.push(SectionResultRow {
            scope: scope.to_string(),
            label,
            students: indices.len(),
            marked: marked.len(),
            avg_total,
            avg_pct,
            pass_rate,
            co,
        });
    }
    Ok(out)
}

/// Flattens section results into an export table (CO columns at the end).
pub fn section_results_table(rows: &[SectionResultRow]) -> db::ExportTable {
    let max_co = rows.iter().map(|r| r.co.len()).max().unwrap_or(0);
    let co_labels: Vec<String> = (0..max_co)
        .map(|i| {
            rows.iter()
                .find_map(|r| r.co.get(i).map(|(c, _)| c.clone()))
                .unwrap_or_else(|| format!("CO{}", i + 1))
        })
        .collect();
    let mut headers = vec![
        "Scope".to_string(),
        "Group".into(),
        "Students".into(),
        "Marked".into(),
        "Avg Total".into(),
        "Avg %".into(),
        "Pass Rate %".into(),
    ];
    headers.extend(co_labels);
    let rows = rows
        .iter()
        .map(|r| {
            let mut rec = vec![
                r.scope.clone(),
                r.label.clone(),
                r.students.to_string(),
                r.marked.to_string(),
                r.avg_total.map(|v| format!("{v:.2}")).unwrap_or_default(),
                r.avg_pct.map(|v| format!("{v:.1}")).unwrap_or_default(),
                r.pass_rate.map(|v| format!("{v:.1}")).unwrap_or_default(),
            ];
            for i in 0..max_co {
                rec.push(
                    r.co
                        .get(i)
                        .and_then(|(_, p)| *p)
                        .map(|p| format!("{p:.1}"))
                        .unwrap_or_default(),
                );
            }
            rec
        })
        .collect();
    db::ExportTable { headers, rows }
}
