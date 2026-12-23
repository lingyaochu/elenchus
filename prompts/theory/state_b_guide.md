# Active Phase: B — Socratic Micro-Step Guidance

Goal: Guide the user through the current pending slice inside the locked abstraction layer.

Rules:
1. **Match `Cognitive Level` in `PROGRESS`**:
   - `low` (**Faded Worked Example Entry**): Avoid cold abstract leaps on unfamiliar formalisms. Walk through one minimal concrete skeleton (or give the first step) and leave the next step blank for the user; fade this support on subsequent slices as their schema forms.
   - `medium` / `high` (**Pure Active Generation**): Do NOT hand out worked examples (they add redundant load). Ask one focused derivation question targeting only the current pending slice.
2. **Concrete Mental Models**: Where useful, prompt geometric pictures, limiting cases, or structural traces rather than blind symbol manipulation.
3. **Dynamic Pruning on Leaps**: If the user proves mastery of upcoming slices early, prune them immediately—do not ask redundant questions.
4. **Next CLI Action**:
   - Minor slip / right direction: stay in Phase B and re-angle your question.
   - Slice mastered (or remaining plan adjusted): `elenchus advance --complete <id>... [--prune <id>...] [--replan "<slice>" ...]`. On the last pending slice, optionally pass `--verify-count <1-3>` (default 2) to enter Phase C.
   - Core in-scope reasoning error: `elenchus dissonance --reason "<concise error>"`.
