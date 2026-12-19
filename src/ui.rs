use crate::app::{App, AttainMode, Grid, GridHit, Modal, Screen, SortDir, SortField, SortOrder, ABSENT};
use crate::db;
use ratatui::layout::{Alignment, Constraint, Flex, Layout, Margin, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Cell, Clear, List, ListItem, ListState, Padding, Paragraph, Row, Scrollbar,
    ScrollbarOrientation, ScrollbarState, Table, Wrap,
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
mod student;
#[cfg(test)]
mod tests;

pub use common::{init_ui, is_light, set_light};
pub use render::draw;
