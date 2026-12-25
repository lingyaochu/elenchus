use std::collections::HashSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::directive::{self, Closing, DirectiveContext};
use crate::error::ElenchusError;
use crate::prompt_loader::{PromptKey, PromptLoader};
use crate::review::{ReviewOutcome, ReviewState, ReviewTarget, format_days};
use crate::tracks::TrackKind;
use crate::tracks::theory::{
    CognitiveLevel, Phase, Slice, TheoryState, VerifyAttempt, format_slices_lines,
};
use crate::util::{format_utc_iso8601, gen_session_id, now_unix_secs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Active,
    Paused,
}

impl fmt::Display for SessionStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Active => f.write_str("active"),
            Self::Paused => f.write_str("paused"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParentContext {
    pub from_session_id: String,
    pub from_topic: String,
    pub from_summary: String,
    pub interface: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedItem {
    pub id: u32,
    pub item: String,
}

/// Sealed modules that an existing session has opened with `unpack`.
///
/// Derived from each session's `ParentContext` rather than stored on the sealed item, so
/// aborting an unpacked session reopens its module.
#[derive(Debug, Default)]
pub struct UnpackedModules(HashSet<(String, String)>);

impl UnpackedModules {
    pub fn new(sessions: &[Session], completed: &[CompletedSession]) -> Self {
        let contexts = sessions
            .iter()
            .filter_map(|s| s.parent_context.as_ref())
            .chain(completed.iter().filter_map(|c| c.unpacked_from.as_ref()));
        Self(
            contexts
                .map(|ctx| (ctx.from_session_id.clone(), ctx.interface.clone()))
                .collect(),
        )
    }

    pub fn contains(&self, source: &CompletedSession, item: &SealedItem) -> bool {
        self.0.contains(&(source.id.clone(), item.item.clone()))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompletedSession {
    pub id: String,
    pub topic: String,
    pub track: TrackKind,
    pub summary: String,
    pub final_level: CognitiveLevel,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slices: Vec<Slice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub misconceptions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unpacked_from: Option<ParentContext>,
    pub duration_sec: u64,
    pub completed_at: String,
    pub completed_at_unix: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sealed: Vec<SealedItem>,
    pub review: ReviewState,
}

impl CompletedSession {
    pub fn pending_count(&self, unpacked: &UnpackedModules) -> usize {
        self.sealed
            .iter()
            .filter(|i| !unpacked.contains(self, i))
            .count()
    }

    pub fn sealed_mark(&self, item: &SealedItem, unpacked: &UnpackedModules) -> &'static str {
        if unpacked.contains(self, item) {
            "[x]"
        } else {
            "[ ]"
        }
    }

    pub fn apply_review(
        &mut self,
        outcome: ReviewOutcome,
        now_unix: u64,
        scenarios: &[String],
        misconceptions: &[String],
    ) {
        self.review.record_review(outcome, now_unix);
        for sc in scenarios {
            self.review.add_scenario(sc);
        }
        for m in misconceptions {
            if !self.misconceptions.iter().any(|existing| existing == m) {
                self.misconceptions.push(m.clone());
            }
        }
    }

    pub fn matches_query(&self, query: &str) -> bool {
        let terms: Vec<String> = query
            .split_whitespace()
            .map(str::to_lowercase)
            .filter(|t| !t.is_empty())
            .collect();
        if terms.is_empty() {
            return true;
        }

        let mut haystack = String::new();
        haystack.push_str(&self.id.to_lowercase());
        haystack.push(' ');
        haystack.push_str(&self.topic.to_lowercase());
        haystack.push(' ');
        haystack.push_str(&self.summary.to_lowercase());
        for slice in &self.slices {
            haystack.push(' ');
            haystack.push_str(&slice.title.to_lowercase());
        }
        for item in &self.sealed {
            haystack.push(' ');
            haystack.push_str(&item.item.to_lowercase());
        }
        for m in &self.misconceptions {
            haystack.push(' ');
            haystack.push_str(&m.to_lowercase());
        }
        if let Some(ctx) = &self.unpacked_from {
            haystack.push(' ');
            haystack.push_str(&ctx.from_topic.to_lowercase());
            haystack.push(' ');
            haystack.push_str(&ctx.interface.to_lowercase());
        }

        terms.iter().all(|term| haystack.contains(term))
    }

    pub fn format_detail(
        &self,
        all_completed: &[CompletedSession],
        unpacked: &UnpackedModules,
    ) -> String {
        let mut lines = Vec::new();
        lines.push("=== COMPLETED SESSION ===".to_string());
        lines.push(format!(
            "Session: {} (track: {}, final_level: {}, duration: {})",
            self.id,
            self.track,
            self.final_level,
            format_duration(self.duration_sec)
        ));
        lines.push(format!("Topic: {}", self.topic));
        lines.push(format!("Completed: {}", self.completed_at));

        if let Some(pid) = &self.parent_id {
            if let Some(parent) = all_completed.iter().find(|c| c.id == *pid) {
                lines.push(format!("Parent Session: {} (\"{}\")", pid, parent.topic));
            } else {
                lines.push(format!("Parent Session: {pid}"));
            }
        }
        if let Some(ctx) = &self.unpacked_from {
            lines.push(format!(
                "Unpacked From: {} (\"{}\") — {}",
                ctx.from_session_id, ctx.from_topic, ctx.interface
            ));
        }

        lines.push(format!("Summary: {}", self.summary));
        lines.extend(format_slices_lines(&self.slices, false));

        if !self.sealed.is_empty() {
            lines.push(format!(
                "Sealed Modules ({}/{} remaining):",
                self.pending_count(unpacked),
                self.sealed.len()
            ));
            for item in &self.sealed {
                let mark = self.sealed_mark(item, unpacked);
                lines.push(format!("  {} #{}: {}", mark, item.id, item.item));
            }
        }

        if !self.misconceptions.is_empty() {
            lines.push(format!(
                "Misconceptions Resolved ({}):",
                self.misconceptions.len()
            ));
            for m in &self.misconceptions {
                lines.push(format!("  - {m}"));
            }
        }

        self.append_review_detail(&mut lines);
        self.append_lineage_detail(all_completed, &mut lines);

        lines.join("\n")
    }

    fn append_review_detail(&self, lines: &mut Vec<String>) {
        let status = self.review.status(now_unix_secs());
        let due_label = if status.retired {
            "retired".to_string()
        } else if status.is_due {
            format!("due now (overdue {})", format_days(-status.due_in_days))
        } else {
            format!("due in {}", format_days(status.due_in_days))
        };
        lines.push(format!(
            "Review Schedule: {} | R={:.0}% | stability={} | difficulty={:.1} | reps={} | lapses={}",
            due_label,
            status.retrievability * 100.0,
            format_days(self.review.stability_days),
            self.review.difficulty,
            self.review.reps,
            self.review.lapses
        ));
        if !self.review.tested_scenarios.is_empty() {
            lines.push(format!(
                "Tested Scenarios ({}):",
                self.review.tested_scenarios.len()
            ));
            for s in &self.review.tested_scenarios {
                lines.push(format!("  - {s}"));
            }
        }
    }

    fn append_lineage_detail(&self, all_completed: &[CompletedSession], lines: &mut Vec<String>) {
        let subsessions: Vec<&CompletedSession> = all_completed
            .iter()
            .filter(|c| c.parent_id.as_deref() == Some(self.id.as_str()))
            .collect();
        if !subsessions.is_empty() {
            lines.push(format!("Subsessions ({}):", subsessions.len()));
            for sub in subsessions {
                lines.push(format!("  - {} \"{}\"", sub.id, sub.topic));
            }
        }

        let unpacked_children: Vec<&CompletedSession> = all_completed
            .iter()
            .filter(|c| {
                c.unpacked_from
                    .as_ref()
                    .is_some_and(|ctx| ctx.from_session_id == self.id)
            })
            .collect();
        if !unpacked_children.is_empty() {
            lines.push(format!("Unpacked Into ({}):", unpacked_children.len()));
            for child in unpacked_children {
                lines.push(format!("  - {} \"{}\"", child.id, child.topic));
            }
        }
    }
}

fn format_duration(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        let m = secs / 60;
        let s = secs % 60;
        if s == 0 {
            format!("{m}m")
        } else {
            format!("{m}m {s}s")
        }
    } else {
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        if m == 0 {
            format!("{h}h")
        } else {
            format!("{h}h {m}m")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub status: SessionStatus,
    pub parent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_context: Option<ParentContext>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_of: Option<ReviewTarget>,
    pub topic: String,
    #[serde(default)]
    pub sealed: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
    #[serde(default)]
    pub subsession_count: u32,
    #[serde(default)]
    pub sealed_count: u32,
    #[serde(default)]
    pub pause_count: u32,
    pub track: TrackKind,
    #[serde(flatten)]
    theory: TheoryState,
}

impl Session {
    pub fn new(
        topic: &str,
        track: TrackKind,
        parent_id: Option<String>,
        parent_context: Option<ParentContext>,
    ) -> Result<Self, ElenchusError> {
        let topic = topic.trim().to_string();
        if topic.is_empty() {
            return Err(ElenchusError::EmptyField { field: "topic" });
        }
        let now = now_unix_secs();
        let ts = format_utc_iso8601(now);
        Ok(Self {
            id: gen_session_id(),
            status: SessionStatus::Active,
            parent_id,
            parent_context,
            review_of: None,
            topic,
            sealed: Vec::new(),
            created_at: ts.clone(),
            updated_at: ts,
            created_at_unix: now,
            updated_at_unix: now,
            subsession_count: 0,
            sealed_count: 0,
            pause_count: 0,
            track,
            theory: TheoryState::new_probe(),
        })
    }

    pub fn new_review(completed: &CompletedSession) -> Result<Self, ElenchusError> {
        let now = now_unix_secs();
        let ts = format_utc_iso8601(now);
        let theory = TheoryState::new_verify_standalone(
            1,
            completed.final_level,
            completed.slices.clone(),
            completed.misconceptions.clone(),
        )?;
        let sealed = completed.sealed.iter().map(|s| s.item.clone()).collect();
        Ok(Self {
            id: gen_session_id(),
            status: SessionStatus::Active,
            parent_id: None,
            parent_context: completed.unpacked_from.clone(),
            review_of: Some(ReviewTarget {
                session_id: completed.id.clone(),
                summary: completed.summary.clone(),
                tested_scenarios: completed.review.tested_scenarios.clone(),
            }),
            topic: completed.topic.clone(),
            sealed,
            created_at: ts.clone(),
            updated_at: ts,
            created_at_unix: now,
            updated_at_unix: now,
            subsession_count: 0,
            sealed_count: 0,
            pause_count: 0,
            track: completed.track,
            theory,
        })
    }

    pub fn theory(&self) -> &TheoryState {
        &self.theory
    }

    pub fn phase_display(&self) -> String {
        self.theory.phase.to_string()
    }

    pub fn phase_machine_name(&self) -> &'static str {
        self.theory.phase.machine_name()
    }

    pub fn is_review(&self) -> bool {
        self.review_of.is_some()
    }

    /// Commands accepted in the current state. `PROGRESS` displays this list and `guard`
    /// enforces it, so the advertised and enforced commands cannot drift apart.
    pub fn allowed_commands(&self) -> Vec<&'static str> {
        let mut cmds = self.theory.transitions().to_vec();
        if self.theory.phase != Phase::Finished {
            // A cold review only checks retention: it never grows the layer or opens prerequisites.
            if !self.is_review() {
                cmds.extend(["seal", "subsession"]);
            }
            cmds.extend(["pause", "abort"]);
        }
        cmds.push("status");
        cmds
    }

    pub fn guard(&self, cmd: &str) -> Result<(), ElenchusError> {
        let allowed = self.allowed_commands();
        if allowed.contains(&cmd) {
            return Ok(());
        }
        Err(ElenchusError::InvalidPhase {
            cmd: cmd.to_string(),
            phase: self.theory.phase.to_string(),
            allowed: allowed.join(", "),
        })
    }

    pub fn set_topic(&mut self, topic: &str) -> Result<(), ElenchusError> {
        let topic = topic.trim().to_string();
        if topic.is_empty() {
            return Err(ElenchusError::EmptyField { field: "topic" });
        }
        self.topic = topic;
        Ok(())
    }

    pub fn touch(&mut self) -> u64 {
        let now = now_unix_secs();
        let elapsed = now.saturating_sub(self.updated_at_unix);
        self.updated_at_unix = now;
        self.updated_at = format_utc_iso8601(now);
        elapsed
    }

    pub fn total_duration_sec(&self) -> u64 {
        now_unix_secs().saturating_sub(self.created_at_unix)
    }

    pub fn add_sealed(&mut self, item: &str) -> Result<(), ElenchusError> {
        self.guard("seal")?;
        let item = item.trim().to_string();
        if item.is_empty() {
            return Err(ElenchusError::EmptyField { field: "item" });
        }
        if !self.sealed.iter().any(|b| b == &item) {
            self.sealed.push(item);
        }
        self.sealed_count += 1;
        Ok(())
    }

    pub fn anchor(
        &mut self,
        level: CognitiveLevel,
        topic: Option<&str>,
        slices: &[String],
        seal: &[String],
    ) -> Result<(), ElenchusError> {
        self.guard("anchor")?;
        let cleaned_topic = match topic {
            Some(refined) => {
                let cleaned = refined.trim().to_string();
                if cleaned.is_empty() {
                    return Err(ElenchusError::EmptyField { field: "topic" });
                }
                Some(cleaned)
            }
            None => None,
        };
        let mut cleaned_seals = Vec::with_capacity(seal.len());
        for item in seal {
            let cleaned = item.trim().to_string();
            if cleaned.is_empty() {
                return Err(ElenchusError::EmptyField { field: "item" });
            }
            cleaned_seals.push(cleaned);
        }

        // Validate and commit theory state before mutating session metadata so errors remain atomic.
        self.theory.anchor(level, slices.to_vec())?;

        if let Some(refined) = cleaned_topic {
            self.topic = refined;
        }
        for item in cleaned_seals {
            if !self.sealed.iter().any(|b| b == &item) {
                self.sealed.push(item);
            }
            self.sealed_count += 1;
        }
        Ok(())
    }

    pub fn advance(
        &mut self,
        complete: &[u32],
        prune: &[u32],
        replan: Option<&[String]>,
        verify_count: Option<u8>,
    ) -> Result<(), ElenchusError> {
        self.guard("advance")?;
        self.theory.advance(
            complete,
            prune,
            replan.map(<[String]>::to_vec),
            verify_count,
        )
    }

    pub fn verify(&mut self, attempt: VerifyAttempt<'_>) -> Result<bool, ElenchusError> {
        self.guard("verify")?;
        let all_passed = self.theory.verify(attempt)?;
        // A cold review has no consolidation step: passing verification ends it.
        if all_passed && self.is_review() {
            self.theory.finish()?;
        }
        Ok(all_passed)
    }

    pub fn enter_dissonance(&mut self, reason: &str) -> Result<(), ElenchusError> {
        // Verify records its own failures; point the caller at that path.
        if self.theory.phase == Phase::Verify {
            return Err(ElenchusError::UseVerifyFailInVerifyPhase);
        }
        self.guard("dissonance")?;
        self.theory.enter_dissonance(reason)
    }

    pub fn record_dissonance_fail(&mut self) -> Result<u8, ElenchusError> {
        self.guard("fail")?;
        self.theory.record_dissonance_fail()
    }

    pub fn resolve_dissonance(
        &mut self,
        level: Option<CognitiveLevel>,
    ) -> Result<Phase, ElenchusError> {
        self.guard("resolve")?;
        self.theory.resolve_dissonance(level)
    }

    pub fn finish(&mut self, summary: &str) -> Result<CompletedSession, ElenchusError> {
        self.guard("finish")?;
        let record = self.into_completed(summary)?;
        self.theory.finish()?;
        Ok(record)
    }

    pub fn into_completed(&self, summary: &str) -> Result<CompletedSession, ElenchusError> {
        let cleaned_summary = summary.trim().to_string();
        if cleaned_summary.is_empty() {
            return Err(ElenchusError::EmptyField { field: "summary" });
        }
        let now = now_unix_secs();
        let sealed = self
            .sealed
            .iter()
            .zip(1u32..)
            .map(|(item, id)| SealedItem {
                id,
                item: item.clone(),
            })
            .collect();
        let theory = &self.theory;
        let dissonance_total = theory.metrics.dissonance_from_b
            + theory.metrics.dissonance_from_c
            + theory.metrics.dissonance_from_e;
        let review = ReviewState::from_initial_session(
            now,
            dissonance_total,
            theory.metrics.dissonance_from_c,
            theory.any_hard_verify(),
            theory.tested_scenarios(),
        );
        Ok(CompletedSession {
            id: self.id.clone(),
            topic: self.topic.clone(),
            track: self.track,
            summary: cleaned_summary,
            final_level: theory.cognitive_level,
            slices: theory.slices.clone(),
            misconceptions: theory.misconceptions.clone(),
            parent_id: self.parent_id.clone(),
            unpacked_from: self.parent_context.clone(),
            duration_sec: self.total_duration_sec(),
            completed_at: format_utc_iso8601(now),
            completed_at_unix: now,
            sealed,
            review,
        })
    }

    pub fn format_progress(&self) -> String {
        let mut lines = Vec::new();
        lines.push("=== PROGRESS ===".to_string());
        lines.push(format!(
            "Session: {} [{}] (track: {})",
            self.id, self.status, self.track
        ));
        if let Some(pid) = &self.parent_id {
            lines.push(format!(
                "Parent Session: {pid} (paused until this subsession finishes)"
            ));
        }
        lines.push(format!("Topic: {}", self.topic));
        if let Some(ctx) = &self.parent_context {
            lines.push(format!(
                "Unpacked From: {} — {}",
                ctx.from_topic, ctx.from_summary
            ));
            lines.push(format!("Interface to Unpack: {}", ctx.interface));
        }
        if let Some(target) = &self.review_of {
            lines.push(format!(
                "Mode: Cold Review (source session: {})",
                target.session_id
            ));
            if !target.tested_scenarios.is_empty() {
                lines.push(
                    "Previously Tested Scenarios (DO NOT reuse; craft a genuinely new transfer angle):"
                        .to_string(),
                );
                for (idx, s) in target.tested_scenarios.iter().enumerate() {
                    lines.push(format!("  #{}: {}", idx + 1, s));
                }
            }
        }
        if !self.sealed.is_empty() {
            lines.push(
                "Sealed (Encapsulated — use interface only; NEVER derive, test, or penalize internals):"
                    .to_string(),
            );
            for (idx, item) in self.sealed.iter().enumerate() {
                lines.push(format!("  #{}: {}", idx + 1, item));
            }
        }
        lines.extend(self.theory.format_progress_lines());
        lines.push(format!(
            "Allowed Next Commands: {}",
            self.allowed_commands().join(", ")
        ));
        lines.join("\n")
    }

    pub fn render_turn(&self, prompts: &PromptLoader) -> String {
        let directive = directive::render(
            prompts,
            self.theory.directive_prompt_key(),
            DirectiveContext {
                session: self,
                closing: None,
            },
        );
        format!(
            "{}\n\n=== DIRECTIVE ===\n{directive}",
            self.format_progress()
        )
    }

    /// The finished directive printed when this session closes.
    pub fn render_closing(&self, prompts: &PromptLoader, closing: Closing) -> String {
        directive::render(
            prompts,
            PromptKey::TheoryFinished,
            DirectiveContext {
                session: self,
                closing: Some(closing),
            },
        )
    }
}

pub fn extract_module_topic(sealed_item: &str) -> String {
    let trimmed = sealed_item.trim();
    for sep in ["：", ":"] {
        if let Some((head, _)) = trimmed.split_once(sep) {
            let head = head.trim();
            if !head.is_empty() {
                return head.to_string();
            }
        }
    }
    trimmed.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directive(session: &Session) -> String {
        let turn = session.render_turn(&PromptLoader::new(None));
        let (_, directive) = turn.split_once("=== DIRECTIVE ===").unwrap();
        directive.to_string()
    }

    fn anchored(level: CognitiveLevel) -> Session {
        let mut s = Session::new("Entropy", TrackKind::Theory, None, None).unwrap();
        s.anchor(level, None, &["Surprise".to_string()], &[])
            .unwrap();
        s
    }

    #[test]
    fn directive_carries_only_the_scaffold_for_the_level() {
        let low = directive(&anchored(CognitiveLevel::Low));
        assert!(low.contains("# Core Cognitive Principles"));
        assert!(low.contains("Faded Worked Example"));
        assert!(!low.contains("Pure Active Generation"));

        let high = directive(&anchored(CognitiveLevel::High));
        assert!(high.contains("# Core Cognitive Principles"));
        assert!(high.contains("Pure Active Generation"));
        assert!(!high.contains("Faded Worked Example"));
    }

    #[test]
    fn dissonance_directive_escalates_with_fail_count() {
        let mut s = anchored(CognitiveLevel::Medium);
        s.enter_dissonance("Confused bits with nats").unwrap();
        let d0 = directive(&s);
        assert!(d0.contains("## Paradox"));
        assert!(!d0.contains("## Concrete Downgrade"));

        s.record_dissonance_fail().unwrap();
        let d1 = directive(&s);
        assert!(d1.contains("## Concrete Downgrade"));
        assert!(!d1.contains("## Paradox"));

        s.record_dissonance_fail().unwrap();
        let d2 = directive(&s);
        assert!(d2.contains("## Atomic Decompose"));
        assert!(!d2.contains("## Deadlock Check"));

        s.record_dissonance_fail().unwrap();
        let d3 = directive(&s);
        assert!(d3.contains("## Atomic Decompose"));
        assert!(d3.contains("## Deadlock Check"));
        assert!(d3.contains("offer `seal` + `resolve`"));
        assert!(!d3.contains("abort --reason forgotten"));
    }

    #[test]
    fn review_directive_drops_learn_only_rules() {
        let mut s = anchored(CognitiveLevel::Medium);
        s.advance(&[1], &[], None, Some(1)).unwrap();
        let learn = directive(&s);
        assert!(!learn.contains("## Cold Review\n"));
        assert!(learn.contains("elenchus seal --item"));
        s.verify(VerifyAttempt::Pass {
            scenario: Some("Biased coin"),
            hard: false,
        })
        .unwrap();
        let record = s.finish("Entropy bounds code length.").unwrap();

        let review_session = Session::new_review(&record).unwrap();
        let progress = review_session.format_progress();
        assert!(!progress.contains("Entropy bounds code length."));
        assert!(!progress.contains("Sound"));
        assert!(!progress.contains("Flawed"));

        let review = directive(&review_session);
        assert!(review.contains("## Cold Review\n"));
        assert!(review.contains("Entropy bounds code length."));
        assert!(review.contains("elenchus pause"));
        assert!(review.contains("elenchus abort"));
        assert!(!review.contains("elenchus seal --item"));
        assert!(!review.contains("**Prerequisite Gaps**"));
        let slots = ["## Sound Scenario", "## Flawed Scenario"];
        assert_eq!(slots.iter().filter(|s| review.contains(*s)).count(), 1);
    }

    #[test]
    fn closing_directive_never_offers_active_session_commands() {
        let mut s = anchored(CognitiveLevel::Medium);
        s.advance(&[1], &[], None, Some(1)).unwrap();
        s.verify(VerifyAttempt::Pass {
            scenario: Some("Biased coin"),
            hard: false,
        })
        .unwrap();
        s.finish("Entropy bounds code length.").unwrap();
        let prompts = PromptLoader::new(None);

        let exit = s.render_closing(&prompts, Closing::default());
        assert!(exit.contains("## Learning Summary"));
        assert!(exit.contains("## Exit"));
        assert!(!exit.contains("# Core Cognitive Principles"));
        assert!(!exit.contains("## Resume Parent"));
        assert!(!exit.contains("elenchus seal --item"));
        assert!(!exit.contains("elenchus pause"));
        assert!(!exit.contains("elenchus abort"));
        assert!(!exit.contains("## Sealed Modules"));

        let nested = s.render_closing(
            &prompts,
            Closing {
                parent_resumes: true,
                ..Closing::default()
            },
        );
        assert!(nested.contains("## Resume Parent"));
        assert!(!nested.contains("## Exit"));
    }

    #[test]
    fn session_json_preserves_flat_track_and_theory_fields() {
        let session = Session::new("Entropy", TrackKind::Theory, None, None).unwrap();
        let val = serde_json::to_value(&session).unwrap();
        assert_eq!(val["track"], "theory");
        assert_eq!(val["phase"], "probe");
        assert_eq!(val["cognitive_level"], "unknown");

        let decoded: Session = serde_json::from_value(val).unwrap();
        assert_eq!(decoded, session);
    }

    #[test]
    fn dissonance_context_round_trips_in_flat_layout() {
        let mut session = Session::new("Entropy", TrackKind::Theory, None, None).unwrap();
        session
            .anchor(CognitiveLevel::Low, None, &["Surprise".to_string()], &[])
            .unwrap();
        session.enter_dissonance("Confused bits with nats").unwrap();
        let val = serde_json::to_value(&session).unwrap();
        assert_eq!(val["phase"], "dissonance");
        assert_eq!(val["dissonance"]["return_to"], "guide");
        assert_eq!(val["dissonance"]["fail_count"], 0);

        let decoded: Session = serde_json::from_value(val.clone()).unwrap();
        assert_eq!(decoded, session);

        // Files written before the context moved into `Phase` stored `"dissonance": null`.
        let mut legacy = val;
        legacy["phase"] = "guide".into();
        legacy["dissonance"] = serde_json::Value::Null;
        let decoded: Session = serde_json::from_value(legacy.clone()).unwrap();
        assert_eq!(decoded.theory().phase, Phase::Guide);

        // A context without the Dissonance phase is not a representable state.
        legacy["dissonance"] = serde_json::json!({
            "return_to": "guide", "reason": "x", "fail_count": 0
        });
        assert!(serde_json::from_value::<Session>(legacy).is_err());
    }
}
