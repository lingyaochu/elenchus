#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "integration tests allow panicking assertions and long end-to-end scenarios"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(1);

fn temp_data_dir(name: &str) -> PathBuf {
    let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "elenchus_test_{}_{}_{}",
        name,
        std::process::id(),
        n
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_cli(data_dir: &PathBuf, args: &[&str]) -> (bool, String, String) {
    let bin = env!("CARGO_BIN_EXE_elenchus");
    let output = Command::new(bin)
        .arg("--data-dir")
        .arg(data_dir)
        .args(args)
        .output()
        .expect("failed to run elenchus binary");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn extract_session_id(stdout: &str) -> String {
    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("Session: ")
            && let Some(id) = rest.split_whitespace().next()
        {
            return id.to_string();
        }
    }
    panic!("could not extract session id from stdout:\n{stdout}");
}

#[test]
fn full_lifecycle_with_telemetry_and_cleanup() {
    let dir = temp_data_dir("full_lifecycle");

    // 1. Start in Probe (A)
    let (ok, out, err) = run_cli(&dir, &["start", "--topic", "Fourier Transform"]);
    assert!(ok, "start failed: {err}");
    assert!(out.contains("Phase: Probe (A)"));
    assert!(out.contains("Active Phase: A"));
    let sid = extract_session_id(&out);

    // 2. Illegal finish in Phase A -> rejected and logged to telemetry
    let (ok, _, err) = run_cli(&dir, &["finish", "--summary", "Premature finish"]);
    assert!(!ok);
    assert!(err.contains("INVALID_PHASE"));

    // 3. Anchor A -> B at Low level (must inject Low-level Faded Worked Example directive)
    let (ok, out, err) = run_cli(
        &dir,
        &[
            "anchor",
            "--level",
            "low",
            "--slices",
            "Inner product intuition",
            "Orthogonality of sinusoids",
            "Continuous integral limit",
        ],
    );
    assert!(ok, "anchor failed: {err}");
    assert!(out.contains("Phase: Guide (B)"));
    assert!(out.contains("Cognitive Level: low"));
    assert!(out.contains("Active Phase: B"));

    // 4. Seal an agreed lower-layer prerequisite
    let (ok, out, err) = run_cli(&dir, &["seal", "--item", "Euler's formula"]);
    assert!(ok, "seal failed: {err}");
    assert!(out.contains("Sealed (Encapsulated"));
    assert!(out.contains("#1: Euler's formula"));

    // 5. Enter Dissonance from B -> escalate fail x2 -> resolve back to B at Medium level
    let (ok, out, err) = run_cli(
        &dir,
        &[
            "dissonance",
            "--reason",
            "Confused frequency with time shift",
        ],
    );
    assert!(ok, "dissonance failed: {err}");
    assert!(out.contains("fail_count=0 [Level 0 (Paradox)]"));
    assert!(out.contains("Active Phase: D"));

    let (ok, out, err) = run_cli(&dir, &["fail"]);
    assert!(ok, "fail 1 failed: {err}");
    assert!(out.contains("fail_count=1 [Level 1 (Concrete/Analogy)]"));

    let (ok, out, err) = run_cli(&dir, &["fail"]);
    assert!(ok, "fail 2 failed: {err}");
    assert!(out.contains("fail_count=2 [Level 2 (Decompose + Partial Clue)]"));

    let (ok, out, err) = run_cli(&dir, &["resolve", "--level", "medium"]);
    assert!(ok, "resolve failed: {err}");
    assert!(out.contains("Phase: Guide (B)"));
    assert!(out.contains("Cognitive Level: medium"));

    // 6. Reject entering Verify while pending slices remain
    let (ok, _, err) = run_cli(&dir, &["advance", "--complete", "1", "--verify-count", "2"]);
    assert!(!ok);
    assert!(err.contains("PENDING_SLICES_REMAIN"));

    // 7. Complete #1 and #3, prune #2 (leap) -> enters Phase C with 2 checks
    let (ok, out, err) = run_cli(
        &dir,
        &[
            "advance",
            "--complete",
            "1",
            "3",
            "--prune",
            "2",
            "--verify-count",
            "2",
        ],
    );
    assert!(ok, "advance failed: {err}");
    assert!(out.contains("Phase: Verify (C)"));
    assert!(out.contains("Verification: 0/2 passed"));
    assert!(out.contains("Misconceptions Hit (1): Confused frequency with time shift"));

    // 8. Fail check 1 -> circuit break to D -> resolve back to C
    let (ok, out, err) = run_cli(
        &dir,
        &[
            "verify",
            "--result",
            "fail",
            "--reason",
            "Forgot integrability condition",
        ],
    );
    assert!(ok, "verify fail failed: {err}");
    assert!(out.contains("Phase: Dissonance (D)"));

    let (ok, out, err) = run_cli(&dir, &["resolve"]);
    assert!(ok, "resolve back to C failed: {err}");
    assert!(out.contains("Phase: Verify (C)"));

    // 9. Pass without --scenario is rejected; passing both checks auto-transitions to E
    let (ok, _, err) = run_cli(&dir, &["verify", "--result", "pass"]);
    assert!(!ok);
    assert!(err.contains("MISSING_SCENARIO"));

    let (ok, out, err) = run_cli(
        &dir,
        &[
            "verify",
            "--result",
            "pass",
            "--scenario",
            "Non-integrable step function boundary check",
        ],
    );
    assert!(ok, "verify pass 1 failed: {err}");
    assert!(out.contains("Verification: 1/2 passed"));
    assert!(out.contains("Phase: Verify (C)"));

    let (ok, out, err) = run_cli(
        &dir,
        &[
            "verify",
            "--result",
            "pass",
            "--scenario",
            "Time-shift phase modulation transfer test",
        ],
    );
    assert!(ok, "verify pass 2 failed: {err}");
    assert!(out.contains("Phase: Consolidate (E)"));

    // 10. Finish E -> requires non-empty --summary, archives to history and deletes active session file
    let (ok, _, err) = run_cli(&dir, &["finish", "--summary", "   "]);
    assert!(!ok);
    assert!(err.contains("EMPTY_FIELD"));
    assert!(dir.join("sessions").join(format!("{sid}.json")).exists());

    let (ok, out, err) = run_cli(
        &dir,
        &[
            "finish",
            "--summary",
            "Fourier transform projects signals onto orthogonal complex exponentials via inner products.",
        ],
    );
    assert!(ok, "finish failed: {err}");
    assert!(out.contains("SESSION FINISHED"));
    assert!(out.contains("## Exit\n"));
    assert!(!out.contains("## Resume Parent"));
    assert!(out.contains("## Sealed Modules"));
    assert!(!out.contains("elenchus seal --item"));
    assert!(!dir.join("sessions").join(format!("{sid}.json")).exists());
    assert!(dir.join("history").join(format!("{sid}.json")).exists());

    // 11. Inspect telemetry JSONL
    let events_raw = fs::read_to_string(dir.join("telemetry").join("events.jsonl")).unwrap();
    let events: Vec<serde_json::Value> = events_raw
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert!(
        events
            .iter()
            .any(|e| e["event"] == "cli_error" && e["error_code"] == "INVALID_PHASE")
    );
    let summary = events
        .iter()
        .find(|e| e["event"] == "session_summary")
        .expect("missing session_summary event");
    assert_eq!(summary["outcome"], "finished");
    assert_eq!(summary["slices_planned"], 3);
    assert_eq!(summary["slices_completed"], 2);
    assert_eq!(summary["slices_pruned"], 1);
    assert_eq!(summary["sound_total"], 1);
    assert_eq!(summary["flawed_total"], 1);
    assert_eq!(summary["dissonance_from_b"], 1);
    assert_eq!(summary["dissonance_from_c"], 1);
    assert_eq!(summary["max_dissonance_fail_count"], 2);
    assert_eq!(summary["sealed_count"], 1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn subsession_pauses_parent_and_auto_resumes_on_finish() {
    let dir = temp_data_dir("subsession");

    let (ok, out, _) = run_cli(&dir, &["start", "--topic", "Lagrangian Mechanics"]);
    assert!(ok);
    let parent_id = extract_session_id(&out);

    let (ok, _, _) = run_cli(
        &dir,
        &[
            "anchor",
            "--level",
            "medium",
            "--slices",
            "Action functional",
            "Euler-Lagrange",
        ],
    );
    assert!(ok);

    // Spawn prerequisite subsession
    let (ok, out, err) = run_cli(&dir, &["subsession", "--topic", "Partial Derivatives"]);
    assert!(ok, "subsession failed: {err}");
    let child_id = extract_session_id(&out);
    assert_ne!(parent_id, child_id);
    assert!(out.contains(&format!("Parent Session: {parent_id}")));

    // Parent cannot be advanced while paused
    let (ok, _, err) = run_cli(
        &dir,
        &["--session", &parent_id, "advance", "--complete", "1"],
    );
    assert!(!ok);
    assert!(err.contains("SESSION_PAUSED"));

    // Finish child session completely
    let (ok, _, _) = run_cli(
        &dir,
        &["anchor", "--level", "high", "--slices", "Definition"],
    );
    assert!(ok);
    let (ok, _, _) = run_cli(&dir, &["advance", "--complete", "1", "--verify-count", "1"]);
    assert!(ok);
    let (ok, _, _) = run_cli(
        &dir,
        &[
            "verify",
            "--result",
            "pass",
            "--scenario",
            "Hold y constant while varying x on paraboloid",
        ],
    );
    assert!(ok);
    let (ok, out, err) = run_cli(
        &dir,
        &[
            "finish",
            "--summary",
            "Partial derivatives hold other variables fixed while differentiating along one coordinate.",
        ],
    );
    assert!(ok, "child finish failed: {err}");
    assert!(out.contains("PARENT SESSION RESUMED"));
    assert!(out.contains("## Resume Parent"));
    assert!(!out.contains("## Exit\n"));
    assert!(out.contains(&format!("Session: {parent_id} [active]")));
    assert!(out.contains("Phase: Guide (B)"));

    // Child file deleted from active sessions, archived to history with parent link, parent now active again
    assert!(
        !dir.join("sessions")
            .join(format!("{child_id}.json"))
            .exists()
    );
    assert!(
        dir.join("history")
            .join(format!("{child_id}.json"))
            .exists()
    );
    let (ok, out, err) = run_cli(&dir, &["status"]);
    assert!(ok, "parent status failed: {err}");
    assert!(out.contains(&format!("Session: {parent_id} [active]")));

    // Complete parent session too and verify subsession <-> parent association in history & show
    let (ok, _, _) = run_cli(
        &dir,
        &["advance", "--complete", "1", "2", "--verify-count", "1"],
    );
    assert!(ok);
    let (ok, _, _) = run_cli(
        &dir,
        &[
            "verify",
            "--result",
            "pass",
            "--scenario",
            "Free particle geodesic action extremum",
        ],
    );
    assert!(ok);
    let (ok, _, err) = run_cli(
        &dir,
        &[
            "finish",
            "--summary",
            "Stationary action yields the Euler-Lagrange equations via calculus of variations.",
        ],
    );
    assert!(ok, "parent finish failed: {err}");

    let (ok, out, err) = run_cli(&dir, &["history"]);
    assert!(ok, "history failed: {err}");
    assert!(out.contains(&format!("[subsession of {parent_id}]")));
    assert!(out.contains("Partial Derivatives"));
    assert!(out.contains("Lagrangian Mechanics"));

    let (ok, out, err) = run_cli(&dir, &["show", &parent_id]);
    assert!(ok, "show parent failed: {err}");
    assert!(out.contains("Subsessions (1):"));
    assert!(out.contains(&format!("- {child_id} \"Partial Derivatives\"")));

    let (ok, out, err) = run_cli(&dir, &["show", &child_id]);
    assert!(ok, "show child failed: {err}");
    assert!(out.contains(&format!(
        "Parent Session: {parent_id} (\"Lagrangian Mechanics\")"
    )));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pause_resume_abort_and_no_telemetry() {
    let dir = temp_data_dir("pause_abort");

    let (ok, out, err) = run_cli(
        &dir,
        &["--no-telemetry", "start", "--topic", "Thermodynamics"],
    );
    assert!(ok, "start failed: {err}");
    let sid = extract_session_id(&out);

    let (ok, out, err) = run_cli(&dir, &["--no-telemetry", "pause"]);
    assert!(ok, "pause failed: {err}");
    assert!(out.contains("paused"));

    let (ok, out, err) = run_cli(&dir, &["--no-telemetry", "resume"]);
    assert!(ok, "resume failed: {err}");
    assert!(out.contains(&format!("Session: {sid} [active]")));

    let (ok, out, err) = run_cli(&dir, &["--no-telemetry", "abort", "--reason", "too_hard"]);
    assert!(ok, "abort failed: {err}");
    assert!(out.contains("aborted and cleaned up"));
    assert!(!dir.join("sessions").join(format!("{sid}.json")).exists());
    assert!(!dir.join("telemetry").join("events.jsonl").exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn encapsulation_slice_cap_finish_history_and_unpack() {
    let dir = temp_data_dir("encapsulation_unpack");

    // 1. Start a broad topic
    let (ok, out, err) = run_cli(&dir, &["start", "--topic", "LLM Inference Systems"]);
    assert!(ok, "start failed: {err}");
    let parent_sid = extract_session_id(&out);

    // 2. Reject anchoring more than 5 slices
    let (ok, _, err) = run_cli(
        &dir,
        &[
            "anchor", "--level", "medium", "--slices", "S1", "S2", "S3", "S4", "S5", "S6",
        ],
    );
    assert!(!ok);
    assert!(err.contains("TOO_MANY_SLICES"));

    // 3. Anchor cleanly with narrowed topic, 2 cohesive slices, and 2 sealed next-layer modules
    let (ok, out, err) = run_cli(
        &dir,
        &[
            "anchor",
            "--level",
            "medium",
            "--topic",
            "Single-GPU Inference Bottlenecks",
            "--slices",
            "Prefill compute-bound vs Decode bandwidth-bound",
            "KV Cache O(n) footprint and exact-prefix constraint",
            "--seal",
            "Transformer Layer Math: maps input + weights to output without exposing matrix blocking",
            "Cluster Scheduling：routes multi-turn requests and separates prefill/decode nodes",
        ],
    );
    assert!(ok, "anchor failed: {err}");
    assert!(out.contains("Topic: Single-GPU Inference Bottlenecks"));
    assert!(out.contains("#1: Transformer Layer Math:"));
    assert!(out.contains("#2: Cluster Scheduling："));

    // 4. Complete slices -> default verify count is 2 -> pass both -> finish with summary
    let (ok, out, err) = run_cli(&dir, &["advance", "--complete", "1", "2"]);
    assert!(ok, "advance failed: {err}");
    assert!(out.contains("Verification: 0/2 passed"));

    let (ok, _, err) = run_cli(
        &dir,
        &[
            "verify",
            "--result",
            "pass",
            "--scenario",
            "Large batch decode arithmetic intensity check",
        ],
    );
    assert!(ok, "verify 1 failed: {err}");
    let (ok, _, err) = run_cli(
        &dir,
        &[
            "verify",
            "--result",
            "pass",
            "--scenario",
            "Prefix cache invalidation on single changed token",
        ],
    );
    assert!(ok, "verify 2 failed: {err}");

    let (ok, out, err) = run_cli(
        &dir,
        &[
            "finish",
            "--summary",
            "Prefill is compute-bound, Decode is HBM-bandwidth-bound, and KV Cache grows O(n) with exact prefix dependency.",
        ],
    );
    assert!(ok, "finish failed: {err}");
    assert!(out.contains("SEALED MODULES (OPTIONAL NEXT-LAYER UNPACK)"));
    assert!(out.contains(&format!("Session: {parent_sid}")));

    // 5. `list` shows the completed session with 2 remaining unpackable modules
    let (ok, out, err) = run_cli(&dir, &["list"]);
    assert!(ok, "list failed: {err}");
    assert!(out.contains("Unpackable Sealed Modules (1):"));
    assert!(out.contains("[ ] #2: Cluster Scheduling："));

    // 6. Unpack module #2 without specifying --from (auto-resolves latest unpackable session)
    let (ok, out, err) = run_cli(&dir, &["unpack", "--id", "2"]);
    assert!(ok, "unpack failed: {err}");
    let next_sid = extract_session_id(&out);
    assert_ne!(parent_sid, next_sid);
    assert!(out.contains("Phase: Probe (A)"));
    assert!(out.contains("Topic: Cluster Scheduling"));
    assert!(out.contains(
        "Unpacked From: Single-GPU Inference Bottlenecks — Prefill is compute-bound, Decode is HBM-bandwidth-bound, and KV Cache grows O(n) with exact prefix dependency."
    ));
    assert!(out.contains("Interface to Unpack: Cluster Scheduling：routes multi-turn requests and separates prefill/decode nodes"));

    // 7. `list` now marks #2 as unpacked ([x]) with 1/2 remaining and points to history
    let (ok, out, err) = run_cli(&dir, &["list"]);
    assert!(ok, "list after unpack failed: {err}");
    assert!(out.contains("(1/2 remaining)"));
    assert!(out.contains("[x] #2: Cluster Scheduling："));
    assert!(out.contains("Completed History: 1 session(s)"));

    // 8. Finish unpacked session (with 0 sealed items) and check lineage in `show`
    let (ok, _, _) = run_cli(
        &dir,
        &["anchor", "--level", "high", "--slices", "PD disaggregation"],
    );
    assert!(ok);
    let (ok, _, _) = run_cli(&dir, &["advance", "--complete", "1", "--verify-count", "1"]);
    assert!(ok);
    let (ok, _, _) = run_cli(
        &dir,
        &[
            "verify",
            "--result",
            "pass",
            "--scenario",
            "KV transfer bandwidth bottleneck under PD split",
        ],
    );
    assert!(ok);
    let (ok, out, err) = run_cli(
        &dir,
        &[
            "finish",
            "--summary",
            "Separating prefill and decode pools prevents compute-heavy prefill bursts from stalling token decode latency.",
        ],
    );
    assert!(ok, "finish unpacked child failed: {err}");
    assert!(!out.contains("SEALED MODULES (OPTIONAL NEXT-LAYER UNPACK)"));

    let (ok, out, err) = run_cli(&dir, &["show", &next_sid]);
    assert!(ok, "show unpacked child failed: {err}");
    assert!(out.contains(&format!("Unpacked From: {parent_sid}")));
    assert!(out.contains("PD disaggregation (completed)"));

    let (ok, out, err) = run_cli(&dir, &["show", &parent_sid]);
    assert!(ok, "show unpacked parent failed: {err}");
    assert!(out.contains("Unpacked Into (1):"));
    assert!(out.contains(&format!("- {next_sid} \"Cluster Scheduling\"")));

    // 9. Aborting an unpacked session reopens its sealed module
    let (ok, _, err) = run_cli(&dir, &["unpack", "--from", &parent_sid, "--id", "1"]);
    assert!(ok, "unpack #1 failed: {err}");
    let (ok, out, _) = run_cli(&dir, &["list"]);
    assert!(ok);
    assert!(!out.contains("Unpackable Sealed Modules"));
    let (ok, _, err) = run_cli(&dir, &["abort"]);
    assert!(ok, "abort unpacked session failed: {err}");
    let (ok, out, _) = run_cli(&dir, &["list"]);
    assert!(ok);
    assert!(out.contains("(1/2 remaining)"));
    assert!(out.contains("[ ] #1: Transformer Layer Math:"));
    assert!(out.contains("[x] #2: Cluster Scheduling："));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn history_query_limit_show_and_unpack_errors() {
    let dir = temp_data_dir("history_and_show");

    // Empty history, show, and unpack behavior
    let (ok, out, err) = run_cli(&dir, &["history"]);
    assert!(ok, "empty history failed: {err}");
    assert!(out.contains("No completed sessions."));
    let (ok, _, err) = run_cli(&dir, &["show"]);
    assert!(!ok);
    assert!(err.contains("NO_COMPLETED_SESSION"));
    let (ok, _, err) = run_cli(&dir, &["unpack", "--id", "1"]);
    assert!(!ok);
    assert!(err.contains("NO_UNPACKABLE_SESSION"));

    // 1. Complete first session with a sealed module
    let (ok, out, err) = run_cli(&dir, &["start", "--topic", "Memory Hierarchy"]);
    assert!(ok, "start 1 failed: {err}");
    let mem_id = extract_session_id(&out);
    let (ok, _, _) = run_cli(
        &dir,
        &[
            "anchor",
            "--level",
            "medium",
            "--slices",
            "Spatial and temporal locality",
            "--seal",
            "Cache Coherence: MESI protocol keeps multi-core L1 caches consistent",
        ],
    );
    assert!(ok);
    let (ok, _, _) = run_cli(&dir, &["advance", "--complete", "1", "--verify-count", "1"]);
    assert!(ok);
    let (ok, _, _) = run_cli(
        &dir,
        &[
            "verify",
            "--result",
            "pass",
            "--scenario",
            "Strided array traversal cache miss escalation",
        ],
    );
    assert!(ok);
    let (ok, _, err) = run_cli(
        &dir,
        &[
            "finish",
            "--summary",
            "Caches exploit spatial and temporal locality to hide DRAM latency.",
        ],
    );
    assert!(ok, "finish 1 failed: {err}");

    // 2. Complete second session without sealed modules, including a misconception
    let (ok, out, err) = run_cli(&dir, &["start", "--topic", "Bayesian Inference"]);
    assert!(ok, "start 2 failed: {err}");
    let bayes_id = extract_session_id(&out);
    let (ok, _, _) = run_cli(
        &dir,
        &[
            "anchor",
            "--level",
            "high",
            "--slices",
            "Prior vs likelihood",
            "Posterior normalization",
        ],
    );
    assert!(ok);
    let (ok, _, _) = run_cli(
        &dir,
        &["dissonance", "--reason", "Confused P(A|B) with P(B|A)"],
    );
    assert!(ok);
    let (ok, _, _) = run_cli(&dir, &["resolve"]);
    assert!(ok);
    let (ok, _, _) = run_cli(
        &dir,
        &["advance", "--complete", "1", "2", "--verify-count", "1"],
    );
    assert!(ok);
    let (ok, _, _) = run_cli(
        &dir,
        &[
            "verify",
            "--result",
            "pass",
            "--scenario",
            "Rare disease base-rate fallacy reversal",
        ],
    );
    assert!(ok);

    // Missing --summary must fail
    let (ok, _, _) = run_cli(&dir, &["finish"]);
    assert!(!ok);

    let (ok, _, err) = run_cli(
        &dir,
        &[
            "finish",
            "--summary",
            "Posterior is proportional to prior times likelihood; evidence normalizes the distribution.",
        ],
    );
    assert!(ok, "finish bayes failed: {err}");

    // `history --limit 1` truncates; `--all` shows both
    let (ok, out, err) = run_cli(&dir, &["history", "--limit", "1"]);
    assert!(ok, "history limit failed: {err}");
    assert!(out.contains("showing 1 of 2"));

    let (ok, out, err) = run_cli(&dir, &["history", "--all"]);
    assert!(ok, "history all failed: {err}");
    assert!(out.contains("Completed Sessions (2):"));
    assert!(out.contains("Bayesian Inference"));
    assert!(out.contains("Memory Hierarchy"));

    // Multi-word case-insensitive `--query` matches across slices/misconceptions/summary
    let (ok, out, err) = run_cli(&dir, &["history", "--query", "posterior p(a|b)"]);
    assert!(ok, "history query failed: {err}");
    assert!(out.contains("Completed Sessions matching \"posterior p(a|b)\" (1):"));
    assert!(out.contains(&bayes_id));
    assert!(!out.contains(&mem_id));

    // Query matching sealed module + summary
    let (ok, out, err) = run_cli(&dir, &["history", "--query", "mesi locality"]);
    assert!(ok, "history sealed query failed: {err}");
    assert!(out.contains(&mem_id));

    // `show <id>` displays full details including duration, slices, and misconceptions
    let (ok, out, err) = run_cli(&dir, &["show", &bayes_id]);
    assert!(ok, "show bayes failed: {err}");
    assert!(out.contains(&format!(
        "Session: {bayes_id} (track: theory, final_level: high, duration:"
    )));
    assert!(out.contains("Prior vs likelihood (completed)"));
    assert!(out.contains("Misconceptions Resolved (1):"));
    assert!(out.contains("Confused P(A|B) with P(B|A)"));

    // `show --session <id>` also works and shows sealed modules
    let (ok, out, err) = run_cli(&dir, &["show", "--session", &mem_id]);
    assert!(ok, "show mem failed: {err}");
    assert!(out.contains(&format!(
        "Session: {mem_id} (track: theory, final_level: medium, duration:"
    )));
    assert!(out.contains("Cache Coherence: MESI protocol"));

    // Unpacking a nonexistent completed session returns COMPLETED_SESSION_NOT_FOUND
    let (ok, _, err) = run_cli(&dir, &["unpack", "--from", "deadbe", "--id", "1"]);
    assert!(!ok);
    assert!(err.contains("COMPLETED_SESSION_NOT_FOUND"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn data_dir_uses_xdg_data_home_and_home_fallback() {
    let root = temp_data_dir("xdg_data_dir");
    let fake_home = root.join("home");
    let xdg_data = root.join("xdg_data");
    fs::create_dir_all(&fake_home).unwrap();
    fs::create_dir_all(&xdg_data).unwrap();

    let bin = env!("CARGO_BIN_EXE_elenchus");

    // 1. Uses `$XDG_DATA_HOME/elenchus` when set
    let output = Command::new(bin)
        .env("HOME", &fake_home)
        .env("XDG_DATA_HOME", &xdg_data)
        .env_remove("ELENCHUS_DATA_DIR")
        .args(["start", "--topic", "XDG Data Topic"])
        .output()
        .expect("failed to run elenchus binary");
    assert!(
        output.status.success(),
        "start with XDG_DATA_HOME failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let sid = extract_session_id(&String::from_utf8_lossy(&output.stdout));
    assert!(
        xdg_data
            .join("elenchus")
            .join("sessions")
            .join(format!("{sid}.json"))
            .exists()
    );

    // 2. Falls back to `$HOME/.local/share/elenchus` when `XDG_DATA_HOME` (and Windows AppData vars) are unset
    let output = Command::new(bin)
        .env("HOME", &fake_home)
        .env_remove("XDG_DATA_HOME")
        .env_remove("ELENCHUS_DATA_DIR")
        .env_remove("LOCALAPPDATA")
        .env_remove("APPDATA")
        .env_remove("USERPROFILE")
        .args(["start", "--topic", "Home Data Topic"])
        .output()
        .expect("failed to run elenchus binary");
    assert!(
        output.status.success(),
        "start with HOME fallback failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let home_sid = extract_session_id(&String::from_utf8_lossy(&output.stdout));
    assert!(
        fake_home
            .join(".local")
            .join("share")
            .join("elenchus")
            .join("sessions")
            .join(format!("{home_sid}.json"))
            .exists()
    );

    // 3. `ELENCHUS_DATA_DIR` takes precedence over `XDG_DATA_HOME`
    let custom_dir = root.join("custom_data");
    let output = Command::new(bin)
        .env("HOME", &fake_home)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("ELENCHUS_DATA_DIR", &custom_dir)
        .args(["start", "--topic", "Custom Env Topic"])
        .output()
        .expect("failed to run elenchus binary");
    assert!(output.status.success());
    let custom_sid = extract_session_id(&String::from_utf8_lossy(&output.stdout));
    assert!(
        custom_dir
            .join("sessions")
            .join(format!("{custom_sid}.json"))
            .exists()
    );

    // 4. On Windows, uses `%LOCALAPPDATA%\elenchus` when `ELENCHUS_DATA_DIR` and `XDG_DATA_HOME` are unset
    #[cfg(target_os = "windows")]
    {
        let local_app_data = root.join("local_app_data");
        fs::create_dir_all(&local_app_data).unwrap();
        let output = Command::new(bin)
            .env("LOCALAPPDATA", &local_app_data)
            .env_remove("XDG_DATA_HOME")
            .env_remove("ELENCHUS_DATA_DIR")
            .args(["start", "--topic", "Windows LocalAppData Topic"])
            .output()
            .expect("failed to run elenchus binary");
        assert!(
            output.status.success(),
            "start with LOCALAPPDATA failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let win_sid = extract_session_id(&String::from_utf8_lossy(&output.stdout));
        assert!(
            local_app_data
                .join("elenchus")
                .join("sessions")
                .join(format!("{win_sid}.json"))
                .exists()
        );
    }

    let _ = fs::remove_dir_all(&root);
}

fn complete_quick_session(
    dir: &PathBuf,
    topic: &str,
    slice: &str,
    scenario: &str,
    summary: &str,
) -> String {
    let (ok, out, err) = run_cli(dir, &["start", "--topic", topic]);
    assert!(ok, "start {topic} failed: {err}");
    let sid = extract_session_id(&out);
    let (ok, _, err) = run_cli(dir, &["anchor", "--level", "medium", "--slices", slice]);
    assert!(ok, "anchor {topic} failed: {err}");
    let (ok, _, err) = run_cli(dir, &["advance", "--complete", "1", "--verify-count", "1"]);
    assert!(ok, "advance {topic} failed: {err}");
    let (ok, _, err) = run_cli(dir, &["verify", "--result", "pass", "--scenario", scenario]);
    assert!(ok, "verify {topic} failed: {err}");
    let (ok, _, err) = run_cli(dir, &["finish", "--summary", summary]);
    assert!(ok, "finish {topic} failed: {err}");
    sid
}

fn backdate_review_days(dir: &Path, session_id: &str, days_ago: u64) {
    let path = dir.join("history").join(format!("{session_id}.json"));
    let raw = fs::read_to_string(&path).unwrap();
    let mut val: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let current = val["review"]["last_reviewed_at_unix"].as_u64().unwrap();
    val["review"]["last_reviewed_at_unix"] =
        serde_json::json!(current.saturating_sub(days_ago * 86_400));
    fs::write(&path, serde_json::to_string_pretty(&val).unwrap()).unwrap();
}

#[test]
fn dsr_review_scheduling_auto_settlement_lapse_and_retire() {
    let dir = temp_data_dir("dsr_review");

    // 1. Complete two sessions; neither is due immediately
    let id_a = complete_quick_session(
        &dir,
        "Entropy and Information",
        "Surprise as -log p",
        "Fair coin vs biased coin expected bits",
        "Shannon entropy measures expected surprise and sets the lossless compression floor.",
    );
    let id_b = complete_quick_session(
        &dir,
        "Virtual Memory Paging",
        "Page table translation",
        "TLB miss walking multi-level page table",
        "Page tables map virtual pages to physical frames while TLBs cache hot translations.",
    );

    // 2. When nothing is due, `elenchus review` prompts with closest upcoming candidates
    let (ok, out, err) = run_cli(&dir, &["review"]);
    assert!(ok, "empty due review failed: {err}");
    assert!(out.contains("No reviews due right now."));
    assert!(out.contains("Closest upcoming candidates"));
    assert!(out.contains(&id_a));
    assert!(out.contains(&id_b));

    // 3. Backdate both so both are due: id_a (4 days ago -> higher R, closer to 0.85) vs id_b (20 days ago -> lower R)
    backdate_review_days(&dir, &id_a, 4);
    backdate_review_days(&dir, &id_b, 20);

    // `list` shows Due Reviews sorted by descending R (id_a before id_b)
    let (ok, out, err) = run_cli(&dir, &["list"]);
    assert!(ok, "list with due reviews failed: {err}");
    assert!(out.contains("Due Reviews (2):"));
    let pos_a = out.find(&id_a).expect("id_a missing in due list");
    let pos_b = out.find(&id_b).expect("id_b missing in due list");
    assert!(
        pos_a < pos_b,
        "expected higher-R due item ({id_a}) before lower-R ({id_b}):\n{out}"
    );

    // 4. Starting a new topic or review auto-pauses any prior active session instead of blocking,
    //    and `resume` cleanly switches focus back while auto-pausing the current active session.
    let (ok, abandoned_out, err) = run_cli(&dir, &["start", "--topic", "Abandoned Chat Topic"]);
    assert!(ok, "abandoned start failed: {err}");
    let abandoned_sid = extract_session_id(&abandoned_out);

    let (ok, start_out, err) = run_cli(&dir, &["start", "--topic", "TCP Congestion Control"]);
    assert!(ok, "start failed: {err}");
    assert!(start_out.contains(&format!(
        "Auto-paused previous active session `{abandoned_sid}`"
    )));
    assert!(!start_out.contains("DUE REVIEW"));
    let active_sid = extract_session_id(&start_out);

    // Clean up the abandoned paused session directly with `--session <id> abort`
    let (ok, _, err) = run_cli(&dir, &["--session", &abandoned_sid, "abort"]);
    assert!(ok, "abort paused session failed: {err}");

    // `review` auto-pauses TCP session; aborting review and running `resume` restores TCP session
    let (ok, review_out, err) = run_cli(&dir, &["review"]);
    assert!(ok, "review while active failed: {err}");
    assert!(review_out.contains(&format!(
        "Auto-paused previous active session `{active_sid}`"
    )));
    let (ok, _, err) = run_cli(&dir, &["abort", "--reason", "other"]);
    assert!(ok, "abort temporary review failed: {err}");
    let (ok, resumed_out, err) = run_cli(&dir, &["resume"]);
    assert!(ok, "resume TCP session failed: {err}");
    assert!(resumed_out.contains(&format!("Session: {active_sid} [active]")));

    // Conflicting review mode flags are rejected by clap at parse time
    let (ok, _, err) = run_cli(&dir, &["review", "--id", &id_a, "--retire", &id_b]);
    assert!(!ok);
    assert!(err.contains("cannot be used with"));

    // Retire/unretire still works even while another session is active
    let (ok, out, err) = run_cli(&dir, &["review", "--retire", &id_b]);
    assert!(ok, "retire failed: {err}");
    assert!(out.contains("Retired"));
    let (ok, out, err) = run_cli(&dir, &["review", "--unretire", &id_b]);
    assert!(ok, "unretire failed: {err}");
    assert!(out.contains("Re-enabled"));

    // Finish the active session -> `finish` surfaces optional 1-line DUE REVIEW (top item: id_a)
    let (ok, _, _) = run_cli(&dir, &["anchor", "--level", "high", "--slices", "AIMD"]);
    assert!(ok);
    let (ok, _, _) = run_cli(&dir, &["advance", "--complete", "1", "--verify-count", "1"]);
    assert!(ok);
    let (ok, _, _) = run_cli(
        &dir,
        &[
            "verify",
            "--result",
            "pass",
            "--scenario",
            "Packet loss halving cwnd under steady RTT",
        ],
    );
    assert!(ok);
    let (ok, finish_out, err) = run_cli(
        &dir,
        &[
            "finish",
            "--summary",
            "AIMD probes bandwidth linearly and backs off multiplicatively on congestion.",
        ],
    );
    assert!(ok, "finish failed: {err}");
    assert!(finish_out.contains("DUE REVIEW (OPTIONAL)"));
    assert!(finish_out.contains(&id_a));
    assert!(!finish_out.contains(&id_b));
    assert!(
        !dir.join("sessions")
            .join(format!("{active_sid}.json"))
            .exists()
    );

    // 5. `elenchus review` auto-picks id_a (highest-R due item), injects previously tested scenarios, and rejects `seal`
    let (ok, out, err) = run_cli(&dir, &["review"]);
    assert!(ok, "review auto-pick failed: {err}");
    assert!(out.contains(&format!("Mode: Cold Review (source session: {id_a})")));
    assert!(out.contains("Previously Tested Scenarios"));
    assert!(out.contains("Fair coin vs biased coin expected bits"));
    assert!(out.contains("Active Phase: C"));
    let rev_sid = extract_session_id(&out);

    let (ok, _, err) = run_cli(&dir, &["seal", "--item", "Should not work"]);
    assert!(!ok);
    assert!(err.contains("INVALID_PHASE"));
    assert!(err.contains("Allowed commands here: verify, pause, abort, status"));

    // Clean pass auto-completes the review, deletes temporary review session, and boosts stability
    let (ok, out, err) = run_cli(
        &dir,
        &[
            "verify",
            "--result",
            "pass",
            "--scenario",
            "Cross-entropy penalty when true and coded distributions diverge",
        ],
    );
    assert!(ok, "review verify pass failed: {err}");
    assert!(out.contains("REVIEW COMPLETE"));
    assert!(out.contains("outcome: clean"));
    assert!(out.contains("DUE REVIEW (OPTIONAL)"));
    assert!(out.contains(&id_b));
    assert!(out.contains("## Due Review"));
    assert!(
        !dir.join("sessions")
            .join(format!("{rev_sid}.json"))
            .exists()
    );

    // Original completed record updated in place with reps=1 and both tested scenarios
    let (ok, show_out, err) = run_cli(&dir, &["show", &id_a]);
    assert!(ok, "show after clean review failed: {err}");
    assert!(show_out.contains("reps=1 | lapses=0"));
    assert!(show_out.contains("Cross-entropy penalty when true and coded distributions diverge"));

    // 6. Review id_b: fail into D -> resolve -> pass records a Lapse and merges new misconception
    let (ok, out, err) = run_cli(&dir, &["review"]);
    assert!(ok, "review id_b failed: {err}");
    assert!(out.contains(&format!("Mode: Cold Review (source session: {id_b})")));

    let (ok, out, err) = run_cli(
        &dir,
        &[
            "verify",
            "--result",
            "fail",
            "--reason",
            "Assumed TLB is flushed on every syscall",
        ],
    );
    assert!(ok, "review fail failed: {err}");
    assert!(out.contains("Phase: Dissonance (D)"));

    let (ok, out, err) = run_cli(&dir, &["resolve"]);
    assert!(ok, "review resolve failed: {err}");
    assert!(out.contains("Phase: Verify (C)"));

    let (ok, out, err) = run_cli(
        &dir,
        &[
            "verify",
            "--result",
            "pass",
            "--scenario",
            "ASID tag preservation across context switches",
        ],
    );
    assert!(ok, "review pass after lapse failed: {err}");
    assert!(out.contains("REVIEW COMPLETE"));
    assert!(out.contains("outcome: lapse"));
    assert!(!out.contains("DUE REVIEW (OPTIONAL)"));
    assert!(!out.contains("## Due Review"));

    let (ok, show_b, err) = run_cli(&dir, &["show", &id_b]);
    assert!(ok, "show id_b failed: {err}");
    assert!(show_b.contains("lapses=1"));
    assert!(show_b.contains("Assumed TLB is flushed on every syscall"));
    assert!(show_b.contains("ASID tag preservation across context switches"));

    // 7. User-initiated early review (--id) + abort distinction:
    //    normal abort leaves DSR unchanged; `--reason forgotten` records a lapse
    let raw_before = fs::read_to_string(dir.join("history").join(format!("{id_a}.json"))).unwrap();
    let val_before: serde_json::Value = serde_json::from_str(&raw_before).unwrap();
    let s_before = val_before["review"]["stability_days"].as_f64().unwrap();

    let (ok, _, err) = run_cli(&dir, &["review", "--id", &id_a]);
    assert!(ok, "manual early review start failed: {err}");
    let (ok, out, err) = run_cli(&dir, &["abort", "--reason", "other"]);
    assert!(ok, "normal review abort failed: {err}");
    assert!(out.contains("without changing DSR state"));

    let raw_after_other =
        fs::read_to_string(dir.join("history").join(format!("{id_a}.json"))).unwrap();
    let val_after_other: serde_json::Value = serde_json::from_str(&raw_after_other).unwrap();
    assert!(
        (val_after_other["review"]["stability_days"]
            .as_f64()
            .unwrap()
            - s_before)
            .abs()
            < f64::EPSILON
    );
    assert_eq!(val_after_other["review"]["lapses"].as_u64().unwrap(), 0);

    let (ok, _, err) = run_cli(&dir, &["review", "--id", &id_a]);
    assert!(ok, "manual review for forgotten failed: {err}");
    let (ok, out, err) = run_cli(&dir, &["abort", "--reason", "forgotten"]);
    assert!(ok, "forgotten review abort failed: {err}");
    assert!(out.contains("lapse recorded"));

    let raw_after_forgot =
        fs::read_to_string(dir.join("history").join(format!("{id_a}.json"))).unwrap();
    let val_after_forgot: serde_json::Value = serde_json::from_str(&raw_after_forgot).unwrap();
    assert!(
        val_after_forgot["review"]["stability_days"]
            .as_f64()
            .unwrap()
            < s_before
    );
    assert_eq!(val_after_forgot["review"]["lapses"].as_u64().unwrap(), 1);

    // 8. Verify review_summary telemetry events were written
    let events_raw = fs::read_to_string(dir.join("telemetry").join("events.jsonl")).unwrap();
    let review_events: Vec<serde_json::Value> = events_raw
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .filter(|e| e["event"] == "review_summary")
        .collect();
    assert_eq!(review_events.len(), 5);
    assert_eq!(review_events[0]["outcome"], "aborted");
    assert_eq!(review_events[1]["outcome"], "clean");
    assert_eq!(review_events[2]["outcome"], "lapse");
    assert_eq!(review_events[3]["outcome"], "aborted");
    assert_eq!(review_events[4]["outcome"], "lapse");

    let _ = fs::remove_dir_all(&dir);
}

fn run_cli_with_home(home: &Path, args: &[&str]) -> (bool, String, String) {
    let bin = env!("CARGO_BIN_EXE_elenchus");
    let output = Command::new(bin)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .args(args)
        .output()
        .expect("failed to run elenchus binary");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn skill_install_and_uninstall_harness_routing_and_dedup() {
    let home = temp_data_dir("skill_install");
    let expected_skill = fs::read_to_string("skills/elenchus/SKILL.md").unwrap();

    // 1. Uninstall still requires an explicit target; zero-arg `skill-install` on a fresh home
    //    installs to `~/.agents/skills/elenchus` (and also `~/.claude/skills/elenchus` if `~/.claude` exists).
    let (ok, _, err) = run_cli_with_home(&home, &["skill-uninstall"]);
    assert!(!ok, "skill-uninstall without target should fail");
    assert!(err.contains("--harness") && err.contains("--dir"));

    let fresh_home = temp_data_dir("skill_fresh_home");
    let (ok, out, err) = run_cli_with_home(&fresh_home, &["skill-install"]);
    assert!(ok, "zero-arg skill-install on fresh home failed: {err}");
    assert!(out.contains("Installed:") && out.contains("(agents)"));
    assert!(
        fresh_home
            .join(".agents")
            .join("skills")
            .join("elenchus")
            .join("SKILL.md")
            .exists()
    );
    assert!(!fresh_home.join(".claude").exists());

    let fresh_claude_home = temp_data_dir("skill_fresh_claude_home");
    fs::create_dir_all(fresh_claude_home.join(".claude")).unwrap();
    let (ok, out, err) = run_cli_with_home(&fresh_claude_home, &["skill-install"]);
    assert!(
        ok,
        "zero-arg skill-install with existing ~/.claude failed: {err}"
    );
    assert!(out.contains("Installed:") && out.contains("(agents)"));
    assert!(out.contains("Installed:") && out.contains("(claude)"));
    assert!(
        fresh_claude_home
            .join(".claude")
            .join("skills")
            .join("elenchus")
            .join("SKILL.md")
            .exists()
    );
    let claude_only_home = temp_data_dir("skill_claude_only_home");
    let (ok, _, err) =
        run_cli_with_home(&claude_only_home, &["skill-install", "--harness", "claude"]);
    assert!(ok, "claude-only install failed: {err}");
    let claude_only_file = claude_only_home
        .join(".claude")
        .join("skills")
        .join("elenchus")
        .join("SKILL.md");
    fs::write(&claude_only_file, "stale claude").unwrap();
    let (ok, out, err) = run_cli_with_home(&claude_only_home, &["skill-install"]);
    assert!(ok, "claude-only bare refresh failed: {err}");
    assert!(out.contains("Updated:") && out.contains("(claude)"));
    assert!(
        !claude_only_home.join(".agents").exists(),
        "refresh must not create unrequested ~/.agents when ~/.claude is already installed"
    );

    let _ = fs::remove_dir_all(&fresh_home);
    let _ = fs::remove_dir_all(&fresh_claude_home);
    let _ = fs::remove_dir_all(&claude_only_home);

    // 2. All .agents-capable harnesses install ONLY to ~/.agents/skills/elenchus (deduplicated)
    let (ok, out, err) = run_cli_with_home(
        &home,
        &[
            "skill-install",
            "--harness",
            "codex,antigravity,deepseek-harness,dsh,pi",
        ],
    );
    assert!(ok, "skill-install failed: {err}");
    assert_eq!(
        out.lines().count(),
        1,
        "expected 1 deduplicated line: {out}"
    );
    let agents_skill = home
        .join(".agents")
        .join("skills")
        .join("elenchus")
        .join("SKILL.md");
    assert_eq!(fs::read_to_string(&agents_skill).unwrap(), expected_skill);
    assert!(!home.join(".codex").exists());
    assert!(!home.join(".gemini").exists());
    assert!(!home.join(".dsh").exists());
    assert!(!home.join(".pi").exists());
    assert!(!home.join(".claude").exists());

    // 3. Claude does not scan ~/.agents/skills and installs to ~/.claude/skills/elenchus
    let (ok, out, err) = run_cli_with_home(&home, &["skill-install", "--harness", "claude"]);
    assert!(ok, "claude skill-install failed: {err}");
    assert!(out.contains("(claude)"));
    let claude_skill = home
        .join(".claude")
        .join("skills")
        .join("elenchus")
        .join("SKILL.md");
    assert_eq!(fs::read_to_string(&claude_skill).unwrap(), expected_skill);

    // 4. Custom --dir installs under <dir>/elenchus/SKILL.md
    let custom_root = home.join("custom_skills");
    let (ok, out, err) = run_cli_with_home(
        &home,
        &["skill-install", "--dir", custom_root.to_str().unwrap()],
    );
    assert!(ok, "custom dir skill-install failed: {err}");
    assert!(out.contains("(--dir)"));
    let custom_skill = custom_root.join("elenchus").join("SKILL.md");
    assert_eq!(fs::read_to_string(&custom_skill).unwrap(), expected_skill);

    // 5. Shadow warning when legacy harness-specific copy already exists
    let legacy_agy = home
        .join(".gemini")
        .join("config")
        .join("skills")
        .join("elenchus")
        .join("SKILL.md");
    fs::create_dir_all(legacy_agy.parent().unwrap()).unwrap();
    fs::write(&legacy_agy, "stale").unwrap();
    let (ok, out, err) = run_cli_with_home(&home, &["skill-install", "--harness", "antigravity"]);
    assert!(ok, "antigravity reinstall failed: {err}");
    assert!(out.contains("Up to date:"));
    assert!(
        err.contains("Warning:") && err.contains("may shadow"),
        "expected shadow warning, got: {err}"
    );

    // 6. Bare `skill-install` refreshes only existing home installations in place
    fs::write(&agents_skill, "outdated v0.1.0 agents skill").unwrap();
    fs::write(&claude_skill, "outdated v0.1.0 claude skill").unwrap();

    let (ok, out, err) = run_cli_with_home(&home, &["skill-install"]);
    assert!(ok, "bare skill-install refresh failed: {err}");
    assert!(out.contains("Updated:") && out.contains("(agents)"));
    assert!(out.contains("Updated:") && out.contains("(claude)"));
    assert!(
        err.contains("Warning:") && err.contains("may shadow"),
        "expected shadow warning during bare refresh, got: {err}"
    );
    assert_eq!(fs::read_to_string(&agents_skill).unwrap(), expected_skill);
    assert_eq!(fs::read_to_string(&claude_skill).unwrap(), expected_skill);

    let (ok, out, err) = run_cli_with_home(&home, &["skill-install"]);
    assert!(ok, "idempotent bare refresh failed: {err}");
    assert!(out.contains("Up to date:") && out.contains("(agents)"));
    assert!(out.contains("Up to date:") && out.contains("(claude)"));

    // 7. Installing one harness also heals any stale sibling harness copy under $HOME,
    //    whereas `--dir` alone stays isolated from $HOME.
    fs::write(&agents_skill, "stale sibling").unwrap();
    let (ok, out, err) = run_cli_with_home(
        &home,
        &["skill-install", "--dir", custom_root.to_str().unwrap()],
    );
    assert!(ok, "--dir install failed: {err}");
    assert!(out.contains("Up to date:") && out.contains("(--dir)"));
    assert_eq!(
        fs::read_to_string(&agents_skill).unwrap(),
        "stale sibling",
        "--dir alone must not mutate $HOME"
    );

    let (ok, out, err) = run_cli_with_home(&home, &["skill-install", "--harness", "claude"]);
    assert!(ok, "claude install with stale sibling failed: {err}");
    assert!(out.contains("Up to date:") && out.contains("(claude)"));
    assert!(out.contains("Updated:") && out.contains("(agents)"));
    assert_eq!(fs::read_to_string(&agents_skill).unwrap(), expected_skill);

    // 8. Uninstall removes SKILL.md and empty dir, but preserves unrelated files
    let extra_file = custom_root.join("elenchus").join("notes.txt");
    fs::write(&extra_file, "keep me").unwrap();

    let (ok, out, err) = run_cli_with_home(
        &home,
        &[
            "skill-uninstall",
            "--harness",
            "codex,claude",
            "--dir",
            custom_root.to_str().unwrap(),
        ],
    );
    assert!(ok, "skill-uninstall failed: {err}");
    assert!(out.contains("Removed:"));
    assert!(!agents_skill.exists());
    assert!(!agents_skill.parent().unwrap().exists());
    assert!(!claude_skill.exists());
    assert!(!claude_skill.parent().unwrap().exists());
    assert!(!custom_skill.exists());
    assert!(
        extra_file.exists(),
        "uninstall must not delete unrelated files"
    );

    // 9. Re-running uninstall is idempotent
    let (ok, out, err) = run_cli_with_home(&home, &["skill-uninstall", "--harness", "claude"]);
    assert!(ok, "idempotent uninstall failed: {err}");
    assert!(out.contains("Not installed:"));

    let _ = fs::remove_dir_all(&home);
}
