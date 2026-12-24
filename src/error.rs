use thiserror::Error;

#[derive(Debug, Error)]
pub enum ElenchusError {
    #[error(
        "No active session found. Start one with `elenchus start --topic \"<topic>\"` or inspect paused sessions with `elenchus list`."
    )]
    NoActiveSession,

    #[error("No paused session found to resume. Inspect sessions with `elenchus list`.")]
    NoPausedSession,

    #[error("Multiple active sessions found ({ids}). Specify one with `--session <id>`.")]
    AmbiguousSession { ids: String },

    #[error(
        "Multiple paused sessions found ({ids}). Specify one with `elenchus resume --session <id>`."
    )]
    AmbiguousPausedSession { ids: String },

    #[error(
        "Session `{id}` not found. Run `elenchus list` or `elenchus history` to inspect existing sessions."
    )]
    SessionNotFound { id: String },

    #[error(
        "Session `{id}` is paused (status: Paused). Finish or abort its subsession, or run `elenchus resume --session {id}` first."
    )]
    SessionPaused { id: String },

    #[error("Session `{id}` is already active.")]
    SessionAlreadyActive { id: String },

    #[error("Invalid command `{cmd}` in phase `{phase}`. Allowed commands here: {allowed}.")]
    InvalidPhase {
        cmd: String,
        phase: String,
        allowed: String,
    },

    #[error(
        "In phase `Verify`, use `elenchus verify --result fail --reason \"<err>\"` instead of `dissonance`."
    )]
    UseVerifyFailInVerifyPhase,

    #[error("`anchor` requires at least one non-empty learning slice via `--slices`.")]
    EmptySlices,

    #[error(
        "Too many slices ({count}; max {max}). Lock this session to one abstraction layer (3-4 cohesive slices) and encapsulate lower-level details with `--seal`."
    )]
    TooManySlices { count: usize, max: usize },

    #[error(
        "No completed sessions found. Complete a session with `elenchus finish --summary \"...\"` first."
    )]
    NoCompletedSession,

    #[error(
        "Completed session `{id}` not found. Run `elenchus history` to inspect completed sessions."
    )]
    CompletedSessionNotFound { id: String },

    #[error(
        "No completed session with pending sealed modules found to unpack. Run `elenchus list` or `elenchus history` to inspect completed sessions."
    )]
    NoUnpackableSession,

    #[error("Sealed module #{id} does not exist in completed session `{session_id}`.")]
    InvalidSealedItemId { session_id: String, id: u32 },

    #[error("`advance` requires at least one of `--complete`, `--prune`, or `--replan`.")]
    EmptyAdvance,

    #[error("Slice id #{id} does not exist in this session.")]
    InvalidSliceId { id: u32 },

    #[error("Slice id #{id} is already `{status}` and cannot be marked again.")]
    SliceAlreadySettled { id: u32, status: String },

    #[error(
        "Cannot enter Verify: {remaining} pending slice(s) remain ({ids}). Complete or prune them first."
    )]
    PendingSlicesRemain { remaining: usize, ids: String },

    #[error("Verify count must be between 1 and 3 (got {count}).")]
    InvalidVerifyCount { count: u8 },

    #[error("`verify --result fail` requires `--reason \"<concise error>\"`.")]
    MissingFailReason,

    #[error("`verify --result pass` requires `--scenario \"<one-line scenario summary>\"`.")]
    MissingScenario,

    #[error(
        "An active session ({ids}) is already running. Pause it with `elenchus pause` before starting a review."
    )]
    ActiveSessionExists { ids: String },

    #[error("Command `{cmd}` is not available in a cold review session.")]
    InvalidReviewCommand { cmd: String },

    #[error("{msg}")]
    ConflictingFlags { msg: String },

    #[error("Empty input for `{field}` is not allowed.")]
    EmptyField { field: &'static str },

    #[error(
        "Could not determine home directory (set `HOME` or `USERPROFILE`, or pass `--dir <skills-dir>`)."
    )]
    HomeDirNotFound,

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

impl ElenchusError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoActiveSession => "NO_ACTIVE_SESSION",
            Self::NoPausedSession => "NO_PAUSED_SESSION",
            Self::AmbiguousSession { .. } => "AMBIGUOUS_SESSION",
            Self::AmbiguousPausedSession { .. } => "AMBIGUOUS_PAUSED_SESSION",
            Self::SessionNotFound { .. } => "SESSION_NOT_FOUND",
            Self::SessionPaused { .. } => "SESSION_PAUSED",
            Self::SessionAlreadyActive { .. } => "SESSION_ALREADY_ACTIVE",
            Self::InvalidPhase { .. } => "INVALID_PHASE",
            Self::UseVerifyFailInVerifyPhase => "USE_VERIFY_FAIL",
            Self::EmptySlices => "EMPTY_SLICES",
            Self::TooManySlices { .. } => "TOO_MANY_SLICES",
            Self::NoCompletedSession => "NO_COMPLETED_SESSION",
            Self::CompletedSessionNotFound { .. } => "COMPLETED_SESSION_NOT_FOUND",
            Self::NoUnpackableSession => "NO_UNPACKABLE_SESSION",
            Self::InvalidSealedItemId { .. } => "INVALID_SEALED_ITEM_ID",
            Self::EmptyAdvance => "EMPTY_ADVANCE",
            Self::InvalidSliceId { .. } => "INVALID_SLICE_ID",
            Self::SliceAlreadySettled { .. } => "SLICE_ALREADY_SETTLED",
            Self::PendingSlicesRemain { .. } => "PENDING_SLICES_REMAIN",
            Self::InvalidVerifyCount { .. } => "INVALID_VERIFY_COUNT",
            Self::MissingFailReason => "MISSING_FAIL_REASON",
            Self::MissingScenario => "MISSING_SCENARIO",
            Self::ActiveSessionExists { .. } => "ACTIVE_SESSION_EXISTS",
            Self::InvalidReviewCommand { .. } => "INVALID_REVIEW_COMMAND",
            Self::ConflictingFlags { .. } => "CONFLICTING_FLAGS",
            Self::EmptyField { .. } => "EMPTY_FIELD",
            Self::HomeDirNotFound => "HOME_DIR_NOT_FOUND",
            Self::Io(_) => "IO_ERROR",
            Self::Json(_) => "JSON_ERROR",
        }
    }
}
