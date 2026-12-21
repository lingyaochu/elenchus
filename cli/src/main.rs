use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};

use elenchus::error::ElenchusError;
use elenchus::prompt_loader::{PromptKey, PromptLoader};
use elenchus::session::{
    extract_module_topic, resolve_data_dir, ParentContext, Session, SessionStatus, SessionStore,
};
use elenchus::telemetry::{AbortReason, Telemetry};
use elenchus::tracks::theory::CognitiveLevel;
use elenchus::tracks::TrackKind;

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
enum VerifyResult {
    Pass,
    Fail,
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
    /// Show current session progress and active directive
    Status,
    /// List all active/paused sessions and pending unpackable capsules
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
    },
    /// Phase B or E -> D: enter cognitive dissonance remodeling on core error
    Dissonance {
        #[arg(long)]
        reason: String,
    },
    /// Phase D: increment self-correction failure count and escalate scaffolding
    Fail,
    /// Phase D -> return_to: resolve contradiction and return to interrupted phase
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
    #[command(alias = "blackbox")]
    Seal {
        #[arg(long)]
        item: String,
    },
    /// Open a sealed module from a finished session as a focused next-layer session
    Unpack {
        /// Completed capsule ID (defaults to the most recent capsule with un-unpacked items)
        #[arg(long)]
        from: Option<String>,
        /// Sealed item number (#id) to unpack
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
    /// Phase E -> Finished: close session, persist summary/capsule to history, and auto-resume parent if nested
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
}

impl Command {
    fn name(&self) -> &'static str {
        match self {
            Self::Start { .. } => "start",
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
        }
    }
}

struct ErrorContext {
    session_id: Option<String>,
    current_phase: Option<String>,
}

fn print_session_turn(session: &Session, prompts: &PromptLoader, include_principles: bool) {
    println!("{}", session.format_progress());
    println!();
    println!("=== DIRECTIVE ===");
    println!(
        "{}",
        prompts.render_directive(session.data.directive_prompt_key(), include_principles)
    );
}

fn maybe_resume_parent(
    parent_id: Option<&str>,
    store: &SessionStore,
    telemetry: &Telemetry,
    prompts: &PromptLoader,
) -> Result<bool, ElenchusError> {
    let Some(pid) = parent_id else {
        return Ok(false);
    };
    let Ok(mut parent) = store.load(pid) else {
        return Ok(false);
    };
    let from_phase = parent.data.phase_machine_name();
    let elapsed = parent.touch();
    parent.status = SessionStatus::Active;
    store.save(&parent)?;
    telemetry.record_transition(
        &parent,
        "auto_resume",
        from_phase,
        parent.data.phase_machine_name(),
        elapsed,
    );
    println!();
    println!("=== PARENT SESSION RESUMED ===");
    print_session_turn(&parent, prompts, true);
    Ok(true)
}

