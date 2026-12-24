//! Prompts and `SKILL.md` name CLI commands as plain text, so the compiler cannot see a
//! renamed subcommand, flag, or flag value. This test checks every command reference against
//! the real binary's `--help`, and every advertised `Allowed Next Commands` entry likewise.
//! Code spans that are not command references (labels, math such as `O(n)`) are not checked.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "contract tests use panicking assertions"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use elenchus::prompt_loader::{PromptKey, PromptLoader};
use elenchus::session::{ParentContext, Session};
use elenchus::skill::EMBEDDED_SKILL_MD;
use elenchus::tracks::TrackKind;
use elenchus::tracks::theory::{CognitiveLevel, VerifyAttempt};

/// CLI subcommands for human setup/maintenance rather than the agent runtime loop.
/// Every other subcommand in `elenchus --help` must be documented in `SKILL.md`.
const HUMAN_ONLY_COMMANDS: &[&str] = &["skill-install", "skill-uninstall"];

/// Cross-phase session commands documented globally rather than in every phase's `Next CLI Action`.
const UNIVERSAL_SESSION_COMMANDS: &[&str] = &["seal", "subsession", "pause", "abort", "status"];

fn help(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_elenchus"))
        .args(args)
        .output()
        .expect("failed to run elenchus");
    assert!(out.status.success(), "`elenchus {}` failed", args.join(" "));
    String::from_utf8_lossy(&out.stdout).to_string()
}

/// `--help` text per subcommand, parsed from the top-level command list.
fn subcommand_help() -> BTreeMap<String, String> {
    let top = help(&["--help"]);
    top.lines()
        .skip_while(|l| l.trim() != "Commands:")
        .skip(1)
        .take_while(|l| !l.trim().is_empty())
        .filter_map(|l| l.split_whitespace().next())
        .filter(|sub| *sub != "help") // clap's built-in, not part of the Elenchus surface
        .map(|sub| (sub.to_string(), help(&[sub, "--help"])))
        .collect()
}

/// Inline code spans outside fenced code blocks.
fn code_spans(markdown: &str) -> Vec<&str> {
    let mut in_fence = false;
    let mut spans = Vec::new();
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        } else if !in_fence {
            spans.extend(line.split('`').skip(1).step_by(2));
        }
    }
    spans
}

/// Whether `needle` occurs in `haystack` as a whole term, not inside a longer word or flag.
fn contains_term(haystack: &str, needle: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    haystack.match_indices(needle).any(|(i, _)| {
        !haystack[..i].chars().next_back().is_some_and(is_word)
            && !haystack[i + needle.len()..]
                .chars()
                .next()
                .is_some_and(is_word)
    })
}

/// `(flag, literal value)` pairs in a span. Placeholders such as `<id>` are not values.
fn flags(tokens: &[&str]) -> Vec<(String, Option<String>)> {
    let bare = |t: &str| {
        t.trim_matches(|c| matches!(c, '[' | ']' | '(' | ')'))
            .to_string()
    };
    tokens
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let flag = bare(t).strip_prefix("--")?.to_string();
            let value = tokens
                .get(i + 1)
                .map(|v| bare(v))
                .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_lowercase() || c == '_'));
            Some((flag, value))
        })
        .collect()
}

fn check_span(span: &str, help: &BTreeMap<String, String>) -> Result<(), String> {
    let tokens: Vec<&str> = span.split_whitespace().collect();
    let named = tokens.first() == Some(&"elenchus");
    let rest = if named { &tokens[1..] } else { &tokens[..] };
    let Some(&first) = rest.first() else {
        return Ok(());
    };
    let (texts, owner): (Vec<&String>, String) = match help.get(first) {
        Some(text) => (vec![text], format!("`{first}`")),
        None if named => return Err(format!("no subcommand `{first}`")),
        None if first.starts_with("--") => (help.values().collect(), "any subcommand".into()),
        None => return Ok(()), // not a command reference
    };
    for (flag, value) in flags(rest) {
        let flag_term = format!("--{flag}");
        let Some(text) = texts.iter().find(|t| contains_term(t, &flag_term)) else {
            return Err(format!("`{flag_term}` is not a flag of {owner}"));
        };
        if let Some(value) = value.filter(|v| !contains_term(text, v)) {
            return Err(format!("`{flag_term}` does not accept `{value}`"));
        }
    }
    Ok(())
}

/// Extracts the subcommand name if `span` references a known CLI subcommand.
fn referenced_subcommand<'a>(span: &'a str, help: &BTreeMap<String, String>) -> Option<&'a str> {
    let mut tokens = span.split_whitespace();
    let first = tokens.next()?;
    let cmd = if first == "elenchus" {
        tokens.next()?
    } else {
        first
    };
    help.contains_key(cmd).then_some(cmd)
}

