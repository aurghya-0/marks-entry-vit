use super::*;

    #[test]
    fn parse_students_csv_supports_headers_bom_quotes_and_headerless() {
        let dir = std::env::temp_dir();
        let p1 = dir.join(format!("marks_entry_roster_hdr_{}.csv", std::process::id()));
        std::fs::write(
            &p1,
            "\u{feff}Roll Number,Student Name,PRN\n101,Aarav Sharma,2310001\n102,Diya Patel,2310002\n",
        )
        .unwrap();
        let quoted = format!("\"{}\"", p1.display());
        let list = parse_students_csv(&quoted).unwrap();
        let _ = std::fs::remove_file(&p1);
        assert_eq!(
            list,
            vec![
                StudentInfo { prn: "2310001".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
                StudentInfo { prn: "2310002".into(), name: "Diya Patel".into(), roll_number: "102".into() },
            ]
        );

        let p2 = dir.join(format!("marks_entry_roster_nohdr_{}.csv", std::process::id()));
        std::fs::write(&p2, "2310009,Rohan Verma,109\n").unwrap();
        let list2 = parse_students_csv(p2.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_file(&p2);
        assert_eq!(
            list2,
            vec![StudentInfo { prn: "2310009".into(), name: "Rohan Verma".into(), roll_number: "109".into() }]
        );
    }

    #[test]
    fn import_students_prefills_blank_batch_and_preserves_existing_marks() {
        let conn = open_in_memory().unwrap();
        let id = create_batch(&conn, "CSDS", 2, 1, None, &[]).unwrap();
        let roster = vec![
            StudentInfo { prn: "2310001".into(), name: "Aarav".into(), roll_number: "101".into() },
            StudentInfo { prn: "2310002".into(), name: "Diya".into(), roll_number: "102".into() },
        ];
        // Blank batch -> resizes to 2 and pre-fills roll numbers.
        assert!(import_students(&conn, id, &roster).unwrap());
        let (info, rows) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.students, 2);
        assert_eq!(rows[0].0, "101");
        assert_eq!(rows[1].0, "102");
        assert_eq!(load_students(&conn, id).unwrap(), roster);

        // Enter a mark, then re-import updated names -> preserves marks and updates students table.
        set_mark(&conn, id, 0, 1, Some(9.5)).unwrap();
        let updated = vec![
            StudentInfo { prn: "2310001".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
            StudentInfo { prn: "2310002".into(), name: "Diya Patel".into(), roll_number: "102".into() },
        ];
        assert!(!import_students(&conn, id, &updated).unwrap());
        let (_, rows_after) = load(&conn, id).unwrap().unwrap();
        assert_eq!(rows_after[0].1[0], Some(9.5));
        assert_eq!(load_students(&conn, id).unwrap(), updated);
    }

    #[test]
    fn parse_txt_roll_list_and_max_marks_roundtrip() {
        let dir = std::env::temp_dir();
        let txt = dir.join(format!("marks_entry_rolls_{}.txt", std::process::id()));
        std::fs::write(&txt, "Roll Number\n23BCE001\n23BCE002\n\n23BCE003\n").unwrap();
        let list = parse_students_csv(txt.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_file(&txt);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].roll_number, "23BCE001");
        assert!(list[0].prn.is_empty() && list[0].name.is_empty());

        let conn = open_in_memory().unwrap();
        let mm = vec![Some(10.0), None, Some(20.0)];
        let id = create_batch(&conn, "Midterm", 3, 1, None, &mm).unwrap();
        assert!(import_students(&conn, id, &list).unwrap());
        let (info, rows) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.students, 3);
        assert_eq!(info.max_marks, mm);
        assert_eq!(rows[2].0, "23BCE003");
        // Plain roll list should not create empty PRN/Name rows in `students`.
        assert!(load_students(&conn, id).unwrap().is_empty());
    }

    #[test]
    fn load_all_records_and_export_query_csv_join_batches_and_roster() {
        let conn = open_in_memory().unwrap();
        let b1 = create_batch(&conn, "CSDS-A", 2, 2, Some(10.0), &[]).unwrap();
        import_students(
            &conn,
            b1,
            &[
                StudentInfo { prn: "231001".into(), name: "Aarav".into(), roll_number: "101".into() },
                StudentInfo { prn: "231002".into(), name: "Diya".into(), roll_number: "102".into() },
            ],
        )
        .unwrap();
        set_mark(&conn, b1, 0, 1, Some(8.0)).unwrap();
        set_mark(&conn, b1, 0, 2, Some(6.0)).unwrap();
        set_absent(&conn, b1, 1, true).unwrap();

        let b2 = create_batch(&conn, "ECE-B", 1, 1, Some(5.0), &[]).unwrap();
        set_roll(&conn, b2, 0, "201").unwrap();
        set_mark(&conn, b2, 0, 1, Some(3.0)).unwrap();

        let (batches, recs) = load_all_records(&conn).unwrap();
        assert_eq!(batches.len(), 2);
        assert_eq!(recs.len(), 3);
        let aarav = recs.iter().find(|r| r.roll_number == "101").unwrap();
        assert_eq!(aarav.prn, "231001");
        assert_eq!(aarav.name, "Aarav");
        assert!(aarav.is_passed());

        let out_path = std::env::temp_dir().join(format!("marks_query_test_{}.csv", std::process::id()));
        let refs: Vec<&QueryRecord> = recs.iter().collect();
        export_query_csv_to(&refs, out_path.to_str().unwrap()).unwrap();
        let csv_text = std::fs::read_to_string(&out_path).unwrap();
        let _ = std::fs::remove_file(&out_path);
        assert!(csv_text.contains("Batch,PRN,Name,Roll Number,Q1,Q2,Total,Status"));
        assert!(csv_text.contains("CSDS-A,231001,Aarav,101,8,6,14,Pass"));
        assert!(csv_text.contains("ECE-B,,,201,3,,3,Below Pass"));
    }

    #[test]
    fn co_map_and_target_persist_and_export_csv() {
        let conn = open_in_memory().unwrap();
        let id = create_batch(&conn, "DS", 3, 1, None, &[Some(10.0), Some(10.0), Some(20.0)]).unwrap();
        assert_eq!(normalize_co("1").unwrap(), Some("CO1".into()));
        assert_eq!(normalize_co(" co2 ").unwrap(), Some("CO2".into()));
        assert_eq!(normalize_co("   ").unwrap(), None);

        let cos = vec![Some("CO1".into()), Some("CO1".into()), Some("CO2".into())];
        set_co_map(&conn, id, &cos).unwrap();
        set_co_target(&conn, id, 60.0).unwrap();

        let (info, _) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.co_map, cos);
        assert_eq!(info.co_target, 60.0);

        let out_path = std::env::temp_dir().join(format!("co_att_test_{}.csv", std::process::id()));
        export_co_attainment_csv_to(
            out_path.to_str().unwrap(),
            60.0,
            &[CoCsvRow {
                co: "CO1".into(),
                questions: "Q1, Q2".into(),
                max_marks: Some(20.0),
                present: 4,
                absent: 1,
                avg_marks: Some(15.0),
                avg_pct: Some(75.0),
                attained_count: 3,
                attainment_pct: Some(75.0),
                level: Some(3),
            }],
        )
        .unwrap();
        let csv_text = std::fs::read_to_string(&out_path).unwrap();
        let _ = std::fs::remove_file(&out_path);
        assert!(csv_text.contains("CO,Questions,Max Marks,Present,Absent (Excluded),Class Avg,Avg %,Attained (>= 60%),Attainment %,Level (0-3)"));
        assert!(csv_text.contains("CO1,\"Q1, Q2\",20,4,1,15.00,75.0%,3/4,75.0%,Level 3"));
    }

    #[test]
    fn multi_assessment_batch_shares_roster_and_exports_consolidated() {
        let conn = open_in_memory().unwrap();
        let mse_id = create_batch_with_exam(
            &conn,
            "CSDS-A",
            "Mid Sem",
            2,
            2,
            None,
            &[Some(15.0), Some(15.0)],
        )
        .unwrap();
        import_students(
            &conn,
            mse_id,
            &[
                StudentInfo { prn: "231001".into(), name: "Aarav".into(), roll_number: "101".into() },
                StudentInfo { prn: "231002".into(), name: "Diya".into(), roll_number: "102".into() },
            ],
        )
        .unwrap();
        let (mse_info, _) = load(&conn, mse_id).unwrap().unwrap();
        assert_eq!(mse_info.exam_name, "Mid Sem");
        let gid = mse_info.group_id;

        // Add Practicals under same batch: roll numbers and PRN/Name are inherited automatically!
        let prac_id = create_assessment(
            &conn,
            gid,
            "Practicals",
            1,
            None,
            None,
            &[Some(20.0)],
            Some(20.0),
        )
        .unwrap();
        let (prac_info, prac_rows) = load(&conn, prac_id).unwrap().unwrap();
        assert_eq!(prac_info.students, 2);
        assert_eq!(prac_rows[0].0, "101");
        assert_eq!(prac_rows[1].0, "102");
        assert_eq!(load_students(&conn, prac_id).unwrap().len(), 2);

        let (grp, assessments) = load_group(&conn, gid).unwrap().unwrap();
        assert_eq!(grp.assessments, 2);
        assert_eq!(assessments.len(), 2);

        let out = std::env::temp_dir().join(format!("consolidated_test_{}.csv", std::process::id()));
        export_consolidated_csv_to(
            out.to_str().unwrap(),
            true,
            &["Mid Sem (/20)".into(), "Practicals (/20)".into()],
            &[ConsolidatedCsvRow {
                prn: "231001".into(),
                name: "Aarav".into(),
                roll_number: "101".into(),
                scores: vec!["16".into(), "18".into()],
                grand_total: "34".into(),
                status: "Pass".into(),
            }],
        )
        .unwrap();
        let txt = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        assert!(txt.contains("PRN,Name,Roll Number,Mid Sem (/20),Practicals (/20),Grand Total,Status"));
        assert!(txt.contains("231001,Aarav,101,16,18,34,Pass"));
    }

    #[test]
    fn typst_exports_generate_valid_documents_with_escaped_text() {
        let conn = open_in_memory().unwrap();
        let id = create_batch_with_exam(
            &conn,
            "CSDS-A #1",
            "Mid Sem",
            2,
            3,
            Some(12.0),
            &[Some(10.0), Some(10.0)],
        )
        .unwrap();
        set_co_map(&conn, id, &[Some("CO1".into()), Some("CO2".into())]).unwrap();
        import_students(
            &conn,
            id,
            &[
                StudentInfo { prn: "231001".into(), name: "Aarav \"A\" *Sharma*".into(), roll_number: "101".into() },
                StudentInfo { prn: "231002".into(), name: "Diya #Patel$".into(), roll_number: "102".into() },
                StudentInfo { prn: "231003".into(), name: "Rohan Verma".into(), roll_number: "103".into() },
            ],
        )
        .unwrap();
        set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        set_mark(&conn, id, 0, 2, Some(7.0)).unwrap();
        set_mark(&conn, id, 1, 1, Some(3.0)).unwrap();
        set_mark(&conn, id, 1, 2, Some(4.0)).unwrap();
        set_absent(&conn, id, 2, true).unwrap();

        let dir = std::env::temp_dir();
        let p_assess = dir.join(format!("typst_assess_{}.typ", std::process::id()));
        let assess_res = export_typst_ordered_to(&conn, id, None, p_assess.to_str().unwrap()).unwrap();
        let pdf_assess = p_assess.with_extension("pdf");
        if assess_res.ends_with(".pdf") {
            assert!(!p_assess.exists(), "intermediate .typ should be removed after PDF compile");
            assert!(pdf_assess.exists() && std::fs::metadata(&pdf_assess).unwrap().len() > 0);
        } else {
            let assess_txt = std::fs::read_to_string(&p_assess).unwrap();
            assert!(assess_txt.contains("#table("));
            assert!(assess_txt.contains("Q1 CO1 (/10)"));
            assert!(assess_txt.contains("Aarav \\\"A\\\" *Sharma*"));
            assert!(assess_txt.contains("Diya #Patel$"));
            assert!(assess_txt.contains("#dc2626"));
        }
        let _ = std::fs::remove_file(&p_assess);
        let _ = std::fs::remove_file(&pdf_assess);

        let p_con = dir.join(format!("typst_con_{}.typ", std::process::id()));
        let con_res = export_consolidated_typst_to(
            p_con.to_str().unwrap(),
            "CSDS-A",
            true,
            &["Mid Sem (/20)".into()],
            "Grand (/20)",
            &[ConsolidatedCsvRow {
                prn: "231001".into(),
                name: "Aarav".into(),
                roll_number: "101".into(),
                scores: vec!["15".into()],
                grand_total: "15".into(),
                status: "Pass".into(),
            }],
            "Students: 1",
        )
        .unwrap();
        let pdf_con = p_con.with_extension("pdf");
        if con_res.ends_with(".pdf") {
            assert!(!p_con.exists());
            assert!(pdf_con.exists() && std::fs::metadata(&pdf_con).unwrap().len() > 0);
        } else {
            let con_txt = std::fs::read_to_string(&p_con).unwrap();
            assert!(con_txt.contains("CSDS-A"));
            assert!(con_txt.contains("CONSOLIDATED MARKS"));
            assert!(con_txt.contains("#15803d"));
        }
        let _ = std::fs::remove_file(&p_con);
        let _ = std::fs::remove_file(&pdf_con);

        let (_, recs) = load_all_records(&conn).unwrap();
        let p_stu = dir.join(format!("typst_stu_{}.typ", std::process::id()));
        let stu_res = export_student_typst_to(&recs[0], p_stu.to_str().unwrap()).unwrap();
        let pdf_stu = p_stu.with_extension("pdf");
        if stu_res.ends_with(".pdf") {
            assert!(!p_stu.exists());
            assert!(pdf_stu.exists() && std::fs::metadata(&pdf_stu).unwrap().len() > 0);
        } else {
            let stu_txt = std::fs::read_to_string(&p_stu).unwrap();
            assert!(stu_txt.contains("Student Marksheet"));
        }
        let _ = std::fs::remove_file(&p_stu);
        let _ = std::fs::remove_file(&pdf_stu);
    }

    #[test]
    fn ff876_ack_meta_persists_and_exports_typst() {
        let conn = open_in_memory().unwrap();
        let id = create_batch_with_exam(&conn, "CSDS-A", "End Sem", 2, 2, None, &[]).unwrap();
        let gid = load(&conn, id).unwrap().unwrap().0.group_id;
        import_students(
            &conn,
            id,
            &[
                StudentInfo { prn: "12611172".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
                StudentInfo { prn: "12614465".into(), name: "Diya Patel".into(), roll_number: "102".into() },
            ],
        )
        .unwrap();

        let meta = AckFormMeta {
            department: "Computer Science (AI & DS)".into(),
            course_name: "Data Structures".into(),
            course_code: "CS2001".into(),
            year_div_branch: "SY CSDS-A".into(),
            faculty_name: "Prof. ABC".into(),
            viewing_slot: "20/12/2026, 10:00 AM - 12:00 PM".into(),
            ..Default::default()
        };
        save_ack_meta(&conn, gid, &meta).unwrap();
        assert_eq!(load_ack_meta(&conn, gid).unwrap(), meta);

        let p = std::env::temp_dir().join(format!("ff876_test_{}.typ", std::process::id()));
        let res = export_ff876_typst_to(&conn, gid, &meta, p.to_str().unwrap()).unwrap();
        let pdf = p.with_extension("pdf");
        if res.ends_with(".pdf") {
            assert!(!p.exists(), "intermediate .typ should be removed after PDF compile");
            assert!(pdf.exists() && std::fs::metadata(&pdf).unwrap().len() > 0);
        } else {
            let txt = std::fs::read_to_string(&p).unwrap();
            assert!(txt.contains("Vishwakarma Institute of Technology"));
            assert!(txt.contains("FF: 876"));
            assert!(txt.contains("Title: Acknowledgement from Students on viewing ESE answer books"));
            assert!(txt.contains("Data Structures"));
            assert!(txt.contains("Aarav Sharma"));
            assert!(txt.contains("12611172"));
            assert!(txt.contains("Signature of faculty:"));
        }
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(&pdf);

        // Identifier selection persists and controls the rendered ID column.
        for (show_roll, show_prn) in [(true, false), (false, true), (false, false)] {
            let mut m = meta.clone();
            m.show_roll = show_roll;
            m.show_prn = show_prn;
            save_ack_meta(&conn, gid, &m).unwrap();
            assert_eq!(load_ack_meta(&conn, gid).unwrap(), m);

            let p = std::env::temp_dir().join(format!(
                "ff876_ids_{}_{}_{}.typ",
                show_roll as u8,
                show_prn as u8,
                std::process::id()
            ));
            let res = export_ff876_typst_to(&conn, gid, &m, p.to_str().unwrap()).unwrap();
            let pdf = p.with_extension("pdf");
            if !res.ends_with(".pdf") {
                let txt = std::fs::read_to_string(&p).unwrap();
                if show_roll {
                    assert!(txt.contains("text(size: 9pt, \"101\")"));
                } else {
                    assert!(!txt.contains("text(size: 9pt, \"101\")"));
                }
                if show_prn {
                    assert!(txt.contains("text(size: 9pt, \"12611172\")"));
                } else {
                    assert!(!txt.contains("12611172"));
                }
                if !show_roll && !show_prn {
                    assert!(!txt.contains("Roll no"));
                    assert!(txt.contains("Name of Student"));
                }
            }
            let _ = std::fs::remove_file(&p);
            let _ = std::fs::remove_file(&pdf);
        }
    }