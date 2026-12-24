use elenchus::directive::Closing;
use elenchus::error::ElenchusError;
use elenchus::review::{ReviewOutcome, ReviewTarget, format_days};
use elenchus::session::Session;
use elenchus::telemetry::{AbortReason, Transition};
use elenchus::util::now_unix_secs;

use crate::commands::AppContext;

#[derive(Debug, Clone, Copy)]
pub enum ReviewAction<'a> {
    Start(Option<&'a str>),
    Retire(&'a str),
    Unretire(&'a str),
}

pub fn review(ctx: &AppContext<'_>, action: ReviewAction<'_>) -> Result<(), ElenchusError> {
    let id = match action {
        ReviewAction::Retire(tid) => return set_retired(ctx, tid, true),
        ReviewAction::Unretire(tid) => return set_retired(ctx, tid, false),
        ReviewAction::Start(id) => id,
    };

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
            println!(
                "Closest upcoming candidates (start manually with `elenchus review --id <id>`):"
            );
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

    let session = ctx.store.create_review_session(&completed)?;
    ctx.telemetry.record_transition(
        &session,
        Transition {
            cmd: "review",
            from_phase: "none",
            to_phase: session.phase_machine_name(),
            elapsed_sec: 0,
        },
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
    target: &ReviewTarget,
    from_phase: &str,
) -> Result<(), ElenchusError> {
    let elapsed = session.touch();
    let theory = session.theory();
    let outcome = theory.review_outcome();
    let now = now_unix_secs();

    let mut completed = ctx.store.load_completed(&target.session_id)?;
    let before = completed.review.clone();

    completed.apply_review(
        outcome,
        now,
        &theory.tested_scenarios(),
        &theory.misconceptions,
    );
    ctx.store.save_completed(&completed)?;

    ctx.telemetry.record_transition(
        session,
        Transition {
            cmd: "verify",
            from_phase,
            to_phase: "finished",
            elapsed_sec: elapsed,
        },
    );
    ctx.telemetry
        .record_review_summary(session, &completed, &outcome.to_string(), &before);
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
    let parent = ctx.parent_to_resume(session);
    let closing = Closing {
        parent_resumes: parent.is_some(),
        ..Closing::default()
    };
    println!();
    println!("=== DIRECTIVE ===");
    println!("{}", session.render_closing(ctx.prompts, closing));

    if let Some(parent) = parent {
        ctx.resume_parent(parent)?;
    }
    Ok(())
}

pub fn settle_review_abort(
    ctx: &AppContext<'_>,
    session: &Session,
    target: &ReviewTarget,
    reason: Option<AbortReason>,
) -> Result<(), ElenchusError> {
    let theory = session.theory();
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

    if record_lapse {
        completed.apply_review(ReviewOutcome::Lapse, now, &[], &theory.misconceptions);
        ctx.store.save_completed(&completed)?;
        ctx.telemetry
            .record_review_summary(session, &completed, "lapse", &before);
        println!(
            "Review session `{}` aborted (lapse recorded for `{}`: stability {} -> {}, next review in ~{}).",
            session.id,
            completed.id,
            format_days(before.stability_days),
            format_days(completed.review.stability_days),
            format_days(completed.review.due_interval_days())
        );
    } else {
        ctx.telemetry
            .record_review_summary(session, &completed, "aborted", &before);
        println!(
            "Review session `{}` (topic: \"{}\") aborted without changing DSR state.",
            session.id, session.topic
        );
    }
    Ok(())
}
