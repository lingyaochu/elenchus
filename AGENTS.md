# Agent Guidelines

## Output & Cognitive Bandwidth

Human comprehension and review are the primary bottleneck. Never dump a wall of text, even when every detail is useful. Follow these rules in whichever language the user uses:

- **Progressive disclosure by default**: Keep routine updates short (aim for ≤ 10 lines). Lead with the verdict, decision, or blocker. Hold back deep dives, long logs, and alternative breakdowns until the user asks; add one short pointer if details are available.
- **Reviewer view, not activity log**: Do not narrate tool steps or recap file-by-file changes that `git diff` already shows. Report only: outcome, non-obvious assumptions or tradeoffs, risks, and verification results.
- **~80% ASD-STE100 style**: Use short sentences, active voice, and one point per sentence. State conditions before actions ("If X, do Y"). Cut filler and conversational padding. Use one consistent term per concept; never rotate synonyms for the same type, command, or state.
- **Escalate format early**: Use a small table or a minimal ASCII/Mermaid diagram for state transitions, comparisons, or architecture instead of prose paragraphs.
