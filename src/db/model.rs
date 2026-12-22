//! The database lives in the user's home directory; exports go to the working directory.

/// The user's home directory.
pub fn home_dir() -> std::path::PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

/// Folder in the home directory that holds the database: `~/vit-marks`.
pub fn data_dir() -> std::path::PathBuf {
    home_dir().join("vit-marks")
}

/// Full path of the marks database: `~/vit-marks/marks.db`.
pub fn db_path() -> std::path::PathBuf {
    data_dir().join("marks.db")
}

/// Short display form of the database path, with the home directory as `~`.
pub fn db_path_short() -> String {
    let path = db_path();
    match path.strip_prefix(home_dir()) {
        Ok(rest) => format!("~{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

pub const DEFAULT_CO_TARGET: f64 = 50.0;
pub const DEFAULT_EXAM_NAME: &str = "Assessment 1";

/// What kind of exam an assessment is. Practicals are usually totalled separately
/// from theory marks in the consolidated sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExamType {
    #[default]
    Theory,
    Practical,
}

impl ExamType {
    pub fn label(self) -> &'static str {
        match self {
            ExamType::Theory => "Theory",
            ExamType::Practical => "Practical",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            ExamType::Theory => "T",
            ExamType::Practical => "P",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "t" | "theory" | "the" => Some(ExamType::Theory),
            "p" | "practical" | "practicals" | "prac" | "lab" => Some(ExamType::Practical),
            _ => None,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            ExamType::Theory => ExamType::Practical,
            ExamType::Practical => ExamType::Theory,
        }
    }
}

/// Compares two roll numbers using case-insensitive natural ordering (numeric chunks by value).
pub fn cmp_roll(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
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

/// A section of a batch, identified by an inclusive roll-number range (e.g. for practicals).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub id: i64,
    pub label: String,
    pub start_roll: String,
    pub end_roll: String,
}

impl Section {
    /// `start_roll` / `end_roll` may be empty to leave that side open.
    pub fn contains(&self, roll: &str) -> bool {
        let roll = roll.trim();
        if roll.is_empty() {
            return false;
        }
        use std::cmp::Ordering;
        let after_start = self.start_roll.trim().is_empty()
            || cmp_roll(&self.start_roll, roll) != Ordering::Greater;
        let before_end = self.end_roll.trim().is_empty()
            || cmp_roll(roll, &self.end_roll) != Ordering::Greater;
        after_start && before_end
    }
}

/// A project group of a batch (for group subjects): a manually entered group
/// number plus the group's project title.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectGroup {
    pub id: i64,
    pub number: String,
    pub title: String,
    pub members: usize,
}

/// (roll number, marks per question (None = not entered yet), absent)
pub type Row = (String, Vec<Option<f64>>, bool);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudentInfo {
    pub prn: String,
    pub name: String,
    pub roll_number: String,
}

/// Display label for a subject: `Name (CODE)`, or whichever part exists.
pub fn subject_label(name: &str, code: &str) -> String {
    match (name.trim(), code.trim()) {
        ("", "") => String::new(),
        (name, "") => name.to_string(),
        ("", code) => code.to_string(),
        (name, code) => format!("{name} ({code})"),
    }
}

/// A subject of a batch, with a name and an optional code.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Subject {
    pub id: i64,
    pub name: String,
    pub code: String,
}

/// One band of a grading scheme: percentages at or above `min_pct` earn `label`.
#[derive(Clone, Debug, PartialEq)]
pub struct GradeBand {
    pub min_pct: f64,
    pub label: String,
}

/// The default grading scheme (used until a profile overrides it).
pub fn default_grade_bands() -> Vec<GradeBand> {
    [("A+", 90.0), ("A", 80.0), ("B+", 70.0), ("B", 60.0), ("C", 50.0), ("D", 40.0)]
        .into_iter()
        .map(|(label, min_pct)| GradeBand { min_pct, label: label.to_string() })
        .collect()
}

/// Parses `90:A+,80:A,...` into sorted (highest first) bands. Invalid entries are skipped.
pub fn decode_grade_bands(raw: &str) -> Vec<GradeBand> {
    let mut out: Vec<GradeBand> = Vec::new();
    for part in raw.split(',') {
        let Some((min, label)) = part.split_once(':') else { continue };
        let Ok(min_pct) = min.trim().parse::<f64>() else { continue };
        let label = label.trim();
        if !(0.0..=100.0).contains(&min_pct) || label.is_empty() || label.chars().count() > 8 {
            continue;
        }
        if out.iter().any(|b| b.label.eq_ignore_ascii_case(label)) {
            continue;
        }
        out.push(GradeBand { min_pct, label: label.to_string() });
    }
    out.sort_by(|a, b| b.min_pct.total_cmp(&a.min_pct));
    out
}

pub fn encode_grade_bands(bands: &[GradeBand]) -> String {
    bands
        .iter()
        .map(|b| format!("{}:{}", b.min_pct, b.label))
        .collect::<Vec<_>>()
        .join(",")
}

/// Letter grade for a percentage; below every band is `F`.
pub fn grade_for_pct(bands: &[GradeBand], pct: f64) -> String {
    bands
        .iter()
        .find(|b| pct + 1e-9 >= b.min_pct)
        .map(|b| b.label.clone())
        .unwrap_or_else(|| "F".to_string())
}

/// A semester profile: settings shared by every batch of one semester, plus a
/// shared subject catalog.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Profile {
    pub id: i64,
    pub name: String,
    pub grade_bands: Vec<GradeBand>,
    pub co_target: f64,
    /// Minimum percentage of the theory component to pass (None = no check).
    pub theory_pass: Option<f64>,
    /// Minimum percentage of the practical component to pass (None = no check).
    pub practical_pass: Option<f64>,
}

impl Profile {
    pub fn grade_for(&self, pct: f64) -> String {
        grade_for_pct(&self.grade_bands, pct)
    }
}


impl Subject {
    pub fn label(&self) -> String {
        subject_label(&self.name, &self.code)
    }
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
    /// Section label (from the batch's roll ranges), if any.
    pub section: String,
    /// Project group number and title for group subjects, if any.
    pub group_number: String,
    pub project_title: String,
    /// Subject and theory/practical type of the assessment.
    pub subject: String,
    pub subject_code: String,
    pub exam_type: ExamType,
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
    /// Exam schedule: date (`YYYY-MM-DD`) and time window (`HH:MM`), all optional.
    pub exam_date: String,
    pub exam_from: String,
    pub exam_to: String,
    /// Sections this exam covers (ids of `sections`); empty = every section.
    pub section_ids: Vec<i64>,
    /// Subject this exam belongs to, e.g. "Data Structures".
    pub subject: String,
    /// Code of the subject (e.g. "DS201") and its id, when set.
    pub subject_code: String,
    pub subject_id: Option<i64>,
    pub exam_type: ExamType,
}

/// Parses a comma-separated list of ids (used for the exam's section selection).
pub fn decode_ids(raw: &str) -> Vec<i64> {
    let mut out = Vec::new();
    for part in raw.split(',') {
        if let Ok(id) = part.trim().parse::<i64>() {
            if id > 0 && !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}

pub fn encode_ids(ids: &[i64]) -> String {
    ids.iter().map(|id| id.to_string()).collect::<Vec<_>>().join(",")
}

impl BatchInfo {
    pub fn subject_label(&self) -> String {
        subject_label(&self.subject, &self.subject_code)
    }

    pub fn subject_short(&self) -> String {
        if self.subject_code.trim().is_empty() {
            self.subject.trim().to_string()
        } else {
            self.subject_code.trim().to_string()
        }
    }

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
