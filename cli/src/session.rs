use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::ElenchusError;
use crate::tracks::theory::{CognitiveLevel, Slice, SliceStatus};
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_summary: Option<String>,
    pub interface: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedItem {
    pub id: u32,
    pub item: String,
    #[serde(default)]
    pub unpacked: bool,
}

fn default_track() -> TrackKind {
    TrackKind::Theory
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capsule {
    pub id: String,
    pub topic: String,
    #[serde(default = "default_track")]
    pub track: TrackKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_level: Option<CognitiveLevel>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slices: Vec<Slice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub misconceptions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unpacked_from: Option<ParentContext>,
    pub completed_at: String,
    pub completed_at_unix: u64,
    #[serde(default)]
    pub items: Vec<SealedItem>,
}

impl Capsule {
    pub fn pending_count(&self) -> usize {
        self.items.iter().filter(|i| !i.unpacked).count()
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
        if let Some(summary) = &self.summary {
            haystack.push(' ');
            haystack.push_str(&summary.to_lowercase());
        }
        for slice in &self.slices {
            haystack.push(' ');
            haystack.push_str(&slice.title.to_lowercase());
        }
        for item in &self.items {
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

    pub fn format_detail(&self, all_completed: &[Capsule]) -> String {
        let mut lines = Vec::new();
        lines.push("=== COMPLETED SESSION ===".to_string());
        if let Some(level) = self.final_level {
            lines.push(format!(
                "Session: {} (track: {}, final_level: {})",
                self.id, self.track, level
            ));
        } else {
            lines.push(format!("Session: {} (track: {})", self.id, self.track));
        }
        lines.push(format!("Topic: {}", self.topic));
        lines.push(format!("Completed: {}", self.completed_at));

        if let Some(pid) = &self.parent_id {
            if let Some(parent) = all_completed.iter().find(|c| c.id == *pid) {
                lines.push(format!(
                    "Parent Session: {} (\"{}\")",
                    pid, parent.topic
                ));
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

        match &self.summary {
            Some(s) => lines.push(format!("Summary: {}", s)),
            None => lines.push("Summary: (none)".to_string()),
        }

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

        if !self.items.is_empty() {
            lines.push(format!(
                "Sealed Modules ({}/{} remaining):",
                self.pending_count(),
                self.items.len()
            ));
            for item in &self.items {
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

        let subsessions: Vec<&Capsule> = all_completed
            .iter()
            .filter(|c| c.parent_id.as_deref() == Some(self.id.as_str()))
            .collect();
        if !subsessions.is_empty() {
            lines.push(format!("Subsessions ({}):", subsessions.len()));
            for sub in subsessions {
                lines.push(format!("  - {} \"{}\"", sub.id, sub.topic));
            }
        }

        let unpacked_children: Vec<&Capsule> = all_completed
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub status: SessionStatus,
    pub parent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_context: Option<ParentContext>,
    pub topic: String,
    #[serde(default, alias = "blackboxes")]
    pub sealed: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
    #[serde(default)]
    pub subsession_count: u32,
    #[serde(default, alias = "blackbox_count")]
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

    pub fn into_capsule(&self, summary: String) -> Result<Capsule, ElenchusError> {
        let cleaned_summary = summary.trim().to_string();
        if cleaned_summary.is_empty() {
            return Err(ElenchusError::EmptyField { field: "summary" });
        }
        let now = now_unix_secs();
        let items = self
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
        Ok(Capsule {
            id: self.id.clone(),
            topic: self.topic.clone(),
            track: self.data.kind(),
            summary: Some(cleaned_summary),
            final_level: Some(theory.cognitive_level),
            slices: theory.slices.clone(),
            misconceptions: theory.misconceptions.clone(),
            parent_id: self.parent_id.clone(),
            unpacked_from: self.parent_context.clone(),
            completed_at: format_utc_iso8601(now),
            completed_at_unix: now,
            items,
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
            lines.push(format!("Parent Session: {} (paused until this subsession finishes)", pid));
        }
        lines.push(format!("Topic: {}", self.topic));
        if let Some(ctx) = &self.parent_context {
            if let Some(summary) = &ctx.from_summary {
                lines.push(format!(
                    "Unpacked From: {} — {}",
                    ctx.from_topic, summary
                ));
            } else {
                lines.push(format!("Unpacked From: {}", ctx.from_topic));
            }
            lines.push(format!("Interface to Unpack: {}", ctx.interface));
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
        lines.extend(self.data.format_progress_lines());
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

pub fn resolve_data_dir(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = explicit {
        return dir;
    }
    if let Some(env_dir) = std::env::var_os("ELENCHUS_DATA_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(env_dir);
    }
    if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("elenchus");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home).join(".cache").join("elenchus");
    }
    std::env::temp_dir().join("elenchus")
}

#[derive(Debug, Clone)]
pub struct SessionStore {
    sessions_dir: PathBuf,
    capsules_dir: PathBuf,
}

impl SessionStore {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            sessions_dir: data_dir.join("sessions"),
            capsules_dir: data_dir.join("capsules"),
        }
    }

    fn path_for(&self, id: &str) -> PathBuf {
        self.sessions_dir.join(format!("{id}.json"))
    }

    fn capsule_path_for(&self, id: &str) -> PathBuf {
        self.capsules_dir.join(format!("{id}.json"))
    }

    pub fn ensure_dir(&self) -> Result<(), ElenchusError> {
        fs::create_dir_all(&self.sessions_dir)?;
        Ok(())
    }

    pub fn save_capsule(&self, capsule: &Capsule) -> Result<(), ElenchusError> {
        fs::create_dir_all(&self.capsules_dir)?;
        let path = self.capsule_path_for(&capsule.id);
        let tmp = self.capsules_dir.join(format!(".{}.json.tmp", capsule.id));
        let json = serde_json::to_string_pretty(capsule)?;
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn load_capsule(&self, id: &str) -> Result<Capsule, ElenchusError> {
        let path = self.capsule_path_for(id);
        if !path.exists() {
            return Err(ElenchusError::CapsuleNotFound { id: id.to_string() });
        }
        let raw = fs::read_to_string(&path)?;
        let capsule: Capsule = serde_json::from_str(&raw)?;
        Ok(capsule)
    }

    pub fn list_capsules(&self) -> Result<Vec<Capsule>, ElenchusError> {
        if !self.capsules_dir.exists() {
            return Ok(Vec::new());
        }
        let mut capsules = Vec::new();
        for entry in fs::read_dir(&self.capsules_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with('.'))
                .unwrap_or(false)
            {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&path)
                && let Ok(capsule) = serde_json::from_str::<Capsule>(&raw)
            {
                capsules.push(capsule);
            }
        }
        capsules.sort_by(|a, b| {
            b.completed_at_unix
                .cmp(&a.completed_at_unix)
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(capsules)
    }

    pub fn resolve_capsule(&self, explicit_id: Option<&str>) -> Result<Capsule, ElenchusError> {
        if let Some(id) = explicit_id {
            return self.load_capsule(id);
        }
        let capsules = self.list_capsules()?;
        capsules
            .into_iter()
            .find(|c| c.pending_count() > 0)
            .ok_or(ElenchusError::NoCapsuleFound)
    }

    pub fn save(&self, session: &Session) -> Result<(), ElenchusError> {
        self.ensure_dir()?;
        let path = self.path_for(&session.id);
        let tmp = self.sessions_dir.join(format!(".{}.json.tmp", session.id));
        let json = serde_json::to_string_pretty(session)?;
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn load(&self, id: &str) -> Result<Session, ElenchusError> {
        let path = self.path_for(id);
        if !path.exists() {
            return Err(ElenchusError::SessionNotFound { id: id.to_string() });
        }
        let raw = fs::read_to_string(&path)?;
        let session: Session = serde_json::from_str(&raw)?;
        Ok(session)
    }

    pub fn delete(&self, id: &str) -> Result<(), ElenchusError> {
        let path = self.path_for(id);
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<Session>, ElenchusError> {
        if !self.sessions_dir.exists() {
            return Ok(Vec::new());
        }
        let mut sessions = Vec::new();
        for entry in fs::read_dir(&self.sessions_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with('.'))
                .unwrap_or(false)
            {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&path)
                && let Ok(session) = serde_json::from_str::<Session>(&raw)
            {
                sessions.push(session);
            }
        }
        sessions.sort_by(|a, b| {
            b.updated_at_unix
                .cmp(&a.updated_at_unix)
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(sessions)
    }

    /// Resolve a session for commands that require an Active session (unless `allow_paused` is true).
    pub fn resolve(
        &self,
        explicit_id: Option<&str>,
        allow_paused: bool,
    ) -> Result<Session, ElenchusError> {
        if let Some(id) = explicit_id {
            let s = self.load(id)?;
            if !allow_paused && s.status == SessionStatus::Paused {
                return Err(ElenchusError::SessionPaused { id: s.id });
            }
            return Ok(s);
        }

        let all = self.list()?;
        let active: Vec<Session> = all
            .into_iter()
            .filter(|s| s.status == SessionStatus::Active)
            .collect();
        match active.len() {
            0 => Err(ElenchusError::NoActiveSession),
            1 => Ok(active.into_iter().next().unwrap()),
            _ => {
                let ids = active
                    .iter()
                    .map(|s| s.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                Err(ElenchusError::AmbiguousSession { ids })
            }
        }
    }

    /// Resolve a paused session for `resume`.
    pub fn resolve_paused(&self, explicit_id: Option<&str>) -> Result<Session, ElenchusError> {
        if let Some(id) = explicit_id {
            let s = self.load(id)?;
            if s.status == SessionStatus::Active {
                return Err(ElenchusError::SessionAlreadyActive { id: s.id });
            }
            return Ok(s);
        }

        let paused: Vec<Session> = self
            .list()?
            .into_iter()
            .filter(|s| s.status == SessionStatus::Paused)
            .collect();
        match paused.len() {
            0 => Err(ElenchusError::NoPausedSession),
            1 => Ok(paused.into_iter().next().unwrap()),
            _ => {
                let ids = paused
                    .iter()
                    .map(|s| s.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                Err(ElenchusError::AmbiguousPausedSession { ids })
            }
        }
    }

    /// Create a fresh session with a collision-free ID.
    pub fn create_session(
        &self,
        topic: String,
        track: TrackKind,
        parent_id: Option<String>,
        parent_context: Option<ParentContext>,
    ) -> Result<Session, ElenchusError> {
        let mut session = Session::new(topic, track, parent_id, parent_context)?;
        while self.path_for(&session.id).exists() || self.capsule_path_for(&session.id).exists() {
            session.id = gen_session_id();
        }
        self.save(&session)?;
        Ok(session)
    }
}
