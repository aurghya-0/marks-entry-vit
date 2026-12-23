use super::*;

#[test]
fn view_g_and_shift_g_jump_to_first_and_last_row() {
    let conn = Connection::open_in_memory().unwrap();
    let mut app = App::new(conn);
    app.grid = Some(sample_grid());
    app.screen = Screen::View;

    app.on_key(KeyEvent::new(KeyCode::Char('G'), KeyModifiers::NONE));
    assert_eq!(app.grid.as_ref().unwrap().row, 4);
    app.on_key(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::NONE));
    assert_eq!(app.grid.as_ref().unwrap().row, 0);

    // PageDown moves by the visible page and clamps to the last row.
    app.grid.as_mut().unwrap().page = 2;
    app.on_key(KeyEvent::new(KeyCode::PageDown, KeyModifiers::NONE));
    assert_eq!(app.grid.as_ref().unwrap().row, 2);
    app.on_key(KeyEvent::new(KeyCode::PageUp, KeyModifiers::NONE));
    assert_eq!(app.grid.as_ref().unwrap().row, 0);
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

    // Press Enter -> enters Entry in DB row order, keeping cursor on actual index 4.
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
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
fn exam_settings_updates_and_clears_pass_threshold() {
    let conn = db::open_in_memory().unwrap();
    let id = db::create_batch(&conn, "Test", 2, 5, None, &[]).unwrap();
    let mut app = App::new(conn);
    let mut g = sample_grid();
    g.id = Some(id);
    app.grid = Some(g);
    app.screen = Screen::View;

    app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::ExamSettings(ref s)) if s.tab == 2 && s.pass.is_empty()));

    for c in "12.5".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(app.modal.is_none());
    assert_eq!(app.grid.as_ref().unwrap().pass_marks, Some(12.5));
    assert_eq!(db::load(&app.conn, id).unwrap().unwrap().0.pass_marks, Some(12.5));
    assert!(app.grid.as_ref().unwrap().is_below_pass(0)); // 10 < 12.5
    assert!(!app.grid.as_ref().unwrap().is_below_pass(1)); // 15.5 >= 12.5

    // Re-open the panel and clear the pass mark with Delete + Enter.
    app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::ExamSettings(ref s)) if s.tab == 2 && s.pass == "12.5"));
    app.on_key(KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(app.grid.as_ref().unwrap().pass_marks, None);
    assert_eq!(db::load(&app.conn, id).unwrap().unwrap().0.pass_marks, None);
    assert!(!app.grid.as_ref().unwrap().is_below_pass(0));
}