fn run(
    cli: &Cli,
    store: &SessionStore,
    telemetry: &Telemetry,
    prompts: &PromptLoader,
    err_ctx: &mut ErrorContext,
) -> Result<(), ElenchusError> {
    let explicit_id = cli.session.as_deref();

    match &cli.command {
        Command::Start { topic, track } => {
            let session = store.create_session(topic.clone(), *track, None, None)?;
            telemetry.record_transition(
                &session,
                "start",
                "none",
                session.data.phase_machine_name(),
                0,
            );
            print_session_turn(&session, prompts, true);
        }

        Command::List => {
            let sessions = store.list()?;
            if sessions.is_empty() {
                println!("No active or paused sessions.");
            } else {
                println!("Sessions ({}):", sessions.len());
                for s in sessions {
                    let parent = s
                        .parent_id
                        .as_deref()
                        .map(|p| format!(" parent={p}"))
                        .unwrap_or_default();
                    println!(
                        "  {} [{}] track={} phase={} topic=\"{}\"{} updated={}",
                        s.id,
                        s.status,
                        s.data.kind(),
                        s.data.phase_display(),
                        s.topic,
                        parent,
                        s.updated_at
                    );
                }
            }

            let all_capsules = store.list_capsules()?;
            let capsules: Vec<_> = all_capsules
                .iter()
                .filter(|c| c.pending_count() > 0)
                .take(5)
                .collect();
            if !capsules.is_empty() {
                println!();
                println!("Unpackable Capsules ({}):", capsules.len());
                for c in capsules {
                    println!(
                        "  {} topic=\"{}\" ({}/{} remaining)",
                        c.id,
                        c.topic,
                        c.pending_count(),
                        c.items.len()
                    );
                    for item in &c.items {
                        let mark = if item.unpacked { "[x]" } else { "[ ]" };
                        println!("    {} #{}: {}", mark, item.id, item.item);
                    }
                }
            }
            if !all_capsules.is_empty() {
                println!();
                println!(
                    "Completed History: {} session(s) (run `elenchus history` to browse, `elenchus show <id>` for summary).",
                    all_capsules.len()
                );
            }
        }

        Command::History { limit, all, query } => {
            let all_completed = store.list_capsules()?;
            if all_completed.is_empty() {
                println!("No completed sessions.");
                return Ok(());
            }

            let cleaned_query = query
                .as_deref()
                .map(str::trim)
                .filter(|q| !q.is_empty());

            let matched: Vec<_> = all_completed
                .into_iter()
                .filter(|c| match cleaned_query {
                    Some(q) => c.matches_query(q),
                    None => true,
                })
                .collect();

            if matched.is_empty() {
                println!(
                    "No completed sessions matching \"{}\".",
                    cleaned_query.unwrap_or_default()
                );
                return Ok(());
            }

            let total_matched = matched.len();
            let shown_items: Vec<_> = if *all {
                matched
            } else {
                matched.into_iter().take(*limit).collect()
            };

            let heading_filter = cleaned_query
                .map(|q| format!(" matching \"{q}\""))
                .unwrap_or_default();
            if shown_items.len() < total_matched {
                println!(
                    "Completed Sessions{} (showing {} of {}; pass --all for full list):",
                    heading_filter,
                    shown_items.len(),
                    total_matched
                );
            } else {
                println!(
                    "Completed Sessions{} ({}):",
                    heading_filter,
                    shown_items.len()
                );
            }

            for c in &shown_items {
                let relation = if let Some(pid) = &c.parent_id {
                    format!(" [subsession of {pid}]")
                } else if let Some(ctx) = &c.unpacked_from {
                    format!(" [unpacked from {}]", ctx.from_session_id)
                } else {
                    String::new()
                };

                let mut meta = Vec::new();
                if !c.slices.is_empty() {
                    meta.push(format!("slices={}", c.slices.len()));
                }
                if !c.items.is_empty() {
                    meta.push(format!("sealed={}/{}", c.pending_count(), c.items.len()));
                }
                if !c.misconceptions.is_empty() {
                    meta.push(format!("misconceptions={}", c.misconceptions.len()));
                }
                let meta_str = if meta.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", meta.join(", "))
                };

                println!(
                    "  {} [{}] topic=\"{}\"{}{}",
                    c.id, c.completed_at, c.topic, relation, meta_str
                );
                if let Some(summary) = &c.summary {
                    println!("    summary: {}", summary);
                }
            }
            println!();
            println!("Inspect full details with: `elenchus show <id>`");
        }

        Command::Show { id } => {
            let target_id = id.as_deref().or(explicit_id);
            let all_completed = store.list_capsules()?;

            if let Some(tid) = target_id {
                err_ctx.session_id = Some(tid.to_string());
                if let Some(record) = all_completed.iter().find(|c| c.id == tid) {
                    println!("{}", record.format_detail(&all_completed));
                } else if let Ok(active) = store.load(tid) {
                    println!("{}", active.format_progress());
                } else {
                    return Err(ElenchusError::SessionNotFound {
                        id: tid.to_string(),
                    });
                }
            } else if let Some(latest) = all_completed.first() {
                err_ctx.session_id = Some(latest.id.clone());
                println!("{}", latest.format_detail(&all_completed));
            } else {
                return Err(ElenchusError::NoCompletedSession);
            }
        }

        Command::Status => {
            let allow_paused = explicit_id.is_some();
            let session = store.resolve(explicit_id, allow_paused)?;
            err_ctx.session_id = Some(session.id.clone());
            err_ctx.current_phase = Some(session.data.phase_machine_name().to_string());
            print_session_turn(&session, prompts, true);
        }

        Command::Anchor {
            level,
            topic,
            slices,
            seal,
        } => {
            let mut session = store.resolve(explicit_id, false)?;
            err_ctx.session_id = Some(session.id.clone());
            let from_phase = session.data.phase_machine_name();
            err_ctx.current_phase = Some(from_phase.to_string());

            if let Some(refined) = topic {
                session.set_topic(refined.clone())?;
            }
            for item in seal {
                session.add_sealed(item.clone())?;
            }
            session.data.as_theory_mut().anchor(*level, slices.clone())?;
            let elapsed = session.touch();
            store.save(&session)?;
            telemetry.record_transition(
                &session,
                "anchor",
                from_phase,
                session.data.phase_machine_name(),
                elapsed,
            );
            print_session_turn(&session, prompts, false);
        }

        Command::Advance {
            complete,
            prune,
            replan,
            verify_count,
        } => {
            let mut session = store.resolve(explicit_id, false)?;
            err_ctx.session_id = Some(session.id.clone());
            let from_phase = session.data.phase_machine_name();
            err_ctx.current_phase = Some(from_phase.to_string());

            session
                .data
                .as_theory_mut()
                .advance(complete, prune, replan.clone(), *verify_count)?;
            let elapsed = session.touch();
            store.save(&session)?;
            telemetry.record_transition(
                &session,
                "advance",
                from_phase,
                session.data.phase_machine_name(),
                elapsed,
            );
            print_session_turn(&session, prompts, false);
        }

        Command::Verify { result, reason } => {
            let mut session = store.resolve(explicit_id, false)?;
            err_ctx.session_id = Some(session.id.clone());
            let from_phase = session.data.phase_machine_name();
            err_ctx.current_phase = Some(from_phase.to_string());

            let pass = matches!(result, VerifyResult::Pass);
            session.data.as_theory_mut().verify(pass, reason.clone())?;
            let elapsed = session.touch();
            store.save(&session)?;
            telemetry.record_transition(
                &session,
                "verify",
                from_phase,
                session.data.phase_machine_name(),
                elapsed,
            );
            print_session_turn(&session, prompts, false);
        }

        Command::Dissonance { reason } => {
            let mut session = store.resolve(explicit_id, false)?;
            err_ctx.session_id = Some(session.id.clone());
            let from_phase = session.data.phase_machine_name();
            err_ctx.current_phase = Some(from_phase.to_string());

            session
                .data
                .as_theory_mut()
                .enter_dissonance(reason.clone())?;
            let elapsed = session.touch();
            store.save(&session)?;
            telemetry.record_transition(
                &session,
                "dissonance",
                from_phase,
                session.data.phase_machine_name(),
                elapsed,
            );
            print_session_turn(&session, prompts, false);
        }

        Command::Fail => {
            let mut session = store.resolve(explicit_id, false)?;
            err_ctx.session_id = Some(session.id.clone());
            let from_phase = session.data.phase_machine_name();
            err_ctx.current_phase = Some(from_phase.to_string());

            session.data.as_theory_mut().record_dissonance_fail()?;
            let elapsed = session.touch();
            store.save(&session)?;
            telemetry.record_transition(
                &session,
                "fail",
                from_phase,
                session.data.phase_machine_name(),
                elapsed,
            );
            print_session_turn(&session, prompts, false);
        }

        Command::Resolve { level } => {
            let mut session = store.resolve(explicit_id, false)?;
            err_ctx.session_id = Some(session.id.clone());
            let from_phase = session.data.phase_machine_name();
            err_ctx.current_phase = Some(from_phase.to_string());

            session.data.as_theory_mut().resolve_dissonance(*level)?;
            let elapsed = session.touch();
            store.save(&session)?;
            telemetry.record_transition(
                &session,
                "resolve",
                from_phase,
                session.data.phase_machine_name(),
                elapsed,
            );
            print_session_turn(&session, prompts, false);
        }

        Command::Subsession { topic, track } => {
            let mut parent = store.resolve(explicit_id, false)?;
            err_ctx.session_id = Some(parent.id.clone());
            let parent_phase = parent.data.phase_machine_name();
            err_ctx.current_phase = Some(parent_phase.to_string());

            // Validate child topic before pausing parent.
            let child =
                store.create_session(topic.clone(), *track, Some(parent.id.clone()), None)?;
            let elapsed = parent.touch();
            parent.status = SessionStatus::Paused;
            parent.subsession_count += 1;
            store.save(&parent)?;

            telemetry.record_transition(
                &parent,
                "subsession_pause",
                parent_phase,
                parent_phase,
                elapsed,
            );
            telemetry.record_transition(
                &child,
                "subsession",
                "none",
                child.data.phase_machine_name(),
                0,
            );
            print_session_turn(&child, prompts, true);
        }

        Command::Seal { item } => {
            let mut session = store.resolve(explicit_id, false)?;
            err_ctx.session_id = Some(session.id.clone());
            let phase = session.data.phase_machine_name();
            err_ctx.current_phase = Some(phase.to_string());

            session.add_sealed(item.clone())?;
            let elapsed = session.touch();
            store.save(&session)?;
            telemetry.record_transition(&session, "seal", phase, phase, elapsed);
            print_session_turn(&session, prompts, false);
        }

        Command::Unpack { from, id, track } => {
            let mut capsule = store.resolve_capsule(from.as_deref())?;
            let target = capsule
                .items
                .iter_mut()
                .find(|i| i.id == *id)
                .ok_or_else(|| ElenchusError::InvalidSealedItemId {
                    capsule_id: capsule.id.clone(),
                    id: *id,
                })?;
            let interface = target.item.clone();
            let topic = extract_module_topic(&interface);
            target.unpacked = true;

            let parent_ctx = ParentContext {
                from_session_id: capsule.id.clone(),
                from_topic: capsule.topic.clone(),
                from_summary: capsule.summary.clone(),
                interface,
            };
            let session = store.create_session(topic, *track, None, Some(parent_ctx))?;
            store.save_capsule(&capsule)?;
            telemetry.record_transition(
                &session,
                "unpack",
                "none",
                session.data.phase_machine_name(),
                0,
            );
            print_session_turn(&session, prompts, true);
        }

        Command::Pause => {
            let mut session = store.resolve(explicit_id, false)?;
            err_ctx.session_id = Some(session.id.clone());
            let phase = session.data.phase_machine_name();
            err_ctx.current_phase = Some(phase.to_string());

            let elapsed = session.touch();
            session.status = SessionStatus::Paused;
            session.pause_count += 1;
            store.save(&session)?;
            telemetry.record_transition(&session, "pause", phase, phase, elapsed);
            println!(
                "Session `{}` (topic: \"{}\") paused in {}. Resume later with `elenchus resume --session {}`.",
                session.id,
                session.topic,
                session.data.phase_display(),
                session.id
            );
        }

        Command::Resume => {
            let mut session = store.resolve_paused(explicit_id)?;
            err_ctx.session_id = Some(session.id.clone());
            let phase = session.data.phase_machine_name();
            err_ctx.current_phase = Some(phase.to_string());

            let elapsed = session.touch();
            session.status = SessionStatus::Active;
            store.save(&session)?;
            telemetry.record_transition(&session, "resume", phase, phase, elapsed);
            print_session_turn(&session, prompts, true);
        }

        Command::Finish { summary } => {
            let mut session = store.resolve(explicit_id, false)?;
            err_ctx.session_id = Some(session.id.clone());
            let from_phase = session.data.phase_machine_name();
            err_ctx.current_phase = Some(from_phase.to_string());

            session.data.as_theory_mut().finish()?;
            let record = session.into_capsule(summary.clone())?;
            let elapsed = session.touch();
            store.save_capsule(&record)?;
            telemetry.record_transition(&session, "finish", from_phase, "finished", elapsed);
            telemetry.record_summary(&session, "finished", None, None);
            store.delete(&session.id)?;

            println!("=== SESSION FINISHED ===");
            println!(
                "Session `{}` (topic: \"{}\") completed and archived to history.",
                session.id, session.topic
            );
            if session.parent_id.is_none() && !record.items.is_empty() {
                println!();
                println!("=== SEALED MODULES (OPTIONAL NEXT-LAYER UNPACK) ===");
                println!("Capsule: {}", record.id);
                for item in &record.items {
                    println!("  #{}: {}", item.id, item.item);
                }
                println!(
                    "To drill into any module later: `elenchus unpack --from {} --id <n>`",
                    record.id
                );
            }
            println!();
            println!("=== DIRECTIVE ===");
            println!("{}", prompts.render_directive(PromptKey::TheoryFinished, false));

            maybe_resume_parent(session.parent_id.as_deref(), store, telemetry, prompts)?;
        }

        Command::Abort { reason } => {
            let allow_paused = explicit_id.is_some();
            let mut session = store.resolve(explicit_id, allow_paused)?;
            err_ctx.session_id = Some(session.id.clone());
            let from_phase = session.data.phase_machine_name();
            err_ctx.current_phase = Some(from_phase.to_string());

            let elapsed = session.touch();
            telemetry.record_transition(&session, "abort", from_phase, "aborted", elapsed);
            telemetry.record_summary(&session, "aborted", *reason, Some(from_phase));
            store.delete(&session.id)?;

            println!(
                "Session `{}` (topic: \"{}\") aborted and cleaned up.",
                session.id, session.topic
            );

            let resumed =
                maybe_resume_parent(session.parent_id.as_deref(), store, telemetry, prompts)?;
            if !resumed {
                println!("Exit Elenchus mode and return to normal assistant behavior.");
            }
        }
    }

    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let data_dir = resolve_data_dir(cli.data_dir.clone());
    let store = SessionStore::new(&data_dir);
    let telemetry = Telemetry::new(&data_dir, cli.no_telemetry);
    let prompts = PromptLoader::new(cli.prompts_dir.clone());

    let mut err_ctx = ErrorContext {
        session_id: cli.session.clone(),
        current_phase: None,
    };

    if let Err(err) = run(&cli, &store, &telemetry, &prompts, &mut err_ctx) {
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
