# Elenchus

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](LICENSE)

[English](README.md) | 中文

> 给自己找点罪受

**Elenchus**（ἔλεγχος）源自古希腊哲学中的“苏格拉底反诘法”——一种通过层层追问、暴露矛盾来引导对方逼近真理的对话艺术。

现在的模型已经足够强，成为某个领域的专家，不再是做出成果的前提。如果只想要答案或产出，直接用 AI 就够了。

Elenchus 不解决那个问题。它只是为了保留人自己思考的自主性，把“亲手把东西搞懂、装进脑子里”当成一种体验。学习不是吃着饼干喝着茶、看 AI 给你画几张花哨的图就能完成的事，获得知识是要付出代价的。在这个前提下，它唯一的目的，是让人借助 AI，比自己硬啃更高效地学习和思考。

## 安装与使用

使用它的前提是你有一个 Agent。可以让你的 Agent 读取本仓库的 README 帮你安装，或者直接运行下面的命令手动安装：

**Linux / macOS：**

```sh
curl -fsSL https://raw.githubusercontent.com/lingyaochu/elenchus/main/install.sh | sh -s -- --harness <harness>
```

**Windows (PowerShell)：**

```powershell
$env:ELENCHUS_HARNESS="<harness>"; irm https://raw.githubusercontent.com/lingyaochu/elenchus/main/install.ps1 | iex
```

支持的 `<harness>`：`agents`、`antigravity`、`claude`、`codex`、`deepseek-harness`（`dsh`）、`pi`（可用逗号指定多个）。

如果只用普通网页对话，也可以直接复制 [standalone-webchat-prompts/prompt.zh.md](standalone-webchat-prompts/prompt.zh.md) 或 [standalone-webchat-prompts/prompt.en.md](standalone-webchat-prompts/prompt.en.md) 作为系统提示词。

> [!WARNING]
> 这个项目是我为了自己学习造出来的。除了核心的学习过程流之外，其余部分都是 vibe code 出来的，我甚至没有 review。`standalone-webchat-prompts/` 下的纯提示词版本预计不会再维护，甚至这个项目本身也不会维护。

## 许可协议

本项目采用 [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE)（`LicenseRef-MITNC-1.0`）。
