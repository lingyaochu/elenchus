use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::ElenchusError;
use crate::review::ReviewStatus;
use crate::session::{CompletedSession, ParentContext, Session, SessionStatus};
use crate::tracks::TrackKind;
use crate::util::gen_session_id;

pub fn resolve_data_dir(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = explicit {
        return dir;
    }
    if let Some(env_dir) = std::env::var_os("ELENCHUS_DATA_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(env_dir);
    }
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("elenchus");
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(local_app_data).join("elenchus");
        }
        if let Some(app_data) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(app_data).join("elenchus");
        }
        if let Some(user_profile) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
            return PathBuf::from(user_profile)
                .join(".local")
                .join("share")
                .join("elenchus");
        }
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("elenchus");
    }
    std::env::temp_dir().join("elenchus")
}

#[derive(Debug, Clone)]
pub struct SessionStore {
    sessions_dir: PathBuf,
    history_dir: PathBuf,
}

impl SessionStore {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            sessions_dir: data_dir.join("sessions"),
            history_dir: data_dir.join("history"),
        }
    }

    fn path_for(&self, id: &str) -> PathBuf {
        self.sessions_dir.join(format!("{id}.json"))
    }

    fn history_path_for(&self, id: &str) -> PathBuf {
        self.history_dir.join(format!("{id}.json"))
    }

    fn persist_new(&self, mut session: Session) -> Result<Session, ElenchusError> {
        while self.path_for(&session.id).exists() || self.history_path_for(&session.id).exists() {
            session.id = gen_session_id();
        }
        self.save(&session)?;
        Ok(session)
    }

    // --- Active / paused sessions ---

    pub fn save(&self, session: &Session) -> Result<(), ElenchusError> {
        write_json_atomic(&self.sessions_dir, &session.id, session)
    }

    pub fn load(&self, id: &str) -> Result<Session, ElenchusError> {
        let path = self.path_for(id);
        if !path.exists() {
            return Err(ElenchusError::SessionNotFound { id: id.to_string() });
        }
        let raw = fs::read_to_string(&path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn delete(&self, id: &str) -> Result<(), ElenchusError> {
        let path = self.path_for(id);
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<Session>, ElenchusError> {
        let mut sessions: Vec<Session> = read_json_dir(&self.sessions_dir)?;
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

        let active: Vec<Session> = self
            .list()?
            .into_iter()
            .filter(|s| s.status == SessionStatus::Active)
            .collect();
        let mut iter = active.into_iter();
        match (iter.next(), iter.next()) {
            (None, _) => Err(ElenchusError::NoActiveSession),
            (Some(single), None) => Ok(single),
            (Some(first), Some(second)) => {
                let ids = [first, second]
                    .into_iter()
                    .chain(iter)
                    .map(|s| s.id)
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
        let mut iter = paused.into_iter();
        match (iter.next(), iter.next()) {
            (None, _) => Err(ElenchusError::NoPausedSession),
            (Some(single), None) => Ok(single),
            (Some(first), Some(second)) => {
                let ids = [first, second]
                    .into_iter()
                    .chain(iter)
                    .map(|s| s.id)
                    .collect::<Vec<_>>()
                    .join(", ");
                Err(ElenchusError::AmbiguousPausedSession { ids })
            }
        }
    }

    pub fn active_session_ids(&self) -> Result<Vec<String>, ElenchusError> {
        Ok(self
            .list()?
            .into_iter()
            .filter(|s| s.status == SessionStatus::Active)
            .map(|s| s.id)
            .collect())
    }

    /// Create a fresh session with a collision-free ID.
    pub fn create_session(
        &self,
        topic: &str,
        track: TrackKind,
        parent_id: Option<String>,
        parent_context: Option<ParentContext>,
    ) -> Result<Session, ElenchusError> {
        let session = Session::new(topic, track, parent_id, parent_context)?;
        self.persist_new(session)
    }

    /// Create a standalone cold review session (accepts optional `parent_id` seam for future continuation warm-ups).
    pub fn create_review_session(
        &self,
        completed: &CompletedSession,
        parent_id: Option<String>,
    ) -> Result<Session, ElenchusError> {
        let session = Session::new_review(completed, parent_id)?;
        self.persist_new(session)
    }

    // --- Completed history ---

    pub fn save_completed(&self, record: &CompletedSession) -> Result<(), ElenchusError> {
        write_json_atomic(&self.history_dir, &record.id, record)
    }

    pub fn load_completed(&self, id: &str) -> Result<CompletedSession, ElenchusError> {
        let path = self.history_path_for(id);
        if !path.exists() {
            return Err(ElenchusError::CompletedSessionNotFound { id: id.to_string() });
        }
        let raw = fs::read_to_string(&path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn list_completed(&self) -> Result<Vec<CompletedSession>, ElenchusError> {
        let mut records: Vec<CompletedSession> = read_json_dir(&self.history_dir)?;
        records.sort_by(|a, b| {
            b.completed_at_unix
                .cmp(&a.completed_at_unix)
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(records)
    }

    pub fn resolve_unpackable(
        &self,
        explicit_id: Option<&str>,
    ) -> Result<CompletedSession, ElenchusError> {
        if let Some(id) = explicit_id {
            return self.load_completed(id);
        }
        self.list_completed()?
            .into_iter()
            .find(|c| c.pending_count() > 0)
            .ok_or(ElenchusError::NoUnpackableSession)
    }

    // --- DSR review queries ---

    /// Check DSR review status for a single completed session (reusable seam for continuation warm-ups).
    pub fn check_review_status(
        &self,
        id: &str,
        now_unix: u64,
    ) -> Result<ReviewStatus, ElenchusError> {
        let completed = self.load_completed(id)?;
        Ok(completed.review.status(now_unix))
    }

    /// List due completed sessions sorted by descending retrievability (closest to 0.85 threshold first).
    pub fn due_reviews(
        &self,
        now_unix: u64,
    ) -> Result<Vec<(CompletedSession, ReviewStatus)>, ElenchusError> {
        let mut due: Vec<(CompletedSession, ReviewStatus)> = self
            .list_completed()?
            .into_iter()
            .filter_map(|c| {
                let status = c.review.status(now_unix);
                status.is_due.then_some((c, status))
            })
            .collect();
        due.sort_by(|(a, sa), (b, sb)| {
            sb.retrievability
                .total_cmp(&sa.retrievability)
                .then_with(|| {
                    a.review
                        .last_reviewed_at_unix
                        .cmp(&b.review.last_reviewed_at_unix)
                })
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(due)
    }

    /// List non-retired, not-yet-due completed sessions sorted by ascending retrievability (soonest due first).
    pub fn upcoming_reviews(
        &self,
        now_unix: u64,
        limit: usize,
    ) -> Result<Vec<(CompletedSession, ReviewStatus)>, ElenchusError> {
        let mut items: Vec<(CompletedSession, ReviewStatus)> = self
            .list_completed()?
            .into_iter()
            .filter_map(|c| {
                let status = c.review.status(now_unix);
                (!status.retired && !status.is_due).then_some((c, status))
            })
            .collect();
        items.sort_by(|(a, sa), (b, sb)| {
            sa.retrievability
                .total_cmp(&sb.retrievability)
                .then_with(|| {
                    a.review
                        .last_reviewed_at_unix
                        .cmp(&b.review.last_reviewed_at_unix)
                })
                .then_with(|| a.id.cmp(&b.id))
        });
        items.truncate(limit);
        Ok(items)
    }
}

fn write_json_atomic<T: Serialize>(dir: &Path, id: &str, value: &T) -> Result<(), ElenchusError> {
    fs::create_dir_all(dir)?;
    let path = dir.join(format!("{id}.json"));
    let tmp = dir.join(format!(".{id}.json.tmp"));
    let json = serde_json::to_string_pretty(value)?;
    fs::write(&tmp, json)?;
    fs::rename(&tmp, &path)?;
    Ok(())
}

fn read_json_dir<T: DeserializeOwned>(dir: &Path) -> Result<Vec<T>, ElenchusError> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with('.'))
        {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&path)
            && let Ok(item) = serde_json::from_str::<T>(&raw)
        {
            items.push(item);
        }
    }
    Ok(items)
}
