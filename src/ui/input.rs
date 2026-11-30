use anyhow::Result;
use crossterm::event::{self, KeyCode, KeyEvent, KeyModifiers};

use crate::app::App;

use super::state::{ActiveTab, InputMode, UiState, VisualizerMode};

mod dispatch;
mod modes;
mod normal;
mod selection;
pub(super) mod text;
