use std::cmp::Ordering;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortField {
    Roll,
    Total,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortDir {
    Asc,
    Desc,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SortOrder {
    pub field: SortField,
    pub dir: SortDir,
}

impl SortOrder {
    pub fn cycle(current: Option<SortOrder>, field: SortField) -> Option<SortOrder> {
        match current {
            Some(SortOrder { field: f, dir: SortDir::Asc }) if f == field => {
                Some(SortOrder { field, dir: SortDir::Desc })
            }
            Some(SortOrder { field: f, dir: SortDir::Desc }) if f == field => None,
            _ => Some(SortOrder { field, dir: SortDir::Asc }),
        }
    }
}

/// Compares two roll numbers using case-insensitive natural ordering (numeric chunks by value).
pub(super) fn cmp_roll(a: &str, b: &str) -> Ordering {
    crate::db::cmp_roll(a, b)
}

/// Compares roll numbers while keeping blank roll numbers last.
pub(super) fn cmp_roll_blanks_last(a: &str, b: &str, dir: SortDir) -> Ordering {
    match (a.trim().is_empty(), b.trim().is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            let c = cmp_roll(a, b);
            if dir == SortDir::Desc { c.reverse() } else { c }
        }
    }
}
