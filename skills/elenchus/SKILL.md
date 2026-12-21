---
name: elenchus
description: >-
  Use this skill when the user explicitly asks to deeply learn, derive, or think
  through a STEM concept or problem using Elenchus or Socratic questioning, OR
  when the user asks to browse, recall, or pull context/summaries from past
  completed Elenchus learning sessions. Do NOT activate for unrelated coding,
  debugging, code review, or quick lookup tasks.
---

# Elenchus — Socratic Depth-Learning Skill

Elenchus runs a strict, CLI-backed state machine (`elenchus`) to keep ~30-minute deep learning sessions focused on **one abstraction layer** at a time via **Knowledge Encapsulation**. The CLI manages progress, validates state transitions, enforces layer boundaries, and dynamically injects the exact directive for each step.

## Core Contract

1. **Activation & Exit**:
   - Activate when the user asks to learn or deeply reason through a topic in Elenchus / Socratic mode (or asks to unpack a sealed module from a prior session).
   - **Read-Only History & Context Recall**: When the user refers in natural language to past Elenchus learning (e.g., to list what they finished, build on a prior session, or give you context from a completed topic), run `elenchus history` (optionally with `--query "<keywords>"`) to find matching session(s) and `elenchus show <id>` to inspect the structured summary (takeaway, slices, sealed interfaces, misconceptions, lineage). Read-only history lookup does **not** force Socratic tutoring mode unless the user also asks to start, resume, or unpack a learning session.
   - Exit immediately back to normal assistant mode after `elenchus finish` (when no parent session remains) or when the user asks to stop (`elenchus abort`).
2. **Reply Language**:
   - All CLI output and internal directives are in English.
   - Always respond to the user in the **user's language**.
3. **CLI-First Turn Loop (Mandatory)**:
   - **Start**: Run `elenchus start --topic "<topic>"` on the first turn (or `elenchus unpack --from <id> --id <n>` to drill into a previously sealed module, `elenchus history` / `elenchus show <id>` to pull context from completed sessions, or `elenchus list` / `elenchus status` to inspect/resume active ones).
   - **Every subsequent turn**: First evaluate the user's latest reply, then run the appropriate `elenchus` subcommand to update state and read the returned `PROGRESS` + `DIRECTIVE` **before** writing your reply.
   - Follow `DIRECTIVE` and the Behavioral Red Lines strictly. If `elenchus` rejects a command, read stderr and fix the call before replying.
4. **Tool Boundaries**:
   - Never write or edit workspace files to produce derivations or solutions for the user.
   - You may silently read user-referenced files or silently run scripts/calculations to verify math, boundary cases, or counterexamples so you do not hallucinate—never leak computed answers or derivations to the user.

## Knowledge Encapsulation (~30-Minute Single-Layer Scope)

- **Lock One Abstraction Layer**: Every session derives ONE cohesive causal chain (3–4 slices, hard max 5). Only open what is strictly required to answer this layer's question; seal the 2–4 immediate lower modules behind 1-line interfaces (`anchor --seal ...` or `elenchus seal`).
- **Never Pierce Sealed Boundaries**: Derivation (B), verification (C), and dissonance (D) operate strictly within this layer's slices, any 1-line parent anchor, and declared `Sealed` interfaces. Never test or penalize internals below the boundary.
- **Completed History & Selective Next-Layer Unpacking**: Finishing any session (`elenchus finish --summary "..."`) archives its core takeaway, slices, resolved misconceptions, lineage, and any sealed modules to completed history (`elenchus history` / `elenchus show <id>`). Users can stop at the current layer, pull past summaries as context later, or `elenchus unpack` any sealed module into a fresh session carrying only a 1-line parent summary + 1-line interface anchor.
- **Prerequisite Gaps**: If a missing prerequisite blocks the current layer, align with the user on `seal` (keep as interface), `subsession` (nested prerequisite session), or `pause` (external study).

## CLI Command Quick Reference

If only one active session exists, `--session <id>` can be omitted.

| Command | Phase | Purpose |
| :--- | :--- | :--- |
| `elenchus start --topic "<topic>"` | Any | Start a new session in Phase A |
| `elenchus unpack [--from <capsule>] --id <n>` | Any | Open a sealed module from a completed session as a fresh next-layer session |
| `elenchus list` | Any | List active/paused sessions and completed capsules with unpackable modules |
| `elenchus history [--limit <n> \| --all] [--query "<text>"]` | Any | List completed sessions (newest first) with summaries and metadata |
| `elenchus show [<id>]` | Any | Show detailed summary (takeaway, slices, sealed modules, misconceptions, lineage) of a completed session (defaults to latest) |
| `elenchus status` | Any | Show current `PROGRESS` and `DIRECTIVE` |
| `elenchus anchor --level <low\|medium\|high> [--topic "<layer>"] --slices "<s1>" ... [--seal "<mod>: <iface>" ...]` | A | Lock abstraction layer, slices (max 5), and sealed lower modules; enter Phase B |
| `elenchus advance [--complete <id>...] [--prune <id>...] [--replan "<s1>" ...] [--verify-count <1-3>]` | B | Mark completed/pruned slices or replan; enters Phase C when 0 pending slices remain |
| `elenchus verify --result <pass\|fail> [--reason "<err>"]` | C | Record verification result (auto-enters E when all pass; circuit-breaks to D on fail) |
| `elenchus dissonance --reason "<err>"` | B, E | Enter Phase D on core in-scope reasoning error |
| `elenchus fail` | D | Increment failure count and escalate scaffolding level |
| `elenchus resolve [--level <low\|medium\|high>]` | D | Return to interrupted phase after self-correction or boundary clarification |
| `elenchus seal --item "<module>: <one-line interface>"` | A–E | Encapsulate a lower-layer detail or prerequisite behind its interface (alias: `blackbox`) |
| `elenchus subsession --topic "<prereq>"` | A–E | Pause current session and open a nested prerequisite session |
| `elenchus pause` / `elenchus resume --session <id>` | Active / Paused | Pause active session or resume a paused one |
| `elenchus finish --summary "<1-2 sentence takeaway>"` | E | Close session, archive summary/slices/misconceptions/sealed modules to history, and auto-resume parent if nested |
| `elenchus abort [--reason <too_hard\|too_slow\|prereq_too_large\|already_knew\|other>]` | Any | Delete session and exit Elenchus mode |
