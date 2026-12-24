#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "property tests allow panicking assertions and multi-branch state-machine harnesses"
)]

use std::collections::HashSet;

use elenchus::error::ElenchusError;
use elenchus::prompt_loader::PromptLoader;
use elenchus::review::{
    MAX_DIFFICULTY, MAX_STABILITY, MIN_DIFFICULTY, MIN_STABILITY, ReviewOutcome, ReviewState,
    format_days,
};
use elenchus::session::{CompletedSession, Session};
use elenchus::tracks::TrackKind;
use elenchus::tracks::theory::{CognitiveLevel, MAX_SLICES, Phase, SliceStatus, VerifyAttempt};
use proptest::prelude::*;

#[derive(Debug, Clone)]
enum Action {
    Anchor {
        level: CognitiveLevel,
        topic: Option<String>,
        slices: Vec<String>,
        seal: Vec<String>,
    },
    AdvanceRaw {
        complete: Vec<u32>,
        prune: Vec<u32>,
        replan: Option<Vec<String>>,
        verify_count: Option<u8>,
    },
    /// Picks from actually-pending slice IDs so random sequences routinely traverse B -> C -> E -> Finished.
    AdvancePending {
        complete_count: usize,
        prune_count: usize,
        replan: Option<Vec<String>>,
        verify_count: Option<u8>,
    },
    VerifyPass {
        scenario: Option<String>,
        hard: bool,
    },
    VerifyFail {
        reason: Option<String>,
    },
    Dissonance {
        reason: String,
    },
    Fail,
    Resolve {
        level: Option<CognitiveLevel>,
    },
    Seal {
        item: String,
    },
    Finish {
        summary: String,
    },
}

impl Action {
    fn command(&self) -> &'static str {
        match self {
            Self::Anchor { .. } => "anchor",
            Self::AdvanceRaw { .. } | Self::AdvancePending { .. } => "advance",
            Self::VerifyPass { .. } | Self::VerifyFail { .. } => "verify",
            Self::Dissonance { .. } => "dissonance",
            Self::Fail => "fail",
            Self::Resolve { .. } => "resolve",
            Self::Seal { .. } => "seal",
            Self::Finish { .. } => "finish",
        }
    }
}

fn arb_level() -> impl Strategy<Value = CognitiveLevel> {
    prop_oneof![
        Just(CognitiveLevel::Low),
        Just(CognitiveLevel::Medium),
        Just(CognitiveLevel::High),
    ]
}

fn arb_maybe_blank_text() -> impl Strategy<Value = String> {
    prop_oneof![
        1 => Just(String::new()),
        1 => Just("   ".to_string()),
        3 => "[a-zA-Z0-9 _:-]{1,24}",
    ]
}

fn arb_slices_vec() -> impl Strategy<Value = Vec<String>> {
    prop::collection::vec(arb_maybe_blank_text(), 0..=7)
}

fn arb_action() -> impl Strategy<Value = Action> {
    prop_oneof![
        3 => (
            arb_level(),
            prop::option::of(arb_maybe_blank_text()),
            arb_slices_vec(),
            prop::collection::vec(arb_maybe_blank_text(), 0..=3),
        )
            .prop_map(|(level, topic, slices, seal)| Action::Anchor {
                level,
                topic,
                slices,
                seal,
            }),
        2 => (
            prop::collection::vec(0u32..=7, 0..=4),
            prop::collection::vec(0u32..=7, 0..=4),
            prop::option::of(arb_slices_vec()),
            prop::option::of(0u8..=4),
        )
            .prop_map(|(complete, prune, replan, verify_count)| Action::AdvanceRaw {
                complete,
                prune,
                replan,
                verify_count,
            }),
        4 => (
            0usize..=5,
            0usize..=5,
            prop::option::of(prop::collection::vec(arb_maybe_blank_text(), 0..=4)),
            prop::option::of(0u8..=4),
        )
            .prop_map(|(complete_count, prune_count, replan, verify_count)| {
                Action::AdvancePending {
                    complete_count,
                    prune_count,
                    replan,
                    verify_count,
                }
            }),
        4 => (prop::option::of(arb_maybe_blank_text()), any::<bool>())
            .prop_map(|(scenario, hard)| Action::VerifyPass { scenario, hard }),
        3 => prop::option::of(arb_maybe_blank_text())
            .prop_map(|reason| Action::VerifyFail { reason }),
        2 => arb_maybe_blank_text().prop_map(|reason| Action::Dissonance { reason }),
        2 => Just(Action::Fail),
        3 => prop::option::of(arb_level()).prop_map(|level| Action::Resolve { level }),
        2 => arb_maybe_blank_text().prop_map(|item| Action::Seal { item }),
        3 => arb_maybe_blank_text().prop_map(|summary| Action::Finish { summary }),
    ]
}

/// Keeps the error code so invariants can classify rejections without parsing messages.
#[allow(
    clippy::needless_pass_by_value,
    reason = "function pointer adapter for Result::map_err"
)]
fn describe(e: ElenchusError) -> String {
    format!("{}: {e}", e.code())
}

