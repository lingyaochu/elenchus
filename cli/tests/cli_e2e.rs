use std::fs;
use std::path::PathBuf;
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
    let (ok, _, err) = run_cli(&dir, &["finish"]);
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
    assert!(out.contains("Faded Worked Example Entry"));

    // 4. Blackbox alias still seals an agreed prerequisite
    let (ok, out, err) = run_cli(&dir, &["blackbox", "--item", "Euler's formula"]);
    assert!(ok, "blackbox failed: {err}");
    assert!(out.contains("Sealed (Encapsulated"));
    assert!(out.contains("#1: Euler's formula"));

    // 5. Enter Dissonance from B -> escalate fail x2 -> resolve back to B at Medium level
    let (ok, out, err) = run_cli(
        &dir,
        &["dissonance", "--reason", "Confused frequency with time shift"],
    );
    assert!(ok, "dissonance failed: {err}");
    assert!(out.contains("Level 0: Paradox"));

    let (ok, out, err) = run_cli(&dir, &["fail"]);
    assert!(ok, "fail 1 failed: {err}");
    assert!(out.contains("Level 1 Scaffolding"));

    let (ok, out, err) = run_cli(&dir, &["fail"]);
    assert!(ok, "fail 2 failed: {err}");
    assert!(out.contains("Level 2+ Scaffolding"));

    let (ok, out, err) = run_cli(&dir, &["resolve", "--level", "medium"]);
    assert!(ok, "resolve failed: {err}");
    assert!(out.contains("Phase: Guide (B)"));
    assert!(out.contains("Pure Active Generation"));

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

    // 9. Pass both checks -> auto transitions to E
    let (ok, out, err) = run_cli(&dir, &["verify", "--result", "pass"]);
    assert!(ok, "verify pass 1 failed: {err}");
    assert!(out.contains("Verification: 1/2 passed"));
    assert!(out.contains("Phase: Verify (C)"));

    let (ok, out, err) = run_cli(&dir, &["verify", "--result", "pass"]);
    assert!(ok, "verify pass 2 failed: {err}");
    assert!(out.contains("Phase: Consolidate (E)"));

    // 10. Finish E -> deletes session file
    let (ok, out, err) = run_cli(&dir, &["finish"]);
    assert!(ok, "finish failed: {err}");
    assert!(out.contains("SESSION FINISHED"));
    assert!(!dir.join("sessions").join(format!("{sid}.json")).exists());

    // 11. Inspect telemetry JSONL
    let events_raw = fs::read_to_string(dir.join("telemetry").join("events.jsonl")).unwrap();
    let events: Vec<serde_json::Value> = events_raw
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert!(events
        .iter()
        .any(|e| e["event"] == "cli_error" && e["error_code"] == "INVALID_PHASE"));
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
    assert_eq!(summary["blackbox_count"], 1);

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
        &["anchor", "--level", "medium", "--slices", "Action functional", "Euler-Lagrange"],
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
    let (ok, _, _) = run_cli(&dir, &["anchor", "--level", "high", "--slices", "Definition"]);
    assert!(ok);
    let (ok, _, _) = run_cli(
        &dir,
        &["advance", "--complete", "1", "--verify-count", "1"],
    );
    assert!(ok);
    let (ok, _, _) = run_cli(&dir, &["verify", "--result", "pass"]);
    assert!(ok);
    let (ok, out, err) = run_cli(&dir, &["finish"]);
    assert!(ok, "child finish failed: {err}");
    assert!(out.contains("PARENT SESSION RESUMED"));
    assert!(out.contains(&format!("Session: {parent_id} [active]")));
    assert!(out.contains("Phase: Guide (B)"));

    // Child file deleted, parent now active again
    assert!(!dir.join("sessions").join(format!("{child_id}.json")).exists());
    let (ok, out, err) = run_cli(&dir, &["status"]);
    assert!(ok, "parent status failed: {err}");
    assert!(out.contains(&format!("Session: {parent_id} [active]")));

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

    let (ok, out, err) = run_cli(
        &dir,
        &["--no-telemetry", "abort", "--reason", "too_hard"],
    );
    assert!(ok, "abort failed: {err}");
    assert!(out.contains("aborted and cleaned up"));
    assert!(!dir.join("sessions").join(format!("{sid}.json")).exists());
    assert!(!dir.join("telemetry").join("events.jsonl").exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn encapsulation_slice_cap_finish_capsule_and_unpack() {
    let dir = temp_data_dir("encapsulation_unpack");

    // 1. Start a broad topic
    let (ok, out, err) = run_cli(&dir, &["start", "--topic", "LLM Inference Systems"]);
    assert!(ok, "start failed: {err}");
    let parent_sid = extract_session_id(&out);

    // 2. Reject anchoring more than 5 slices
    let (ok, _, err) = run_cli(
        &dir,
        &[
            "anchor",
            "--level",
            "medium",
            "--slices",
            "S1",
            "S2",
            "S3",
            "S4",
            "S5",
            "S6",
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

    let (ok, _, err) = run_cli(&dir, &["verify", "--result", "pass"]);
    assert!(ok, "verify 1 failed: {err}");
    let (ok, _, err) = run_cli(&dir, &["verify", "--result", "pass"]);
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
    assert!(out.contains(&format!("Capsule: {parent_sid}")));

    // 5. `list` shows the completed capsule with 2 remaining unpackable items
    let (ok, out, err) = run_cli(&dir, &["list"]);
    assert!(ok, "list failed: {err}");
    assert!(out.contains("Unpackable Capsules (1):"));
    assert!(out.contains("[ ] #2: Cluster Scheduling："));

    // 6. Unpack module #2 without specifying --from (auto-resolves latest pending capsule)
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

    // 7. `list` now marks #2 as unpacked ([x]) with 1/2 remaining
    let (ok, out, err) = run_cli(&dir, &["list"]);
    assert!(ok, "list after unpack failed: {err}");
    assert!(out.contains("(1/2 remaining)"));
    assert!(out.contains("[x] #2: Cluster Scheduling："));

    let _ = fs::remove_dir_all(&dir);
}
