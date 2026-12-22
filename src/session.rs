use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::ElenchusError;
use crate::review::{format_days, ReviewOutcome, ReviewState, ReviewTarget};
use crate::tracks::theory::{CognitiveLevel, Slice, SliceStatus, TheoryState};
use crate::tracks::{TrackData, TrackKind};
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
    #[serde(default)]
    pub unpacked: bool,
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
    pub fn pending_count(&self) -> usize {
        self.sealed.iter().filter(|i| !i.unpacked).count()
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
            .map(|t| t.to_lowercase())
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

    pub fn format_detail(&self, all_completed: &[CompletedSession]) -> String {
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
                lines.push(format!("Parent Session: {}", pid));
            }
        }
        if let Some(ctx) = &self.unpacked_from {
            lines.push(format!(
                "Unpacked From: {} (\"{}\") — {}",
                ctx.from_session_id, ctx.from_topic, ctx.interface
            ));
        }

        lines.push(format!("Summary: {}", self.summary));

        if !self.slices.is_empty() {
            let completed = self
                .slices
                .iter()
                .filter(|s| s.status == SliceStatus::Completed)
                .count();
            let pruned = self
                .slices
                .iter()
                .filter(|s| s.status == SliceStatus::Pruned)
                .count();
            lines.push(format!(
                "Slices ({} total | {} completed, {} pruned):",
                self.slices.len(),
                completed,
                pruned
            ));
            for slice in &self.slices {
                let mark = match slice.status {
                    SliceStatus::Pending => "[ ]",
                    SliceStatus::Completed => "[x]",
                    SliceStatus::Pruned => "[~]",
                };
                lines.push(format!(
                    "  {} #{}: {} ({})",
                    mark, slice.id, slice.title, slice.status
                ));
            }
        }

        if !self.sealed.is_empty() {
            lines.push(format!(
                "Sealed Modules ({}/{} remaining):",
                self.pending_count(),
                self.sealed.len()
            ));
            for item in &self.sealed {
                let mark = if item.unpacked { "[x]" } else { "[ ]" };
                lines.push(format!("  {} #{}: {}", mark, item.id, item.item));
            }
        }

        if !self.misconceptions.is_empty() {
            lines.push(format!(
                "Misconceptions Resolved ({}):",
                self.misconceptions.len()
            ));
            for m in &self.misconceptions {
                lines.push(format!("  - {}", m));
            }
        }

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
                lines.push(format!("  - {}", s));
            }
        }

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
                    .map(|ctx| ctx.from_session_id == self.id)
                    .unwrap_or(false)
            })
            .collect();
        if !unpacked_children.is_empty() {
            lines.push(format!("Unpacked Into ({}):", unpacked_children.len()));
            for child in unpacked_children {
                lines.push(format!("  - {} \"{}\"", child.id, child.topic));
            }
        }

        lines.join("\n")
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
    #[serde(flatten)]
    pub data: TrackData,
}

impl Session {
    pub fn new(
        topic: String,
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
            data: TrackData::new(track),
        })
    }

    pub fn new_review(
        completed: &CompletedSession,
        parent_id: Option<String>,
    ) -> Result<Self, ElenchusError> {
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
            parent_id,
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
            data: TrackData::Theory(theory),
        })
    }

    pub fn is_review(&self) -> bool {
        self.review_of.is_some()
    }

    pub fn reject_if_review(&self, cmd: &str) -> Result<(), ElenchusError> {
        if self.is_review() {
            return Err(ElenchusError::InvalidReviewCommand {
                cmd: cmd.to_string(),
            });
        }
        Ok(())
    }

    pub fn set_topic(&mut self, topic: String) -> Result<(), ElenchusError> {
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

    pub fn add_sealed(&mut self, item: String) -> Result<(), ElenchusError> {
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

    pub fn into_completed(&self, summary: String) -> Result<CompletedSession, ElenchusError> {
        let cleaned_summary = summary.trim().to_string();
        if cleaned_summary.is_empty() {
            return Err(ElenchusError::EmptyField { field: "summary" });
        }
        let now = now_unix_secs();
        let sealed = self
            .sealed
            .iter()
            .enumerate()
            .map(|(idx, item)| SealedItem {
                id: (idx + 1) as u32,
                item: item.clone(),
                unpacked: false,
            })
            .collect();
        let theory = self.data.as_theory();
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
            track: self.data.kind(),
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
            self.id,
            self.status,
            self.data.kind()
        ));
        if let Some(pid) = &self.parent_id {
            lines.push(format!(
                "Parent Session: {} (paused until this subsession finishes)",
                pid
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
            lines.push(format!("Core Takeaway: {}", target.summary));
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
        lines.extend(self.data.format_progress_lines(self.is_review()));
        lines.join("\n")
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