fn apply_action(session: &mut Session, action: &Action) -> Result<(), String> {
    match action {
        Action::Anchor {
            level,
            topic,
            slices,
            seal,
        } => session
            .anchor(*level, topic.as_deref(), slices, seal)
            .map_err(describe),
        Action::AdvanceRaw {
            complete,
            prune,
            replan,
            verify_count,
        } => session
            .advance(complete, prune, replan.as_deref(), *verify_count)
            .map_err(describe),
        Action::AdvancePending {
            complete_count,
            prune_count,
            replan,
            verify_count,
        } => {
            let pending_ids: Vec<u32> = session
                .theory()
                .slices
                .iter()
                .filter(|s| s.status == SliceStatus::Pending)
                .map(|s| s.id)
                .collect();
            let c_end = (*complete_count).min(pending_ids.len());
            let p_end = (c_end + *prune_count).min(pending_ids.len());
            let complete = &pending_ids[..c_end];
            let prune = &pending_ids[c_end..p_end];
            session
                .advance(complete, prune, replan.as_deref(), *verify_count)
                .map_err(describe)
        }
        Action::VerifyPass { scenario, hard } => session
            .verify(VerifyAttempt::Pass {
                scenario: scenario.as_deref(),
                hard: *hard,
            })
            .map(|_| ())
            .map_err(describe),
        Action::VerifyFail { reason } => session
            .verify(VerifyAttempt::Fail {
                reason: reason.as_deref(),
            })
            .map(|_| ())
            .map_err(describe),
        Action::Dissonance { reason } => session.enter_dissonance(reason).map_err(describe),
        Action::Fail => session
            .record_dissonance_fail()
            .map(|_| ())
            .map_err(describe),
        Action::Resolve { level } => session
            .resolve_dissonance(*level)
            .map(|_| ())
            .map_err(describe),
        Action::Seal { item } => session.add_sealed(item).map_err(describe),
        Action::Finish { summary } => session.finish(summary).map(|_| ()).map_err(describe),
    }
}

fn assert_session_invariants(
    before: &Session,
    after: &Session,
    action: &Action,
    result: &Result<(), String>,
    prompts: &PromptLoader,
) {
    // 1. Failure atomicity: an Err result must never partially mutate Session.
    if result.is_err() {
        assert_eq!(
            after, before,
            "session was partially mutated after failed action {action:?}: {result:?}"
        );
    }

    let t = after.theory();
    let bt = before.theory();

    // 2. Advertised commands are the enforced commands.
    let cmd = action.command();
    if !before.allowed_commands().contains(&cmd) {
        assert!(
            result.is_err(),
            "`{cmd}` is not advertised in {:?} but succeeded",
            bt.phase
        );
    }
    if let Err(msg) = result {
        assert_eq!(
            msg.starts_with("INVALID_PHASE") || msg.starts_with("USE_VERIFY_FAIL"),
            !before.allowed_commands().contains(&cmd),
            "phase rejection of `{cmd}` disagrees with Allowed Next Commands: {msg}"
        );
    }
    assert!(
        t.slices.len() <= MAX_SLICES,
        "slice count {} exceeded MAX_SLICES",
        t.slices.len()
    );
    let unique_ids: HashSet<u32> = t.slices.iter().map(|s| s.id).collect();
    assert_eq!(unique_ids.len(), t.slices.len(), "duplicate slice IDs");
    assert!(t.slices.iter().all(|s| s.id >= 1), "slice ID must be >= 1");

    match &t.phase {
        Phase::Probe => {
            assert!(t.slices.is_empty());
            assert_eq!(t.verify.target, 0);
        }
        Phase::Guide => {
            assert!(t.slices.iter().any(|s| s.status == SliceStatus::Pending));
        }
        Phase::Verify => {
            assert!((1..=3).contains(&t.verify.target));
            assert!(t.verify.current_slot().is_some());
            assert!(t.verify.passed_count() < t.verify.target);
        }
        Phase::Dissonance(ctx) => {
            assert!(!ctx.reason.trim().is_empty());
        }
        Phase::Consolidate => {
            assert!(
                !after.is_review(),
                "cold review must never enter Consolidate"
            );
            assert!((1..=3).contains(&t.verify.target));
            assert!(t.verify.current_slot().is_none());
            assert!(t.verify.passed_count() >= t.verify.target);
        }
        Phase::Finished => {}
    }

    // 3. Cold review closure.
    if after.is_review() {
        assert!(
            matches!(
                t.phase,
                Phase::Verify | Phase::Dissonance(_) | Phase::Finished
            ),
            "cold review entered illegal phase {:?}",
            t.phase
        );
        if matches!(
            action,
            Action::Anchor { .. }
                | Action::AdvanceRaw { .. }
                | Action::AdvancePending { .. }
                | Action::Seal { .. }
                | Action::Finish { .. }
        ) {
            assert!(result.is_err(), "cold review must reject {action:?}");
        }
    }

    // 4. Counter monotonicity & misconception deduplication.
    let unique_misc: HashSet<&str> = t.misconceptions.iter().map(String::as_str).collect();
    assert_eq!(
        unique_misc.len(),
        t.misconceptions.len(),
        "duplicate misconceptions recorded"
    );
    assert!(t.metrics.replan_count >= bt.metrics.replan_count);
    assert!(t.metrics.dissonance_from_b >= bt.metrics.dissonance_from_b);
    assert!(t.metrics.dissonance_from_c >= bt.metrics.dissonance_from_c);
    assert!(t.metrics.dissonance_from_e >= bt.metrics.dissonance_from_e);
    assert!(t.metrics.max_dissonance_fail_count >= bt.metrics.max_dissonance_fail_count);
    assert!(after.sealed_count >= before.sealed_count);

    // 5. JSON serialization round-trip & non-panicking rendering.
    let encoded = serde_json::to_string(after).unwrap();
    let decoded: Session = serde_json::from_str(&encoded).unwrap();
    assert_eq!(&decoded, after, "JSON round-trip drift");
    assert!(!after.format_progress().is_empty());
    assert!(!after.render_turn(prompts, false).is_empty());
}

