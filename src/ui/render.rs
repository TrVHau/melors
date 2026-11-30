use std::cmp::min;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::Local;
use ratatui::layout::{Alignment, Constraint, Direction, Flex, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph};

use crate::app::App;

use super::state::{
    ActiveTab, InputMode, PlaylistModalMode, SortMode, UiState, UiTheme, VisualizerMode,
};

mod chrome;
mod lists;
mod playback;
mod playlists;
mod theme;
mod visualizer;

use chrome::ModalSpec;
