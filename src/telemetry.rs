use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use serde::Serialize;

use crate::review::ReviewState;
use crate::session::{CompletedSession, Session};
use crate::tracks::theory::{PremiseKind, SliceStatus};
use crate::util::{format_utc_iso8601, now_unix_secs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
#[value(rename_all = "snake_case")]
pub enum AbortReason {
    #[value(alias = "too-hard")]
    TooHard,
    #[value(alias = "too-slow")]
    TooSlow,
    #[value(alias = "prereq-too-large")]
    PrereqTooLarge,
    #[value(alias = "already-knew")]
    AlreadyKnew,
    Forgotten,
    Other,
}

#[derive(Debug, Clone, Copy)]
pub struct Transition<'a> {
    pub cmd: &'a str,
    pub from_phase: &'a str,
    pub to_phase: &'a str,
    pub elapsed_sec: u64,
}

#[derive(Debug, Clone)]
pub struct Telemetry {
    enabled: bool,
    events_path: PathBuf,
}

#[derive(Debug, Serialize)]
struct TransitionEvent<'a> {
    event: &'static str,
    ts: String,
    session_id: &'a str,
    parent_id: Option<&'a str>,
    track: String,
    cmd: &'a str,
    from_phase: &'a str,
    to_phase: &'a str,
    elapsed_sec: u64,
}

#[derive(Debug, Serialize)]
struct VerifySlotSummary {
    kind: PremiseKind,
    passed: bool,
    first_pass: bool,
    attempts: u8,
}

#[derive(Debug, Serialize)]
struct SessionSummaryEvent<'a> {
    event: &'static str,
    ts: String,
    session_id: &'a str,
    parent_id: Option<&'a str>,
    track: String,
    outcome: &'static str,
    abort_reason: Option<AbortReason>,
    aborted_at_phase: Option<&'a str>,
    total_duration_sec: u64,
    init_level: String,
    final_level: String,
    slices_planned: usize,
    slices_completed: usize,
    slices_pruned: usize,
    replan_count: u32,
    verify_slots: Vec<VerifySlotSummary>,
    sound_first_pass: usize,
    sound_total: usize,
    flawed_first_pass: usize,
    flawed_total: usize,
    dissonance_from_b: u32,
    dissonance_from_c: u32,
    dissonance_from_e: u32,
    max_dissonance_fail_count: u8,
    subsession_count: u32,
    sealed_count: u32,
    pause_count: u32,
}

#[derive(Debug, Serialize)]
struct ReviewSummaryEvent<'a> {
    event: &'static str,
    ts: String,
    session_id: &'a str,
    source_session_id: &'a str,
    outcome: &'a str,
    stability_before: f64,
    stability_after: f64,
    difficulty_before: f64,
    difficulty_after: f64,
    retrievability_at_review: f64,
    elapsed_days: f64,
    duration_sec: u64,
}

#[derive(Debug, Serialize)]
struct CliErrorEvent<'a> {
    event: &'static str,
    ts: String,
    session_id: Option<&'a str>,
    cmd: &'a str,
    current_phase: Option<&'a str>,
    error_code: &'a str,
}

impl Telemetry {
    pub fn new(data_dir: &Path, cli_disable: bool) -> Self {
        let env_disabled = std::env::var("ELENCHUS_NO_TELEMETRY")
            .is_ok_and(|v| matches!(v.as_str(), "1" | "true" | "TRUE" | "yes"));
        Self {
            enabled: !(cli_disable || env_disabled),
            events_path: data_dir.join("telemetry").join("events.jsonl"),
        }
    }

    pub fn record_transition(&self, session: &Session, transition: Transition<'_>) {
        if !self.enabled {
            return;
        }
        let evt = TransitionEvent {
            event: "transition",
            ts: format_utc_iso8601(now_unix_secs()),
            session_id: &session.id,
            parent_id: session.parent_id.as_deref(),
            track: session.track.to_string(),
            cmd: transition.cmd,
            from_phase: transition.from_phase,
            to_phase: transition.to_phase,
            elapsed_sec: transition.elapsed_sec,
        };
        self.append_json(&evt);
    }