#[test]
fn prompt_command_references_match_the_cli() {
    let help = subcommand_help();
    let loader = PromptLoader::new(None);
    let mut documents: Vec<(String, String)> = PromptKey::ALL
        .iter()
        .map(|&key| (format!("{key:?}"), loader.load(key)))
        .collect();
    documents.push(("SKILL.md".into(), EMBEDDED_SKILL_MD.to_string()));

    let mut problems = Vec::new();
    for (doc, text) in &documents {
        for span in code_spans(text) {
            if let Err(why) = check_span(span, &help) {
                problems.push(format!("{doc}: `{span}`: {why}"));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn skill_md_covers_all_agent_subcommands() {
    let help = subcommand_help();

    for &excluded in HUMAN_ONLY_COMMANDS {
        assert!(
            help.contains_key(excluded),
            "stale HUMAN_ONLY_COMMANDS entry `{excluded}` is not in `elenchus --help`"
        );
    }

    let documented: BTreeSet<&str> = code_spans(EMBEDDED_SKILL_MD)
        .into_iter()
        .filter_map(|span| {
            let mut tokens = span.split_whitespace();
            (tokens.next() == Some("elenchus")).then(|| tokens.next())?
        })
        .collect();

    let missing: Vec<&str> = help
        .keys()
        .map(String::as_str)
        .filter(|cmd| !HUMAN_ONLY_COMMANDS.contains(cmd) && !documented.contains(cmd))
        .collect();
    assert!(
        missing.is_empty(),
        "CLI subcommand(s) missing from SKILL.md (document them or add to HUMAN_ONLY_COMMANDS): {}",
        missing.join(", ")
    );
}

fn push_dissonance_ladder(
    samples: &mut Vec<(String, Session)>,
    prefix: &str,
    mut session: Session,
) {
    samples.push((format!("{prefix} fail=0"), session.clone()));
    for fail in 1..=3 {
        session.record_dissonance_fail().unwrap();
        samples.push((format!("{prefix} fail={fail}"), session.clone()));
    }
}

fn active_state_samples() -> Vec<(String, Session)> {
    let mut samples = Vec::new();

    let probe = Session::new("Entropy", TrackKind::Theory, None, None).unwrap();
    samples.push(("A (probe)".into(), probe.clone()));

    let unpacked_ctx = ParentContext {
        from_session_id: "parent-1".into(),
        from_topic: "Information".into(),
        from_summary: "Surprise scales with -log p.".into(),
        interface: "Entropy: expected surprise".into(),
    };
    let unpacked = Session::new("Entropy", TrackKind::Theory, None, Some(unpacked_ctx)).unwrap();
    samples.push(("A (unpacked)".into(), unpacked));

    let mut low_b = probe.clone();
    low_b
        .anchor(CognitiveLevel::Low, None, &["Surprise".into()], &[])
        .unwrap();
    samples.push(("B (low)".into(), low_b));

    let mut s = probe;
    s.anchor(CognitiveLevel::Medium, None, &["Surprise".into()], &[])
        .unwrap();
    samples.push(("B (medium)".into(), s.clone()));

    s.enter_dissonance("Confused bits with nats").unwrap();
    push_dissonance_ladder(&mut samples, "D (normal)", s.clone());
    s.resolve_dissonance(None).unwrap();

    s.advance(&[1], &[], None, Some(2)).unwrap();
    samples.push(("C (slot 1)".into(), s.clone()));
    let pass = VerifyAttempt::Pass {
        scenario: Some("Biased coin"),
        hard: false,
    };
    s.verify(pass).unwrap();
    samples.push(("C (slot 2)".into(), s.clone()));
    s.verify(VerifyAttempt::Pass {
        scenario: Some("Uniform die"),
        hard: false,
    })
    .unwrap();
    samples.push(("E (consolidate)".into(), s.clone()));

    let completed = s.finish("Entropy bounds code length.").unwrap();
    let mut review = Session::new_review(&completed).unwrap();
    samples.push(("C (cold review)".into(), review.clone()));

    review
        .verify(VerifyAttempt::Fail {
            reason: Some("Forgot log base"),
        })
        .unwrap();
    push_dissonance_ladder(&mut samples, "D (cold review)", review);

    samples
}

#[test]
fn rendered_directives_and_allowed_commands_stay_in_sync() {
    let help = subcommand_help();
    let loader = PromptLoader::new(None);
    let mut problems = Vec::new();

    for (label, session) in active_state_samples() {
        let allowed = session.allowed_commands();
        for &cmd in &allowed {
            if !help.contains_key(cmd) {
                problems.push(format!("{label}: allowed command `{cmd}` is not in CLI"));
            }
        }

        let turn = session.render_turn(&loader, true);
        let (_, directive) = turn
            .split_once("=== DIRECTIVE ===")
            .expect("render_turn must include DIRECTIVE section");
        let referenced: BTreeSet<&str> = code_spans(directive)
            .into_iter()
            .filter_map(|span| referenced_subcommand(span, &help))
            .collect();

        for &cmd in &referenced {
            if !allowed.contains(&cmd) {
                problems.push(format!(
                    "{label}: directive references disallowed command `{cmd}` (allowed: {})",
                    allowed.join(", ")
                ));
            }
        }
        for &cmd in &allowed {
            if !UNIVERSAL_SESSION_COMMANDS.contains(&cmd) && !referenced.contains(cmd) {
                problems.push(format!(
                    "{label}: phase command `{cmd}` is missing from rendered directive"
                ));
            }
        }
    }

    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
