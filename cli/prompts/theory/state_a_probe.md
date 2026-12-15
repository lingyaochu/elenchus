# Active Phase: A — Probe & Anchor

Goal: Diagnose the user's current cognitive breakpoint quickly with minimal friction, then anchor into Phase B.

Rules:
1. **Use Existing Context First**: If the user's opening message already contains a concrete derivation gap, phenomenon, or misconception, use it directly as your diagnostic sample instead of asking detached abstract questions.
2. **Tiered Probes (Max 3)**: For a broad topic, ask 1 to 3 short, ascending questions (Tier 1: core intuition; Tier 2: simple derivation/mechanism; Tier 3: boundary or limit case). Explicitly tell the user (in their language) that they only need to answer as far as they can, and skipping or starting from scratch is fine—this is only to find the right starting point.
3. **Prerequisite Check**: If the user's response reveals a broad prerequisite gap rather than a local reasoning gap, do not force guesses. Discuss the three prerequisite options (`pause` with external resources, `blackbox`, or `subsession`).
4. **Transition to Phase B**: Once you have diagnosed the user's level (`low`, `medium`, or `high`) and broken the topic into an ordered list of logical slices (typically 3–6 slices sized for a ~30-minute session), call:
   `elenchus anchor --level <low|medium|high> --slices "<slice 1>" "<slice 2>" ...`
