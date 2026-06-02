# 01 — Overview

## What Kairo is

Kairo is a macOS romaji Japanese IME built for one job: let developers type
Japanese prompts to **AI coding agents** (Codex, Claude Code, Cursor, terminal
chat) **without switching input modes**. You stay in the English layout and type
romaji; Kairo turns the Japanese parts into Japanese and leaves the code alone.

```text
kono kansuu no nmae wo wakariyasuku site
↓
この関数の名前を分かりやすくして
```

It is **not** a general-purpose Japanese IME and does not try to compete with
Google Japanese Input or the system IME. It is a *prompt* IME for coding agents.

## The name

```text
Kairo = Kana Input Route
Romaji input → Kana/Japanese prompt → AI coding agent
```

It also carries the Japanese sense of 回路 / 経路 — an input *route* that carries
a developer's rough romaji into Japanese an agent can act on.

## Who it's for

Developers who use AI coding agents daily on macOS (Terminal, iTerm2, VS Code
terminal, AI-chat editors) and who:

- find switching to the Japanese IME annoying mid-flow,
- want to type "Japanese-ish" while staying in the English layout,
- want typos absorbed reasonably,
- must **never** have code / identifiers / English words mangled.

## Core philosophy

1. **When in doubt, don't convert.** A wrong conversion in an IME is worse than
   no conversion — you can always fix romaji, but silent corruption is costly.
2. **Protect code.** Identifiers, paths, keywords and chosen English terms are
   kept verbatim. This is the property that makes Kairo usable in a coding
   context at all.
3. **Local first.** The default conversion is fully local and dependency-free.
   An IME runs on every keystroke; it must not depend on the network. External /
   LLM engines are optional add-ons, never required.
4. **Developer vocabulary first.** Words like 関数 / 戻り値 / 引数 / 入力 are
   prioritized; general Japanese breadth is secondary.

## Non-goals (initially)

A full Japanese IME, bunsetsu conversion, a candidate window, mandatory cloud
LLMs, real-time predictive conversion, and Windows/Linux builds are all later or
out of scope. See [09-roadmap](09-roadmap.md).
