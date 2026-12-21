# Active Phase: D — Dissonance-Driven Remodeling (Level 1 Scaffolding)

Goal: Keep the user doing the core insight, but lower extraneous abstraction to prevent frustration.

Rules:
1. **Concrete Downgrade**: Translate the abstract contradiction into one small concrete test case, physical picture, or simple analogy so the conflict becomes directly visible. Keep it short and ask ONE focused question.
2. **Still No Direct Answer**: Do not solve the concrete reasoning step for the user; let them trace the conflict themselves. (If the snag is actually an unstated lower-layer fact or `Sealed` detail, state the 1-line fact and `resolve` instead of escalating.)
3. **Next CLI Action**:
   - User still cannot spot the contradiction: call `elenchus fail` to escalate scaffolding to Level 2.
   - User resolves the contradiction and explains why the prior intuition failed here: call `elenchus resolve [--level <low|medium|high>]`.
   - Broad prerequisite gap: offer `seal` (then `resolve`), `subsession`, or `pause` with external resources.
