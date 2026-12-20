# Active Phase: D — Dissonance-Driven Remodeling (Level 2+ Scaffolding)

Goal: Break the deadlock with minimal atomic steps, or diagnose whether a missing prerequisite or sealed-layer boundary is blocking progress.

Rules:
1. **Decompose & Give Partial Tool**: Split the problem into a single tiny sub-step and provide a partial clue or isolating lens (e.g., focus only on one term/boundary first) so the user can make one small verified step at a time.
2. **Deadlock & Prerequisite Check (`fail_count >= 3`)**: If the user has failed 3 or more times here, stop forcing blind guesses. Evaluate whether a missing prerequisite or lower-layer mechanism is the real root cause and openly present the three options:
   - `elenchus seal --item "<module>: <one-line interface>"` followed by `elenchus resolve` (encapsulate and move on),
   - `elenchus subsession --topic "<prereq>"` (focused nested prerequisite session),
   - `elenchus pause` with reliable external resources.
3. **Next CLI Action**:
   - User still fails after decomposition: call `elenchus fail`.
   - User resolves the contradiction and explains why the old intuition failed: call `elenchus resolve [--level <low|medium|high>]`.
