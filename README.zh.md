# Elenchus

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](LICENSE)

[English](README.md) | 中文

> 给自己找点罪受

**Elenchus**（ἔλεγχος）源自古希腊哲学中的“苏格拉底反诘法”——一种通过层层追问、暴露矛盾来引导对方逼近真理的对话艺术。

现在的模型已经足够强，成为某个领域的专家，不再是做出成果的前提。如果只想要答案或产出，直接用 AI 就够了。

Elenchus 不解决那个问题。它只是为了保留人自己思考的自主性，把“亲手把东西搞懂、装进脑子里”当成一种体验。学习不是吃着饼干喝着茶、看 AI 给你画几张花哨的图就能完成的事，获得知识是要付出代价的。在这个前提下，它唯一的目的，是让人借助 AI，比自己硬啃更高效地学习和思考。

## 这是什么 & 怎么用

Elenchus 是一个本地 CLI 状态机加上一套 Agent Skill，面向约 30 分钟的短程学习，目前内置 `theory` track（适用于数学、物理、计算机与系统原理这类从前提经逻辑推导得出结论的知识）。

它服务于你真正想搞懂的东西，尽量舍掉无关的难度和流程。每次会话只锁在一个抽象层里，下层前置细节先写成单行接口放着，避免一路追问前置知识跑偏；以后需要深挖时，再把这些封装的模块单独展开。过程里没有笔记模板、技能树或打分表，进度和每一步的规则都由本地 CLI 在后台管，让 Agent 每次只抛一个聚焦问题。推导完会用边界和迁移问题检验是否真懂，几天后再用一题无提示的冷复习确认东西留在了脑子里；学完的记录也可以在以后的对话里随时调出来当上下文。

装好之后，**你不需要手动敲任何 CLI 命令**——正常用自然语言和你的 Agent 对话即可，Agent 会在后台调用 `elenchus`：

- **学一个主题**：`用 Elenchus 带我推导一下香农熵为什么是 -Σ p log p`
- **展开下层模块**：`把上次 Elenchus 里先封装起来的模块挑一个展开学`
- **到期复习**：`看看我有哪些 Elenchus 主题该复习了，来测一下`

学完收尾（或你随时说停）即退出 Elenchus 模式，回到普通对话。

## 安装

使用它的前提是你有一个 Agent。可以让你的 Agent 读取本仓库的 README 帮你安装，或者直接运行下面的命令手动安装：

**Linux / macOS：**

```sh
curl -fsSL https://raw.githubusercontent.com/lingyaochu/elenchus/main/install.sh | sh
```

**Windows (PowerShell)：**

```powershell
irm https://raw.githubusercontent.com/lingyaochu/elenchus/main/install.ps1 | iex
```

默认装入 `~/.agents/skills`（覆盖 Antigravity、Codex、DeepSeek Harness、Pi 等；若本机存在 `~/.claude` 会同步装入 Claude Code）。后续升级直接重跑同一条命令即可自动刷新已安装的 skill；也可显式指定目标：`elenchus skill-install --harness <agents|antigravity|claude|codex|deepseek-harness|pi>`。

如果只用普通网页对话，也可以直接复制 [standalone-webchat-prompts/prompt.zh.md](standalone-webchat-prompts/prompt.zh.md) 或 [standalone-webchat-prompts/prompt.en.md](standalone-webchat-prompts/prompt.en.md) 作为系统提示词。

> [!WARNING]
> 这个项目是我为了自己学习造出来的。除了核心的学习过程流之外，其余部分都是 vibe code 出来的，我甚至没有 review。`standalone-webchat-prompts/` 下的纯提示词版本预计不会再维护，甚至这个项目本身也不会维护。

## 许可协议

本项目采用 [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE)（`LicenseRef-MITNC-1.0`）。
