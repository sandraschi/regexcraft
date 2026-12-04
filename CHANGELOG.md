# Changelog

## RegexCraft v0.2.0 (2026-12-04)

- **Live Regex Studio**: live-as-you-type matching over multiline haystacks with inline `LayoutJob` match highlighting, `VALID` / `SYNTAX ERROR` badge, `i/m/s/x` flag pills, and 6 real-world presets.
- **AST Pattern Explainer & All Matches**: token-by-token plain-English regex breakdown, multi-match capture-group inspector (numbered + named), and color-coded step trace.
- **Find & Replace + 6-Language Code Export**: live `$0`/`$1`/`${name}` substitution preview, copy-ready snippets for Rust, Python, JavaScript, Go, PowerShell, and `rg`, plus interactive SQLite Saved Sessions.
- **Visual Backtrack/ReDoS Lab & CyberChef-Style Byte Pipeline**: horizontal timing bar chart, clickable pipeline step chips (`base64`, `hex`, `gzip`, `url`, `json`), and one-click `Send output to Regex Haystack`.
- **Midnight Indigo (Dark) & Crisp Slate Paper (Light) Theme**: KPI strip, rounded cards, semantic badges, active sidebar pills, and a native 6-tab interactive User Guide (`F1`) with one-click example loaders.
- **Fleet LLM Setup & Live Assistant Chat**: `craft-ai-core` integration (`~/.craft/ai_config.json`) supporting 8 providers, live model discovery, Ollama VRAM management, and live async pattern chat.
- **CLI & MCP `2026-07-28`**: `19` MCP stdio tools (`explain_pattern`, `find_all_matches`, `replace_preview`, and 6 `regexcraft_llm_*` tools added). `21/21` workspace tests passing.

## RegexCraft v0.1.0 (2026-11-23)

- 6 integrated workbenches: Pattern Tracer, Groups Table, Backtrack Lab, Byte Pipeline, Test Generator, and 6-Tab Help.
- Bundled SQLite persistence (`%LOCALAPPDATA%\regexcraft\regexcraft.db`) and 10 MCP `2026-07-28` stdio tools.
