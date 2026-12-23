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
    fn menu_t_toggles_theme_and_persists_the_choice() {
        let conn = db::open_in_memory().unwrap();
        let mut app = App::new(conn);
        let start = crate::ui::is_light();
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(crate::ui::is_light(), !start);
        let saved = db::get_setting(&app.conn, "theme").unwrap();
        assert_eq!(saved, if start { "dark" } else { "light" });
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(crate::ui::is_light(), start);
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

        // Consolidated check
        app.open_consolidated(gid);
        let cs = app.consolidated.as_ref().unwrap();
        assert_eq!(cs.grand_max(), Some(40.0)); // 20 (scaled MSE) + 20 (Practicals)
        assert!((cs.rows[0].grand_total - 31.0).abs() < 1e-6); // 16 + 15
        assert!((cs.rows[0].theory_total - 16.0).abs() < 1e-6);
        assert!((cs.rows[0].practical_total - 15.0).abs() < 1e-6);
        assert!((cs.rows[1].grand_total - 15.0).abs() < 1e-6); // 10 + 5
        assert!((cs.rows[1].theory_total - 10.0).abs() < 1e-6);
        assert!((cs.rows[1].practical_total - 5.0).abs() < 1e-6);
        assert!(cs.has_practical());
        assert!(cs.has_theory());
        assert_eq!(cs.theory_max(), Some(20.0));
        assert_eq!(cs.practical_max(), Some(20.0));
        assert!(cs.rows[0].theory_any && cs.rows[0].practical_any);
        assert!(cs.rows[2].all_absent);
        assert!(cs.rows[2].theory_absent && cs.rows[2].practical_absent);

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
    fn command_palette_filters_and_runs_a_command() {
        let conn = db::open_in_memory().unwrap();
        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char(':'), KeyModifiers::NONE));
        assert!(matches!(app.modal, Some(Modal::CommandPalette { .. })));
        for c in "saved".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::List);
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
        assert_eq!(cs.grade_for_total(18.0), "A+");
        assert_eq!(cs.grade_for_total(15.0), "B+");
        assert_eq!(cs.grade_for_total(5.0), "F");
        assert_eq!(cs.row_passed(0), Some(true)); // 18 / 20 clears the 80% theory pass
        assert_eq!(cs.row_passed(1), Some(false)); // 15 / 20 does not
        assert_eq!(cs.row_status(1), "Below Pass");
        let payload = cs.export_payload();
        assert!(payload.headers.iter().any(|h| h.contains("Mid Sem")));
        assert_eq!(payload.rows[0].grade, "A+");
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

    #[test]
    fn typing_replaces_cell_and_f2_appends() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "TypeTest", 2, 2, None, &[]).unwrap();
        db::set_roll(&conn, id, 0, "101").unwrap();
        db::set_mark(&conn, id, 0, 1, Some(4.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(6.0)).unwrap();
        let mut app = App::new(conn);
        app.open_view(id);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)); // Q1
        assert_eq!((app.grid.as_ref().unwrap().row, app.grid.as_ref().unwrap().col), (0, 1));

        // Typing replaces the old value "4"; the next digit appends to "9".
        app.on_key(KeyEvent::new(KeyCode::Char('9'), KeyModifiers::NONE));
        assert_eq!(app.grid.as_ref().unwrap().cells[0][1], "9");
        app.on_key(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::NONE));
        assert_eq!(app.grid.as_ref().unwrap().cells[0][1], "95");

        // F2 switches to append mode; Delete then typing starts fresh.
        app.on_key(KeyEvent::new(KeyCode::F(2), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('0'), KeyModifiers::NONE));
        assert_eq!(app.grid.as_ref().unwrap().cells[0][1], "950");
        app.on_key(KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('7'), KeyModifiers::NONE));
        assert_eq!(app.grid.as_ref().unwrap().cells[0][1], "7");

        // Moving off the cell commits the value to the database.
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        let (_, rows) = db::load(&app.conn, id).unwrap().unwrap();
        assert_eq!(rows[0].1[0], Some(7.0));
    }

    #[test]
    fn next_empty_and_fill_column_with_undo() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "NextEmpty", 2, 3, None, &[Some(10.0), Some(10.0)]).unwrap();
        for (i, roll) in ["101", "102", "103"].iter().enumerate() {
            db::set_roll(&conn, id, i, roll).unwrap();
        }
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_absent(&conn, id, 2, true).unwrap();
        let mut app = App::new(conn);
        app.open_view(id);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)); // Q1 row 0

        app.on_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
        assert_eq!((app.grid.as_ref().unwrap().row, app.grid.as_ref().unwrap().col), (0, 2));
        app.on_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
        assert_eq!((app.grid.as_ref().unwrap().row, app.grid.as_ref().unwrap().col), (1, 1));

        // Fill Q1 with 11: rejected because max marks is 10.
        app.on_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL));
        for c in "11".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(matches!(&app.modal, Some(Modal::FillColumn { error: Some(_), .. })));
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(app.modal.is_none());

        // Fill Q1 with 7: applies to non-absent students only and is undoable.
        app.on_key(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL));
        app.on_key(KeyEvent::new(KeyCode::Char('7'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        let g = app.grid.as_ref().unwrap();
        assert_eq!(g.cells[0][1], "7");
        assert_eq!(g.cells[1][1], "7");
        assert_eq!(g.cells[2][1], ABSENT);
        let (_, rows) = db::load(&app.conn, id).unwrap().unwrap();
        assert_eq!(rows[0].1[0], Some(7.0));
        assert_eq!(rows[1].1[0], Some(7.0));
        assert!(rows[2].2);

        app.on_key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL));
        let g = app.grid.as_ref().unwrap();
        assert_eq!(g.cells[0][1], "8");
        assert_eq!(g.cells[1][1], "");
        assert_eq!(g.cells[2][1], ABSENT);
        let (_, rows) = db::load(&app.conn, id).unwrap().unwrap();
        assert_eq!(rows[0].1[0], Some(8.0));
        assert_eq!(rows[1].1[0], None);
    }

    #[test]
    fn paste_block_fills_identifiers_absent_validation_and_undo() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "PasteTest", 2, 3, None, &[Some(10.0), Some(10.0)]).unwrap();
        for (i, roll) in ["101", "102", "103"].iter().enumerate() {
            db::set_roll(&conn, id, i, roll).unwrap();
        }
        db::set_mark(&conn, id, 0, 1, Some(5.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(6.0)).unwrap();
        db::set_mark(&conn, id, 1, 1, Some(4.0)).unwrap();
        db::set_mark(&conn, id, 1, 2, Some(3.0)).unwrap();

        let mut app = App::new(conn);
        app.open_view(id);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_paste("201\t7\t8\n202\t9\tA\n".into());
        {
            let g = app.grid.as_ref().unwrap();
            assert_eq!(g.cells[0], vec!["201", "7", "8"]);
            assert_eq!(g.cells[1][0], "202");
            assert!(g.is_absent(1));
            assert_eq!(g.cells[1][1], ABSENT);
            assert_eq!(g.cells[2][0], "103");
        }
        let (_, rows) = db::load(&app.conn, id).unwrap().unwrap();
        assert_eq!(rows[0].0, "201");
        assert_eq!(rows[0].1, vec![Some(7.0), Some(8.0)]);
        assert_eq!(rows[1].0, "202");
        assert!(rows[1].2);

        app.on_key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL));
        {
            let g = app.grid.as_ref().unwrap();
            assert_eq!(g.cells[0], vec!["101", "5", "6"]);
            assert_eq!(g.cells[1], vec!["102", "4", "3"]);
            assert!(!g.is_absent(1));
        }
        let (_, rows) = db::load(&app.conn, id).unwrap().unwrap();
        assert_eq!(rows[0].0, "101");
        assert_eq!(rows[0].1, vec![Some(5.0), Some(6.0)]);
        assert_eq!(rows[1].0, "102");
        assert!(!rows[1].2);
        assert_eq!(rows[1].1, vec![Some(4.0), Some(3.0)]);

        // Over-max and non-numeric values are skipped and reported; CSV (commas) also works.
        {
            let g = app.grid.as_mut().unwrap();
            g.row = 0;
            g.col = 0;
        }
        app.on_paste("999\t11\t5".into());
        let g = app.grid.as_ref().unwrap();
        assert_eq!(g.cells[0][0], "999");
        assert_eq!(g.cells[0][1], "5");
        assert_eq!(g.cells[0][2], "5");
        assert!(app.status.as_ref().is_some_and(|(m, ok)| !ok && m.contains("skipped 1 invalid")));

        {
            let g = app.grid.as_mut().unwrap();
            g.row = 2;
            g.col = 0;
        }
        app.on_paste("301,6,7".into());
        let g = app.grid.as_ref().unwrap();
        assert_eq!(g.cells[2], vec!["301", "6", "7"]);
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

    #[test]
    fn help_overlay_opens_scrolls_and_closes() {
        let mut app = App::new(db::open_in_memory().unwrap());
        app.on_key(KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE));
        assert!(matches!(app.modal, Some(Modal::Help { scroll: 0 })));
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert!(matches!(app.modal, Some(Modal::Help { scroll: 1 })));
        app.on_key(KeyEvent::new(KeyCode::PageDown, KeyModifiers::NONE));
        assert!(matches!(app.modal, Some(Modal::Help { scroll: 9 })));
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(app.modal.is_none());
    }

    #[test]
    fn ctrl_c_asks_for_confirmation_before_quitting() {
        let mut app = App::new(db::open_in_memory().unwrap());
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(!app.quit);
        assert!(matches!(&app.modal, Some(Modal::Confirm(_, Action::Quit))));
        app.on_key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE));
        assert!(!app.quit);
        assert!(app.modal.is_none());
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        app.on_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE));
        assert!(app.quit);
    }

    #[test]
    fn status_messages_persist_expire_and_keep_history() {
        use std::time::{Duration, Instant};
        let mut app = App::new(db::open_in_memory().unwrap());
        app.set_status("Saved something.", true);
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(app.status.as_ref().unwrap().0, "Saved something.");

        app.status_at = Some(Instant::now() - Duration::from_secs(10));
        assert!(app.tick());
        assert!(app.status.is_none());
        assert!(app.message_history().iter().any(|(m, ok)| m == "Saved something." && *ok));

        // Errors stay until replaced or a screen change.
        app.set_status("Something failed.", false);
        app.status_at = Some(Instant::now() - Duration::from_secs(20));
        assert!(!app.tick());
        assert_eq!(app.status.as_ref().unwrap().0, "Something failed.");
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::List);
        assert!(app.status.is_none());
    }

    #[test]
    fn export_menu_preselects_last_format_and_remembers_status_path() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "UsabilityExport", 1, 1, None, &[Some(10.0)]).unwrap();
        db::set_roll(&conn, id, 0, "101").unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        let mut app = App::new(conn);
        app.open_view(id);

        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        assert!(matches!(&app.modal, Some(Modal::ExportMenu { sel: 0, .. })));
        for _ in 0..3 {
            app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.modal.is_none());
        assert_eq!(app.last_export_format, ExportFormat::Xlsx);
        assert_eq!(db::get_setting(&app.conn, "export_format").as_deref(), Some("xlsx"));
        let msg = &app.status.as_ref().unwrap().0;
        assert!(msg.contains("Exported") && msg.contains("exports"), "{msg}");

        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        assert!(matches!(&app.modal, Some(Modal::ExportMenu { sel: 3, .. })));
        let _ = std::fs::remove_dir_all("exports/UsabilityExport");
    }

    #[test]
    fn undo_history_survives_reopening_an_assessment() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "UndoPersist", 2, 2, None, &[]).unwrap();
        db::set_roll(&conn, id, 0, "101").unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(7.0)).unwrap();
        let mut app = App::new(conn);
        app.open_view(id);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)); // Q1
        app.on_key(KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)); // commit ""
        assert_eq!(db::load(&app.conn, id).unwrap().unwrap().1[0].1[0], None);

        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::View);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Entry);
        assert!(!app.grid.as_ref().unwrap().undo_stack.is_empty());

        app.on_key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL));
        assert_eq!(app.grid.as_ref().unwrap().cells[0][1], "8");
        assert_eq!(db::load(&app.conn, id).unwrap().unwrap().1[0].1[0], Some(8.0));
    }

    #[test]
    fn paste_roll_into_already_absent_row_and_undo() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "AbsentPaste", 1, 1, None, &[]).unwrap();
        db::set_roll(&conn, id, 0, "101").unwrap();
        db::set_absent(&conn, id, 0, true).unwrap();
        let mut app = App::new(conn);
        app.open_view(id);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_paste("202\tA".into());
        let g = app.grid.as_ref().unwrap();
        assert_eq!(g.cells[0][0], "202");
        assert!(g.is_absent(0));
        let rows = db::load(&app.conn, id).unwrap().unwrap().1;
        assert_eq!(rows[0].0, "202");
        assert!(rows[0].2);

        app.on_key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::CONTROL));
        let g = app.grid.as_ref().unwrap();
        assert_eq!(g.cells[0][0], "101");
        assert!(g.is_absent(0));
        let rows = db::load(&app.conn, id).unwrap().unwrap().1;
        assert_eq!(rows[0].0, "101");
        assert!(rows[0].2);
    }

    #[test]
    fn message_modal_needs_escape_or_enter() {
        let mut app = App::new(db::open_in_memory().unwrap());
        app.modal = Some(Modal::Message("boom".into()));
        app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        assert!(matches!(app.modal, Some(Modal::Message(_))));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.modal.is_none());
    }