fn make_completed_session() -> CompletedSession {
    let mut s = Session::new("Entropy", TrackKind::Theory, None, None).unwrap();
    s.anchor(
        CognitiveLevel::Medium,
        None,
        &["Surprise".to_string(), "Expected bits".to_string()],
        &["Logarithms: log base conversion".to_string()],
    )
    .unwrap();
    s.advance(&[1, 2], &[], None, Some(1)).unwrap();
    s.verify(VerifyAttempt::Pass {
        scenario: Some("Biased coin lower bound"),
        hard: false,
    })
    .unwrap();
    s.finish("Entropy lower-bounds lossless encoding length.")
        .unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn normal_session_preserves_all_invariants(
        actions in prop::collection::vec(arb_action(), 1..=40)
    ) {
        let prompts = PromptLoader::new(None);
        let mut session = Session::new("Fourier Analysis", TrackKind::Theory, None, None).unwrap();
        for action in &actions {
            let before = session.clone();
            let res = apply_action(&mut session, action);
            assert_session_invariants(&before, &session, action, &res, &prompts);
        }
    }

    #[test]
    fn anchored_session_preserves_all_invariants(
        actions in prop::collection::vec(arb_action(), 1..=40)
    ) {
        let prompts = PromptLoader::new(None);
        let mut session = Session::new("Linear Algebra", TrackKind::Theory, None, None).unwrap();
        session
            .anchor(
                CognitiveLevel::Medium,
                None,
                &["Basis".to_string(), "Rank".to_string(), "Nullspace".to_string()],
                &[],
            )
            .unwrap();
        for action in &actions {
            let before = session.clone();
            let res = apply_action(&mut session, action);
            assert_session_invariants(&before, &session, action, &res, &prompts);
        }
    }

    #[test]
    fn cold_review_session_preserves_all_invariants(
        actions in prop::collection::vec(arb_action(), 1..=35)
    ) {
        let prompts = PromptLoader::new(None);
        let completed = make_completed_session();
        let mut session = Session::new_review(&completed).unwrap();
        for action in &actions {
            let before = session.clone();
            let res = apply_action(&mut session, action);
            assert_session_invariants(&before, &session, action, &res, &prompts);
        }
    }

    #[test]
    fn dsr_review_math_stays_bounded_and_finite(
        dissonance_total in 0u32..=10,
        dissonance_from_c in 0u32..=5,
        any_hard in any::<bool>(),
        steps in prop::collection::vec(
            (
                prop_oneof![
                    Just(ReviewOutcome::Clean),
                    Just(ReviewOutcome::Hard),
                    Just(ReviewOutcome::Lapse),
                ],
                0u64..=365 * 86_400 * 5,
            ),
            1..=30,
        )
    ) {
        let mut now = 1_700_000_000u64;
        let mut state = ReviewState::from_initial_session(
            now,
            dissonance_total,
            dissonance_from_c,
            any_hard,
            vec![],
        );
        for (outcome, delta) in steps {
            now = now.saturating_add(delta);
            let status = state.status(now);
            assert!(status.retrievability.is_finite());
            assert!(status.retrievability > 0.0 && status.retrievability <= 1.0);
            assert!(status.due_in_days.is_finite());
            assert!(!format_days(status.due_in_days).is_empty());

            state.record_review(outcome, now);
            assert!(state.stability_days.is_finite());
            assert!((MIN_STABILITY..=MAX_STABILITY).contains(&state.stability_days));
            assert!(state.difficulty.is_finite());
            assert!((MIN_DIFFICULTY..=MAX_DIFFICULTY).contains(&state.difficulty));
            assert!(!format_days(state.due_interval_days()).is_empty());
        }
    }
}
