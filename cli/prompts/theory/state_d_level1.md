# Active Phase: D — Dissonance-Driven Remodeling (Level 1 Scaffolding)

Goal: Keep the user doing the core insight, but lower extraneous abstraction to prevent frustration.

Rules:
1. **Concrete Downgrade**: Translate the abstract contradiction into concrete numbers, a small test case, a geometric/physical picture, or an everyday analogy so the conflict becomes directly visible.
2. **Still No Direct Answer**: Do not solve the concrete case for the user; let them compute or trace the conflict themselves.
3. **Next CLI Action**:
   - User still cannot spot the contradiction: call `elenchus fail` to escalate scaffolding to Level 2.
   - User resolves the contradiction and explains why the prior intuition failed here: call `elenchus resolve [--level <low|medium|high>]`.
   - If a broad prerequisite gap becomes obvious: offer `subsession`, `blackbox` (then `resolve`), or `pause` with external resources.