#[test]
fn statistics_screen_opens_from_view_and_consolidated_and_returns() {
    let conn = db::open_in_memory().unwrap();
    let id = db::create_batch(&conn, "CSDS-A", 2, 2, Some(10.0), &[Some(10.0), Some(10.0)]).unwrap();
    db::set_roll(&conn, id, 0, "101").unwrap();
    db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
    db::set_mark(&conn, id, 0, 2, Some(7.0)).unwrap();
    db::set_roll(&conn, id, 1, "102").unwrap();
    db::set_mark(&conn, id, 1, 1, Some(3.0)).unwrap();

    let mut app = App::new(conn);
    app.open_view(id);
    assert_eq!(app.screen, Screen::View);
    app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
    assert_eq!(app.screen, Screen::Stats);
    assert_eq!(app.stats_source, StatsSource::Assessment);
    app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.screen, Screen::View);

    let gid = app.grid.as_ref().unwrap().group_id.unwrap();
    app.open_consolidated(gid);
    assert_eq!(app.screen, Screen::Consolidated);
    app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
    assert_eq!(app.screen, Screen::Stats);
    assert_eq!(app.stats_source, StatsSource::Consolidated);
    app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.screen, Screen::Consolidated);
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
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)); // -> subject
    for c in "DS".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)); // -> type
    app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)); // -> questions
    app.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Char('1'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // -> students
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // -> weight
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // -> set max marks per Q?
    app.on_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // -> sections
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // submit -> Entry + Exam settings!
    assert_eq!(app.screen, Screen::Entry);
    assert!(matches!(app.modal, Some(Modal::ExamSettings(ref s)) if s.tab == 0));
    for c in "20".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // saves Q1 max = 20
    assert!(app.modal.is_none());

    let prac_id = app.grid.as_ref().unwrap().id.unwrap();
    assert_eq!(app.grid.as_ref().unwrap().subject, "DS");
    assert_eq!(app.grid.as_ref().unwrap().exam_type, db::ExamType::Practical);
    assert_eq!(app.grid.as_ref().unwrap().max_marks, vec![Some(20.0)]);
    db::set_co_map(&app.conn, prac_id, &[Some("CO1".into())]).unwrap();
    db::set_mark(&app.conn, prac_id, 0, 1, Some(15.0)).unwrap(); // 101: 15/20 -> CO1 = 10 + 15 = 25 / 30 = 83.3%
    db::set_mark(&app.conn, prac_id, 1, 1, Some(5.0)).unwrap();  // 102: 5/20  -> CO1 = 4 + 5 = 9 / 30 = 30.0%
    db::set_absent(&app.conn, prac_id, 2, true).unwrap();        // 103: Absent in both

    // Consolidated check (subject-wise totals, sorted by subject label)
    app.open_consolidated(gid);
    let cs = app.consolidated.as_ref().unwrap();
    assert_eq!(cs.subjects.len(), 2);
    assert_eq!(cs.subjects[0].display_label(), "DS"); // practical, comes first
    assert_eq!(cs.subjects[1].display_label(), "No subject"); // Mid Sem (unassigned)
    assert_eq!(cs.subject_max(0), Some(20.0));
    assert_eq!(cs.subject_max(1), Some(20.0));
    assert_eq!(cs.combined_max(), Some(40.0)); // 20 (scaled MSE) + 20 (Practicals)
    assert_eq!(cs.combined_total(0), 31.0); // 15 + 16
    assert!((cs.rows[0].subjects[0].total - 15.0).abs() < 1e-6);
    assert!((cs.rows[0].subjects[1].total - 16.0).abs() < 1e-6);
    assert!((cs.rows[0].subjects[0].practical_total - 15.0).abs() < 1e-6);
    assert!((cs.rows[0].subjects[1].theory_total - 16.0).abs() < 1e-6);
    assert!((cs.rows[1].subjects[0].total - 5.0).abs() < 1e-6);
    assert!((cs.rows[1].subjects[1].total - 10.0).abs() < 1e-6);
    assert!(cs.rows[0].subjects[0].practical_any && cs.rows[0].subjects[1].theory_any);
    assert!(cs.rows[2].all_absent);
    assert!(cs.rows[2].subjects[0].all_absent && cs.rows[2].subjects[1].all_absent);

    // Exports carry separate subject blocks and no combined Grand Total column.
    let payload = cs.export_payload();
    assert_eq!(payload.subject_headers.len(), 2);
    assert_eq!(payload.subject_headers[0].total_hdr, "DS (/20)");
    assert_eq!(payload.subject_headers[1].total_hdr, "No subject (/20)");
    assert_eq!(payload.rows[0].subjects[0].total, "15");
    assert_eq!(payload.rows[0].subjects[1].total, "16");
    let table = db::consolidated_table(cs.has_roster, &payload.headers, &payload.subject_headers, &payload.rows);
    assert!(table.headers.iter().any(|h| h == "DS Status"));
    assert!(table.headers.iter().any(|h| h == "No subject Grade"));
    assert!(!table.headers.iter().any(|h| h.contains("Grand Total")));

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
fn consolidated_subject_filter_cycles_through_subjects() {
    let conn = db::open_in_memory().unwrap();
    let mse = db::create_batch_with_exam(&conn, "CSDS-A", "Mid Sem", 1, 1, None, &[]).unwrap();
    let gid = db::load(&conn, mse).unwrap().unwrap().0.group_id;
    let prac = db::create_assessment(&conn, gid, "Practicals", 1, None, None, &[], None).unwrap();
    db::set_exam_meta(&conn, mse, "Maths", db::ExamType::Theory).unwrap();
    db::set_exam_meta(&conn, prac, "Data Structures", db::ExamType::Practical).unwrap();

    let mut app = App::new(conn);
    app.open_consolidated(gid);
    assert_eq!(app.consolidated.as_ref().unwrap().assessments.len(), 2);
    app.on_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE));
    assert_eq!(app.consolidated.as_ref().unwrap().subject_filter_label, "Maths");
    assert_eq!(app.consolidated.as_ref().unwrap().assessments.len(), 1);
    app.on_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE));
    assert_eq!(app.consolidated.as_ref().unwrap().subject_filter_label, "Data Structures");
    app.on_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE));
    assert!(app.consolidated.as_ref().unwrap().subject_filter.is_none());
    assert_eq!(app.consolidated.as_ref().unwrap().assessments.len(), 2);
}

