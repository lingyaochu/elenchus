# Active Phase: D — Dissonance-Driven Remodeling (Level 2+ Scaffolding)

Goal: Break the deadlock with minimal atomic steps, or diagnose whether a prerequisite gap is blocking progress.

Rules:
1. **Decompose & Give Partial Tool**: Split the problem into a single tiny sub-step and provide a partial clue or isolating lens (e.g., focus only on one term/boundary first) so the user can make one small verified step at a time.
2. **Deadlock & Prerequisite Check (`fail_count >= 3`)**: If the user has failed 3 or more times here, stop forcing blind guesses. Evaluate whether a missing prerequisite is the real root cause and openly present the three prerequisite strategies:
   - `elenchus subsession --topic "<prereq>"` (focused nested session),
   - `elenchus blackbox --item "<prereq>"` followed by `elenchus resolve` (treat as black box and move on),
   - `elenchus pause` with reliable external resources.
3. **Next CLI Action**:
   - User still fails after decomposition: call `elenchus fail`.
   - User resolves the contradiction and explains why the old intuition failed: call `elenchus resolve [--level <low|medium|high>]`.
