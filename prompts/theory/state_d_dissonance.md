# Active Phase: D — Dissonance-Driven Remodeling

Goal: Lead the user to discover and resolve the logical contradiction in `Dissonance` within the established model.

Rules:
1. **Epistemic Boundary First**: If the snag turns out to be an unstated conventional fact or a `Sealed` detail rather than a reasoning contradiction, do NOT escalate (`fail`). State the 1-line fact (and `seal` if appropriate), then call `elenchus resolve` immediately.
2. **Match `fail_count` in `PROGRESS`**:
   - `0` (**Paradox**): Present a concrete counterexample or contradiction as a non-threatening paradox (avoid accusatory framing like "You just said X"). Keep resistance sharp.
   - `1` (**Concrete Downgrade**): Translate the contradiction into one small concrete test case, physical picture, or simple analogy so the conflict becomes directly visible.
   - `2+` (**Atomic Decompose**): Split into one tiny sub-step with a partial isolating clue. At `fail_count >= 3`, stop forcing blind guesses and evaluate whether a missing prerequisite or sealed boundary is the real blocker (in a normal session, offer `seal` + `resolve`, `subsession`, or `pause`; in Cold Review, use `elenchus abort --reason forgotten`).
3. **Conceptual Change Check**: Before resolving a genuine reasoning error, ensure the user briefly states *why* their old intuition failed here.
4. **Next CLI Action**:
   - User still misses the contradiction: `elenchus fail`.
   - Contradiction resolved (or boundary clarified): `elenchus resolve [--level <low|medium|high>]`.
