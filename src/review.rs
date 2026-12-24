use std::fmt;

use serde::{Deserialize, Serialize};

use crate::util::format_utc_iso8601;

pub const TARGET_RETENTION: f64 = 0.85;
pub const MIN_STABILITY: f64 = 0.5;
pub const MAX_STABILITY: f64 = 3650.0;
pub const MIN_DIFFICULTY: f64 = 1.0;
pub const MAX_DIFFICULTY: f64 = 10.0;
const SECS_PER_DAY: f64 = 86_400.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewOutcome {
    Clean,
    Hard,
    Lapse,
}

impl fmt::Display for ReviewOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Clean => f.write_str("clean"),
            Self::Hard => f.write_str("hard"),
            Self::Lapse => f.write_str("lapse"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReviewStatus {
    pub retrievability: f64,
    pub elapsed_days: f64,
    pub due_in_days: f64,
    pub is_due: bool,
    pub retired: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewTarget {
    pub session_id: String,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tested_scenarios: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReviewState {
    pub stability_days: f64,
    pub difficulty: f64,
    pub last_reviewed_at: String,
    pub last_reviewed_at_unix: u64,
    pub reps: u32,
    pub lapses: u32,
    pub retired: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tested_scenarios: Vec<String>,
}

impl ReviewState {
    pub fn from_initial_session(
        completed_at_unix: u64,
        dissonance_total: u32,
        dissonance_from_c: u32,
        any_hard: bool,
        tested_scenarios: Vec<String>,
    ) -> Self {
        let (stability_days, difficulty) = if dissonance_from_c > 0 || dissonance_total >= 2 {
            (0.7, 7.0)
        } else if dissonance_total == 1 || any_hard {
            (1.2, 5.5)
        } else {
            (2.0, 4.0)
        };

        Self {
            stability_days,
            difficulty,
            last_reviewed_at: format_utc_iso8601(completed_at_unix),
            last_reviewed_at_unix: completed_at_unix,
            reps: 0,
            lapses: 0,
            retired: false,
            tested_scenarios,
        }
    }

    pub fn retrievability(&self, now_unix: u64) -> f64 {
        let elapsed_days = elapsed_days_since(self.last_reviewed_at_unix, now_unix);
        let s = self.stability_days.max(MIN_STABILITY);
        1.0 / (1.0 + elapsed_days / (9.0 * s))
    }

    pub fn due_interval_days(&self) -> f64 {
        let s = self.stability_days.max(MIN_STABILITY);
        9.0 * s * (1.0 / TARGET_RETENTION - 1.0)
    }

    pub fn status(&self, now_unix: u64) -> ReviewStatus {
        let elapsed_days = elapsed_days_since(self.last_reviewed_at_unix, now_unix);
        let retrievability = self.retrievability(now_unix);
        let due_in_days = self.due_interval_days() - elapsed_days;
        let is_due = !self.retired && retrievability <= TARGET_RETENTION;
        ReviewStatus {
            retrievability,
            elapsed_days,
            due_in_days,
            is_due,
            retired: self.retired,
        }
    }

    pub fn record_review(&mut self, outcome: ReviewOutcome, now_unix: u64) {
        let r = self.retrievability(now_unix);
        let s = self.stability_days.max(MIN_STABILITY);
        let d = self.difficulty.clamp(MIN_DIFFICULTY, MAX_DIFFICULTY);
        let ease = (11.0 - d) / 6.0;
        let spacing_factor = ((1.0 - r).max(0.0) / (1.0 - TARGET_RETENTION)).powf(0.8);
        let damp = s.powf(-0.15);
        let base_inc = 1.5 * ease * spacing_factor * damp;

        match outcome {
            ReviewOutcome::Clean => {
                self.stability_days =
                    round2((s * (1.0 + base_inc)).clamp(MIN_STABILITY, MAX_STABILITY));
                self.difficulty = round2((d - 0.3).clamp(MIN_DIFFICULTY, MAX_DIFFICULTY));
                self.reps += 1;
            }
            ReviewOutcome::Hard => {
                self.stability_days =
                    round2((s * (1.0 + 0.35 * base_inc)).clamp(MIN_STABILITY, MAX_STABILITY));
                self.difficulty = round2((d + 0.4).clamp(MIN_DIFFICULTY, MAX_DIFFICULTY));
                self.reps += 1;
            }
            ReviewOutcome::Lapse => {
                let cap = (s * 0.5).max(MIN_STABILITY);
                let collapsed = (0.7 * s.powf(0.25) * ease).clamp(MIN_STABILITY, cap);
                self.stability_days = round2(collapsed);
                self.difficulty = round2((d + 1.5).clamp(MIN_DIFFICULTY, MAX_DIFFICULTY));
                self.lapses += 1;
            }
        }

        self.last_reviewed_at_unix = now_unix;
        self.last_reviewed_at = format_utc_iso8601(now_unix);
    }

    pub fn add_scenario(&mut self, scenario: &str) {
        let cleaned = scenario.trim();
        if !cleaned.is_empty() && !self.tested_scenarios.iter().any(|s| s == cleaned) {
            self.tested_scenarios.push(cleaned.to_string());
        }
    }
}

fn elapsed_days_since(from_unix: u64, now_unix: u64) -> f64 {
    let elapsed_secs = now_unix.saturating_sub(from_unix);
    let whole_days = u32::try_from(elapsed_secs / 86_400).unwrap_or(u32::MAX);
    let rem_secs = u32::try_from(elapsed_secs % 86_400).unwrap_or(0);
    f64::from(whole_days) + f64::from(rem_secs) / SECS_PER_DAY
}

pub fn format_days(days: f64) -> String {
    let abs = days.abs();
    if abs < 1.0 {
        let hours = (abs * 24.0).round().max(1.0);
        format!("{hours:.0}h")
    } else if abs < 10.0 {
        format!("{abs:.1}d")
    } else {
        format!("{:.0}d", abs.round())
    }
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 86_400;

    #[test]
    fn initial_stability_reflects_learning_difficulty() {
        let clean = ReviewState::from_initial_session(1_000, 0, 0, false, vec![]);
        let mid = ReviewState::from_initial_session(1_000, 1, 0, false, vec![]);
        let hard_pass = ReviewState::from_initial_session(1_000, 0, 0, true, vec![]);
        let rough = ReviewState::from_initial_session(1_000, 1, 1, false, vec![]);

        assert!(clean.stability_days > mid.stability_days);
        assert!((mid.stability_days - hard_pass.stability_days).abs() < f64::EPSILON);
        assert!(mid.stability_days > rough.stability_days);
        assert!(clean.difficulty < rough.difficulty);
    }

    #[test]
    fn overdue_clean_pass_earns_larger_bonus_than_early_pass() {
        let t0 = 1_700_000_000;
        let mut early = ReviewState::from_initial_session(t0, 0, 0, false, vec![]);
        let mut on_time = early.clone();
        let mut overdue = early.clone();

        early.record_review(ReviewOutcome::Clean, t0 + DAY / 4);
        on_time.record_review(ReviewOutcome::Clean, t0 + 4 * DAY);
        overdue.record_review(ReviewOutcome::Clean, t0 + 20 * DAY);

        assert!(early.stability_days < on_time.stability_days);
        assert!(on_time.stability_days < overdue.stability_days);
        assert!(early.stability_days < 2.5);
        assert!(overdue.stability_days > 8.0);
    }

    #[test]
    fn hard_and_lapse_adjust_stability_and_difficulty() {
        let t0 = 1_700_000_000;
        let mut hard = ReviewState::from_initial_session(t0, 0, 0, false, vec![]);
        let mut clean = hard.clone();
        let mut lapse = hard.clone();

        let t1 = t0 + 4 * DAY;
        clean.record_review(ReviewOutcome::Clean, t1);
        hard.record_review(ReviewOutcome::Hard, t1);
        lapse.record_review(ReviewOutcome::Lapse, t1);

        assert!(hard.stability_days > 2.0 && hard.stability_days < clean.stability_days);
        assert!(hard.difficulty > clean.difficulty);
        assert!(lapse.stability_days < 2.0);
        assert!(lapse.difficulty > hard.difficulty);
        assert_eq!(lapse.lapses, 1);
        assert_eq!(lapse.reps, 0);
    }

    #[test]
    fn retired_items_are_never_due() {
        let t0 = 1_700_000_000;
        let mut state = ReviewState::from_initial_session(t0, 0, 0, false, vec![]);
        assert!(state.status(t0 + 10 * DAY).is_due);

        state.retired = true;
        assert!(!state.status(t0 + 10 * DAY).is_due);
    }
}
