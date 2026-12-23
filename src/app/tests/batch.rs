use super::*;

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
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));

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
    // Should open the exam settings panel (max marks tab) immediately when 'y' was selected in Setup.
    assert!(matches!(app.modal, Some(Modal::ExamSettings(ref s)) if s.tab == 0 && s.max_fields.len() == 3));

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
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));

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
fn ack_form_modal_prefills_saves_and_reloads_metadata() {
    let conn = db::open_in_memory().unwrap();
    let id = db::create_batch_with_exam(&conn, "CSDS-A", "End Sem", 2, 1, None, &[]).unwrap();
    let gid = db::load(&conn, id).unwrap().unwrap().0.group_id;

    let mut app = App::new(conn);
    app.open_batch(gid);
    app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
    let ff_idx = match &app.modal {
        Some(Modal::ExportMenu { items, .. }) => items
            .iter()
            .position(|i| i.label.contains("FF: 876"))
            .expect("FF: 876 item in the export menu"),
        _ => panic!("expected the export menu"),
    };
    for _ in 0..ff_idx {
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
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
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // submit fields -> ID selection modal
    assert!(matches!(&app.modal, Some(Modal::AckIdChoice { sel: 0, .. })));

    let saved = db::load_ack_meta(&app.conn, gid).unwrap();
    assert_eq!(saved.department, "CS");
    assert_eq!(saved.course_name, "DBMS");
    assert_eq!(saved.year_div_branch, "CSDS-A");

    // Choose "Roll Number only", preview, then export.
    app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    assert!(matches!(&app.modal, Some(Modal::AckIdChoice { sel: 1, .. })));
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(matches!(&app.modal, Some(Modal::Ff876Preview { .. })));
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let saved = db::load_ack_meta(&app.conn, gid).unwrap();
    assert!(saved.show_roll);
    assert!(!saved.show_prn);
    assert!(app.status.is_some());

    // Clean up generated test artifact files in exports/.
    let _ = std::fs::remove_dir_all("exports");
}

#[test]
fn grid_shows_sections_and_project_groups_and_edits_them() {
    let conn = db::open_in_memory().unwrap();
    let mut app = App::new(conn);
    let id = db::create_batch(&app.conn, "CSDS-A", 1, 3, None, &[]).unwrap();
    for (i, roll) in ["21BCE001", "21BCE002", "21BCE003"].iter().enumerate() {
        db::set_roll(&app.conn, id, i, roll).unwrap();
    }
    let gid = db::load(&app.conn, id).unwrap().unwrap().0.group_id;
    db::save_section(&app.conn, gid, None, "S1", "21BCE001", "21BCE001").unwrap();
    db::save_section(&app.conn, gid, None, "S2", "21BCE002", "21BCE003").unwrap();
    db::save_project_group(&app.conn, gid, None, "1", "Project One").unwrap();
    db::set_student_group(&app.conn, gid, "21BCE002", "1").unwrap();

    app.open_view(id);
    let g = app.grid.as_ref().unwrap();
    assert_eq!(g.ncols(), 4); // roll + Q1 + section + group
    assert_eq!(g.section_col(), Some(2));
    assert_eq!(g.group_col(), Some(3));
    assert_eq!(g.section_for_row(0).unwrap().label, "S1");
    assert_eq!(g.section_for_row(2).unwrap().label, "S2");
    assert_eq!(g.group_for_row(1), Some("1"));
    assert_eq!(g.project_title_for_row(1), Some("Project One"));

    // `,` / `.` jump between section starts in View.
    app.on_key(KeyEvent::new(KeyCode::Char('.'), KeyModifiers::NONE));
    assert_eq!(app.grid.as_ref().unwrap().row, 1);
    app.on_key(KeyEvent::new(KeyCode::Char('.'), KeyModifiers::NONE));
    assert_eq!(app.grid.as_ref().unwrap().row, 0); // wraps around
    app.on_key(KeyEvent::new(KeyCode::Char(','), KeyModifiers::NONE));
    assert_eq!(app.grid.as_ref().unwrap().row, 1);

    // `[` / `]` do the same in Entry.
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(app.screen, Screen::Entry);
    app.grid.as_mut().unwrap().row = 0;
    app.on_key(KeyEvent::new(KeyCode::Char(']'), KeyModifiers::NONE));
    assert_eq!(app.grid.as_ref().unwrap().row, 1);

    // Typing a group number in the group column persists to the batch.
    let g = app.grid.as_mut().unwrap();
    g.row = 0;
    g.col = g.group_col().unwrap();
    app.on_key(KeyEvent::new(KeyCode::Char('3'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    let saved = db::load_student_groups(&app.conn, gid).unwrap();
    assert_eq!(saved.get("21bce001"), Some(&"3".to_string()));
    assert_eq!(app.grid.as_ref().unwrap().group_for_row(0), Some("3"));
}

#[test]
fn batch_hub_opens_section_and_project_group_managers() {
    let conn = db::open_in_memory().unwrap();
    let mut app = App::new(conn);
    let id = db::create_batch(&app.conn, "CSDS-A", 1, 2, None, &[]).unwrap();
    let gid = db::load(&app.conn, id).unwrap().unwrap().0.group_id;
    app.open_batch(gid);
    assert_eq!(app.screen, Screen::Batch);

    app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::ManageMenu { .. })));
    app.on_key(KeyEvent::new(KeyCode::Char('2'), KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::SectionList { group_id, .. }) if group_id == gid));
    app.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
    for c in "S1".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    for c in "21BCE001".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    for c in "21BCE030".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let sections = db::load_sections(&app.conn, gid).unwrap();
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0].label, "S1");
    assert_eq!(sections[0].start_roll, "21BCE001");
    assert_eq!(sections[0].end_roll, "21BCE030");
    app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));

    app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Char('4'), KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::ProjectGroupList { group_id, .. }) if group_id == gid));
    app.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
    for c in "G1".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    for c in "Capstone".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let groups = db::load_project_groups(&app.conn, gid).unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].number, "G1");
    assert_eq!(groups[0].title, "Capstone");
}

