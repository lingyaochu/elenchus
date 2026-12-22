use elenchus::error::ElenchusError;
use elenchus::prompt_loader::PromptKey;
use elenchus::review::{format_days, ReviewOutcome};
use elenchus::session::Session;
use elenchus::telemetry::AbortReason;
use elenchus::util::now_unix_secs;

use crate::commands::AppContext;

pub fn review(
    ctx: &AppContext<'_>,
    id: Option<&str>,
    retire: Option<&str>,
    unretire: Option<&str>,
) -> Result<(), ElenchusError> {
    let mode_count =
        usize::from(id.is_some()) + usize::from(retire.is_some()) + usize::from(unretire.is_some());
    if mode_count > 1 {
        return Err(ElenchusError::ConflictingFlags {
            msg: "Use at most one of `--id`, `--retire`, or `--unretire`.".to_string(),
        });
    }

    if let Some(tid) = retire {
        return set_retired(ctx, tid, true);
    }
    if let Some(tid) = unretire {
        return set_retired(ctx, tid, false);
    }

    let active_ids = ctx.store.active_session_ids()?;
    if !active_ids.is_empty() {
        return Err(ElenchusError::ActiveSessionExists {
            ids: active_ids.join(", "),
        });
    }

    let now = now_unix_secs();
    let completed = if let Some(tid) = id {
        ctx.store.load_completed(tid)?
    } else if let Some((top, _)) = ctx.store.due_reviews(now)?.into_iter().next() {
        top
    } else {
        println!("No reviews due right now.");
        let upcoming = ctx.store.upcoming_reviews(now, 3)?;
        if !upcoming.is_empty() {
            println!("Closest upcoming candidates (start manually with `elenchus review --id <id>`):");
            for (c, st) in upcoming {
                println!(
                    "  {} topic=\"{}\" (R={:.0}%, due in {})",
                    c.id,
                    c.topic,
                    st.retrievability * 100.0,
                    format_days(st.due_in_days)
                );
            }
        }
        return Ok(());
    };

    let session = ctx.store.create_review_session(&completed, None)?;
    ctx.telemetry.record_transition(
        &session,
        "review",
        "none",
        session.data.phase_machine_name(),
        0,
    );
    ctx.print_turn(&session, true);
    Ok(())
}

fn set_retired(ctx: &AppContext<'_>, id: &str, retired: bool) -> Result<(), ElenchusError> {
    let mut completed = ctx.store.load_completed(id)?;
    completed.review.retired = retired;
    ctx.store.save_completed(&completed)?;
    if retired {
        println!(
            "Retired `{}` (topic: \"{}\") from future review recommendations.",
            completed.id, completed.topic
        );
    } else {
        println!(
            "Re-enabled `{}` (topic: \"{}\") for future review recommendations.",
            completed.id, completed.topic
        );
    }
    Ok(())
}

pub fn settle_review_pass(
    ctx: &AppContext<'_>,
    session: &mut Session,
    from_phase: &str,
) -> Result<(), ElenchusError> {
    let elapsed = session.touch();
    let target = session
        .review_of
        .as_ref()
        .expect("review session has review_of target")
        .clone();
    let theory = session.data.as_theory();
    let outcome = theory.review_outcome();
    let now = now_unix_secs();

    let mut completed = ctx.store.load_completed(&target.session_id)?;
    let before = completed.review.clone();
    let st_before = before.status(now);

    completed.apply_review(outcome, now, &theory.tested_scenarios(), &theory.misconceptions);
    ctx.store.save_completed(&completed)?;

    ctx.telemetry
        .record_transition(session, "verify", from_phase, "finished", elapsed);
    ctx.telemetry.record_review_summary(
        session,
        &completed.id,
        &outcome.to_string(),
        &before,
        &completed.review,
        &st_before,
    );
    ctx.store.delete(&session.id)?;

    println!("=== REVIEW COMPLETE ===");
    println!(
        "Reviewed `{}` (topic: \"{}\") | outcome: {} | stability: {} -> {} | next review in ~{}",
        completed.id,
        completed.topic,
        outcome,
        format_days(before.stability_days),
        format_days(completed.review.stability_days),
        format_days(completed.review.due_interval_days())
    );
    println!();
    println!("=== DIRECTIVE ===");
    println!(
        "{}",
        ctx.prompts
            .render_directive(PromptKey::TheoryReviewFinished, false)
    );

    ctx.maybe_resume_parent(session.parent_id.as_deref())?;
    Ok(())
}

pub fn settle_review_abort(
    ctx: &AppContext<'_>,
    session: &Session,
    reason: Option<AbortReason>,
) -> Result<(), ElenchusError> {
    let target = session
        .review_of
        .as_ref()
        .expect("review session has review_of target");
    let theory = session.data.as_theory();
    let record_lapse = reason == Some(AbortReason::Forgotten) || theory.had_verify_lapse();
    let now = now_unix_secs();

    let Ok(mut completed) = ctx.store.load_completed(&target.session_id) else {
        println!(
            "Review session `{}` (topic: \"{}\") aborted and cleaned up.",
            session.id, session.topic
        );
        return Ok(());
    };

    let before = completed.review.clone();
    let st_before = before.status(now);

    if record_lapse {
        completed.apply_review(ReviewOutcome::Lapse, now, &[], &theory.misconceptions);
        ctx.store.save_completed(&completed)?;
        ctx.telemetry.record_review_summary(
            session,
            &completed.id,
            "lapse",
            &before,
            &completed.review,
            &st_before,
        );
        println!(
            "Review session `{}` aborted (lapse recorded for `{}`: stability {} -> {}, next review in ~{}).",
            session.id,
            completed.id,
            format_days(before.stability_days),
            format_days(completed.review.stability_days),
            format_days(completed.review.due_interval_days())
        );
    } else {
        ctx.telemetry.record_review_summary(
            session,
            &completed.id,
            "aborted",
            &before,
            &before,
            &st_before,
        );
        println!(
            "Review session `{}` (topic: \"{}\") aborted without changing DSR state.",
            session.id, session.topic
        );
    }
    Ok(())
}
