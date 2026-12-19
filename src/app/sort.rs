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
    let (ta, tb) = (a.trim(), b.trim());
    let mut ia = ta.chars().peekable();
    let mut ib = tb.chars().peekable();
    loop {
        match (ia.peek().copied(), ib.peek().copied()) {
            (None, None) => return ta.cmp(tb),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ca), Some(cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let (mut na, mut nb) = (String::new(), String::new());
                while let Some(&c) = ia.peek() {
                    if !c.is_ascii_digit() {
                        break;
                    }
                    na.push(c);
                    ia.next();
                }
                while let Some(&c) = ib.peek() {
                    if !c.is_ascii_digit() {
                        break;
                    }
                    nb.push(c);
                    ib.next();
                }
                let za = na.trim_start_matches('0');
                let zb = nb.trim_start_matches('0');
                let ord = za.len().cmp(&zb.len()).then_with(|| za.cmp(zb));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(ca), Some(cb)) => {
                let ord = ca.to_ascii_lowercase().cmp(&cb.to_ascii_lowercase());
                if ord != Ordering::Equal {
                    return ord;
                }
                ia.next();
                ib.next();
            }
        }
    }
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