#[test]
fn exam_details_editor_saves_schedule_and_limits_sections() {
    let conn = db::open_in_memory().unwrap();
    let mut app = App::new(conn);
    let id = db::create_batch(&app.conn, "CSDS-A", 1, 4, None, &[]).unwrap();
    for (i, roll) in ["21BCE001", "21BCE002", "21BCE003", "21BCE004"].iter().enumerate() {
        db::set_roll(&app.conn, id, i, roll).unwrap();
    }
    let gid = db::load(&app.conn, id).unwrap().unwrap().0.group_id;
    db::save_section(&app.conn, gid, None, "S1", "21BCE001", "21BCE002").unwrap();
    let s2 = db::save_section(&app.conn, gid, None, "S2", "21BCE003", "21BCE004").unwrap();

    app.open_view(id);
    app.on_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
    assert!(app.details.is_some());

    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)); // subject
    for c in "DS".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)); // type
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)); // date
    for c in "2026-12-22".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    for c in "10:00".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    for c in "12:30".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    for c in "S2".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));

    let (info, rows) = db::load(&app.conn, id).unwrap().unwrap();
    assert_eq!(info.subject, "DS");
    assert_eq!(info.exam_date, "2026-12-22");
    assert_eq!(info.exam_from, "10:00");
    assert_eq!(info.exam_to, "12:30");
    assert_eq!(info.section_ids, vec![s2]);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].0, "21BCE003");
    assert_eq!(app.screen, Screen::View);
    assert!(app.details.is_none());

    // An invalid time keeps the editor open with an error and saves nothing.
    app.on_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
    for _ in 0..4 {
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)); // from time
    }
    app.on_key(KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE));
    for c in "25:00".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    for _ in 0..2 {
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(app.details.as_ref().is_some_and(|d| d.error.is_some()));
    let (info, _) = db::load(&app.conn, id).unwrap().unwrap();
    assert_eq!(info.exam_from, "10:00");
}

