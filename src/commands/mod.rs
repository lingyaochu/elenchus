pub mod flow;
pub mod inspect;
pub mod lifecycle;
pub mod review;

use elenchus::error::ElenchusError;
use elenchus::prompt_loader::PromptLoader;
use elenchus::session::{Session, SessionStatus};
use elenchus::store::SessionStore;
use elenchus::telemetry::Telemetry;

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

impl<'a> AppContext<'a> {
    /// Resolve an active (or optionally paused) session and record it in `err_ctx`.
    pub fn load_active(&mut self, allow_paused: bool) -> Result<(Session, &'static str), ElenchusError> {
        let session = self.store.resolve(self.explicit_id, allow_paused)?;
        let phase = session.data.phase_machine_name();
        self.err_ctx.session_id = Some(session.id.clone());
        self.err_ctx.current_phase = Some(phase.to_string());
        Ok((session, phase))
    }

    /// Resolve a paused session for `resume` and record it in `err_ctx`.
    pub fn load_paused(&mut self) -> Result<(Session, &'static str), ElenchusError> {
        let session = self.store.resolve_paused(self.explicit_id)?;
        let phase = session.data.phase_machine_name();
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
        include_principles: bool,
    ) -> Result<(), ElenchusError> {
        let elapsed = session.touch();
        self.store.save(session)?;
        self.telemetry.record_transition(
            session,
            command,
            from_phase,
            session.data.phase_machine_name(),
            elapsed,
        );
        self.print_turn(session, include_principles);
        Ok(())
    }

    pub fn print_turn(&self, session: &Session, include_principles: bool) {
        println!("{}", session.format_progress());
        println!();
        println!("=== DIRECTIVE ===");
        println!(
            "{}",
            self.prompts.render_directive(
                session.data.directive_prompt_key(session.is_review()),
                include_principles,
            )
        );
    }

    pub fn maybe_resume_parent(&self, parent_id: Option<&str>) -> Result<bool, ElenchusError> {
        let Some(pid) = parent_id else {
            return Ok(false);
        };
        let Ok(mut parent) = self.store.load(pid) else {
            return Ok(false);
        };
        let from_phase = parent.data.phase_machine_name();
        let elapsed = parent.touch();
        parent.status = SessionStatus::Active;
        self.store.save(&parent)?;
        self.telemetry.record_transition(
            &parent,
            "auto_resume",
            from_phase,
            parent.data.phase_machine_name(),
            elapsed,
        );
        println!();
        println!("=== PARENT SESSION RESUMED ===");
        self.print_turn(&parent, true);
        Ok(true)
    }
}