    pub fn record_summary(
        &self,
        session: &Session,
        outcome: &'static str,
        abort_reason: Option<AbortReason>,
        aborted_at_phase: Option<&str>,
    ) {
        if !self.enabled {
            return;
        }
        let theory = session.theory();
        let slices_planned = theory.slices.len();
        let slices_completed = theory
            .slices
            .iter()
            .filter(|s| s.status == SliceStatus::Completed)
            .count();
        let slices_pruned = theory
            .slices
            .iter()
            .filter(|s| s.status == SliceStatus::Pruned)
            .count();

        let verify_slots: Vec<VerifySlotSummary> = theory
            .verify
            .slots
            .iter()
            .map(|s| VerifySlotSummary {
                kind: s.kind,
                passed: s.passed,
                first_pass: s.passed && s.attempts == 1,
                attempts: s.attempts,
            })
            .collect();

        let sound_total = verify_slots
            .iter()
            .filter(|s| s.kind == PremiseKind::Sound)
            .count();
        let sound_first_pass = verify_slots
            .iter()
            .filter(|s| s.kind == PremiseKind::Sound && s.first_pass)
            .count();
        let flawed_total = verify_slots
            .iter()
            .filter(|s| s.kind == PremiseKind::Flawed)
            .count();
        let flawed_first_pass = verify_slots
            .iter()
            .filter(|s| s.kind == PremiseKind::Flawed && s.first_pass)
            .count();

        let evt = SessionSummaryEvent {
            event: "session_summary",
            ts: format_utc_iso8601(now_unix_secs()),
            session_id: &session.id,
            parent_id: session.parent_id.as_deref(),
            track: session.track.to_string(),
            outcome,
            abort_reason,
            aborted_at_phase,
            total_duration_sec: session.total_duration_sec(),
            init_level: theory
                .metrics
                .init_level
                .map_or_else(|| "unknown".to_string(), |l| l.to_string()),
            final_level: theory.cognitive_level.to_string(),
            slices_planned,
            slices_completed,
            slices_pruned,
            replan_count: theory.metrics.replan_count,
            verify_slots,
            sound_first_pass,
            sound_total,
            flawed_first_pass,
            flawed_total,
            dissonance_from_b: theory.metrics.dissonance_from_b,
            dissonance_from_c: theory.metrics.dissonance_from_c,
            dissonance_from_e: theory.metrics.dissonance_from_e,
            max_dissonance_fail_count: theory.metrics.max_dissonance_fail_count,
            subsession_count: session.subsession_count,
            sealed_count: session.sealed_count,
            pause_count: session.pause_count,
        };
        self.append_json(&evt);
    }

    pub fn record_review_summary(
        &self,
        session: &Session,
        completed: &CompletedSession,
        outcome: &str,
        before: &ReviewState,
    ) {
        if !self.enabled {
            return;
        }
        let now = now_unix_secs();
        let status_before = before.status(now);
        let evt = ReviewSummaryEvent {
            event: "review_summary",
            ts: format_utc_iso8601(now),
            session_id: &session.id,
            source_session_id: &completed.id,
            outcome,
            stability_before: before.stability_days,
            stability_after: completed.review.stability_days,
            difficulty_before: before.difficulty,
            difficulty_after: completed.review.difficulty,
            retrievability_at_review: status_before.retrievability,
            elapsed_days: status_before.elapsed_days,
            duration_sec: session.total_duration_sec(),
        };
        self.append_json(&evt);
    }

    pub fn record_error(
        &self,
        session_id: Option<&str>,
        cmd: &str,
        current_phase: Option<&str>,
        error_code: &str,
    ) {
        if !self.enabled {
            return;
        }
        let evt = CliErrorEvent {
            event: "cli_error",
            ts: format_utc_iso8601(now_unix_secs()),
            session_id,
            cmd,
            current_phase,
            error_code,
        };
        self.append_json(&evt);
    }

    fn append_json<T: Serialize>(&self, payload: &T) {
        if let Some(parent) = self.events_path.parent()
            && fs::create_dir_all(parent).is_err()
        {
            return;
        }
        let Ok(line) = serde_json::to_string(payload) else {
            return;
        };
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.events_path)
        {
            let _ = writeln!(file, "{line}");
        }
    }
}
