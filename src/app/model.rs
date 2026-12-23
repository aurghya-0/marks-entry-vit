use crate::db;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use ratatui::layout::Rect;
use std::collections::{HashMap, HashSet};
use super::analysis::SectionResultRow;
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Screen {
    #[default]
    Menu,
    Setup,
    Entry,
    List,
    Batch,
    View,
    Consolidated,
    Attainment,
    Query,
    Student,
    Stats,
}

/// Where the Statistics screen gets its numbers from.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum StatsSource {
    #[default]
    Assessment,
    Consolidated,
}

pub enum Action {
    Quit,
    Delete(i64),
    DeleteGroup(i64),
    DeleteSection { group_id: i64, batch_name: String, id: i64 },
    DeleteProjectGroup { group_id: i64, batch_name: String, number: String },
    DeleteSubject { group_id: i64, batch_name: String, id: i64 },
    DeleteStudent { group_id: i64, batch_name: String, roll: String },
    ApplyExamDetails {
        batch_id: i64,
        group_id: i64,
        return_to: Screen,
        name: String,
        subject: String,
        exam_type: db::ExamType,
        date: String,
        from: String,
        to: String,
        section_ids: Vec<i64>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Csv,
    Typst,
    Json,
    Xlsx,
}

impl ExportFormat {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "csv" => Some(ExportFormat::Csv),
            "typ" | "typst" | "pdf" => Some(ExportFormat::Typst),
            "json" => Some(ExportFormat::Json),
            "xlsx" | "excel" | "xls" => Some(ExportFormat::Xlsx),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ExportFormat::Csv => "csv",
            ExportFormat::Typst => "typst",
            ExportFormat::Json => "json",
            ExportFormat::Xlsx => "xlsx",
        }
    }
}

#[derive(Clone, Debug)]
pub enum ExportAction {
    GroupMarks { group_id: i64, format: ExportFormat },
    Assessment { id: i64, order: Option<Vec<usize>>, format: ExportFormat },
    Consolidated { group_id: i64, format: ExportFormat },
    CombinedCo { group_id: i64, format: ExportFormat },
    CurrentCo { format: ExportFormat },
    Query { format: ExportFormat },
    StudentTypst,
    AllMarksheets { id: i64 },
    SectionResults { group_id: i64, format: ExportFormat },
    Ff876Form(i64),
}

#[derive(Clone, Debug)]
pub struct ExportItem {
    pub label: &'static str,
    pub desc: &'static str,
    pub action: ExportAction,
}

