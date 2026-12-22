use elenchus::error::ElenchusError;
use elenchus::prompt_loader::PromptKey;
use elenchus::review::format_days;
use elenchus::session::{extract_module_topic, ParentContext, SessionStatus};
use elenchus::telemetry::AbortReason;
use elenchus::tracks::TrackKind;
use elenchus::util::now_unix_secs;

use crate::commands::review::settle_review_abort;
use crate::commands::AppContext;

pub fn start(ctx: &AppContext<'_>, topic: &str, track: TrackKind) -> Result<(), ElenchusError> {
    let session = ctx
        .store
        .create_session(topic.to_string(), track, None, None)?;
    ctx.telemetry.record_transition(
        &session,
        "start",
        "none",
        session.data.phase_machine_name(),
        0,
    );
    ctx.print_turn(&session, true);
    Ok(())
}

pub fn subsession(
    ctx: &mut AppContext<'_>,
    topic: &str,
    track: TrackKind,
) -> Result<(), ElenchusError> {
    let (mut parent, parent_phase) = ctx.load_active(false)?;
    parent.reject_if_review("subsession")?;

    // Validate child topic before pausing parent.
    let child =
        ctx.store
            .create_session(topic.to_string(), track, Some(parent.id.clone()), None)?;
    let elapsed = parent.touch();
    parent.status = SessionStatus::Paused;
    parent.subsession_count += 1;
    ctx.store.save(&parent)?;

    ctx.telemetry.record_transition(
        &parent,
        "subsession_pause",
        parent_phase,
        parent_phase,
        elapsed,
    );
    ctx.telemetry.record_transition(
        &child,
        "subsession",
        "none",
        child.data.phase_machine_name(),
        0,
    );
    ctx.print_turn(&child, true);
    Ok(())
}

pub fn seal(ctx: &mut AppContext<'_>, item: &str) -> Result<(), ElenchusError> {
    let (mut session, phase) = ctx.load_active(false)?;
    session.reject_if_review("seal")?;

    session.add_sealed(item.to_string())?;
    ctx.commit_turn(&mut session, "seal", phase, false)
}

pub fn unpack(
    ctx: &AppContext<'_>,
    from: Option<&str>,
    id: u32,
    track: TrackKind,
) -> Result<(), ElenchusError> {
    let mut completed = ctx.store.resolve_unpackable(from)?;
    let target = completed
        .sealed
        .iter_mut()
        .find(|i| i.id == id)
        .ok_or_else(|| ElenchusError::InvalidSealedItemId {
            session_id: completed.id.clone(),
            id,
        })?;
    let interface = target.item.clone();
    let topic = extract_module_topic(&interface);
    target.unpacked = true;

    let parent_ctx = ParentContext {
        from_session_id: completed.id.clone(),
        from_topic: completed.topic.clone(),
        from_summary: completed.summary.clone(),
        interface,
    };
    let session = ctx
        .store
        .create_session(topic, track, None, Some(parent_ctx))?;
    ctx.store.save_completed(&completed)?;
    ctx.telemetry.record_transition(
        &session,
        "unpack",
        "none",
        session.data.phase_machine_name(),
        0,
    );
    ctx.print_turn(&session, true);
    Ok(())
}

pub fn pause(ctx: &mut AppContext<'_>) -> Result<(), ElenchusError> {
    let (mut session, phase) = ctx.load_active(false)?;
    let elapsed = session.touch();
    session.status = SessionStatus::Paused;
    session.pause_count += 1;
    ctx.store.save(&session)?;
    ctx.telemetry
        .record_transition(&session, "pause", phase, phase, elapsed);
    println!(
        "Session `{}` (topic: \"{}\") paused in {}. Resume later with `elenchus resume --session {}`.",
        session.id,
        session.topic,
        session.data.phase_display(),
        session.id
    );
    Ok(())
}

pub fn resume(ctx: &mut AppContext<'_>) -> Result<(), ElenchusError> {
    let (mut session, phase) = ctx.load_paused()?;
    session.status = SessionStatus::Active;
    ctx.commit_turn(&mut session, "resume", phase, true)
}

pub fn finish(ctx: &mut AppContext<'_>, summary: &str) -> Result<(), ElenchusError> {
    let (mut session, from_phase) = ctx.load_active(false)?;
    session.reject_if_review("finish")?;

    session.data.as_theory_mut().finish()?;
    let record = session.into_completed(summary.to_string())?;
    let elapsed = session.touch();
    ctx.store.save_completed(&record)?;
    ctx.telemetry
        .record_transition(&session, "finish", from_phase, "finished", elapsed);
    ctx.telemetry
        .record_summary(&session, "finished", None, None);
    ctx.store.delete(&session.id)?;

    println!("=== SESSION FINISHED ===");
    println!(
        "Session `{}` (topic: \"{}\") completed and archived to history.",
        session.id, session.topic
    );
    if session.parent_id.is_none() && !record.sealed.is_empty() {
        println!();
        println!("=== SEALED MODULES (OPTIONAL NEXT-LAYER UNPACK) ===");
        println!("Session: {}", record.id);
        for item in &record.sealed {
            println!("  #{}: {}", item.id, item.item);
        }
        println!(
            "To drill into any module later: `elenchus unpack --from {} --id <n>`",
            record.id
        );
    }
    if session.parent_id.is_none()
        && let Some((due_item, due_status)) = ctx
            .store
            .due_reviews(now_unix_secs())?
            .into_iter()
            .find(|(c, _)| c.id != record.id)
    {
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
    }
    println!();
    println!("=== DIRECTIVE ===");
    println!(
        "{}",
        ctx.prompts
            .render_directive(PromptKey::TheoryFinished, false)
    );

    ctx.maybe_resume_parent(session.parent_id.as_deref())?;
    Ok(())
}

pub fn abort(ctx: &mut AppContext<'_>, reason: Option<AbortReason>) -> Result<(), ElenchusError> {
    let allow_paused = ctx.explicit_id.is_some();
    let (mut session, from_phase) = ctx.load_active(allow_paused)?;

    let elapsed = session.touch();
    ctx.telemetry
        .record_transition(&session, "abort", from_phase, "aborted", elapsed);

    if session.is_review() {
        settle_review_abort(ctx, &session, reason)?;
    } else {
        ctx.telemetry
            .record_summary(&session, "aborted", reason, Some(from_phase));
        println!(
            "Session `{}` (topic: \"{}\") aborted and cleaned up.",
            session.id, session.topic
        );
    }

    ctx.store.delete(&session.id)?;

    let resumed = ctx.maybe_resume_parent(session.parent_id.as_deref())?;
    if !resumed {
        println!("Exit Elenchus mode and return to normal assistant behavior.");
    }
    Ok(())
}
