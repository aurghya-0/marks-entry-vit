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
    fn sidebar_is_hidden_when_narrow_and_navigates_when_wide() {
        use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
        let conn = db::open_in_memory().unwrap();
        let mut app = App::new(conn);

        let mut narrow = Terminal::new(TestBackend::new(100, 30)).unwrap();
        let buf = narrow.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(!content.contains("NAVIGATION"));

        let mut wide = Terminal::new(TestBackend::new(132, 31)).unwrap();
        let buf = wide.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("NAVIGATION"));
        assert!(content.contains("Saved batches"));
        let rect = app
            .hits
            .borrow()
            .iter()
            .find(|h| h.target == HitTarget::SidebarNav(2))
            .map(|h| h.rect)
            .expect("sidebar hit area");
        app.on_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x + 2,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(app.screen, Screen::List);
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

    #[test]
    fn draw_view_shows_section_and_project_group_columns() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "CSDS-A", 1, 3, None, &[]).unwrap();
        for (i, roll) in ["21BCE001", "21BCE002", "21BCE003"].iter().enumerate() {
            db::set_roll(&conn, id, i, roll).unwrap();
        }
        let gid = db::load(&conn, id).unwrap().unwrap().0.group_id;
        db::save_section(&conn, gid, None, "S1", "21BCE001", "21BCE002").unwrap();
        db::save_section(&conn, gid, None, "S2", "21BCE003", "21BCE003").unwrap();
        db::save_project_group(&conn, gid, None, "G1", "Capstone Project").unwrap();
        db::set_student_group(&conn, gid, "21BCE002", "G1").unwrap();

        let mut app = App::new(conn);
        app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::View);
        app.grid.as_mut().unwrap().row = 1;

        let mut term = Terminal::new(TestBackend::new(120, 30)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("Sec"));
        assert!(content.contains("Group"));
        assert!(content.contains("S1"));
        assert!(content.contains("S2"));
        assert!(content.contains("G1"));

        // The batch hub's manager modals render too.
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.screen, Screen::Batch);
        app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('2'), KeyModifiers::NONE));
        let mut term = Terminal::new(TestBackend::new(90, 24)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("Sections"));
        assert!(content.contains("21BCE001"));
        app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('4'), KeyModifiers::NONE));
        let mut term = Terminal::new(TestBackend::new(90, 24)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("Project Groups"));
        assert!(content.contains("Capstone Project"));
    }

    #[test]
    fn draw_exam_details_strip_records_schedule_and_sections() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "CSDS-A", 1, 2, None, &[]).unwrap();
        let gid = db::load(&conn, id).unwrap().unwrap().0.group_id;
        let s1 = db::save_section(&conn, gid, None, "S1", "101", "110").unwrap();
        db::set_exam_details(&conn, id, "2026-12-22", "10:00", "12:00", &[s1]).unwrap();
        let mut app = App::new(conn);
        app.open_view(id);
        app.on_key(KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE));
        let mut term = Terminal::new(TestBackend::new(110, 32)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        for label in ["Name", "Subject", "Type", "Date", "From", "To", "Sections"] {
            assert!(content.contains(label), "missing {label}: {content}");
        }
        assert!(content.contains("2026-12-22"));
        assert!(content.contains("10:00"));
        assert!(content.contains("S1"));
        assert!(content.contains("Enter next/save"));
    }

    #[test]
    fn draw_batch_hub_shows_subject_and_exam_type() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "CSDS-A", 1, 2, None, &[]).unwrap();
        db::set_exam_meta(&conn, id, "DBMS", db::ExamType::Practical).unwrap();
        let gid = db::load(&conn, id).unwrap().unwrap().0.group_id;
        let quiz = db::create_assessment(&conn, gid, "Quiz", 1, None, None, &[], None).unwrap();
        db::set_exam_meta(&conn, quiz, "Maths", db::ExamType::Theory).unwrap();
        let mut app = App::new(conn);
        app.open_batch(gid);
        let mut term = Terminal::new(TestBackend::new(110, 24)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("DBMS"));
        assert!(content.contains("Maths"));
        assert!(content.contains("1 assessment(s)"));
        assert!(content.contains("[P]"));
    }

    #[test]
    fn draw_consolidated_shows_subject_total_without_type_split() {
        let conn = db::open_in_memory().unwrap();
        let mse = db::create_batch_with_exam(&conn, "CSDS-A", "Mid Sem", 1, 2, None, &[Some(10.0)]).unwrap();
        let gid = db::load(&conn, mse).unwrap().unwrap().0.group_id;
        let prac = db::create_assessment(&conn, gid, "Practicals", 1, None, None, &[Some(10.0)], None).unwrap();
        db::set_exam_meta(&conn, prac, "DS", db::ExamType::Practical).unwrap();
        db::set_mark(&conn, mse, 0, 1, Some(8.0)).unwrap();
        db::set_mark(&conn, prac, 0, 1, Some(6.0)).unwrap();
        db::set_roll(&conn, mse, 1, "102").unwrap();
        db::set_absent(&conn, mse, 1, true).unwrap();
        db::set_absent(&conn, prac, 1, true).unwrap();

        let mut app = App::new(conn);
        app.open_consolidated(gid);
        let mut term = Terminal::new(TestBackend::new(120, 30)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("DS (/10)"), "{content}");
        assert!(content.contains("Combined Assessment Totals"));
        assert!(!content.contains("Theory (/10)"));
        assert!(!content.contains("Prac (/10)"));
    }

    #[test]
    fn draw_subject_manager_lists_names_and_codes() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "CSDS-A", 1, 2, None, &[]).unwrap();
        let gid = db::load(&conn, id).unwrap().unwrap().0.group_id;
        db::save_subject(&conn, gid, None, "Data Structures", "DS201").unwrap();
        let mut app = App::new(conn);
        app.open_batch(gid);
        app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('3'), KeyModifiers::NONE));
        let mut term = Terminal::new(TestBackend::new(100, 24)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("Subjects"));
        assert!(content.contains("DS201"));
        assert!(content.contains("Data Structures"));
    }

    #[test]
    fn draw_help_overlay_lists_shortcuts_and_recent_messages() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "HelpTest", 1, 1, None, &[]).unwrap();
        db::set_roll(&conn, id, 0, "101").unwrap();
        db::set_mark(&conn, id, 0, 1, Some(5.0)).unwrap();
        let mut app = App::new(conn);
        app.open_view(id);
        app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)); // Entry
        app.on_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL)); // status message
        app.on_key(KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE));
        let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("Help"));
        assert!(content.contains("Marks entry"));
        assert!(content.contains("Ctrl+F"));
        assert!(content.contains("Ctrl+L"));
        assert!(content.contains("Paste"));
        // Recent messages live at the bottom; End scrolls the overlay to them.
        app.on_key(KeyEvent::new(KeyCode::End, KeyModifiers::NONE));
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("Recent messages"));
        assert!(content.contains("All marks are filled in."));
    }

    #[test]
    fn draw_filtered_student_list_shows_counts_and_matches_only() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "FilterDraw", 1, 2, None, &[]).unwrap();
        let roster = vec![
            db::StudentInfo { prn: "231001".into(), name: "Aarav".into(), roll_number: "21BCE001".into() },
            db::StudentInfo { prn: "231002".into(), name: "Diya".into(), roll_number: "21BCE002".into() },
        ];
        db::import_students(&conn, id, &roster).unwrap();
        let gid = db::load(&conn, id).unwrap().unwrap().0.group_id;
        let mut app = App::new(conn);
        app.open_batch(gid);
        app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::NONE));
        app.on_key(KeyEvent::new(KeyCode::Char('/'), KeyModifiers::NONE));
        for c in "Diya".chars() {
            app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        let mut term = Terminal::new(TestBackend::new(100, 24)).unwrap();
        let buf = term.draw(|f| draw(f, &mut app)).unwrap().buffer.clone();
        let content: String = buf.content.iter().map(|c| c.symbol()).collect();
        assert!(content.contains("Diya"));
        assert!(content.contains("1/2"));
        assert!(!content.contains("Aarav"));
    }

    #[test]
    fn mouse_click_selects_menu_and_modal_rows() {
        use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch(&conn, "MouseTest", 1, 1, None, &[]).unwrap();
        let gid = db::load(&conn, id).unwrap().unwrap().0.group_id;
        let mut app = App::new(conn);
        let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        let _ = term.draw(|f| draw(f, &mut app)).unwrap();
        let rect = app
            .hits
            .borrow()
            .iter()
            .find(|h| h.target == HitTarget::Menu(1))
            .map(|h| h.rect)
            .expect("menu row hit area");
        let click = |x: u16, y: u16| {
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: x,
                row: y,
                modifiers: KeyModifiers::NONE,
            }
        };
        app.on_mouse(click(rect.x + 2, rect.y));
        assert_eq!(app.menu_sel, 1);
        app.on_mouse(click(rect.x + 2, rect.y));
        assert_eq!(app.screen, Screen::List);

        app.open_batch(gid);
        app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::NONE));
        let _ = term.draw(|f| draw(f, &mut app)).unwrap();
        let rect = app
            .hits
            .borrow()
            .iter()
            .find(|h| h.target == HitTarget::ModalRow(2))
            .map(|h| h.rect)
            .expect("modal row hit area");
        app.on_mouse(click(rect.x + 2, rect.y));
        assert!(matches!(&app.modal, Some(Modal::ManageMenu { sel: 2, .. })));
        app.on_mouse(click(rect.x + 2, rect.y));
        assert!(matches!(&app.modal, Some(Modal::SubjectList { .. })));
    }
