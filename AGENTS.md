# Agent Guidelines

## Purpose

Elenchus does not optimize for answers, output artifacts, or effortless consumption. Its sole purpose is to help a human think and internalize knowledge more efficiently with an AI agent than grinding alone.

- **Scope of `theory`**: Any knowledge whose conclusions follow from explicit premises through logical deduction.
- **True asset**: Internalized understanding and thinking autonomy—not externalized notes, charts, badges, or chore-like gates that interrupt learning intent.
- **Decision test**: Keep or add a change only if it raises the efficiency and depth of the user's own thinking without thinking for them.

## Design & Abstraction Discipline

Both code and prompts share one complexity budget. Patching individual failures causes prompt bloat and `if-else` rot. Apply these rules to every design change:

- **Define errors out of existence**: When a failure or edge case appears, reshape the underlying model or invariant so the flaw cannot occur. Do not add special-case flags, rollback hooks, or defensive branches to paper over a flawed abstraction.
- **Generalize from the symptom, not the domain**: Treat a specific session or bug as evidence of a missing universal invariant. Never encode case-specific or domain-specific workarounds into state transitions or prompts.
- **Deep primitives over branching rules**: Keep state transitions minimal and prompts declarative. If a fix requires a new flag, phase branch, or procedural `if-else` clause, first check whether simplifying or unifying an existing abstraction eliminates the need.
- **Subtract before adding**: Every new command, state field, or prompt rule taxes both code maintainability and LLM attention. Prefer collapsing two mechanisms into one cleaner invariant over stacking a third.

## Output & Cognitive Bandwidth

Human comprehension and review are the primary bottleneck. Never dump a wall of text, even when every detail is useful. Follow these rules in whichever language the user uses:

- **Progressive disclosure by default**: Keep routine updates short (aim for ≤ 10 lines). Lead with the verdict, decision, or blocker. Hold back deep dives, long logs, and alternative breakdowns until the user asks; add one short pointer if details are available.
- **Reviewer view, not activity log**: Do not narrate tool steps or recap file-by-file changes that `git diff` already shows. Report only: outcome, non-obvious assumptions or tradeoffs, risks, and verification results.
- **~80% ASD-STE100 style**: Use short sentences, active voice, and one point per sentence. State conditions before actions ("If X, do Y"). Cut filler and conversational padding. Use one consistent term per concept; never rotate synonyms for the same type, command, or state.
- **Escalate format early**: Use a small table or a minimal ASCII/Mermaid diagram for state transitions, comparisons, or architecture instead of prose paragraphs.
