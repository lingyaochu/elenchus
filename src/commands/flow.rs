use elenchus::error::ElenchusError;
use elenchus::tracks::theory::CognitiveLevel;

use crate::VerifyResult;
use crate::commands::AppContext;
use crate::commands::review::settle_review_pass;

pub fn anchor(
    ctx: &mut AppContext<'_>,
    level: CognitiveLevel,
    topic: Option<&str>,
    slices: &[String],
    seal: &[String],
) -> Result<(), ElenchusError> {
    let (mut session, from_phase) = ctx.load_active(false)?;
    session.anchor(level, topic, slices, seal)?;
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
    session.advance(complete, prune, replan, verify_count)?;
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
    let pass = matches!(result, VerifyResult::Pass);
    let all_passed = session.verify(pass, reason, scenario, hard)?;

    if all_passed && let Some(target) = session.review_of.clone() {
        settle_review_pass(ctx, &mut session, &target, from_phase)
    } else {
        ctx.commit_turn(&mut session, "verify", from_phase, false)
    }
}

pub fn dissonance(ctx: &mut AppContext<'_>, reason: &str) -> Result<(), ElenchusError> {
    let (mut session, from_phase) = ctx.load_active(false)?;
    session.enter_dissonance(reason)?;
    ctx.commit_turn(&mut session, "dissonance", from_phase, false)
}

pub fn fail(ctx: &mut AppContext<'_>) -> Result<(), ElenchusError> {
    let (mut session, from_phase) = ctx.load_active(false)?;
    session.record_dissonance_fail()?;
    ctx.commit_turn(&mut session, "fail", from_phase, false)
}

pub fn resolve(
    ctx: &mut AppContext<'_>,
    level: Option<CognitiveLevel>,
) -> Result<(), ElenchusError> {
    let (mut session, from_phase) = ctx.load_active(false)?;
    session.resolve_dissonance(level)?;
    ctx.commit_turn(&mut session, "resolve", from_phase, false)
}
