mod commands;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};

use commands::{
    AppContext, ErrorContext, flow, inspect, lifecycle, review, review::ReviewAction,
    skill as skill_cmd,
};
use elenchus::error::ElenchusError;
use elenchus::prompt_loader::PromptLoader;
use elenchus::skill::Harness;
use elenchus::store::{SessionStore, resolve_data_dir};
use elenchus::telemetry::{AbortReason, Telemetry};
use elenchus::tracks::TrackKind;
use elenchus::tracks::theory::{CognitiveLevel, VerifyAttempt};

#[derive(Debug, Parser)]
#[command(
    name = "elenchus",
    version,
    about = "Socratic depth-learning state machine CLI for AI agent harnesses"
)]
struct Cli {
    /// Target session ID (optional when only one active/paused session matches)
    #[arg(long, global = true)]
    session: Option<String>,

    /// Disable local telemetry logging (events.jsonl)
    #[arg(long, global = true)]
    no_telemetry: bool,

    /// Override directory containing custom Markdown prompt templates
    #[arg(long, global = true)]
    prompts_dir: Option<PathBuf>,

    /// Override root data directory for sessions and telemetry
    #[arg(long, global = true, hide = true)]
    data_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum VerifyResult {
    Pass,
    Fail,
}

#[derive(Debug, Args)]
#[group(id = "skill_target", required = true, multiple = true)]
struct SkillTargetArgs {
    /// Target agent harness(es); repeatable or comma-separated (required unless --dir is passed)
    #[arg(long, value_enum, value_delimiter = ',', num_args = 1.., group = "skill_target")]
    harness: Vec<Harness>,
    /// Custom skills root directory (installs/removes `<dir>/elenchus/SKILL.md`)
    #[arg(long, num_args = 1.., group = "skill_target")]
    dir: Vec<PathBuf>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Start a new learning session in Phase A (Probe)
    Start {
        /// Topic to study
        #[arg(long)]
        topic: String,
        /// Learning track (defaults to theory)
        #[arg(long, value_enum, default_value_t = TrackKind::Theory)]
        track: TrackKind,
    },
    /// Start a 1-question cold DSR review (or retire/unretire a completed topic)
    Review {
        /// Review a specific completed session ID (works even if not yet due)
        #[arg(long, group = "review_mode")]
        id: Option<String>,
        /// Retire a completed session from future review recommendations
        #[arg(long, group = "review_mode")]
        retire: Option<String>,
        /// Re-enable a retired completed session for future reviews
        #[arg(long, group = "review_mode")]
        unretire: Option<String>,
    },
    /// Show current session progress and active directive
    Status,
    /// List all active/paused sessions and pending unpackable sealed modules
    List,
    /// List completed sessions (newest first) with optional keyword filter
    History {
        /// Maximum number of completed sessions to display (ignored when --all is set)
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// Show all completed sessions without limit
        #[arg(long)]
        all: bool,
        /// Optional case-insensitive filter matched against topic, summary, slices, sealed items, and misconceptions
        #[arg(long)]
        query: Option<String>,
    },
    /// Show detailed summary of a completed (or active/paused) session by ID (defaults to latest completed)
    Show {
        /// Session ID to inspect (can also be passed via --session <id>)
        id: Option<String>,
    },
    /// Phase A -> B: set cognitive level, cohesive slices (1..=5), and sealed lower-layer interfaces
    Anchor {
        #[arg(long, value_enum)]
        level: CognitiveLevel,
        /// Optional refined topic locked to the current abstraction layer
        #[arg(long)]
        topic: Option<String>,
        #[arg(long, num_args = 1.., required = true)]
        slices: Vec<String>,
        /// Encapsulated lower-layer modules (name + one-line interface; 2-4 immediate next-layer items)
        #[arg(long, num_args = 1..)]
        seal: Vec<String>,
    },
    /// Phase B: mark completed/pruned slices, optionally replan, and enter Phase C when done
    Advance {
        #[arg(long, num_args = 1..)]
        complete: Vec<u32>,
        #[arg(long, num_args = 1..)]
        prune: Vec<u32>,
        #[arg(long, num_args = 1..)]
        replan: Option<Vec<String>>,
        /// Number of open-ended verification scenarios (1..=3) when finishing the last slice
        #[arg(long)]
        verify_count: Option<u8>,
    },
    /// Phase C: record open-ended verification result (pass or fail)
    Verify {
        #[arg(long, value_enum)]
        result: VerifyResult,
        /// Concise description of the error (required when --result fail)
        #[arg(long)]
        reason: Option<String>,
        /// Concise one-line summary of the tested scenario (required when --result pass)
        #[arg(long)]
        scenario: Option<String>,
        /// Mark a passed verification as hard (hesitated or needed minor re-angling without hitting D)
        #[arg(long, default_value_t = false)]
        hard: bool,
    },
    /// Phase B or E -> D: enter cognitive dissonance remodeling on core error
    Dissonance {
        #[arg(long)]
        reason: String,
    },
    /// Phase D: increment self-correction failure count and escalate scaffolding
    Fail,
    /// Phase D -> `return_to`: resolve contradiction and return to interrupted phase
    Resolve {
        #[arg(long, value_enum)]
        level: Option<CognitiveLevel>,
    },
    /// Any phase: pause current session and open an independent nested prerequisite session
    Subsession {
        #[arg(long)]
        topic: String,
        #[arg(long, value_enum, default_value_t = TrackKind::Theory)]
        track: TrackKind,
    },
    /// Any phase: encapsulate a lower-layer detail or prerequisite as an interface-only boundary
    Seal {
        #[arg(long)]
        item: String,
    },
    /// Open a sealed module from a completed session as a focused next-layer session
    Unpack {
        /// Completed session ID (defaults to the most recent completed session with pending sealed modules)
        #[arg(long)]
        from: Option<String>,
        /// Sealed module number (#id) to unpack
        #[arg(long)]
        id: u32,
        /// Learning track (defaults to theory)
        #[arg(long, value_enum, default_value_t = TrackKind::Theory)]
        track: TrackKind,
    },
    /// Pause the current active session (e.g. for external self-study)
    Pause,
    /// Resume a paused session
    Resume,
    /// Phase E -> Finished: close session, archive summary to history, and auto-resume parent if nested
    Finish {
        /// Concise 1-2 sentence core takeaway saved to completed history (required)
        #[arg(long)]
        summary: String,
    },
    /// Abort and delete the session immediately
    Abort {
        #[arg(long, value_enum)]
        reason: Option<AbortReason>,
    },
    /// Install the embedded Elenchus skill into the specified agent harness(es) or skills directory
    SkillInstall(SkillTargetArgs),
    /// Uninstall the Elenchus skill from the specified agent harness(es) or skills directory
    SkillUninstall(SkillTargetArgs),
}

impl Command {
    fn name(&self) -> &'static str {
        match self {
            Self::Start { .. } => "start",
            Self::Review { .. } => "review",
            Self::Status => "status",
            Self::List => "list",
            Self::History { .. } => "history",
            Self::Show { .. } => "show",
            Self::Anchor { .. } => "anchor",
            Self::Advance { .. } => "advance",
            Self::Verify { .. } => "verify",
            Self::Dissonance { .. } => "dissonance",
            Self::Fail => "fail",
            Self::Resolve { .. } => "resolve",
            Self::Subsession { .. } => "subsession",
            Self::Seal { .. } => "seal",
            Self::Unpack { .. } => "unpack",
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::Finish { .. } => "finish",
            Self::Abort { .. } => "abort",
            Self::SkillInstall(_) => "skill-install",
            Self::SkillUninstall(_) => "skill-uninstall",
        }
    }
}