#[test]
fn exam_section_change_asks_before_dropping_marks() {
    let conn = db::open_in_memory().unwrap();
    let mut app = App::new(conn);
    let id = db::create_batch(&app.conn, "CSDS-A", 1, 2, None, &[]).unwrap();
    db::set_roll(&app.conn, id, 0, "21BCE001").unwrap();
    db::set_roll(&app.conn, id, 1, "21BCE002").unwrap();
    db::set_mark(&app.conn, id, 0, 1, Some(7.0)).unwrap();
    let gid = db::load(&app.conn, id).unwrap().unwrap().0.group_id;
    db::save_section(&app.conn, gid, None, "S1", "21BCE001", "21BCE001").unwrap();
    let s2 = db::save_section(&app.conn, gid, None, "S2", "21BCE002", "21BCE002").unwrap();

    app.open_view(id);
    app.on_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
    for _ in 0..6 {
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    }
    for c in "S2".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::Confirm(_, _))));
    // Nothing changes until the confirmation is accepted.
    let (info, _) = db::load(&app.conn, id).unwrap().unwrap();
    assert_eq!(info.students, 2);
    assert!(info.section_ids.is_empty());

    app.on_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE));
    let (info, rows) = db::load(&app.conn, id).unwrap().unwrap();
    assert_eq!(info.section_ids, vec![s2]);
    assert_eq!(info.students, 1);
    assert_eq!(rows[0].0, "21BCE002");
}

#[test]
fn batch_hub_groups_assessments_by_subject() {
    let conn = db::open_in_memory().unwrap();
    let mut app = App::new(conn);
    let first = db::create_batch_with_exam(&app.conn, "CSDS-A", "Maths Mid", 1, 1, None, &[]).unwrap();
    let gid = db::load(&app.conn, first).unwrap().unwrap().0.group_id;
    let ds_mid = db::create_assessment(&app.conn, gid, "DS Mid", 1, None, None, &[], None).unwrap();
    let ds_prac = db::create_assessment(&app.conn, gid, "DS Practical", 1, None, None, &[], None).unwrap();
    let no_sub = db::create_assessment(&app.conn, gid, "General", 1, None, None, &[], None).unwrap();
    db::set_exam_meta(&app.conn, first, "Maths", db::ExamType::Theory).unwrap();
    db::set_exam_meta(&app.conn, ds_mid, "Data Structures", db::ExamType::Theory).unwrap();
    db::set_exam_meta(&app.conn, ds_prac, "Data Structures", db::ExamType::Practical).unwrap();
    let _ = no_sub; // stays without a subject

    app.open_batch(gid);
    let hub = app.batch_hub.as_ref().unwrap();
    let groups = hub.subject_groups();
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].0, "Data Structures");
    assert_eq!(groups[0].1, vec![1, 2]);
    assert_eq!(groups[1].0, "Maths");
    assert_eq!(groups[1].1, vec![0]);
    assert_eq!(groups[2].0, "");
    assert_eq!(groups[2].1, vec![3]);

    // Navigation follows the grouped display order: [1, 2, 0, 3].
    assert_eq!(hub.selected, 0);
    app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    assert_eq!(app.batch_hub.as_ref().unwrap().selected, 3);
    app.on_key(KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
    assert_eq!(app.batch_hub.as_ref().unwrap().selected, 0);
    app.on_key(KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
    assert_eq!(app.batch_hub.as_ref().unwrap().selected, 2);
    app.on_key(KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
    assert_eq!(app.batch_hub.as_ref().unwrap().selected, 1);
    app.on_key(KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
    assert_eq!(app.batch_hub.as_ref().unwrap().selected, 1);
    app.on_key(KeyEvent::new(KeyCode::Char('G'), KeyModifiers::NONE));
    assert_eq!(app.batch_hub.as_ref().unwrap().selected, 3);
    app.on_key(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::NONE));
    assert_eq!(app.batch_hub.as_ref().unwrap().selected, 1);
}

#[test]
fn subject_manager_creates_subjects_and_exam_details_cycles_them() {
    let conn = db::open_in_memory().unwrap();
    let mut app = App::new(conn);
    let id = db::create_batch_with_exam(&app.conn, "CSDS-A", "Mid Sem", 1, 1, None, &[]).unwrap();
    let gid = db::load(&app.conn, id).unwrap().unwrap().0.group_id;
    app.open_batch(gid);

    app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::ManageMenu { .. })));
    app.on_key(KeyEvent::new(KeyCode::Char('3'), KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::SubjectList { .. })));
    app.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
    for c in "Data Structures".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    for c in "DS201".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let subjects = db::load_subjects(&app.conn, gid).unwrap();
    assert_eq!(subjects.len(), 1);
    assert_eq!(subjects[0].label(), "Data Structures (DS201)");
    db::set_exam_meta(&app.conn, id, "DS201", db::ExamType::Theory).unwrap();
    app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)); // close the manager

    // The hub groups the assessment under the subject label.
    app.open_batch(gid);
    let groups = app.batch_hub.as_ref().unwrap().subject_groups();
    assert_eq!(groups[0].0, "Data Structures (DS201)");

    // Exam details offers the subject via left/right cycling.
    app.open_view(id);
    app.on_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)); // subject field
    app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
    assert_eq!(app.details.as_ref().unwrap().fields[1], "Data Structures (DS201)");
}

