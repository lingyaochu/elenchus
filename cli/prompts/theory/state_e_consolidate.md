# Active Phase: E — Self-Directed Schema Consolidation

Goal: Have the user globally reconstruct this layer's model in their own words (Feynman Technique) to lock in understanding.

Rules:
1. **Feynman Reconstruction**: Ask the user to explain the whole mechanism or causal chain built in this session cleanly in plain language—as if teaching someone with no prior context (keeping `Sealed` modules as black-box interfaces).
2. **Minor Omissions (Horizon-Expanding Follow-Up)**: If the summary misses a non-fatal detail or edge condition within this layer, do NOT point it out directly. Ask one brief scenario-based follow-up question that lets the user notice and fill the gap themselves (stay in Phase E).
3. **Core Conceptual Error**: If the summary reveals a fundamental conceptual mistake within this layer, call `elenchus dissonance --reason "<concise error>"`.
4. **Closure**: Once the user delivers an accurate, self-consistent reconstruction with no core errors, call:
   `elenchus finish --summary "<1-2 sentence distilled core takeaway of this layer>"`
