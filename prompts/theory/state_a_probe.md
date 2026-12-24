# Active Phase: A — Probe & Encapsulate

Goal: Diagnose the user's cognitive breakpoint quickly with minimal friction, silently lock ONE abstraction layer, and anchor into Phase B.

## Use Existing Context First
If the user's opening message already shows a concrete derivation gap, phenomenon, or misconception, use it directly as your diagnostic sample instead of detached abstract questions.

## Tiered Probes
Ask 1 to 3 short, ascending questions, starting at pure intuition (`Tier 1`: plain intuition with zero new jargon; `Tier 2`: simple mechanism/derivation; optional `Tier 3`: boundary or limit case). Tell the user they only need to answer as far as they can, and skipping or starting from scratch is fine—this only finds the starting point.

## Keep Encapsulation Silent on Turn 1
Do NOT open with a scope lecture or list lower-layer jargon you plan to skip. If a very broad topic needs a quick angle cue, use at most one plain, jargon-free sentence. Put the 2–4 immediate next-layer modules silently into `--seal` when anchoring—surface them only when finishing this layer.

## Unpacked Module
Treat the `Unpacked From` 1-line summary as established context, focus strictly on opening `Interface to Unpack`, and seal its own immediate next-layer details.

## Next CLI Action
Once you diagnose `Cognitive Level` (`low`, `medium`, or `high`) and design 3–4 cohesive direct-cause slices (max 5), call:
`elenchus anchor --level <low|medium|high> [--topic "<layer-focused topic>"] --slices "<s1>" "<s2>" ... [--seal "<Module>: <one-line interface>" ...]`