#[test]
fn section_manager_shows_member_counts_and_overlaps() {
    let conn = db::open_in_memory().unwrap();
    let mut app = App::new(conn);
    let id = db::create_batch(&app.conn, "CSDS-A", 1, 3, None, &[]).unwrap();
    for (i, roll) in ["21BCE001", "21BCE002", "21BCE003"].iter().enumerate() {
        db::set_roll(&app.conn, id, i, roll).unwrap();
    }
    let gid = db::load(&app.conn, id).unwrap().unwrap().0.group_id;
    db::save_section(&app.conn, gid, None, "S1", "21BCE001", "21BCE002").unwrap();
    db::save_section(&app.conn, gid, None, "S2", "21BCE002", "21BCE003").unwrap();

    app.open_batch(gid);
    app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Char('2'), KeyModifiers::NONE));
    match &app.modal {
        Some(Modal::SectionList { counts, overlaps, .. }) => {
            assert_eq!(counts, &vec![2, 2]);
            assert_eq!(overlaps, &vec![1, 1]);
        }
        _ => panic!("expected the sections manager"),
    }
}

#[test]
fn add_assessment_can_be_limited_to_sections_at_creation() {
    let conn = db::open_in_memory().unwrap();
    let mut app = App::new(conn);
    let id = db::create_batch(&app.conn, "CSDS-A", 1, 4, None, &[]).unwrap();
    for (i, roll) in ["21BCE001", "21BCE002", "21BCE003", "21BCE004"].iter().enumerate() {
        db::set_roll(&app.conn, id, i, roll).unwrap();
    }
    let gid = db::load(&app.conn, id).unwrap().unwrap().0.group_id;
    let s2 = db::save_section(&app.conn, gid, None, "S2", "21BCE003", "21BCE004").unwrap();

    app.open_batch(gid);
    app.on_key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE));
    for c in "Practicals".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // subject
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // type
    app.on_key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // questions
    app.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Char('1'), KeyModifiers::NONE));
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // students
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // weight
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // per-q max
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // sections
    for c in "S2".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // create

    assert_eq!(app.screen, Screen::Entry);
    let (info, rows) = db::load(&app.conn, app.grid.as_ref().unwrap().id.unwrap()).unwrap().unwrap();
    assert_eq!(info.section_ids, vec![s2]);
    assert_eq!(info.students, 2);
    assert_eq!(info.exam_type, db::ExamType::Practical);
    assert_eq!(rows[0].0, "21BCE003");
    assert_eq!(rows[1].0, "21BCE004");
}

#[test]
fn batch_hub_r_opens_section_results_with_export_menu() {
    let conn = db::open_in_memory().unwrap();
    let id = db::create_batch_with_exam(&conn, "CSDS-A", "Mid Sem", 1, 2, None, &[Some(10.0)]).unwrap();
    let gid = db::load(&conn, id).unwrap().unwrap().0.group_id;
    db::save_section(&conn, gid, None, "S1", "101", "101").unwrap();
    db::set_roll(&conn, id, 0, "101").unwrap();
    db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();

    let mut app = App::new(conn);
    app.open_batch(gid);
    app.on_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));
    assert!(matches!(&app.modal, Some(Modal::SectionResults { rows, .. }) if !rows.is_empty()));
    app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
    assert!(matches!(&app.modal, Some(Modal::ExportMenu { items, .. }) if items.len() == 4));
}
