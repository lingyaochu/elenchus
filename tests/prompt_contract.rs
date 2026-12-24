//! Prompts and `SKILL.md` name CLI commands as plain text, so the compiler cannot see a
//! renamed subcommand, flag, or flag value. This test checks every command reference against
//! the real binary's `--help`, and every advertised `Allowed Next Commands` entry likewise.
//! Code spans that are not command references (labels, math such as `O(n)`) are not checked.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::process::Command;

use elenchus::prompt_loader::{PromptKey, PromptLoader};
use elenchus::session::Session;
use elenchus::skill::EMBEDDED_SKILL_MD;
use elenchus::tracks::TrackKind;
use elenchus::tracks::theory::{CognitiveLevel, VerifyAttempt};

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
fn allowed_commands_are_real_subcommands() {
    let help = subcommand_help();
    let mut s = Session::new("Entropy", TrackKind::Theory, None, None).unwrap();
    let mut sessions = vec![s.clone()];
    s.anchor(CognitiveLevel::Medium, None, &["Surprise".into()], &[])
        .unwrap();
    sessions.push(s.clone());
    s.enter_dissonance("Confused bits with nats").unwrap();
    sessions.push(s.clone());
    s.resolve_dissonance(None).unwrap();
    s.advance(&[1], &[], None, Some(1)).unwrap();
    sessions.push(s.clone());
    let pass = VerifyAttempt::Pass {
        scenario: Some("Biased coin"),
        hard: false,
    };
    s.verify(pass).unwrap();
    sessions.push(s.clone());
    let review = Session::new_review(&s.finish("Entropy bounds code length.").unwrap()).unwrap();
    sessions.push(review);

    for session in &sessions {
        for cmd in session.allowed_commands() {
            assert!(help.contains_key(cmd), "`{cmd}` is not a subcommand");
        }
    }
}
