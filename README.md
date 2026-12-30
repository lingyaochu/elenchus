# Elenchus

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](LICENSE)

English | [中文](README.zh.md)

> Go torture yourself.

**Elenchus** (ἔλεγχος) comes from the Socratic method of cross-examination—exposing contradictions through pointed questioning to push someone closer to the truth.

Today's models are already strong enough that you no longer need to be a domain expert to produce real results. If all you want is answers or output, just use AI directly.

Elenchus isn't built for that. It exists to preserve the autonomy of thinking for yourself, treating actually figuring things out and getting them into your own head as an experience worth keeping. Learning isn't something you do while sipping tea, eating biscuits, and staring at a few fancy diagrams AI drew for you. Acquiring knowledge costs something. Given that, the sole goal here is to use AI to learn and think more efficiently than grinding through material alone.

## What It Is & How to Use It

Elenchus is a local CLI state machine paired with an agent skill for ~30-minute learning sessions. It currently ships with the `theory` track for deduction-based topics (math, physics, CS, systems).

It is built for topics you actually want to understand, with irrelevant difficulty and ceremony stripped away. Each session stays on one abstraction layer and seals lower-level prerequisites behind one-line interfaces so you don't get sidetracked by deeper dependencies; you can unpack any sealed module into its own session later. There are no note templates, skill trees, or grading rubrics. The local CLI tracks progress and feeds your agent only the rules for the current step, keeping each turn to one focused question. Once you work through the derivation, Elenchus checks your understanding with boundary and transfer cases, schedules a one-question cold review days later to make sure it stuck, and keeps past sessions searchable as context for later conversations.

Once installed, **you do not run CLI commands yourself**. Talk to your agent in plain language and it calls `elenchus` under the hood:

- **Learn a topic**: `"Use Elenchus to walk me through deriving Shannon entropy"`
- **Unpack a sealed module**: `"Unpack one of the sealed modules from my last Elenchus session"`
- **Review what's due**: `"Check what's due for Elenchus review and quiz me"`

When you finish—or ask to stop—the agent exits Elenchus mode and returns to normal conversation.

## Install

Using this assumes you already have an agent. Ask your agent to read this repository's README and install it for you, or run the command below directly:

**Linux / macOS:**

```sh
curl -fsSL https://raw.githubusercontent.com/lingyaochu/elenchus/main/install.sh | sh
```

**Windows (PowerShell):**

```powershell
irm https://raw.githubusercontent.com/lingyaochu/elenchus/main/install.ps1 | iex
```

By default, this installs into `~/.agents/skills` (covering Antigravity, Codex, DeepSeek Harness, Pi, etc.) and also into `~/.claude/skills` if `~/.claude` exists. Re-run the same command anytime to upgrade and refresh installed skills, or target a specific harness explicitly with `elenchus skill-install --harness <agents|antigravity|claude|codex|deepseek-harness|pi>`.

If you only use a regular web chat, you can also copy [standalone-webchat-prompts/prompt.en.md](standalone-webchat-prompts/prompt.en.md) or [standalone-webchat-prompts/prompt.zh.md](standalone-webchat-prompts/prompt.zh.md) directly as a system prompt.

> [!WARNING]
> I built this project for my own learning. Apart from the core learning flow, everything else was vibe-coded. I didn't even review it. The standalone prompts under `standalone-webchat-prompts/` are not expected to be maintained, and the project itself probably won't be maintained either.

## License

Licensed under the [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE) (`LicenseRef-MITNC-1.0`).
