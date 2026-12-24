use std::fmt;

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::error::ElenchusError;
use crate::prompt_loader::{PromptKey, PromptLoader};
use crate::review::ReviewOutcome;
use crate::util::{rand_u64, shuffle};

pub const MAX_SLICES: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Probe,
    Guide,
    Verify,
    Dissonance,
    Consolidate,
    Finished,
}

impl fmt::Display for Phase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Probe => "Probe (A)",
            Self::Guide => "Guide (B)",
            Self::Verify => "Verify (C)",
            Self::Dissonance => "Dissonance (D)",
            Self::Consolidate => "Consolidate (E)",
            Self::Finished => "Finished",
        };
        f.write_str(s)
    }
}

impl Phase {
    pub fn machine_name(self) -> &'static str {
        match self {
            Self::Probe => "probe",
            Self::Guide => "guide",
            Self::Verify => "verify",
            Self::Dissonance => "dissonance",
            Self::Consolidate => "consolidate",
            Self::Finished => "finished",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum CognitiveLevel {
    #[value(skip)]
    Unknown,
    Low,
    Medium,
    High,
}

impl fmt::Display for CognitiveLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Unknown => "unknown",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SliceStatus {
    Pending,
    Completed,
    Pruned,
}

impl fmt::Display for SliceStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Pending => "pending",
            Self::Completed => "completed",
            Self::Pruned => "pruned",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slice {
    pub id: u32,
    pub title: String,
    pub status: SliceStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PremiseKind {
    Sound,
    Flawed,
}

impl fmt::Display for PremiseKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sound => f.write_str("Sound (valid premise — verify/derive why it holds)"),
            Self::Flawed => f.write_str("Flawed (hidden flaw/paradox — uncover where it breaks)"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifyAttempt<'a> {
    Pass {
        scenario: Option<&'a str>,
        hard: bool,
    },
    Fail {
        reason: Option<&'a str>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifySlot {
    pub kind: PremiseKind,
    pub passed: bool,
    pub attempts: u8,
    #[serde(default)]
    pub hard: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct VerifyProgress {
    pub target: u8,
    pub slots: Vec<VerifySlot>,
}

impl VerifyProgress {
    pub fn generate(target: u8) -> Result<Self, ElenchusError> {
        if !(1..=3).contains(&target) {
            return Err(ElenchusError::InvalidVerifyCount { count: target });
        }
        let mut kinds = match target {
            1 => {
                if rand_u64().is_multiple_of(2) {
                    vec![PremiseKind::Sound]
                } else {
                    vec![PremiseKind::Flawed]
                }
            }
            2 => vec![PremiseKind::Sound, PremiseKind::Flawed],
            3 => {
                if rand_u64().is_multiple_of(2) {
                    vec![PremiseKind::Sound, PremiseKind::Sound, PremiseKind::Flawed]
                } else {
                    vec![PremiseKind::Sound, PremiseKind::Flawed, PremiseKind::Flawed]
                }
            }
            _ => unreachable!(),
        };
        shuffle(&mut kinds);
        let slots = kinds
            .into_iter()
            .map(|kind| VerifySlot {
                kind,
                passed: false,
                attempts: 0,
                hard: false,
                scenario: None,
            })
            .collect();
        Ok(Self { target, slots })
    }

    pub fn passed_count(&self) -> u8 {
        u8::try_from(self.slots.iter().filter(|s| s.passed).count()).unwrap_or(u8::MAX)
    }

    pub fn current_slot_index(&self) -> Option<usize> {
        self.slots.iter().position(|s| !s.passed)
    }

    pub fn current_slot(&self) -> Option<&VerifySlot> {
        self.slots.iter().find(|s| !s.passed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReturnPhase {
    Guide,
    Verify,
    Consolidate,
}

impl ReturnPhase {
    pub fn into_phase(self) -> Phase {
        match self {
            Self::Guide => Phase::Guide,
            Self::Verify => Phase::Verify,
            Self::Consolidate => Phase::Consolidate,
        }
    }
}

impl fmt::Display for ReturnPhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.into_phase().fmt(f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DissonanceContext {
    pub return_to: ReturnPhase,
    pub reason: String,
    pub fail_count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TheoryMetrics {
    pub init_level: Option<CognitiveLevel>,
    pub replan_count: u32,
    pub dissonance_from_b: u32,
    pub dissonance_from_c: u32,
    pub dissonance_from_e: u32,
    pub max_dissonance_fail_count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TheoryState {
    pub phase: Phase,
    pub cognitive_level: CognitiveLevel,
    pub slices: Vec<Slice>,
    pub misconceptions: Vec<String>,
    pub verify: VerifyProgress,
    pub dissonance: Option<DissonanceContext>,
    #[serde(default)]
    pub metrics: TheoryMetrics,
}

impl TheoryState {
    pub(crate) fn new_probe() -> Self {
        Self {
            phase: Phase::Probe,
            cognitive_level: CognitiveLevel::Unknown,
            slices: Vec::new(),
            misconceptions: Vec::new(),
            verify: VerifyProgress::default(),
            dissonance: None,
            metrics: TheoryMetrics::default(),
        }
    }

    /// Standalone cold State C verification session for DSR spaced review.
    pub(crate) fn new_verify_standalone(
        target: u8,
        level: CognitiveLevel,
        slices: Vec<Slice>,
        misconceptions: Vec<String>,
    ) -> Result<Self, ElenchusError> {
        let verify = VerifyProgress::generate(target)?;
        let cognitive_level = match level {
            CognitiveLevel::Unknown => CognitiveLevel::Medium,
            CognitiveLevel::Low | CognitiveLevel::Medium | CognitiveLevel::High => level,
        };
        Ok(Self {
            phase: Phase::Verify,
            cognitive_level,
            slices,
            misconceptions,
            verify,
            dissonance: None,
            metrics: TheoryMetrics {
                init_level: Some(cognitive_level),
                ..TheoryMetrics::default()
            },
        })
    }

    pub fn allowed_commands(&self, is_review: bool) -> Vec<&'static str> {
        if is_review {
            return match self.phase {
                Phase::Verify => vec!["verify", "pause", "abort", "status"],
                Phase::Dissonance => vec!["fail", "resolve", "pause", "abort", "status"],
                Phase::Finished => vec!["status"],
                Phase::Probe | Phase::Guide | Phase::Consolidate => vec!["abort", "status"],
            };
        }
        match self.phase {
            Phase::Probe => vec!["anchor", "seal", "subsession", "pause", "abort", "status"],
            Phase::Guide => vec![
                "advance",
                "dissonance",
                "seal",
                "subsession",
                "pause",
                "abort",
                "status",
            ],
            Phase::Verify => vec!["verify", "seal", "subsession", "pause", "abort", "status"],
            Phase::Dissonance => vec![
                "fail",
                "resolve",
                "seal",
                "subsession",
                "pause",
                "abort",
                "status",
            ],
            Phase::Consolidate => vec![
                "finish",
                "dissonance",
                "seal",
                "subsession",
                "pause",
                "abort",
                "status",
            ],
            Phase::Finished => vec!["status"],
        }
    }

    fn require_phase(
        &self,
        cmd: &str,
        expected: &[Phase],
        is_review: bool,
    ) -> Result<(), ElenchusError> {
        if expected.contains(&self.phase) {
            Ok(())
        } else {
            Err(ElenchusError::InvalidPhase {
                cmd: cmd.to_string(),
                phase: self.phase.to_string(),
                allowed: self.allowed_commands(is_review).join(", "),
            })
        }
    }

    pub(crate) fn anchor(
        &mut self,
        level: CognitiveLevel,
        raw_slices: Vec<String>,
    ) -> Result<(), ElenchusError> {
        self.require_phase("anchor", &[Phase::Probe], false)?;
        let cleaned: Vec<String> = raw_slices
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if cleaned.is_empty() {
            return Err(ElenchusError::EmptySlices);
        }
        if cleaned.len() > MAX_SLICES {
            return Err(ElenchusError::TooManySlices {
                count: cleaned.len(),
                max: MAX_SLICES,
            });
        }

        self.cognitive_level = level;
        if self.metrics.init_level.is_none() {
            self.metrics.init_level = Some(level);
        }
        self.slices = cleaned
            .into_iter()
            .zip(1u32..)
            .map(|(title, id)| Slice {
                id,
                title,
                status: SliceStatus::Pending,
            })
            .collect();
        self.phase = Phase::Guide;
        Ok(())
    }

    fn validate_replan(
        &self,
        complete_ids: &[u32],
        prune_ids: &[u32],
        replan_slices: Option<Vec<String>>,
    ) -> Result<Option<Vec<String>>, ElenchusError> {
        let Some(new_titles) = replan_slices else {
            return Ok(None);
        };
        let cleaned: Vec<String> = new_titles
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if cleaned.is_empty() {
            return Err(ElenchusError::EmptySlices);
        }
        let settled_after = self
            .slices
            .iter()
            .filter(|s| {
                s.status != SliceStatus::Pending
                    || complete_ids.contains(&s.id)
                    || prune_ids.contains(&s.id)
            })
            .count();
        if settled_after + cleaned.len() > MAX_SLICES {
            return Err(ElenchusError::TooManySlices {
                count: settled_after + cleaned.len(),
                max: MAX_SLICES,
            });
        }
        Ok(Some(cleaned))
    }

    fn validate_verify_readiness(
        &self,
        complete_ids: &[u32],
        prune_ids: &[u32],
        has_replan: bool,
    ) -> Result<(), ElenchusError> {
        if has_replan {
            return Err(ElenchusError::PendingSlicesRemain {
                remaining: 1,
                ids: "newly replanned slices".to_string(),
            });
        }
        let remaining: Vec<u32> = self
            .slices
            .iter()
            .filter(|s| {
                s.status == SliceStatus::Pending
                    && !complete_ids.contains(&s.id)
                    && !prune_ids.contains(&s.id)
            })
            .map(|s| s.id)
            .collect();
        if !remaining.is_empty() {
            let ids = remaining
                .iter()
                .map(|id| format!("#{id}"))
                .collect::<Vec<_>>()
                .join(", ");
            return Err(ElenchusError::PendingSlicesRemain {
                remaining: remaining.len(),
                ids,
            });
        }
        Ok(())
    }

    pub(crate) fn advance(
        &mut self,
        complete_ids: &[u32],
        prune_ids: &[u32],
        replan_slices: Option<Vec<String>>,
        verify_count: Option<u8>,
    ) -> Result<(), ElenchusError> {
        self.require_phase("advance", &[Phase::Guide], false)?;
        if complete_ids.is_empty() && prune_ids.is_empty() && replan_slices.is_none() {
            return Err(ElenchusError::EmptyAdvance);
        }
        if let Some(count) = verify_count
            && !(1..=3).contains(&count)
        {
            return Err(ElenchusError::InvalidVerifyCount { count });
        }

        // Validate all target IDs before mutating state so failures remain atomic.
        for &id in complete_ids.iter().chain(prune_ids.iter()) {
            let slice = self
                .slices
                .iter()
                .find(|s| s.id == id)
                .ok_or(ElenchusError::InvalidSliceId { id })?;
            if slice.status != SliceStatus::Pending {
                return Err(ElenchusError::SliceAlreadySettled {
                    id,
                    status: slice.status.to_string(),
                });
            }
        }

        let cleaned_replan = self.validate_replan(complete_ids, prune_ids, replan_slices)?;
        if verify_count.is_some() {
            self.validate_verify_readiness(complete_ids, prune_ids, cleaned_replan.is_some())?;
        }

        for &id in complete_ids {
            if let Some(s) = self.slices.iter_mut().find(|s| s.id == id) {
                s.status = SliceStatus::Completed;
            }
        }
        for &id in prune_ids {
            if let Some(s) = self.slices.iter_mut().find(|s| s.id == id) {
                s.status = SliceStatus::Pruned;
            }
        }

        if let Some(new_titles) = cleaned_replan {
            let max_id = self.slices.iter().map(|s| s.id).max().unwrap_or(0);
            self.slices.retain(|s| s.status != SliceStatus::Pending);
            for (title, id) in new_titles.into_iter().zip((max_id + 1)..) {
                self.slices.push(Slice {
                    id,
                    title,
                    status: SliceStatus::Pending,
                });
            }
            self.metrics.replan_count += 1;
        }

        if !self.slices.iter().any(|s| s.status == SliceStatus::Pending) {
            let target = verify_count.unwrap_or(2);
            self.verify = VerifyProgress::generate(target)?;
            self.phase = Phase::Verify;
        }

        Ok(())
    }

    pub(crate) fn verify(
        &mut self,
        attempt: VerifyAttempt<'_>,
        is_review: bool,
    ) -> Result<bool, ElenchusError> {
        self.require_phase("verify", &[Phase::Verify], is_review)?;
        let idx = self
            .verify
            .current_slot_index()
            .ok_or_else(|| ElenchusError::InvalidPhase {
                cmd: "verify".to_string(),
                phase: self.phase.to_string(),
                allowed: self.allowed_commands(is_review).join(", "),
            })?;

        match attempt {
            VerifyAttempt::Pass { scenario, hard } => {
                let cleaned_scenario = scenario
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .ok_or(ElenchusError::MissingScenario)?;
                self.verify.slots[idx].attempts += 1;
                self.verify.slots[idx].passed = true;
                self.verify.slots[idx].hard = hard;
                self.verify.slots[idx].scenario = Some(cleaned_scenario);
                let all_passed = self.verify.passed_count() >= self.verify.target;
                if all_passed {
                    self.phase = if is_review {
                        Phase::Finished
                    } else {
                        Phase::Consolidate
                    };
                }
                Ok(all_passed)
            }
            VerifyAttempt::Fail { reason } => {
                let reason = reason
                    .map(|r| r.trim().to_string())
                    .filter(|r| !r.is_empty())
                    .ok_or(ElenchusError::MissingFailReason)?;
                self.verify.slots[idx].attempts += 1;
                self.record_misconception(&reason);
                self.metrics.dissonance_from_c += 1;
                self.dissonance = Some(DissonanceContext {
                    return_to: ReturnPhase::Verify,
                    reason,
                    fail_count: 0,
                });
                self.phase = Phase::Dissonance;
                Ok(false)
            }
        }
    }

    pub fn tested_scenarios(&self) -> Vec<String> {
        let mut out = Vec::new();
        for slot in &self.verify.slots {
            if let Some(s) = &slot.scenario {
                let cleaned = s.trim();
                if !cleaned.is_empty() && !out.iter().any(|existing| existing == cleaned) {
                    out.push(cleaned.to_string());
                }
            }
        }
        out
    }

    pub fn any_hard_verify(&self) -> bool {
        self.verify.slots.iter().any(|s| s.hard)
    }

    pub fn had_verify_lapse(&self) -> bool {
        self.metrics.dissonance_from_c > 0
            || self.dissonance.is_some()
            || self
                .verify
                .slots
                .iter()
                .any(|s| (s.passed && s.attempts > 1) || (!s.passed && s.attempts > 0))
    }

    pub fn review_outcome(&self) -> ReviewOutcome {
        if self.had_verify_lapse() {
            ReviewOutcome::Lapse
        } else if self.any_hard_verify() {
            ReviewOutcome::Hard
        } else {
            ReviewOutcome::Clean
        }
    }

    pub(crate) fn enter_dissonance(
        &mut self,
        reason: &str,
        is_review: bool,
    ) -> Result<(), ElenchusError> {
        if self.phase == Phase::Verify {
            return Err(ElenchusError::UseVerifyFailInVerifyPhase);
        }
        self.require_phase("dissonance", &[Phase::Guide, Phase::Consolidate], is_review)?;
        let reason = reason.trim().to_string();
        if reason.is_empty() {
            return Err(ElenchusError::EmptyField { field: "reason" });
        }

        let return_to = match self.phase {
            Phase::Guide => {
                self.metrics.dissonance_from_b += 1;
                ReturnPhase::Guide
            }
            Phase::Consolidate => {
                self.metrics.dissonance_from_e += 1;
                ReturnPhase::Consolidate
            }
            Phase::Probe | Phase::Verify | Phase::Dissonance | Phase::Finished => unreachable!(),
        };

        self.record_misconception(&reason);
        self.dissonance = Some(DissonanceContext {
            return_to,
            reason,
            fail_count: 0,
        });
        self.phase = Phase::Dissonance;
        Ok(())
    }

    pub(crate) fn record_dissonance_fail(&mut self, is_review: bool) -> Result<u8, ElenchusError> {
        self.require_phase("fail", &[Phase::Dissonance], is_review)?;
        let allowed = self.allowed_commands(is_review).join(", ");
        let phase = self.phase.to_string();
        let ctx = self
            .dissonance
            .as_mut()
            .ok_or(ElenchusError::InvalidPhase {
                cmd: "fail".to_string(),
                phase,
                allowed,
            })?;
        ctx.fail_count = ctx.fail_count.saturating_add(1);
        if ctx.fail_count > self.metrics.max_dissonance_fail_count {
            self.metrics.max_dissonance_fail_count = ctx.fail_count;
        }
        Ok(ctx.fail_count)
    }

    pub(crate) fn resolve_dissonance(
        &mut self,
        new_level: Option<CognitiveLevel>,
        is_review: bool,
    ) -> Result<Phase, ElenchusError> {
        self.require_phase("resolve", &[Phase::Dissonance], is_review)?;
        let allowed = self.allowed_commands(is_review).join(", ");
        let phase = self.phase.to_string();
        let ctx = self.dissonance.take().ok_or(ElenchusError::InvalidPhase {
            cmd: "resolve".to_string(),
            phase,
            allowed,
        })?;
        if let Some(level) = new_level {
            self.cognitive_level = level;
        }
        let target = ctx.return_to.into_phase();
        self.phase = target;
        Ok(target)
    }

    pub(crate) fn finish(&mut self) -> Result<(), ElenchusError> {
        self.require_phase("finish", &[Phase::Consolidate], false)?;
        self.phase = Phase::Finished;
        Ok(())
    }

    pub(crate) fn directive_prompt_key(&self) -> PromptKey {
        match self.phase {
            Phase::Probe => PromptKey::TheoryStateA,
            Phase::Guide => PromptKey::TheoryStateB,
            Phase::Verify => PromptKey::TheoryStateC,
            Phase::Dissonance => PromptKey::TheoryStateD,
            Phase::Consolidate => PromptKey::TheoryStateE,
            Phase::Finished => PromptKey::TheoryFinished,
        }
    }

    pub(crate) fn render_directive(
        &self,
        prompts: &PromptLoader,
        include_principles: bool,
    ) -> String {
        let body = prompts.load(self.directive_prompt_key());
        prompts.wrap_directive(&body, include_principles)
    }

    pub(crate) fn format_progress_lines(&self, is_review: bool) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(format!("Phase: {}", self.phase));
        lines.push(format!("Cognitive Level: {}", self.cognitive_level));
        lines.extend(format_slices_lines(&self.slices, true));

        if self.phase == Phase::Verify || self.verify.target > 0 {
            lines.push(format!(
                "Verification: {}/{} passed",
                self.verify.passed_count(),
                self.verify.target
            ));
            if self.phase == Phase::Verify
                && let Some((idx, slot)) = self
                    .verify
                    .current_slot_index()
                    .and_then(|i| self.verify.slots.get(i).map(|s| (i, s)))
            {
                let attempt_note = if slot.attempts > 0 {
                    format!(", prior fails: {}", slot.attempts)
                } else {
                    String::new()
                };
                lines.push(format!(
                    "Current Verify Slot ({}/{}{}): {}",
                    idx + 1,
                    self.verify.target,
                    attempt_note,
                    slot.kind
                ));
            }
        }

        if let Some(d) = &self.dissonance {
            let scaffold = match d.fail_count {
                0 => "Level 0 (Paradox)",
                1 => "Level 1 (Concrete/Analogy)",
                2 => "Level 2 (Decompose + Partial Clue)",
                _ => "Level 2+ (Deadlock/Prerequisite Check)",
            };
            lines.push(format!(
                "Dissonance: return_to={}, fail_count={} [{}], reason=\"{}\"",
                d.return_to, d.fail_count, scaffold, d.reason
            ));
        }

        if !self.misconceptions.is_empty() {
            lines.push(format!(
                "Misconceptions Hit ({}): {}",
                self.misconceptions.len(),
                self.misconceptions.join(" | ")
            ));
        }

        lines.push(format!(
            "Allowed Next Commands: {}",
            self.allowed_commands(is_review).join(", ")
        ));
        lines
    }

    fn record_misconception(&mut self, reason: &str) {
        if !self.misconceptions.iter().any(|m| m == reason) {
            self.misconceptions.push(reason.to_string());
        }
    }
}

pub(crate) fn format_slices_lines(slices: &[Slice], include_pending: bool) -> Vec<String> {
    if slices.is_empty() {
        return Vec::new();
    }
    let completed = slices
        .iter()
        .filter(|s| s.status == SliceStatus::Completed)
        .count();
    let pruned = slices
        .iter()
        .filter(|s| s.status == SliceStatus::Pruned)
        .count();
    let header = if include_pending {
        let pending = slices
            .iter()
            .filter(|s| s.status == SliceStatus::Pending)
            .count();
        format!(
            "Slices ({} total | {completed} completed, {pruned} pruned, {pending} pending):",
            slices.len()
        )
    } else {
        format!(
            "Slices ({} total | {completed} completed, {pruned} pruned):",
            slices.len()
        )
    };
    let mut lines = Vec::with_capacity(slices.len() + 1);
    lines.push(header);
    for slice in slices {
        let mark = match slice.status {
            SliceStatus::Pending => "[ ]",
            SliceStatus::Completed => "[x]",
            SliceStatus::Pruned => "[~]",
        };
        lines.push(format!(
            "  {mark} #{}: {} ({})",
            slice.id, slice.title, slice.status
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_plan_guarantees_mix_for_two_or_three() {
        for _ in 0..30 {
            let v2 = VerifyProgress::generate(2).unwrap();
            assert_eq!(v2.slots.len(), 2);
            assert!(v2.slots.iter().any(|s| s.kind == PremiseKind::Sound));
            assert!(v2.slots.iter().any(|s| s.kind == PremiseKind::Flawed));

            let v3 = VerifyProgress::generate(3).unwrap();
            assert_eq!(v3.slots.len(), 3);
            assert!(v3.slots.iter().any(|s| s.kind == PremiseKind::Sound));
            assert!(v3.slots.iter().any(|s| s.kind == PremiseKind::Flawed));
        }
        let v1 = VerifyProgress::generate(1).unwrap();
        assert_eq!(v1.slots.len(), 1);
        assert!(VerifyProgress::generate(0).is_err());
        assert!(VerifyProgress::generate(4).is_err());
    }

    #[test]
    fn probe_guide_and_dissonance_return_stack() {
        let mut st = TheoryState::new_probe();
        assert_eq!(st.directive_prompt_key(), PromptKey::TheoryStateA);

        // Cannot finish from Probe
        assert!(matches!(
            st.finish(),
            Err(ElenchusError::InvalidPhase { .. })
        ));

        // Anchor A -> B (Low level)
        st.anchor(
            CognitiveLevel::Low,
            vec!["Intuition".into(), "Derivation".into(), "Boundary".into()],
        )
        .unwrap();
        assert_eq!(st.phase, Phase::Guide);
        assert_eq!(st.directive_prompt_key(), PromptKey::TheoryStateB);

        // Reject entering Verify while pending slices remain
        assert!(matches!(
            st.advance(&[1], &[], None, Some(2)),
            Err(ElenchusError::PendingSlicesRemain { .. })
        ));

        // Dissonance from B -> D -> fail x2 -> resolve back to B with Medium level
        st.enter_dissonance("Confused force with velocity", false)
            .unwrap();
        assert_eq!(st.phase, Phase::Dissonance);
        assert_eq!(st.directive_prompt_key(), PromptKey::TheoryStateD);
        assert_eq!(st.misconceptions, vec!["Confused force with velocity"]);

        assert_eq!(st.record_dissonance_fail(false).unwrap(), 1);
        assert_eq!(st.record_dissonance_fail(false).unwrap(), 2);

        let returned = st
            .resolve_dissonance(Some(CognitiveLevel::Medium), false)
            .unwrap();
        assert_eq!(returned, Phase::Guide);
        assert_eq!(st.directive_prompt_key(), PromptKey::TheoryStateB);
    }

    #[test]
    fn verify_consolidate_and_finish_lifecycle() {
        let mut st = TheoryState::new_probe();
        st.anchor(
            CognitiveLevel::Medium,
            vec!["Intuition".into(), "Derivation".into(), "Boundary".into()],
        )
        .unwrap();

        // Complete #1, prune #2 (leap), complete #3 and enter C with 2 checks
        st.advance(&[1, 3], &[2], None, Some(2)).unwrap();
        assert_eq!(st.phase, Phase::Verify);
        assert_eq!(st.verify.target, 2);

        // Fail check 1 -> circuit break to D -> resolve back to C
        st.verify(
            VerifyAttempt::Fail {
                reason: Some("Missed boundary assumption"),
            },
            false,
        )
        .unwrap();
        assert_eq!(st.phase, Phase::Dissonance);
        assert_eq!(st.resolve_dissonance(None, false).unwrap(), Phase::Verify);
        assert_eq!(st.verify.passed_count(), 0);
        assert_eq!(st.verify.slots[0].attempts, 1);

        // Pass without scenario must fail
        assert!(matches!(
            st.verify(
                VerifyAttempt::Pass {
                    scenario: None,
                    hard: false,
                },
                false,
            ),
            Err(ElenchusError::MissingScenario)
        ));

        // Pass both checks -> auto transition to E
        assert!(
            !st.verify(
                VerifyAttempt::Pass {
                    scenario: Some("Boundary check on zero friction limit"),
                    hard: false,
                },
                false,
            )
            .unwrap()
        );
        assert_eq!(st.phase, Phase::Verify);
        assert!(
            st.verify(
                VerifyAttempt::Pass {
                    scenario: Some("Flawed conservation claim under external force"),
                    hard: true,
                },
                false,
            )
            .unwrap()
        );
        assert_eq!(st.phase, Phase::Consolidate);
        assert_eq!(st.tested_scenarios().len(), 2);
        assert!(st.any_hard_verify());

        // Dissonance from E -> D -> resolve back to E
        st.enter_dissonance("Omitted conservation condition", false)
            .unwrap();
        assert_eq!(
            st.resolve_dissonance(None, false).unwrap(),
            Phase::Consolidate
        );

        // Finish E -> Finished
        st.finish().unwrap();
        assert_eq!(st.phase, Phase::Finished);
    }

    #[test]
    fn replan_replaces_only_pending_slices() {
        let mut st = TheoryState::new_probe();
        st.anchor(
            CognitiveLevel::Medium,
            vec!["S1".into(), "S2".into(), "S3".into()],
        )
        .unwrap();
        st.advance(&[1], &[], Some(vec!["S2a".into(), "S2b".into()]), None)
            .unwrap();
        assert_eq!(st.phase, Phase::Guide);
        assert_eq!(st.metrics.replan_count, 1);
        assert_eq!(st.slices.len(), 3);
        assert_eq!(st.slices[0].id, 1);
        assert_eq!(st.slices[0].status, SliceStatus::Completed);
        assert_eq!(st.slices[1].id, 4);
        assert_eq!(st.slices[1].title, "S2a");
        assert_eq!(st.slices[2].id, 5);
        assert_eq!(st.slices[2].title, "S2b");
    }
}
