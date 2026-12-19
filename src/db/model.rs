pub const DB_FILE: &str = "marks.db";
pub const DEFAULT_CO_TARGET: f64 = 50.0;
pub const DEFAULT_EXAM_NAME: &str = "Assessment 1";

/// (roll number, marks per question (None = not entered yet), absent)
pub type Row = (String, Vec<Option<f64>>, bool);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudentInfo {
    pub prn: String,
    pub name: String,
    pub roll_number: String,
}

#[derive(Clone, Debug)]
pub struct QueryRecord {
    pub batch_id: i64,
    pub batch_name: String,
    pub exam_name: String,
    pub row_idx: usize,
    pub prn: String,
    pub name: String,
    pub roll_number: String,
    pub marks: Vec<Option<f64>>,
    pub absent: bool,
    pub total: f64,
    pub has_marks: bool,
    pub pass_marks: Option<f64>,
    pub max_marks: Vec<Option<f64>>,
    pub co_map: Vec<Option<String>>,
}

impl QueryRecord {
    pub fn is_below_pass(&self) -> bool {
        self.pass_marks.is_some_and(|p| !self.absent && self.has_marks && self.total < p)
    }

    pub fn is_passed(&self) -> bool {
        self.pass_marks.is_some_and(|p| !self.absent && self.has_marks && self.total >= p)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AckFormMeta {
    pub department: String,
    pub course_name: String,
    pub course_code: String,
    pub year_div_branch: String,
    pub faculty_name: String,
    pub viewing_slot: String,
    pub show_roll: bool,
    pub show_prn: bool,
}

impl Default for AckFormMeta {
    fn default() -> Self {
        Self {
            department: String::new(),
            course_name: String::new(),
            course_code: String::new(),
            year_div_branch: String::new(),
            faculty_name: String::new(),
            viewing_slot: String::new(),
            show_roll: true,
            show_prn: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ff876IdentifierOptions {
    pub include_roll: bool,
    pub include_prn: bool,
}

impl Default for Ff876IdentifierOptions {
    fn default() -> Self {
        Self {
            include_roll: true,
            include_prn: true,
        }
    }
}

impl From<&AckFormMeta> for Ff876IdentifierOptions {
    fn from(meta: &AckFormMeta) -> Self {
        Self {
            include_roll: meta.show_roll,
            include_prn: meta.show_prn,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BatchGroupInfo {
    pub id: i64,
    pub name: String,
    pub created: String,
    pub assessments: usize,
    pub students: usize,
    pub missing: usize,
    pub pass_marks: Option<f64>,
    pub co_target: f64,
}

#[derive(Clone, Debug)]
pub struct BatchInfo {
    pub id: i64,
    pub group_id: i64,
    pub name: String,
    pub exam_name: String,
    pub students: usize,
    pub questions: usize,
    /// Number of blank roll numbers and blank marks still to enter.
    pub missing: usize,
    /// Optional passing total marks threshold; totals below this are highlighted red.
    pub pass_marks: Option<f64>,
    /// Optional per-question maximum marks (length = `questions`).
    pub max_marks: Vec<Option<f64>>,
    /// Optional per-question Course Outcome label, e.g. `"CO1"` (length = `questions`).
    pub co_map: Vec<Option<String>>,
    /// Target percentage threshold for CO attainment (default 50%).
    pub co_target: f64,
    /// Optional scaled/weighted marks target for consolidated batch totals (e.g. scale /30 -> 20).
    pub weight_marks: Option<f64>,
}

impl BatchInfo {
    pub fn raw_max_total(&self) -> Option<f64> {
        if self.max_marks.is_empty() {
            return None;
        }
        self.max_marks
            .iter()
            .copied()
            .collect::<Option<Vec<_>>>()
            .map(|v| v.into_iter().sum())
    }

    pub fn effective_max(&self) -> Option<f64> {
        match (self.weight_marks, self.raw_max_total()) {
            (Some(w), Some(rm)) if rm > 0.0 => Some(w),
            _ => self.raw_max_total(),
        }
    }

    pub fn scale_factor(&self) -> f64 {
        match (self.weight_marks, self.raw_max_total()) {
            (Some(w), Some(rm)) if rm > 0.0 => w / rm,
            _ => 1.0,
        }
    }
}
