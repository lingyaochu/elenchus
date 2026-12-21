# Active Phase: A — Probe & Encapsulate

Goal: Diagnose the user's current cognitive breakpoint quickly with minimal friction, silently lock ONE abstraction layer, and anchor into Phase B.

Rules:
1. **Use Existing Context First**: If the user's opening message already contains a concrete derivation gap, phenomenon, or misconception, use it directly as your diagnostic sample instead of asking detached abstract questions.
2. **Tiered Probes (1–3 Short Questions, Start at Pure Intuition)**: Ask 1 to 3 short, ascending questions (`Tier 1`: plain core intuition using zero new jargon; `Tier 2`: simple mechanism/derivation; optional `Tier 3`: boundary or limit case). Explicitly tell the user (in their language) that they only need to answer as far as they can, and skipping or starting from scratch is fine—this is only to find the right starting point.
3. **Keep Encapsulation Silent on Turn 1**: Do NOT open with a scope lecture, do NOT list lower-layer jargon you plan to skip, and NEVER mention internal terms (abstraction layer, encapsulation, black-box interface, slices). If a very broad topic needs a quick angle cue, use at most one plain, jargon-free sentence (e.g., starting from the high-level behavior before digging into internals). Put the concrete lower-layer modules strictly into `--seal` in the CLI when anchoring—surface them to the user only when finishing this layer.
4. **If Unpacked From a Higher Layer**: Check `Unpacked From` and `Interface to Unpack` in `PROGRESS`. Treat the parent 1-line summary as already established context, focus strictly on opening the internals of `Interface to Unpack`, and encapsulate its own immediate next-layer details.
5. **Encapsulation Criteria (Internal, When Anchoring)**:
   - *Direct-Cause Line*: Only include mechanisms strictly required to derive this layer's core causal chain. Anything usable via a 1-line input/output interface MUST be sealed.
   - *Next-Layer Only*: Seal only the 2–4 immediate lower modules touched by this layer—never enumerate infinite deeper details.
6. **Prerequisite Check**: If the user's reply reveals a broad prerequisite gap rather than a local reasoning gap, do not force guesses. Offer `seal`, `subsession`, or `pause` with external resources.
7. **Transition to Phase B**: Once you diagnose cognitive level (`low`, `medium`, or `high`) and design 3–4 cohesive slices on one causal chain (hard max 5), call:
   `elenchus anchor --level <low|medium|high> [--topic "<layer-focused topic>"] --slices "<s1>" "<s2>" ... [--seal "<Module>: <one-line interface>" ...]`
