use super::*;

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
fn query_multiterm_search_clears_filters_and_opens_marksheet() {
    let conn = db::open_in_memory().unwrap();
    let b1 = db::create_batch(&conn, "CSDS-A", 2, 2, Some(10.0), &[]).unwrap();
    db::import_students(
        &conn,
        b1,
        &[
            db::StudentInfo { prn: "231001".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
            db::StudentInfo { prn: "231002".into(), name: "Diya Patel".into(), roll_number: "102".into() },
        ],
    )
    .unwrap();
    db::set_mark(&conn, b1, 0, 1, Some(8.0)).unwrap();
    db::set_mark(&conn, b1, 0, 2, Some(6.0)).unwrap();
    db::set_mark(&conn, b1, 1, 1, Some(3.0)).unwrap();
    db::set_mark(&conn, b1, 1, 2, Some(4.0)).unwrap();

    let b2 = db::create_batch_with_exam(&conn, "ECE-B", "Practicals", 2, 1, Some(10.0), &[]).unwrap();
    db::set_roll(&conn, b2, 0, "201").unwrap();
    db::set_absent(&conn, b2, 0, true).unwrap();

    let mut app = App::new(conn);
    app.on_key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE));
    assert_eq!(app.query.filtered.len(), 3);

    // Multi-term search: every term must match somewhere (name + roll here).
    for c in "aarav 101".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    assert_eq!(app.query.filtered.len(), 1);
    assert_eq!(app.query.records[app.query.filtered[0]].roll_number, "101");

    // Assessment/exam names are searchable too.
    app.on_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));
    for c in "assessment".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    assert_eq!(app.query.filtered.len(), 2);
    app.on_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL));

    // End/Home jump to the last/first result.
    app.on_key(KeyEvent::new(KeyCode::End, KeyModifiers::NONE));
    assert_eq!(app.query.sel, 2);
    app.on_key(KeyEvent::new(KeyCode::Home, KeyModifiers::NONE));
    assert_eq!(app.query.sel, 0);

    // Delete clears whichever option filter is focused.
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)); // Batch
    app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    assert!(app.query.batch_id.is_some());
    app.on_key(KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE));
    assert!(app.query.batch_id.is_none());

    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)); // Status
    app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE)); // Passed
    app.on_key(KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE));
    assert_eq!(app.query.filtered.len(), 3);

    // Exam filter cycles through the assessment names found in the data.
    for _ in 0..4 {
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    }
    assert_eq!(app.query.focus, 6);
    app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    assert_eq!(app.query.filtered.len(), 2);
    app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    assert_eq!(app.query.filtered.len(), 1);
    app.on_key(KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE));
    assert_eq!(app.query.filtered.len(), 3);

    // 's' opens the selected student's marksheet and Esc returns to the query.
    app.on_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
    assert_eq!(app.screen, Screen::Student);
    assert!(!app.student_view.typing_lookup);
    assert!(app.student_view.current().is_some());
    app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.screen, Screen::Query);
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

    // Open batch view, press `s` on row 0 ("101") -> opens Student Marksheet for Aarav, Right steps to Diya.
    app.open_view(b1);
    app.on_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
    assert_eq!(app.screen, Screen::Student);
    assert_eq!(app.student_view.current().unwrap().name, "Aarav");
    app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    assert_eq!(app.student_view.current().unwrap().name, "Diya");
    app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(app.screen, Screen::View);
}

#[test]
fn query_subject_filter_narrows_records() {
    let conn = db::open_in_memory().unwrap();
    let a = db::create_batch_with_exam(&conn, "CSDS-A", "Mid Sem", 1, 1, None, &[]).unwrap();
    let b = db::create_batch_with_exam(&conn, "CSDS-B", "Mid Sem", 1, 1, None, &[]).unwrap();
    db::set_exam_meta(&conn, a, "Maths", db::ExamType::Theory).unwrap();
    db::set_exam_meta(&conn, b, "Data Structures", db::ExamType::Practical).unwrap();
    for (id, roll) in [(a, "101"), (b, "201")] {
        db::set_roll(&conn, id, 0, roll).unwrap();
        db::set_mark(&conn, id, 0, 1, Some(5.0)).unwrap();
    }

    let mut app = App::new(conn);
    app.open_query(None, Screen::Menu);
    app.query.focus = 7;
    app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    let subject = app.query.subject.clone().unwrap();
    assert_eq!(app.query.filtered.len(), 1);
    let rec = &app.query.records[app.query.filtered[0]];
    assert_eq!(db::subject_label(&rec.subject, &rec.subject_code), subject);
    app.on_key(KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE));
    assert!(app.query.subject.is_none());
    assert_eq!(app.query.filtered.len(), 2);
}

