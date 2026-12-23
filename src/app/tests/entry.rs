use super::*;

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
