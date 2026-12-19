use crate::db;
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
    Delete(i64),
    DeleteGroup(i64),
}

#[derive(Clone, Debug)]
pub enum ExportAction {
    GroupMarks { group_id: i64, typst: bool },
    Assessment { id: i64, order: Option<Vec<usize>>, typst: bool },
    Consolidated { group_id: i64, typst: bool },
    CombinedCo { group_id: i64, typst: bool },
    CurrentCo { typst: bool },
    Query { typst: bool },
    StudentTypst,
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
        fields: [String; 5],
        focus: usize,
        error: Option<String>,
    },
    WeightInput(i64, String, Option<String>),
    RenameAssessment(i64, String, Option<String>),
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
}

pub struct Setup {
    pub fields: [String; 6],
    pub focus: usize,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub enum UndoOp {
    Cell { row: usize, col: usize, prev: String },
    Absent { row: usize, prev_marks: Vec<String>, was_absent: bool },
    InsertRow { at: usize },
    DeleteRow { at: usize, row_data: Vec<String>, was_absent: bool },
}

/// What an absent student shows in every marks cell.
pub const ABSENT: &str = "A";
