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

mod views;
mod queries;
mod batch;
mod entry;
mod misc;
