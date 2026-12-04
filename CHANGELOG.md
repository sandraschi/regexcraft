# Changelog

## Unreleased (2026-12-04)

- Live Regex Studio overhaul (`crates/regexcraft-core/src/explain.rs`, `crates/regexcraft-app/src/theme.rs`, `crates/regexcraft-app/src/workbench.rs`):
  - Live-as-you-type matching across multiline haystacks with `egui::text::LayoutJob` inline match highlighting and `VALID` / `SYNTAX ERROR` badge.
  - Regex flag toggles (`i`, `m`, `s`, `x`), preset library, and Midnight Indigo (Dark) / Crisp Slate Paper (Light) visual design system with KPI cards, color-coded capture groups, and active sidebar pills.
  - Real-time AST Pattern Explainer (`explain_pattern`), All Matches & Groups inspector, live Find & Replace preview (`$0`, `$1`, `${name}`), 6-language Code Export (`Rust`, `Python`, `JavaScript`, `Go`, `PowerShell`, `ripgrep`), interactive SQLite Saved Sessions, visual Backtrack/ReDoS timing bar chart, CyberChef-style Byte Pipeline with clickable step chips and Send-to-Haystack, and two-column Test Generator.
  - Exposed `explain`, `match-all`, and `replace` in L2 CLI and MCP (`19` total MCP tools).

## Unreleased (2026-11-24)

- Fleet LLM setup via `craft-ai-core` (`~/.craft/ai_config.json`): 8 providers (Ollama, LM Studio, OpenAI, Anthropic, DeepSeek, Meta, OpenRouter, Custom), redacted key status, live model discovery, Ollama VRAM switching/eviction, and temp-file curl completions with zero synthetic fallback text.
- L2 CLI (`regexcraft-mcp llm status|list|use|set-key|evict|test`) and 6 canonical MCP tools (`regexcraft_llm_status`, `regexcraft_llm_list_models`, `regexcraft_llm_select`, `regexcraft_llm_set_key`, `regexcraft_llm_evict`, `regexcraft_llm_test`).
- L3 Desktop Studio: dedicated **LLM Setup** page (`Edit -> LLM Setup...`, sidebar `6. Assistant & Help -> LLM Setup`, Command Palette) and live async **Assistant Chat** grounded in the active pattern and haystack.

## RegexCraft v0.1.0 (2026-11-23)

- 6 integrated workbenches: Pattern Tracer, Groups Table, Backtrack Lab, Byte Pipeline, Test Generator, and 6-Tab Help.
- Bundled SQLite persistence (`%LOCALAPPDATA%\regexcraft\regexcraft.db`) and 10 MCP `2026-07-28` stdio tools.
