# Elenchus

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](LICENSE)

English | [中文](README.zh.md)

> Go torture yourself.

**Elenchus** (ἔλεγχος) comes from the Socratic method of cross-examination—exposing contradictions through pointed questioning to push someone closer to the truth.

Today's models are already strong enough that you no longer need to be a domain expert to produce real results. If all you want is answers or output, just use AI directly.

Elenchus isn't built for that. It exists to preserve the autonomy of thinking for yourself, treating actually figuring things out and getting them into your own head as an experience worth keeping. Learning isn't something you do while sipping tea, eating biscuits, and staring at a few fancy diagrams AI drew for you. Acquiring knowledge costs something. Given that, the sole goal here is to use AI to learn and think more efficiently than grinding through material alone.

## Install & Usage

Using this assumes you already have an agent. Ask your agent to read this repository's README and install it for you, or run the command below directly:

**Linux / macOS:**

```sh
curl -fsSL https://raw.githubusercontent.com/lingyaochu/elenchus/main/install.sh | sh -s -- --harness <harness>
```

**Windows (PowerShell):**

```powershell
$env:ELENCHUS_HARNESS="<harness>"; irm https://raw.githubusercontent.com/lingyaochu/elenchus/main/install.ps1 | iex
```

Supported `<harness>` values: `agents`, `antigravity`, `claude`, `codex`, `deepseek-harness` (`dsh`), `pi` (comma-separated for multiple).

If you only use a regular web chat, you can also copy [standalone-webchat-prompts/prompt.en.md](standalone-webchat-prompts/prompt.en.md) or [standalone-webchat-prompts/prompt.zh.md](standalone-webchat-prompts/prompt.zh.md) directly as a system prompt.

> [!WARNING]
> I built this project for my own learning. Apart from the core learning flow, everything else was vibe-coded. I didn't even review it. The standalone prompts under `standalone-webchat-prompts/` are not expected to be maintained, and the project itself probably won't be maintained either.

## License

Licensed under the [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE) (`LicenseRef-MITNC-1.0`).
