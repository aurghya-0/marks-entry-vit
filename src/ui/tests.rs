    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::Terminal;

    #[test]
    fn draw_menu_and_view_at_standard_and_compact_sizes() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "Quiz 1", 2, 3, Some(10.0), &[Some(10.0), Some(10.0)]).unwrap();
        db::set_roll(&conn, id, 0, "23BCE001").unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(7.0)).unwrap();
        db::set_roll(&conn, id, 1, "23BCE002").unwrap();
        db::set_mark(&conn, id, 1, 1, Some(3.0)).unwrap();
        db::set_mark(&conn, id, 1, 2, Some(4.0)).unwrap();
        db::set_roll(&conn, id, 2, "23BCE003").unwrap();
        db::set_absent(&conn, id, 2, true).unwrap();

        let mut app = App::new(conn);
        for (w, h) in [(80, 24), (50, 12)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
            let content: String = buf.content.iter().map(|c| c.symbol()).collect();
            assert!(content.contains("New entry"));
            assert!(content.contains("Quit"));
        }

        // Open batch hub -> assessment view, sort by total descending, and render.
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Batch);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::View);

        let mut term = Terminal::new(TestBackend::new(90, 24)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("Overview"));
        assert!(content.contains("Total (/20) ▼"));
        assert!(content.contains("Absent"));
        assert!(content.contains("Pass"));
    }

    #[test]
    fn draw_view_shows_prn_and_name_when_roster_imported() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "CSDS-A", 2, 2, Some(10.0), &[Some(10.0), Some(10.0)]).unwrap();
        let roster = vec![
            db::StudentInfo { prn: "2310001".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
            db::StudentInfo { prn: "2310002".into(), name: "Diya Patel".into(), roll_number: "102".into() },
        ];
        db::import_students(&conn, id, &roster).unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(7.0)).unwrap();
        db::set_mark(&conn, id, 1, 1, Some(3.0)).unwrap();
        db::set_mark(&conn, id, 1, 2, Some(4.0)).unwrap();

        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::View);

        let mut term = Terminal::new(TestBackend::new(110, 24)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("PRN"));
        assert!(content.contains("Name"));
        assert!(content.contains("2310001"));
        assert!(content.contains("Aarav Sharma"));
        assert!(content.contains("2 in roster"));
        assert!(content.contains("Average"));
        // Q1 avg = (8 + 3) / 2 = 5.5, Q2 avg = (7 + 4) / 2 = 5.5, Total avg = 11.0
        assert!(content.contains("5.5"));
        assert!(content.contains("11.0"));
        assert!(content.contains("Q1 (/10)"));
        assert!(content.contains("Total (/20)"));
    }

    #[test]
    fn draw_query_renders_filters_and_matching_rows() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "CSDS-A", 2, 2, Some(10.0), &[]).unwrap();
        db::import_students(
            &conn,
            id,
            &[
                db::StudentInfo { prn: "2310001".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
                db::StudentInfo { prn: "2310002".into(), name: "Diya Patel".into(), roll_number: "102".into() },
            ],
        )
        .unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(7.0)).unwrap();
        db::set_mark(&conn, id, 1, 1, Some(3.0)).unwrap();
        db::set_mark(&conn, id, 1, 2, Some(4.0)).unwrap();

        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Query);

        let mut term = Terminal::new(TestBackend::new(110, 24)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("Query Filters"));
        assert!(content.contains("Results"));
        assert!(content.contains("2/2 matches"));
        assert!(content.contains("Aarav Sharma"));
        assert!(content.contains("Below"));
        assert!(content.contains("Pass"));
    }

    #[test]
    fn draw_student_renders_single_student_marksheet_without_others() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "CSDS-A", 2, 2, Some(10.0), &[Some(10.0), Some(10.0)]).unwrap();
        db::import_students(
            &conn,
            id,
            &[
                db::StudentInfo { prn: "2310001".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
                db::StudentInfo { prn: "2310002".into(), name: "Diya Patel".into(), roll_number: "102".into() },
            ],
        )
        .unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(7.0)).unwrap();
        db::set_mark(&conn, id, 1, 1, Some(3.0)).unwrap();
        db::set_mark(&conn, id, 1, 2, Some(4.0)).unwrap();

        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
        for c in "101".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Student);

        let mut term = Terminal::new(TestBackend::new(90, 24)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("Student Marksheet"));
        assert!(content.contains("Aarav Sharma"));
        assert!(content.contains("2310001"));
        assert!(content.contains("15 / 20"));
        assert!(content.contains("PASS"));
        // Other student must not appear on the individual marksheet screen.
        assert!(!content.contains("Diya Patel"));
    }

    #[test]
    fn draw_attainment_renders_co_breakdown_and_grid_shows_co_tags() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "COA-B", 2, 2, Some(10.0), &[Some(10.0), Some(10.0)]).unwrap();
        db::set_co_map(&conn, id, &[Some("CO1".into()), Some("CO2".into())]).unwrap();
        db::set_roll(&conn, id, 0, "101").unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(6.0)).unwrap();
        db::set_roll(&conn, id, 1, "102").unwrap();
        db::set_absent(&conn, id, 1, true).unwrap();

        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::View);

        let mut term = Terminal::new(TestBackend::new(110, 26)).unwrap();
        let view_buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let view_text: String = view_buf.content.iter().map(|c| c.symbol()).collect();
        assert!(view_text.contains("Q1 CO1 (/10)"));
        assert!(view_text.contains("Q2 CO2 (/10)"));

        app.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Attainment);
        let att_buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let att_text: String = att_buf.content.iter().map(|c| c.symbol()).collect();
        assert!(att_text.contains("CO Attainment"));
        assert!(att_text.contains("CO1"));
        assert!(att_text.contains("CO2"));
        assert!(att_text.contains("Level 3"));
        assert!(att_text.contains("Overall attainment"));
        assert!(att_text.contains("Mean level"));
    }

    #[test]
    fn draw_batch_hub_and_consolidated_sheet_render_cleanly() {
        let conn = db::open_in_memory().unwrap();
        let mse = db::create_batch_with_exam(
            &conn,
            "CSDS-A",
            "Mid Sem",
            2,
            2,
            None,
            &[Some(15.0), Some(15.0)],
        )
        .unwrap();
        db::import_students(
            &conn,
            mse,
            &[
                db::StudentInfo { prn: "231001".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
                db::StudentInfo { prn: "231002".into(), name: "Diya Patel".into(), roll_number: "102".into() },
            ],
        )
        .unwrap();
        let gid = db::load(&conn, mse).unwrap().unwrap().0.group_id;
        db::set_weight_marks(&conn, mse, Some(20.0)).unwrap();
        db::set_mark(&conn, mse, 0, 1, Some(15.0)).unwrap();
        db::set_mark(&conn, mse, 0, 2, Some(15.0)).unwrap(); // 30/30 -> 20 scaled
        db::set_mark(&conn, mse, 1, 1, Some(9.0)).unwrap();
        db::set_mark(&conn, mse, 1, 2, Some(6.0)).unwrap();  // 15/30 -> 10 scaled

        let prac = db::create_assessment(&conn, gid, "Practicals", 1, None, None, &[Some(20.0)], None).unwrap();
        db::set_mark(&conn, prac, 0, 1, Some(18.0)).unwrap();
        db::set_absent(&conn, prac, 1, true).unwrap();
        db::set_group_pass_marks(&conn, gid, Some(25.0)).unwrap();

        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Batch);

        let mut term = Terminal::new(TestBackend::new(110, 26)).unwrap();
        let hub_buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let hub_txt: String = hub_buf.content.iter().map(|c| c.symbol()).collect();
        assert!(hub_txt.contains("Mid Sem"));
        assert!(hub_txt.contains("Practicals"));
        assert!(hub_txt.contains("Per-Q Max"));
        assert!(hub_txt.contains("15, 15 (=30)"));
        assert!(hub_txt.contains("2 imported"));

        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Consolidated);
        let con_buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let con_txt: String = con_buf.content.iter().map(|c| c.symbol()).collect();
        assert!(con_txt.contains("Consolidated"));
        assert!(con_txt.contains("Aarav Sharma"));
        assert!(con_txt.contains("38")); // 20 + 18
        assert!(con_txt.contains("Below"));
        assert!(con_txt.contains("Pass"));
    }

    #[test]
    fn query_warns_when_min_total_exceeds_max_total() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "Quiz 1", 2, 2, Some(10.0), &[]).unwrap();
        db::set_roll(&conn, id, 0, "101").unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();

        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE));
        // Tab to Min total (3), type 50, Tab to Max total (4), type 10.
        for _ in 0..3 {
            app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        }
        for c in "50".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.on_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        for c in "10".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }

        for (w, h) in [(110, 24), (60, 20)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
            let content: String = buf.content.iter().map(|c| c.symbol()).collect();
            assert!(content.contains("greater than max"));
        }
    }
    #[test]
    fn mouse_click_selects_grid_cell_and_wheel_moves_rows() {
        use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "Quiz 1", 2, 3, Some(10.0), &[Some(10.0), Some(10.0)]).unwrap();
        for i in 0..3 {
            db::set_roll(&conn, id, i, &format!("23BCE00{}", i + 1)).unwrap();
        }
        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::View);

        let mut term = Terminal::new(TestBackend::new(110, 24)).unwrap();
        let _ = term.draw(|f| draw(f, &mut app)).unwrap();
        let hit = app.grid.as_ref().unwrap().hit.clone();
        assert!(hit.cols.len() >= 3);
        let (x, _, col) = hit.cols[2];
        let y = hit.rows.y + 3; // header separator + two student rows
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: x,
            row: y,
            modifiers: KeyModifiers::NONE,
        });
        let g = app.grid.as_ref().unwrap();
        assert_eq!(g.row, 2);
        assert_eq!(g.col, col);

        app.on_mouse(MouseEvent {
            kind: MouseEventKind::ScrollUp,
            column: x,
            row: y,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.grid.as_ref().unwrap().row, 1);
    }

    #[test]
    fn draw_stats_renders_charts_for_assessment_and_consolidated() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "Quiz 1", 2, 3, Some(10.0), &[Some(10.0), Some(10.0)]).unwrap();
        db::set_roll(&conn, id, 0, "101").unwrap();
        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, id, 0, 2, Some(7.0)).unwrap();
        db::set_roll(&conn, id, 1, "102").unwrap();
        db::set_mark(&conn, id, 1, 1, Some(3.0)).unwrap();
        db::set_mark(&conn, id, 1, 2, Some(4.0)).unwrap();
        db::set_roll(&conn, id, 2, "103").unwrap();
        db::set_absent(&conn, id, 2, true).unwrap();

        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::View);
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Stats);

        for (w, h) in [(110, 30), (60, 20)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
            let content: String = buf.content.iter().map(|c| c.symbol()).collect();
            assert!(content.contains("Statistics"));
            assert!(content.contains("Median"));
            assert!(content.contains("Score distribution"));
            assert!(content.contains("Per-question averages"));
            assert!(content.contains("Pass rate"));
        }

        // Esc back to View, then to Batch and into the consolidated sheet for the other chart flavour.
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::View);
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Batch);
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Consolidated);
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Stats);

        let mut term = Terminal::new(TestBackend::new(110, 30)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("Consolidated"));
        assert!(content.contains("Per-assessment averages"));
        assert!(content.contains("Score distribution"));
    }
