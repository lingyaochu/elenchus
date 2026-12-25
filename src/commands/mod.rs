pub mod flow;
pub mod inspect;
pub mod lifecycle;
pub mod review;

use elenchus::error::ElenchusError;
use elenchus::prompt_loader::PromptLoader;
use elenchus::review::format_days;
use elenchus::session::{Session, SessionStatus};
use elenchus::store::SessionStore;
use elenchus::telemetry::{Telemetry, Transition};
use elenchus::util::now_unix_secs;

pub struct ErrorContext {
    pub session_id: Option<String>,
    pub current_phase: Option<String>,
}

pub struct AppContext<'a> {
    pub store: &'a SessionStore,
    pub telemetry: &'a Telemetry,
    pub prompts: &'a PromptLoader,
    pub explicit_id: Option<&'a str>,
    pub err_ctx: &'a mut ErrorContext,
}

impl AppContext<'_> {
    /// Resolve an active (or optionally paused) session and record it in `err_ctx`.
    pub fn load_active(
        &mut self,
        allow_paused: bool,
    ) -> Result<(Session, &'static str), ElenchusError> {
        let session = self.store.resolve(self.explicit_id, allow_paused)?;
        let phase = session.phase_machine_name();
        self.err_ctx.session_id = Some(session.id.clone());
        self.err_ctx.current_phase = Some(phase.to_string());
        Ok((session, phase))
    }

    /// Resolve a paused session for `resume` and record it in `err_ctx`.
    pub fn load_paused(&mut self) -> Result<(Session, &'static str), ElenchusError> {
        let session = self.store.resolve_paused(self.explicit_id)?;
        let phase = session.phase_machine_name();
        self.err_ctx.session_id = Some(session.id.clone());
        self.err_ctx.current_phase = Some(phase.to_string());
        Ok((session, phase))
    }

    /// Persist a mutated session, log its phase transition, and print the next turn directive.
    pub fn commit_turn(
        &self,
        session: &mut Session,
        command: &str,
        from_phase: &str,
    ) -> Result<(), ElenchusError> {
        let elapsed = session.touch();
        self.store.save(session)?;
        self.telemetry.record_transition(
            session,
            Transition {
                cmd: command,
                from_phase,
                to_phase: session.phase_machine_name(),
                elapsed_sec: elapsed,
            },
        );
        self.print_turn(session);
        Ok(())
    }

    pub fn print_turn(&self, session: &Session) {
        println!("{}", session.render_turn(self.prompts));
    }

    /// Print the top optional due review item (excluding `exclude_id`), returning `true` if one was listed.
    pub fn print_optional_due_review(&self, exclude_id: &str) -> Result<bool, ElenchusError> {
        let Some((due_item, due_status)) = self
            .store
            .due_reviews(now_unix_secs())?
            .into_iter()
            .find(|(c, _)| c.id != exclude_id)
        else {
            return Ok(false);
        };
        println!();
        println!("=== DUE REVIEW (OPTIONAL) ===");
        println!(
            "  {} topic=\"{}\" (R={:.0}%, overdue {})",
            due_item.id,
            due_item.topic,
            due_status.retrievability * 100.0,
            format_days(-due_status.due_in_days)
        );
        println!(
            "  Optional 1-question cold review: `elenchus review --id {}`",
            due_item.id
        );
        Ok(true)
    }

    /// Record telemetry and print a concise notice for any prior active sessions auto-paused on switch.
    pub fn report_auto_paused(&self, paused: &[(Session, u64)]) {
        for (prev, elapsed) in paused {
            let phase = prev.phase_machine_name();
            self.telemetry.record_transition(
                prev,
                Transition {
                    cmd: "auto_pause",
                    from_phase: phase,
                    to_phase: phase,
                    elapsed_sec: *elapsed,
                },
            );
            println!(
                "Auto-paused previous active session `{}` (topic: \"{}\").\n",
                prev.id, prev.topic
            );
        }
    }

    /// The parent that resumes when `session` closes, if it still exists.
    pub fn parent_to_resume(&self, session: &Session) -> Option<Session> {
        session
            .parent_id
            .as_deref()
            .and_then(|pid| self.store.load(pid).ok())
    }

    pub fn resume_parent(&self, mut parent: Session) -> Result<(), ElenchusError> {
        let from_phase = parent.phase_machine_name();
        let elapsed = parent.touch();
        parent.status = SessionStatus::Active;
        self.store.save(&parent)?;
        self.telemetry.record_transition(
            &parent,
            Transition {
                cmd: "auto_resume",
                from_phase,
                to_phase: parent.phase_machine_name(),
                elapsed_sec: elapsed,
            },
        );
        println!();
        println!("=== PARENT SESSION RESUMED ===");
        self.print_turn(&parent);
        Ok(())
    }
}
