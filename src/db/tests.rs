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
            &[
                ConsolidatedSubjectHeader { label: "CS".into(), total_hdr: "CS (/20)".into() },
                ConsolidatedSubjectHeader { label: "DS".into(), total_hdr: "DS (/20)".into() },
            ],
            &[ConsolidatedCsvRow {
                prn: "231001".into(),
                name: "Aarav".into(),
                roll_number: "101".into(),
                scores: vec!["16".into(), "18".into()],
                subjects: vec![
                    ConsolidatedCsvSubject {
                        total: "16".into(),
                        status: "Pass".into(),
                        grade: "A".into(),
                        ..Default::default()
                    },
                    ConsolidatedCsvSubject {
                        total: "18".into(),
                        status: "Pass".into(),
                        grade: "A+".into(),
                        ..Default::default()
                    },
                ],
                section: String::new(),
                group_number: String::new(),
                project_title: String::new(),
            }],
        )
        .unwrap();
        let txt = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        assert!(txt.contains(
            "PRN,Name,Roll Number,Mid Sem (/20),Practicals (/20),CS (/20),CS Status,CS Grade,DS (/20),DS Status,DS Grade"
        ));
        assert!(txt.contains("231001,Aarav,101,16,18,16,Pass,A,18,Pass,A+"));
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
            &[ConsolidatedSubjectHeader { label: "CS".into(), total_hdr: "CS (/20)".into() }],
            &[ConsolidatedCsvRow {
                prn: "231001".into(),
                name: "Aarav".into(),
                roll_number: "101".into(),
                scores: vec!["15".into()],
                subjects: vec![ConsolidatedCsvSubject {
                    total: "15".into(),
                    status: "Pass".into(),
                    ..Default::default()
                }],
                section: String::new(),
                group_number: String::new(),
                project_title: String::new(),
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
    fn sections_crud_and_natural_roll_ranges() {
        let conn = open_in_memory().unwrap();
        let id = create_batch(&conn, "CSDS-A", 1, 1, None, &[]).unwrap();
        let gid = load(&conn, id).unwrap().unwrap().0.group_id;

        let s1 = save_section(&conn, gid, None, "S1", "21BCE001", "21BCE030").unwrap();
        save_section(&conn, gid, None, "S2", "21BCE031", "21BCE060").unwrap();
        let sections = load_sections(&conn, gid).unwrap();
        assert_eq!(sections.len(), 2);
        assert_eq!(section_for_roll(&sections, "21BCE010").unwrap().label, "S1");
        assert_eq!(section_for_roll(&sections, "21BCE031").unwrap().label, "S2");
        assert!(section_for_roll(&sections, "21BCE060").is_some());
        assert!(section_for_roll(&sections, "21BCE061").is_none());
        assert!(section_for_roll(&sections, "").is_none());

        // Natural ordering: 21BCE99 < 21BCE100 even though "9" > "1" as text.
        save_section(&conn, gid, Some(s1), "S1", "21BCE001", "21BCE099").unwrap();
        let sections = load_sections(&conn, gid).unwrap();
        assert!(section_for_roll(&sections, "21BCE100").is_none());
        assert_eq!(section_for_roll(&sections, "21BCE099").unwrap().label, "S1");

        // Open-ended ranges are allowed.
        save_section(&conn, gid, Some(s1), "S1", "21BCE001", "").unwrap();
        let sections = load_sections(&conn, gid).unwrap();
        assert!(section_for_roll(&sections, "99ZZZ").is_some());

        delete_section(&conn, s1).unwrap();
        assert_eq!(load_sections(&conn, gid).unwrap().len(), 1);
    }

    #[test]
    fn project_groups_assign_students_and_rename() {
        let conn = open_in_memory().unwrap();
        let id = create_batch(&conn, "CSDS-A", 1, 2, None, &[]).unwrap();
        let gid = load(&conn, id).unwrap().unwrap().0.group_id;

        save_project_group(&conn, gid, None, "1", "Smart attendance").unwrap();
        save_project_group(&conn, gid, None, "2", "Campus route finder").unwrap();
        set_student_group(&conn, gid, "21BCE001", "1").unwrap();
        set_student_group(&conn, gid, "21BCE002", "2").unwrap();

        let groups = load_project_groups(&conn, gid).unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].members, 1);
        assert_eq!(project_title(&groups, "2"), Some("Campus route finder"));
        assert_eq!(project_title(&groups, "9"), None);

        // Renaming a group number carries its students along.
        save_project_group(&conn, gid, Some("1"), "G1", "Smart attendance v2").unwrap();
        let groups = load_project_groups(&conn, gid).unwrap();
        let map = load_student_groups(&conn, gid).unwrap();
        assert_eq!(map.get("21bce001"), Some(&"G1".to_string()));
        assert_eq!(project_title(&groups, "G1"), Some("Smart attendance v2"));

        // Clearing one student's group removes the assignment.
        set_student_group(&conn, gid, "21BCE002", "").unwrap();
        assert_eq!(load_student_groups(&conn, gid).unwrap().len(), 1);

        // Deleting the group ungroups its remaining students.
        delete_project_group(&conn, gid, "G1").unwrap();
        assert!(load_student_groups(&conn, gid).unwrap().is_empty());
        assert_eq!(load_project_groups(&conn, gid).unwrap().len(), 1);
    }

    #[test]
    fn consolidated_csv_includes_section_and_project_group_when_present() {
        let out = std::env::temp_dir().join(format!("consolidated_sections_{}.csv", std::process::id()));
        export_consolidated_csv_to(
            out.to_str().unwrap(),
            true,
            &["Mid Sem (/20)".into()],
            &[ConsolidatedSubjectHeader { label: "Mid".into(), total_hdr: "Mid (/20)".into() }],
            &[ConsolidatedCsvRow {
                prn: "231001".into(),
                name: "Aarav".into(),
                roll_number: "101".into(),
                scores: vec!["16".into()],
                subjects: vec![ConsolidatedCsvSubject {
                    total: "21".into(),
                    status: "Pass".into(),
                    ..Default::default()
                }],
                section: "S1".into(),
                group_number: "G1".into(),
                project_title: "Capstone".into(),
            }],
        )
        .unwrap();
        let txt = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        assert!(txt.contains(
            "PRN,Name,Roll Number,Section,Mid Sem (/20),Mid (/20),Status,Grade,Group,Project"
        ));
        assert!(txt.contains("231001,Aarav,101,S1,16,21,Pass,,G1,Capstone"));
    }

    #[test]
    fn query_records_and_csv_carry_section_and_project_group() {
        let conn = open_in_memory().unwrap();
        let id = create_batch_with_exam(&conn, "CSDS-A", "Practicals", 1, 1, None, &[]).unwrap();
        let gid = load(&conn, id).unwrap().unwrap().0.group_id;
        save_section(&conn, gid, None, "S1", "1", "30").unwrap();
        save_project_group(&conn, gid, None, "G1", "Capstone").unwrap();
        set_exam_meta(&conn, id, "Data Structures", ExamType::Practical).unwrap();
        let sid = load_subjects(&conn, gid).unwrap()[0].id;
        save_subject(&conn, gid, Some(sid), "Data Structures", "DS201").unwrap();
        set_roll(&conn, id, 0, "21BCE001").unwrap();
        set_student_group(&conn, gid, "21BCE001", "G1").unwrap();
        set_mark(&conn, id, 0, 1, Some(9.0)).unwrap();

        let (_, recs) = load_all_records(&conn).unwrap();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].section, "S1");
        assert_eq!(recs[0].group_number, "G1");
        assert_eq!(recs[0].project_title, "Capstone");
        assert_eq!(recs[0].subject, "Data Structures");
        assert_eq!(recs[0].subject_code, "DS201");
        assert_eq!(recs[0].exam_type, ExamType::Practical);

        let out = std::env::temp_dir().join(format!("marks_query_sections_{}.csv", std::process::id()));
        let refs: Vec<&QueryRecord> = recs.iter().collect();
        export_query_csv_to(&refs, out.to_str().unwrap()).unwrap();
        let txt = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        assert!(txt.contains("Batch,PRN,Name,Roll Number,Subject,Subject Code,Type,Section,Q1,Total,Status,Group,Project"));
        assert!(txt.contains("CSDS-A,,,21BCE001,Data Structures,DS201,Practical,S1,9,9,Entered,G1,Capstone"));
    }

    #[test]
    fn exam_subject_and_type_persist() {
        let conn = open_in_memory().unwrap();
        let id = create_batch_with_exam(&conn, "CSDS-A", "Mid Sem", 1, 2, None, &[]).unwrap();
        let (info, _) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.exam_type, ExamType::Theory);
        assert!(info.subject.is_empty());

        set_exam_meta(&conn, id, "Data Structures", ExamType::Practical).unwrap();
        let (info, _) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.subject, "Data Structures");
        assert_eq!(info.exam_type, ExamType::Practical);
        assert_eq!(ExamType::parse("practical"), Some(ExamType::Practical));
        assert_eq!(ExamType::parse("Theory"), Some(ExamType::Theory));
        assert_eq!(ExamType::parse("nonsense"), None);
        assert_eq!(ExamType::Practical.toggle(), ExamType::Theory);
    }

    #[test]
    fn exam_details_schedule_and_section_selection() {
        let conn = open_in_memory().unwrap();
        let id = create_batch_with_exam(&conn, "CSDS-A", "Practicals", 1, 6, None, &[]).unwrap();
        let gid = load(&conn, id).unwrap().unwrap().0.group_id;
        let s1 = save_section(&conn, gid, None, "S1", "21BCE001", "21BCE003").unwrap();
        let s2 = save_section(&conn, gid, None, "S2", "21BCE004", "21BCE006").unwrap();
        let roster: Vec<StudentInfo> = (1..=6)
            .map(|i| StudentInfo {
                prn: format!("23100{i}"),
                name: format!("Student {i}"),
                roll_number: format!("21BCE00{i}"),
            })
            .collect();
        import_students(&conn, id, &roster).unwrap();
        set_mark(&conn, id, 0, 1, Some(9.0)).unwrap();
        set_mark(&conn, id, 3, 1, Some(8.0)).unwrap();

        set_exam_details(&conn, id, "2026-12-22", "10:00", "12:00", &[s2]).unwrap();
        let (info, _) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.exam_date, "2026-12-22");
        assert_eq!(info.exam_from, "10:00");
        assert_eq!(info.exam_to, "12:00");
        assert_eq!(info.section_ids, vec![s2]);
        assert_eq!(exam_section_ids(&conn, id).unwrap(), vec![s2]);

        // Restricting to S2 keeps only those students (and keeps their marks by roll).
        assert_eq!(section_selection_marks_removed(&conn, id, &[s2]).unwrap(), 1);
        let applied = apply_section_selection(&conn, id, &[s2]).unwrap().unwrap();
        assert_eq!(applied, SectionApply { total: 3, added: 0, removed: 3 });
        let (info, rows) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.students, 3);
        assert_eq!(rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), vec!["21BCE004", "21BCE005", "21BCE006"]);
        assert_eq!(rows[0].1[0], Some(8.0));

        // An empty selection means all sections: the other students come back.
        let applied = apply_section_selection(&conn, id, &[]).unwrap().unwrap();
        assert_eq!(applied, SectionApply { total: 6, added: 3, removed: 0 });
        let (_, rows) = load(&conn, id).unwrap().unwrap();
        assert_eq!(rows[0].0, "21BCE001");
        // Marks of students removed from the exam are gone (the UI asks first).
        assert_eq!(rows[0].1[0], None);

        // A selection that matches nobody changes nothing.
        assert!(apply_section_selection(&conn, id, &[999]).unwrap().is_none());

        // Deleting a section drops it from the exams that had selected it.
        set_exam_details(&conn, id, "", "", "", &[s1, s2]).unwrap();
        delete_section(&conn, s2).unwrap();
        let (info, _) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.section_ids, vec![s1]);
    }

    #[test]
    fn subjects_have_names_codes_and_link_to_assessments() {
        let conn = open_in_memory().unwrap();
        let id = create_batch_with_exam(&conn, "CSDS-A", "Mid Sem", 1, 2, None, &[]).unwrap();
        let gid = load(&conn, id).unwrap().unwrap().0.group_id;

        let ds = save_subject(&conn, gid, None, "Data Structures", "ds201").unwrap();
        let maths = save_subject(&conn, gid, None, "Mathematics", "MA101").unwrap();
        let subjects = load_subjects(&conn, gid).unwrap();
        assert_eq!(subjects.len(), 2);
        assert_eq!(subjects[0].code, "DS201"); // codes are stored uppercase
        assert_eq!(subjects[0].label(), "Data Structures (DS201)");

        // Resolve by code, name and full label.
        assert_eq!(resolve_subject(&conn, gid, "ds201").unwrap(), Some(ds));
        assert_eq!(resolve_subject(&conn, gid, "Data Structures").unwrap(), Some(ds));
        assert_eq!(resolve_subject(&conn, gid, "Data Structures (DS201)").unwrap(), Some(ds));
        assert_eq!(resolve_subject(&conn, gid, "  ").unwrap(), None);
        // Unknown text creates a new subject.
        let new_id = resolve_subject(&conn, gid, "Physics").unwrap().unwrap();
        assert!(new_id != ds && new_id != maths);
        assert_eq!(load_subjects(&conn, gid).unwrap().len(), 3);

        // Duplicate codes reuse the existing subject in the shared catalog.
        assert_eq!(save_subject(&conn, gid, None, "Other", "DS201").unwrap(), ds);

        // Linking and unlinking.
        set_subject(&conn, id, Some(ds)).unwrap();
        let (info, _) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.subject, "Data Structures");
        assert_eq!(info.subject_code, "DS201");
        assert_eq!(info.subject_id, Some(ds));
        delete_subject(&conn, ds).unwrap();
        let (info, _) = load(&conn, id).unwrap().unwrap();
        assert!(info.subject.is_empty() && info.subject_code.is_empty() && info.subject_id.is_none());
    }

    #[test]
    fn legacy_subject_text_is_migrated_to_the_subjects_table() {
        let path = std::env::temp_dir().join(format!("marks_subject_migration_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let id = {
            let conn = open_at(&path).unwrap();
            let id = create_batch_with_exam(&conn, "CSDS-A", "Mid Sem", 1, 1, None, &[]).unwrap();
            conn.execute(
                "UPDATE batches SET subject = 'Data Structures' WHERE id = ?1",
                [id],
            )
            .unwrap();
            // Pretend this database predates the versioned migrations so the
            // legacy subject text is migrated on the next open.
            conn.execute_batch("PRAGMA user_version = 0;").unwrap();
            id
        };
        let conn = open_at(&path).unwrap();
        let (info, _) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.subject, "Data Structures");
        let subjects = load_subjects(&conn, info.group_id).unwrap();
        assert_eq!(subjects.len(), 1);
        assert_eq!(subjects[0].name, "Data Structures");
        drop(conn);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn file_databases_use_wal_and_back_up_before_schema_upgrades() {
        let path = std::env::temp_dir().join(format!("marks_wal_backup_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let conn = open_at(&path).unwrap();
            let mode: String = conn.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
            assert_eq!(mode.to_ascii_lowercase(), "wal");
            create_batch(&conn, "CSDS-A", 1, 1, None, &[]).unwrap();
            // Pretend this database predates the current schema version.
            conn.execute_batch("PRAGMA user_version = 0;").unwrap();
        }
        let backup = std::env::temp_dir().join(format!("marks_wal_backup_{}.db.bak", std::process::id()));
        let _ = std::fs::remove_file(&backup);
        let conn = open_at(&path).unwrap();
        assert!(backup.exists(), "a pre-migration backup should be written");
        let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        drop(conn);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&backup);
        for suffix in ["-wal", "-shm"] {
            let p = std::env::temp_dir().join(format!("marks_wal_backup_{}.db{suffix}", std::process::id()));
            let _ = std::fs::remove_file(p);
        }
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
    #[test]
    fn roster_reimport_merges_by_roll_and_keeps_assignments() {
        let conn = open_in_memory().unwrap();
        let id = create_batch(&conn, "CSDS-A", 1, 2, None, &[]).unwrap();
        let gid = load(&conn, id).unwrap().unwrap().0.group_id;
        let first = vec![
            StudentInfo { prn: "1".into(), name: "Aarav".into(), roll_number: "101".into() },
            StudentInfo { prn: "2".into(), name: "Diya".into(), roll_number: "102".into() },
        ];
        import_students(&conn, id, &first).unwrap();
        save_project_group(&conn, gid, None, "G1", "Capstone").unwrap();
        set_student_group(&conn, gid, "101", "G1").unwrap();

        // The new file repeats 101 with a new name and adds 103; 102 is omitted.
        let second = vec![
            StudentInfo { prn: "1".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
            StudentInfo { prn: "3".into(), name: "Rohan".into(), roll_number: "103".into() },
        ];
        import_students(&conn, id, &second).unwrap();
        let roster = load_students(&conn, id).unwrap();
        assert_eq!(roster.len(), 3);
        assert_eq!(roster[0].roll_number, "101");
        assert_eq!(roster[0].name, "Aarav Sharma");
        assert_eq!(roster[1].roll_number, "102");
        assert_eq!(roster[2].roll_number, "103");
        assert_eq!(load_student_groups(&conn, gid).unwrap().get("101"), Some(&"G1".to_string()));

        let (info, rows) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.students, 3);
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn add_and_remove_student_syncs_assessment_rows() {
        let conn = open_in_memory().unwrap();
        let id = create_batch(&conn, "CSDS-A", 1, 1, None, &[]).unwrap();
        let gid = load(&conn, id).unwrap().unwrap().0.group_id;

        add_student(
            &conn,
            gid,
            &StudentInfo { prn: "231001".into(), name: "Aarav".into(), roll_number: "201".into() },
        )
        .unwrap();
        let (info, rows) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.students, 2);
        let ri = rows.iter().position(|r| r.0 == "201").unwrap();
        set_mark(&conn, id, ri, 1, Some(9.0)).unwrap();

        update_student(&conn, gid, "201", "231009", "Aarav Sharma").unwrap();
        let roster = load_group_students(&conn, gid).unwrap();
        assert_eq!(roster[0].name, "Aarav Sharma");
        assert_eq!(roster[0].prn, "231009");

        remove_student(&conn, gid, "201").unwrap();
        let (info, rows) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.students, 1);
        assert!(rows.iter().all(|r| r.0 != "201"));
        assert!(load_group_students(&conn, gid).unwrap().is_empty());
    }

    #[test]
    fn versioned_migrations_track_user_version_and_are_idempotent() {
        let conn = open_in_memory().unwrap();
        let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, SCHEMA_VERSION);

        // Running again on an up-to-date database changes nothing.
        run_migrations(&conn).unwrap();
        let again: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(again, SCHEMA_VERSION);

        // A v1 database is upgraded to the latest version.
        conn.execute_batch("PRAGMA user_version = 1;").unwrap();
        run_migrations(&conn).unwrap();
        let upgraded: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(upgraded, SCHEMA_VERSION);
    }

    #[test]
    fn profiles_are_shared_per_semester_and_grade_totals() {
        let conn = open_in_memory().unwrap();
        let a = create_batch_with_exam(&conn, "CSDS-A", "Mid Sem", 1, 2, None, &[]).unwrap();
        let b = create_batch_with_exam(&conn, "CSDS-B", "Mid Sem", 1, 2, None, &[]).unwrap();
        let ga = load(&conn, a).unwrap().unwrap().0.group_id;
        let gb = load(&conn, b).unwrap().unwrap().0.group_id;

        // Subjects belong to the profile catalog, so both batches see them.
        let sid = save_subject(&conn, ga, None, "Data Structures", "DS201").unwrap();
        assert_eq!(load_subjects(&conn, gb).unwrap().len(), 1);
        assert_eq!(resolve_subject(&conn, gb, "ds201").unwrap(), Some(sid));

        // Profile settings are shared by every batch of the profile.
        let bands = decode_grade_bands("90:A+,80:A,40:D");
        assert_eq!(grade_for_pct(&bands, 85.0), "A");
        assert_eq!(grade_for_pct(&bands, 39.0), "F");
        let pid = profile_id_for_group(&conn, ga).unwrap();
        assert_eq!(profile_id_for_group(&conn, gb).unwrap(), pid);
        save_profile(&conn, Some(pid), "Semester 5", &bands, 60.0, Some(40.0), Some(35.0)).unwrap();
        let profile = profile_for_group(&conn, gb).unwrap().unwrap();
        assert_eq!(profile.name, "Semester 5");
        assert_eq!(profile.theory_pass, Some(40.0));
        assert_eq!(profile.practical_pass, Some(35.0));
        assert_eq!(profile.grade_for(92.0), "A+");

        // A second profile is isolated from the first.
        let other = save_profile(&conn, None, "Semester 6", &default_grade_bands(), 50.0, None, None).unwrap();
        set_group_profile(&conn, gb, other).unwrap();
        assert_eq!(profile_id_for_group(&conn, gb).unwrap(), other);
        assert_eq!(profile_id_for_group(&conn, ga).unwrap(), pid);
    }

    #[test]
    fn ff876_metadata_is_remembered_per_subject() {
        let conn = open_in_memory().unwrap();
        let a = create_batch_with_exam(&conn, "CSDS-A", "End Sem", 1, 1, None, &[]).unwrap();
        let b = create_batch_with_exam(&conn, "CSDS-B", "End Sem", 1, 1, None, &[]).unwrap();
        let ga = load(&conn, a).unwrap().unwrap().0.group_id;
        let gb = load(&conn, b).unwrap().unwrap().0.group_id;
        let sid = save_subject(&conn, ga, None, "DBMS", "CS301").unwrap();
        set_subject(&conn, a, Some(sid)).unwrap();
        set_subject(&conn, b, Some(sid)).unwrap();

        let meta = AckFormMeta {
            department: "Computer Science".into(),
            course_name: "DBMS".into(),
            course_code: "CS301".into(),
            year_div_branch: "SY CSDS-A".into(),
            faculty_name: "Prof. ABC".into(),
            viewing_slot: "20/12/2026".into(),
            show_roll: true,
            show_prn: false,
        };
        save_ack_meta(&conn, ga, &meta).unwrap();
        // The other batch uses the same subject, so it sees the same metadata.
        let loaded = load_ack_meta(&conn, gb).unwrap();
        assert_eq!(loaded.department, "Computer Science");
        assert_eq!(loaded.course_name, "DBMS");
        assert!(!loaded.show_prn);
    }

    #[test]
    fn json_and_xlsx_table_exports_escape_and_pack_correctly() {
        let headers = vec!["Name".to_string(), "Total".to_string()];
        let rows = vec![vec!["Aarav \"A\" & Co".to_string(), "18".to_string()]];
        let json = table_to_json(&headers, &rows);
        assert!(json.contains("\\\"A\\\""), "quotes must be escaped: {json}");
        assert!(json.contains("\"Total\": 18"), "numbers stay numbers: {json}");

        let p = std::env::temp_dir().join(format!("table_export_{}.xlsx", std::process::id()));
        write_table_xlsx(p.to_str().unwrap(), "Marks & More", &headers, &rows).unwrap();
        let bytes = std::fs::read(&p).unwrap();
        let _ = std::fs::remove_file(&p);
        assert_eq!(&bytes[..4], b"PK\x03\x04");
        // Entries are stored uncompressed, so the sheet XML is readable.
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("inlineStr"));
        assert!(text.contains("Aarav &quot;A&quot; &amp; Co"));
    }

    #[test]
    fn all_student_marksheets_export_as_one_document() {
        let conn = open_in_memory().unwrap();
        let id = create_batch_with_exam(&conn, "CSDS-A", "Mid Sem", 2, 2, None, &[]).unwrap();
        import_students(
            &conn,
            id,
            &[
                StudentInfo { prn: "231001".into(), name: "Aarav".into(), roll_number: "101".into() },
                StudentInfo { prn: "231002".into(), name: "Diya".into(), roll_number: "102".into() },
            ],
        )
        .unwrap();
        set_mark(&conn, id, 0, 1, Some(5.0)).unwrap();
        set_mark(&conn, id, 1, 2, Some(6.0)).unwrap();

        let p = std::env::temp_dir().join(format!("all_marksheets_{}.typ", std::process::id()));
        let res = export_all_students_typst_to(&conn, id, p.to_str().unwrap()).unwrap();
        let pdf = p.with_extension("pdf");
        if res.ends_with(".pdf") {
            assert!(!p.exists());
            assert!(pdf.exists() && std::fs::metadata(&pdf).unwrap().len() > 0);
        } else {
            let txt = std::fs::read_to_string(&p).unwrap();
            assert!(txt.contains("Aarav"));
            assert!(txt.contains("Diya"));
            assert!(txt.contains("#pagebreak()"));
        }
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(&pdf);
    }