fn dispatch(cmd: &Command, ctx: &mut AppContext<'_>) -> Result<(), ElenchusError> {
    match cmd {
        Command::Start { topic, track } => lifecycle::start(ctx, topic, *track),
        Command::Review {
            id,
            retire,
            unretire,
        } => {
            let action = if let Some(tid) = retire.as_deref() {
                ReviewAction::Retire(tid)
            } else if let Some(tid) = unretire.as_deref() {
                ReviewAction::Unretire(tid)
            } else {
                ReviewAction::Start(id.as_deref())
            };
            review::review(ctx, action)
        }
        Command::Status => inspect::status(ctx),
        Command::List => inspect::list(ctx),
        Command::History { limit, all, query } => {
            inspect::history(ctx, *limit, *all, query.as_deref())
        }
        Command::Show { id } => inspect::show(ctx, id.as_deref()),
        Command::Anchor {
            level,
            topic,
            slices,
            seal,
        } => flow::anchor(ctx, *level, topic.as_deref(), slices, seal),
        Command::Advance {
            complete,
            prune,
            replan,
            verify_count,
        } => flow::advance(ctx, complete, prune, replan.as_deref(), *verify_count),
        Command::Verify {
            result,
            reason,
            scenario,
            hard,
        } => {
            let attempt = match result {
                VerifyResult::Pass => VerifyAttempt::Pass {
                    scenario: scenario.as_deref(),
                    hard: *hard,
                },
                VerifyResult::Fail => VerifyAttempt::Fail {
                    reason: reason.as_deref(),
                },
            };
            flow::verify(ctx, attempt)
        }
        Command::Dissonance { reason } => flow::dissonance(ctx, reason),
        Command::Fail => flow::fail(ctx),
        Command::Resolve { level } => flow::resolve(ctx, *level),
        Command::Subsession { topic, track } => lifecycle::subsession(ctx, topic, *track),
        Command::Seal { item } => lifecycle::seal(ctx, item),
        Command::Unpack { from, id, track } => lifecycle::unpack(ctx, from.as_deref(), *id, *track),
        Command::Pause => lifecycle::pause(ctx),
        Command::Resume => lifecycle::resume(ctx),
        Command::Finish { summary } => lifecycle::finish(ctx, summary),
        Command::Abort { reason } => lifecycle::abort(ctx, *reason),
        Command::SkillInstall(_) | Command::SkillUninstall(_) => unreachable!(),
    }
}

fn run_skill_result(res: Result<(), ElenchusError>) -> ExitCode {
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error [{}]: {err}", err.code());
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    if let Command::SkillInstall(args) = &cli.command {
        return run_skill_result(skill_cmd::install(&args.harness, &args.dir));
    }
    if let Command::SkillUninstall(args) = &cli.command {
        return run_skill_result(skill_cmd::uninstall(&args.harness, &args.dir));
    }

    let data_dir = resolve_data_dir(cli.data_dir.clone());
    let store = SessionStore::new(&data_dir);
    let telemetry = Telemetry::new(&data_dir, cli.no_telemetry);
    let prompts = PromptLoader::new(cli.prompts_dir.clone());

    let mut err_ctx = ErrorContext {
        session_id: cli.session.clone(),
        current_phase: None,
    };
    let mut ctx = AppContext {
        store: &store,
        telemetry: &telemetry,
        prompts: &prompts,
        explicit_id: cli.session.as_deref(),
        err_ctx: &mut err_ctx,
    };

    if let Err(err) = dispatch(&cli.command, &mut ctx) {
        telemetry.record_error(
            err_ctx.session_id.as_deref(),
            cli.command.name(),
            err_ctx.current_phase.as_deref(),
            err.code(),
        );
        eprintln!("Error [{}]: {}", err.code(), err);
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
