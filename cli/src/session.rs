use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::ElenchusError;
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
pub struct Session {
    pub id: String,
    pub status: SessionStatus,
    pub parent_id: Option<String>,
    pub topic: String,
    #[serde(default)]
    pub blackboxes: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
    #[serde(default)]
    pub subsession_count: u32,
    #[serde(default)]
    pub blackbox_count: u32,
    #[serde(default)]
    pub pause_count: u32,
    #[serde(flatten)]
    pub data: TrackData,
}

impl Session {
    pub fn new(topic: String, track: TrackKind, parent_id: Option<String>) -> Result<Self, ElenchusError> {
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
            topic,
            blackboxes: Vec::new(),
            created_at: ts.clone(),
            updated_at: ts,
            created_at_unix: now,
            updated_at_unix: now,
            subsession_count: 0,
            blackbox_count: 0,
            pause_count: 0,
            data: TrackData::new(track),
        })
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

    pub fn add_blackbox(&mut self, item: String) -> Result<(), ElenchusError> {
        let item = item.trim().to_string();
        if item.is_empty() {
            return Err(ElenchusError::EmptyField { field: "item" });
        }
        if !self.blackboxes.iter().any(|b| b == &item) {
            self.blackboxes.push(item);
        }
        self.blackbox_count += 1;
        Ok(())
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
        if !self.blackboxes.is_empty() {
            lines.push(format!("Blackboxes (do NOT test internals): {}", self.blackboxes.join(" | ")));
        }
        lines.extend(self.data.format_progress_lines());
        lines.join("\n")
    }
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
}

impl SessionStore {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            sessions_dir: data_dir.join("sessions"),
        }
    }

    fn path_for(&self, id: &str) -> PathBuf {
        self.sessions_dir.join(format!("{id}.json"))
    }

    pub fn ensure_dir(&self) -> Result<(), ElenchusError> {
        fs::create_dir_all(&self.sessions_dir)?;
        Ok(())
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
    ) -> Result<Session, ElenchusError> {
        let mut session = Session::new(topic, track, parent_id)?;
        while self.path_for(&session.id).exists() {
            session.id = gen_session_id();
        }
        self.save(&session)?;
        Ok(session)
    }
}
