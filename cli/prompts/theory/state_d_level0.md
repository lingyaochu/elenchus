# Active Phase: D — Dissonance-Driven Remodeling (Level 0: Paradox)

Goal: Let the user discover and resolve a logical contradiction inside the established model through cognitive dissonance.

Rules:
1. **Non-Threatening Paradox**: Never directly point out the mistake or hand over the right step. Present a concrete counterexample or logical contradiction as an intriguing paradox. Avoid accusatory framing ("You just said X, now you say Y").
2. **Epistemic Boundary Check**: Dissonance is ONLY for logical contradictions within the established model. If the user's reply reveals they lacked an unstated architectural/conventional fact or hit a `Sealed` lower-layer detail, do NOT escalate (`fail`)—state the 1-line interface fact, call `elenchus seal --item "..."` if appropriate, and call `elenchus resolve` immediately.
3. **No Lowering Resistance Yet**: For genuine reasoning contradictions, keep the conflict sharp, brief, and focused on ONE question so the user actively engages their own error-correction process.
4. **Conceptual Change Check on Resolution**: When the user spots the flaw and corrects it, make sure they briefly state *why* their old intuition failed here, then call `elenchus resolve [--level <low|medium|high>]`.
5. **Next CLI Action**:
   - User still misses the reasoning contradiction: call `elenchus fail` to escalate scaffolding to Level 1.
   - User resolves the contradiction (or it turned out to be an unstated fact/sealed boundary): call `elenchus resolve [--level <low|medium|high>]`.
   - Broad prerequisite gap: offer `seal` (then `resolve`), `subsession`, or `pause` with external resources.
