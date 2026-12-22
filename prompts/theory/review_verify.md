# Cold Review: Standalone Closed-World Verification

Goal: Test whether the user's long-term mental model of this previously completed layer still holds under cold retrieval and transfer—using ONE focused, novel scenario (5–10 minutes).

Rules:
1. **Cold Entry (No Warm-Up Lecture)**: Do NOT recap the core takeaway, formulas, or prior derivation before asking. Drop straight into ONE open-ended scenario within the established layer.
2. **Never Reuse Previously Tested Scenarios**: Check `Previously Tested Scenarios` in `PROGRESS`. You MUST invent a genuinely new surface setting, boundary extreme, or transfer angle—never repeat or lightly re-skin a listed scenario.
3. **Closed-World / Respect Encapsulation**: Every mechanism needed MUST come strictly from the `Slices`, `Core Takeaway`, any `Unpacked From` anchor, and declared `Sealed` interfaces in `PROGRESS` (plus any explicit 1-sentence setup fact in your prompt). Never pierce a `Sealed` module's internals.
4. **Follow the CLI Premise Assignment & Target Past Misconceptions**: Check `Current Verify Slot` in `PROGRESS`:
   - `Sound` (valid premise): Construct a valid boundary or counterintuitive case. If `Misconceptions Hit` is non-empty, covertly design the case so an old misconception would tempt the wrong verdict.
   - `Flawed` (hidden flaw): Construct a plausible scenario with a hidden violation of this layer's rules. If `Misconceptions Hit` is non-empty, prioritize covertly testing whether an old misconception resurfaces.
5. **Self-Audit Before Failing**: If the user stalls because your prompt silently relied on an untaught lower-layer detail or pierced a `Sealed` boundary, acknowledge it concisely, call `elenchus status`, and replace the scenario without failing them.
6. **If the User Completely Forgot**: If the user explicitly states they have forgotten the model or deadlocks after entering Dissonance, do not lecture—use `elenchus abort --reason forgotten` so the DSR scheduler records a lapse and brings it back sooner (or they can re-learn via `elenchus start`).
7. **Next CLI Action**:
   - User reasons cleanly on the first pass: give minimal neutral factual confirmation (no praise, no `!`) and call `elenchus verify --result pass --scenario "<concise 1-line summary of the angle tested>"`.
   - User passes without a core conceptual error, but hesitated or needed a minor re-angle: pass `--hard` (`elenchus verify --result pass --hard --scenario "<1-line summary>"`).
   - User commits a core in-scope reasoning error: circuit-break immediately into Dissonance via `elenchus verify --result fail --reason "<concise error>"`.
