use crate::app::{
    student_matches, App, AttainMode, ConsolidatedState, DetailsEdit, ExamSettingsState, Grid, GridHit,
    HitArea, HitTarget, Modal, PaletteCommand, QuerySort, Screen, SortDir, SortField, SortOrder, StatsSource,
    ABSENT,
};
use crate::db;
use ratatui::layout::{Alignment, Constraint, Flex, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Bar, BarChart, BarGroup, Block, BorderType, Borders, Cell, Gauge, List, ListItem,
    ListState, Padding, Paragraph, Row, Scrollbar, ScrollbarOrientation, ScrollbarState, Table,
    Wrap,
};
use ratatui::Frame;

use common::*;

mod attainment;
mod batch;
mod common;
mod grid;
mod list;
mod menu;
mod modals;
mod render;
mod stats;
mod student;
#[cfg(test)]
mod tests;

pub use common::{current_theme, init_ui, next_theme, Theme};
pub use render::draw;
