pub mod theory;

use std::fmt;

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::prompt_loader::PromptKey;
use crate::tracks::theory::TheoryState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    Theory,
}

impl fmt::Display for TrackKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Theory => f.write_str("theory"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "track", rename_all = "snake_case")]
pub enum TrackData {
    Theory(TheoryState),
}

impl TrackData {
    pub fn new(kind: TrackKind) -> Self {
        match kind {
            TrackKind::Theory => Self::Theory(TheoryState::new_probe()),
        }
    }

    pub fn kind(&self) -> TrackKind {
        match self {
            Self::Theory(_) => TrackKind::Theory,
        }
    }

    pub fn phase_display(&self) -> String {
        match self {
            Self::Theory(t) => t.phase.to_string(),
        }
    }

    pub fn phase_machine_name(&self) -> &'static str {
        match self {
            Self::Theory(t) => t.phase.machine_name(),
        }
    }

    pub fn directive_prompt_key(&self, is_review: bool) -> PromptKey {
        match self {
            Self::Theory(t) => t.directive_prompt_key(is_review),
        }
    }

    pub fn format_progress_lines(&self, is_review: bool) -> Vec<String> {
        match self {
            Self::Theory(t) => t.format_progress_lines(is_review),
        }
    }

    pub fn as_theory(&self) -> &TheoryState {
        match self {
            Self::Theory(t) => t,
        }
    }

    pub fn as_theory_mut(&mut self) -> &mut TheoryState {
        match self {
            Self::Theory(t) => t,
        }
    }
}