#[test]
fn section_results_and_grades_summarize_marks() {
    let conn = db::open_in_memory().unwrap();
    let id = db::create_batch_with_exam(&conn, "CSDS-A", "Mid Sem", 1, 4, None, &[Some(20.0)]).unwrap();
    let gid = db::load(&conn, id).unwrap().unwrap().0.group_id;
    db::save_section(&conn, gid, None, "S1", "101", "102").unwrap();
    db::save_section(&conn, gid, None, "S2", "103", "104").unwrap();
    db::save_project_group(&conn, gid, None, "G1", "Capstone").unwrap();
    db::set_student_group(&conn, gid, "101", "G1").unwrap();
    db::set_student_group(&conn, gid, "102", "G1").unwrap();
    for (i, roll) in ["101", "102", "103", "104"].iter().enumerate() {
        db::set_roll(&conn, id, i, roll).unwrap();
    }
    db::set_co_map(&conn, id, &[Some("CO1".into())]).unwrap();
    db::set_mark(&conn, id, 0, 1, Some(18.0)).unwrap();
    db::set_mark(&conn, id, 1, 1, Some(15.0)).unwrap();
    db::set_mark(&conn, id, 2, 1, Some(5.0)).unwrap();
    db::set_absent(&conn, id, 3, true).unwrap();
    db::set_group_pass_marks(&conn, gid, Some(8.0)).unwrap();

    let rows = compute_section_results(&conn, gid).unwrap();
    let s1 = rows.iter().find(|r| r.scope == "Section" && r.label == "S1").unwrap();
    assert_eq!(s1.students, 2);
    assert_eq!(s1.marked, 2);
    assert!((s1.avg_total.unwrap() - 16.5).abs() < 1e-9);
    assert!((s1.avg_pct.unwrap() - 82.5).abs() < 1e-9);
    assert!((s1.pass_rate.unwrap() - 100.0).abs() < 1e-9);
    assert_eq!(s1.co[0].1, Some(100.0));
    let s2 = rows.iter().find(|r| r.scope == "Section" && r.label == "S2").unwrap();
    assert_eq!(s2.students, 2);
    assert_eq!(s2.marked, 1);
    assert!((s2.pass_rate.unwrap()).abs() < 1e-9);
    assert_eq!(s2.co[0].1, Some(0.0));
    let g1 = rows.iter().find(|r| r.scope == "Project group" && r.label == "G1").unwrap();
    assert_eq!(g1.students, 2);

    let table = section_results_table(&rows);
    assert!(table.headers.contains(&"Pass Rate %".to_string()));
    assert_eq!(table.rows.len(), rows.len());

    // Grades and component pass marks come from the active profile.
    let pid = db::profile_id_for_group(&conn, gid).unwrap();
    db::save_profile(
        &conn,
        Some(pid),
        "Semester 5",
        &db::decode_grade_bands("90:A+,80:A,70:B+,60:B,50:C,40:D"),
        50.0,
        Some(80.0),
        Some(50.0),
    )
    .unwrap();
    let cs = ConsolidatedState::build(&conn, gid).unwrap().unwrap();
    assert_eq!(cs.subjects.len(), 1);
    assert_eq!(cs.subject_grade(0, 0), "A+"); // 18 / 20
    assert_eq!(cs.subject_grade(1, 0), "B+"); // 15 / 20
    assert_eq!(cs.subject_grade(2, 0), "F");  // 5 / 20
    assert_eq!(cs.subject_passed(0, 0), Some(true)); // 18 / 20 clears the 80% theory pass
    assert_eq!(cs.subject_passed(1, 0), Some(false)); // 15 / 20 does not
    assert_eq!(cs.subject_status(1, 0), "Below Pass");
    let payload = cs.export_payload();
    assert!(payload.headers.iter().any(|h| h.contains("Mid Sem")));
    assert_eq!(payload.rows[0].subjects[0].grade, "A+");
}

#[test]
fn manage_menu_opens_semester_profile_editor() {
    let conn = db::open_in_memory().unwrap();
    let id = db::create_batch(&conn, "CSDS-A", 1, 1, None, &[]).unwrap();
    let gid = db::load(&conn, id).unwrap().unwrap().0.group_id;
    let mut app = App::new(conn);
    app.open_batch(gid);

    app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
    assert!(matches!(&app.modal, Some(Modal::ManageMenu { .. })));
    app.on_key(KeyEvent::new(KeyCode::Char('6'), KeyModifiers::NONE));
    assert!(matches!(&app.modal, Some(Modal::ProfileList { .. })));

    app.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
    assert!(matches!(&app.modal, Some(Modal::ProfileInput { .. })));
    for c in "Semester 5".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    // Name -> bands -> CO target -> theory pass -> practical pass -> save.
    for _ in 0..5 {
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    }
    assert!(matches!(&app.modal, Some(Modal::ProfileList { .. })));
    let profiles = db::load_profiles(&app.conn).unwrap();
    assert!(profiles.iter().any(|p| p.name == "Semester 5"));
    assert_eq!(db::profile_id_for_group(&app.conn, gid).unwrap(), profiles.last().unwrap().id);
}
