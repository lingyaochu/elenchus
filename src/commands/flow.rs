use elenchus::error::ElenchusError;
use elenchus::tracks::theory::CognitiveLevel;

use crate::commands::review::settle_review_pass;
use crate::commands::AppContext;
use crate::VerifyResult;

pub fn anchor(
    ctx: &mut AppContext<'_>,
    level: CognitiveLevel,
    topic: Option<&str>,
    slices: &[String],
    seal: &[String],
) -> Result<(), ElenchusError> {
    let (mut session, from_phase) = ctx.load_active(false)?;
    session.reject_if_review("anchor")?;

    if let Some(refined) = topic {
        session.set_topic(refined.to_string())?;
    }
    for item in seal {
        session.add_sealed(item.clone())?;
    }
    session.data.as_theory_mut().anchor(level, slices.to_vec())?;
    ctx.commit_turn(&mut session, "anchor", from_phase, false)
}

pub fn advance(
    ctx: &mut AppContext<'_>,
    complete: &[u32],
    prune: &[u32],
    replan: Option<&[String]>,
    verify_count: Option<u8>,
) -> Result<(), ElenchusError> {
    let (mut session, from_phase) = ctx.load_active(false)?;
    session.reject_if_review("advance")?;

    session.data.as_theory_mut().advance(
        complete,
        prune,
        replan.map(|v| v.to_vec()),
        verify_count,
    )?;
    ctx.commit_turn(&mut session, "advance", from_phase, false)
}

pub fn verify(
    ctx: &mut AppContext<'_>,
    result: VerifyResult,
    reason: Option<&str>,
    scenario: Option<&str>,
    hard: bool,
) -> Result<(), ElenchusError> {
    let (mut session, from_phase) = ctx.load_active(false)?;
    let is_review = session.is_review();
    let pass = matches!(result, VerifyResult::Pass);

    let all_passed = session.data.as_theory_mut().verify(
        pass,
        reason.map(str::to_string),
        scenario.map(str::to_string),
        hard,
        is_review,
    )?;

    if is_review && all_passed {
        settle_review_pass(ctx, &mut session, from_phase)
    } else {
        ctx.commit_turn(&mut session, "verify", from_phase, false)
    }
}

pub fn dissonance(ctx: &mut AppContext<'_>, reason: &str) -> Result<(), ElenchusError> {
    let (mut session, from_phase) = ctx.load_active(false)?;
    let is_review = session.is_review();
    session
        .data
        .as_theory_mut()
        .enter_dissonance(reason.to_string(), is_review)?;
    ctx.commit_turn(&mut session, "dissonance", from_phase, false)
}

pub fn fail(ctx: &mut AppContext<'_>) -> Result<(), ElenchusError> {
    let (mut session, from_phase) = ctx.load_active(false)?;
    let is_review = session.is_review();
    session.data.as_theory_mut().record_dissonance_fail(is_review)?;
    ctx.commit_turn(&mut session, "fail", from_phase, false)
}

pub fn resolve(
    ctx: &mut AppContext<'_>,
    level: Option<CognitiveLevel>,
) -> Result<(), ElenchusError> {
    let (mut session, from_phase) = ctx.load_active(false)?;
    let is_review = session.is_review();
    session.data.as_theory_mut().resolve_dissonance(level, is_review)?;
    ctx.commit_turn(&mut session, "resolve", from_phase, false)
}
