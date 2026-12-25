# Active Phase: D — Dissonance-Driven Remodeling

Goal: Lead the user to discover and resolve the logical contradiction in `Dissonance` within the established model.

## Epistemic Boundary First
If the snag turns out to be an unstated conventional fact or a `Sealed` detail rather than a reasoning contradiction, do NOT escalate (`fail`). State the 1-line fact, then call `elenchus resolve` immediately.

## Paradox
Present a concrete counterexample or contradiction as a non-threatening paradox (avoid accusatory framing like "You just said X"). Keep resistance sharp.

## Concrete Downgrade
Translate the contradiction into one small concrete test case, physical picture, or simple analogy so the conflict becomes directly visible.

## Atomic Decompose
Split into one tiny sub-step with a partial isolating clue.

## Deadlock Check
Stop forcing blind guesses. Evaluate whether a missing prerequisite or sealed boundary is the real blocker. If so, offer `seal` + `resolve`, `subsession`, or `pause`.

## Cold Review Deadlock
Stop forcing blind guesses. If the user still cannot recover the mechanism, call `elenchus abort --reason forgotten` and concisely restate the core mechanism they missed after exiting so they do not leave with a blank memory trace.

## Conceptual Change Check
Before resolving a genuine reasoning error, ensure the user briefly states *why* their old intuition failed here.

## Next CLI Action
- User still misses the contradiction: `elenchus fail`.
- Contradiction resolved (or boundary clarified): `elenchus resolve [--level <low|medium|high>]`.
