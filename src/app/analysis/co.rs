use crate::db::{self, BatchGroupInfo, BatchInfo, Row};
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use super::super::grid::{co_level, CoReport, CoStat};
use super::super::model::Screen;
use super::super::sort::cmp_roll;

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