pub enum Modal {
    Message(String),
    Confirm(String, Action),
    ExportMenu { title: String, items: Vec<ExportItem>, sel: usize },
    PassInput(String, Option<String>),
    MaxMarks { target_id: Option<i64>, fields: Vec<String>, focus: usize, error: Option<String> },
    CoMap { fields: Vec<String>, focus: usize, error: Option<String> },
    CoTargetInput(String, Option<String>),
    ImportInput(i64, String, Option<String>),
    ImportGroupInput(i64, String, Option<String>),
    AddAssessment {
        group_id: i64,
        default_students: usize,
        has_roster: bool,
        fields: [String; 8],
        focus: usize,
        error: Option<String>,
    },
    ExamSettings(Box<ExamSettingsState>),
    SectionList {
        group_id: i64,
        batch_name: String,
        sections: Vec<db::Section>,
        counts: Vec<usize>,
        overlaps: Vec<usize>,
        sel: usize,
    },
    SectionInput {
        group_id: i64,
        batch_name: String,
        edit_id: Option<i64>,
        fields: [String; 3],
        focus: usize,
        error: Option<String>,
    },
    SubjectList {
        group_id: i64,
        batch_name: String,
        subjects: Vec<db::Subject>,
        sel: usize,
    },
    SubjectInput {
        group_id: i64,
        batch_name: String,
        edit_id: Option<i64>,
        fields: [String; 2],
        focus: usize,
        error: Option<String>,
    },
    ProjectGroupList {
        group_id: i64,
        batch_name: String,
        groups: Vec<db::ProjectGroup>,
        sel: usize,
    },
    ProjectGroupInput {
        group_id: i64,
        batch_name: String,
        edit_number: Option<String>,
        fields: [String; 2],
        focus: usize,
        error: Option<String>,
    },
    GroupAssign {
        group_id: i64,
        batch_name: String,
        group_number: String,
        students: Vec<db::StudentInfo>,
        current: HashMap<String, String>,
        marked: HashSet<String>,
        sel: usize,
        filter: String,
        filtering: bool,
    },
    GroupMark {
        group_number: String,
        question: usize,
        value: String,
        error: Option<String>,
    },
    FillColumn {
        question: usize,
        value: String,
        error: Option<String>,
    },
    ManageMenu {
        group_id: i64,
        batch_name: String,
        sel: usize,
    },
    CommandPalette {
        input: String,
        sel: usize,
        commands: Vec<PaletteCommand>,
        filtered: Vec<usize>,
    },
    StudentList {
        group_id: i64,
        batch_name: String,
        students: Vec<db::StudentInfo>,
        sel: usize,
        filter: String,
        filtering: bool,
    },
    StudentInput {
        group_id: i64,
        batch_name: String,
        edit_roll: Option<String>,
        fields: [String; 3],
        focus: usize,
        error: Option<String>,
    },
    AckForm {
        group_id: i64,
        batch_name: String,
        fields: [String; 6],
        focus: usize,
        error: Option<String>,
    },
    AckIdChoice {
        group_id: i64,
        batch_name: String,
        meta: db::AckFormMeta,
        sel: usize,
    },
    Ff876Identifiers {
        group_id: i64,
        batch_name: String,
        meta: db::AckFormMeta,
        options: db::Ff876IdentifierOptions,
        focus: usize,
    },
    Ff876Preview {
        group_id: i64,
        batch_name: String,
        meta: db::AckFormMeta,
    },
    ProfileList {
        group_id: i64,
        batch_name: String,
        profiles: Vec<db::Profile>,
        active_id: i64,
        sel: usize,
    },
    ProfileInput {
        group_id: i64,
        batch_name: String,
        edit_id: Option<i64>,
        fields: [String; 5],
        focus: usize,
        error: Option<String>,
    },
    SectionResults {
        group_id: i64,
        batch_name: String,
        rows: Vec<SectionResultRow>,
        sel: usize,
    },
    Help {
        scroll: usize,
    },
}

/// A clickable region recorded while drawing a screen or modal.
#[derive(Clone, Debug)]
pub struct HitArea {
    pub rect: Rect,
    pub target: HitTarget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitTarget {
    Menu(usize),
    SidebarNav(usize),
    BatchRow(usize),
    BatchHubRow(usize),
    QueryRow(usize),
    ConsolidatedRow(usize),
    AttainmentRow(usize),
    ModalRow(usize),
}

pub struct Setup {
    pub fields: [String; 6],
    pub focus: usize,
    pub error: Option<String>,
}

/// Inline editor for an assessment's metadata on the assessment screen.
#[derive(Clone, Debug, Default)]
pub struct DetailsEdit {
    pub fields: [String; 7],
    pub focus: usize,
    pub error: Option<String>,
    pub subjects: Vec<db::Subject>,
}

/// Tabs of the unified exam settings panel: max marks, weight, pass, CO map.
#[derive(Clone, Debug, Default)]
pub struct ExamSettingsState {
    pub tab: usize,
    pub max_fields: Vec<String>,
    pub co_fields: Vec<String>,
    pub weight: String,
    pub pass: String,
    pub focus: usize,
    pub error: Option<String>,
}

/// One searchable entry in the command palette; running it replays `keys`.
#[derive(Clone, Debug)]
pub struct PaletteCommand {
    pub label: String,
    pub hint: String,
    pub keys: Vec<(KeyCode, KeyModifiers)>,
}

#[derive(Clone, Debug)]
pub enum UndoOp {
    Cell { row: usize, col: usize, prev: String },
    Absent { row: usize, prev_marks: Vec<String>, was_absent: bool },
    InsertRow { at: usize },
    DeleteRow { at: usize, row_data: Vec<String>, was_absent: bool },
    Paste { changes: Vec<(usize, usize, String)> },
}

/// What an absent student shows in every marks cell.
pub const ABSENT: &str = "A";
