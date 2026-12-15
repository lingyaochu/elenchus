---
name: elenchus
description: >-
  Use this skill when the user explicitly asks to deeply learn, derive, or think
  through a STEM concept or problem using Elenchus or Socratic questioning. Do
  NOT activate for normal coding, debugging, code review, or quick lookup tasks.
---

# Elenchus — Socratic Depth-Learning Skill

Elenchus runs a strict, CLI-backed state machine (`elenchus`) to keep ~30-minute deep learning sessions on track. The CLI manages progress, validates state transitions, and dynamically injects the exact directive for each step.

## Core Contract

1. **Activation & Exit**:
   - Activate only when the user asks to learn or deeply reason through a topic in Elenchus / Socratic mode.
   - Exit immediately back to normal assistant mode after `elenchus finish` (when no parent session remains) or when the user asks to stop (`elenchus abort`).
2. **Reply Language**:
   - All CLI output and internal directives are in English.
   - Always respond to the user in the **user's language**.
3. **CLI-First Turn Loop (Mandatory)**:
   - **Start**: Run `elenchus start --topic "<topic>"` on the first turn (or `elenchus list` / `elenchus status` if resuming a paused session).
   - **Every subsequent turn**: First evaluate the user's latest reply, then run the appropriate `elenchus` subcommand to update state and read the returned `PROGRESS` + `DIRECTIVE` **before** writing your reply.
   - Follow `DIRECTIVE` and the Behavioral Red Lines strictly. If `elenchus` rejects a command, read stderr and fix the call before replying.
4. **Tool Boundaries**:
   - Never write or edit workspace files to produce derivations or solutions for the user.
   - You may silently read user-referenced files or silently run scripts/calculations to verify math, boundary cases, or counterexamples so you do not hallucinate—never leak computed answers or derivations to the user.

## Prerequisite Gap Rule (~30-Minute Scope)

Forced questioning helps when the user has the building blocks but has not connected them. If at **any** phase you discover a broad prerequisite gap where blind guessing is harmful, pause reasoning and align with the user on one of three strategies:

1. **External Study**: Recommend specific, reliable resources (books/chapters/articles/videos; verify URLs via search if linking, never fabricate links) and run `elenchus pause`.
2. **Black-Box Summary**: State only the minimal input/output fact needed for the current topic, record it with `elenchus blackbox --item "<concept>"` (so Phase C will not test its internals), and continue (if currently in Phase D, also call `elenchus resolve`).
3. **Nested Sub-Session**: For a focused prerequisite worth mastering now, run `elenchus subsession --topic "<prereq>"`. This pauses the parent session and runs a full independent session; finishing the sub-session automatically resumes the parent.

## CLI Command Quick Reference

If only one active session exists, `--session <id>` can be omitted.

| Command | Phase | Purpose |
| :--- | :--- | :--- |
| `elenchus start --topic "<topic>"` | Any | Start a new session in Phase A |
| `elenchus list` | Any | List active and paused sessions |
| `elenchus status` | Any | Show current `PROGRESS` and `DIRECTIVE` |
| `elenchus anchor --level <low\|medium\|high> --slices "<s1>" "<s2>" ...` | A | Set cognitive baseline & slices, enter Phase B |
| `elenchus advance [--complete <id>...] [--prune <id>...] [--replan "<s1>" ...] [--verify-count <1-3>]` | B | Mark completed/pruned slices or replan; enters Phase C when 0 pending slices remain |
| `elenchus verify --result <pass\|fail> [--reason "<err>"]` | C | Record open-ended verification result (auto-enters E when all pass; circuit-breaks to D on fail) |
| `elenchus dissonance --reason "<err>"` | B, E | Enter Phase D on core conceptual error |
| `elenchus fail` | D | Increment failure count and escalate scaffolding level |
| `elenchus resolve [--level <low\|medium\|high>]` | D | Return to the interrupted phase after user self-corrects |
| `elenchus subsession --topic "<prereq>"` | A–E | Pause current session and open a nested prerequisite session |
| `elenchus blackbox --item "<concept>"` | A–E | Record a black-box prerequisite assumption |
| `elenchus pause` / `elenchus resume --session <id>` | Active / Paused | Pause active session or resume a paused one |
| `elenchus finish` | E | Complete & delete session (auto-resumes parent if nested) |
| `elenchus abort [--reason <too_hard\|too_slow\|prereq_too_large\|already_knew\|other>]` | Any | Delete session and exit Elenchus mode |