#[test]
fn bulk_group_assignment_marks_and_unmarks_students() {
    let conn = db::open_in_memory().unwrap();
    let mut app = App::new(conn);
    let id = db::create_batch(&app.conn, "CSDS-A", 1, 3, None, &[]).unwrap();
    let roster = vec![
        db::StudentInfo { prn: "231001".into(), name: "Aarav".into(), roll_number: "21BCE001".into() },
        db::StudentInfo { prn: "231002".into(), name: "Diya".into(), roll_number: "21BCE002".into() },
        db::StudentInfo { prn: "231003".into(), name: "Rohan".into(), roll_number: "21BCE003".into() },
    ];
    db::import_students(&app.conn, id, &roster).unwrap();
    let gid = db::load(&app.conn, id).unwrap().unwrap().0.group_id;
    db::save_project_group(&app.conn, gid, None, "G1", "Project One").unwrap();
    db::save_project_group(&app.conn, gid, None, "G2", "Project Two").unwrap();

    app.open_batch(gid);
    app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Char('4'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Char('A'), KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::GroupAssign { .. })));
    app.on_key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));

    let map = db::load_student_groups(&app.conn, gid).unwrap();
    assert_eq!(map.get("21bce001"), Some(&"G1".to_string()));
    assert_eq!(map.get("21bce003"), Some(&"G1".to_string()));
    assert_eq!(map.get("21bce002"), None);

    // Unmarking a student and saving clears their assignment.
    app.on_key(KeyEvent::new(KeyCode::Char('A'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let map = db::load_student_groups(&app.conn, gid).unwrap();
    assert_eq!(map.get("21bce001"), None);
    assert_eq!(map.get("21bce003"), Some(&"G1".to_string()));
}

#[test]
fn group_mark_fills_a_group_and_individual_edits_still_work() {
    let conn = db::open_in_memory().unwrap();
    let mut app = App::new(conn);
    let id = db::create_batch(&app.conn, "CSDS-A", 1, 3, None, &[]).unwrap();
    for (i, roll) in ["21BCE001", "21BCE002", "21BCE003"].iter().enumerate() {
        db::set_roll(&app.conn, id, i, roll).unwrap();
    }
    let gid = db::load(&app.conn, id).unwrap().unwrap().0.group_id;
    db::save_project_group(&app.conn, gid, None, "G1", "Capstone").unwrap();
    for roll in ["21BCE001", "21BCE002", "21BCE003"] {
        db::set_student_group(&app.conn, gid, roll, "G1").unwrap();
    }

    app.open_view(id);
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(app.screen, Screen::Entry);
    app.grid.as_mut().unwrap().row = 0;
    app.grid.as_mut().unwrap().col = 1;
    app.on_key(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL));
    assert!(matches!(app.modal, Some(Modal::GroupMark { .. })));
    app.on_key(KeyEvent::new(KeyCode::Char('8'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let (_, rows) = db::load(&app.conn, id).unwrap().unwrap();
    assert!(rows.iter().all(|r| r.1[0] == Some(8.0)));

    // One student can then be adjusted without touching the rest of the group.
    app.grid.as_mut().unwrap().row = 1;
    app.grid.as_mut().unwrap().col = 1;
    app.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    let (_, rows) = db::load(&app.conn, id).unwrap().unwrap();
    assert_eq!(rows[0].1[0], Some(8.0));
    assert_eq!(rows[1].1[0], Some(5.0));
    assert_eq!(rows[2].1[0], Some(8.0));
}

#[test]
fn student_manager_adds_and_removes_students() {
    let conn = db::open_in_memory().unwrap();
    let mut app = App::new(conn);
    let id = db::create_batch(&app.conn, "CSDS-A", 1, 1, None, &[]).unwrap();
    let gid = db::load(&app.conn, id).unwrap().unwrap().0.group_id;

    app.open_batch(gid);
    app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::StudentList { .. })));

    app.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
    for c in "201".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    for c in "231001".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    for c in "Aarav".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let roster = db::load_group_students(&app.conn, gid).unwrap();
    assert_eq!(roster.len(), 1);
    assert_eq!(roster[0].roll_number, "201");

    // Deleting asks first and then removes the student's rows.
    app.on_key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::Confirm(_, _))));
    app.on_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE));
    assert!(db::load_group_students(&app.conn, gid).unwrap().is_empty());
    let (_, rows) = db::load(&app.conn, id).unwrap().unwrap();
    assert!(rows.iter().all(|r| r.0 != "201"));
}

#[test]
fn student_and_group_assign_lists_support_filtering() {
    let conn = db::open_in_memory().unwrap();
    let mut app = App::new(conn);
    let id = db::create_batch(&app.conn, "FilterTest", 1, 3, None, &[]).unwrap();
    let roster = vec![
        db::StudentInfo { prn: "231001".into(), name: "Aarav".into(), roll_number: "21BCE001".into() },
        db::StudentInfo { prn: "231002".into(), name: "Diya".into(), roll_number: "21BCE002".into() },
        db::StudentInfo { prn: "231003".into(), name: "Rohan".into(), roll_number: "21BCE003".into() },
    ];
    db::import_students(&app.conn, id, &roster).unwrap();
    let gid = db::load(&app.conn, id).unwrap().unwrap().0.group_id;
    db::save_project_group(&app.conn, gid, None, "G1", "Project One").unwrap();

    app.open_batch(gid);
    app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::NONE));
    assert!(matches!(&app.modal, Some(Modal::StudentList { filter, filtering: false, .. }) if filter.is_empty()));
    app.on_key(KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE));
    for c in "Diya".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    assert!(matches!(&app.modal, Some(Modal::StudentList { filter, filtering: true, .. }) if filter == "Diya"));
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // leave filter input
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // edit the filtered student
    assert!(matches!(&app.modal, Some(Modal::StudentInput { edit_roll: Some(r), .. }) if r == "21BCE002"));
    app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));

    app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Char('4'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Char('A'), KeyModifiers::NONE));
    assert!(matches!(&app.modal, Some(Modal::GroupAssign { .. })));
    app.on_key(KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE));
    for c in "Aarav".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(matches!(&app.modal, Some(Modal::GroupAssign { filter, filtering: false, .. }) if filter == "Aarav"));
    app.on_key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let map = db::load_student_groups(&app.conn, gid).unwrap();
    assert_eq!(map.get("21bce001"), Some(&"G1".to_string()));
    assert_eq!(map.get("21bce002"), None);
    assert_eq!(map.get("21bce003"), None);
}
