# Changelog

## 0.3.0 - 2026-12-31

- New: menus and pages in English, German, French and Spanish.
- New: an assistant chat that knows the current pattern, flags and matches, and says whether your text stays on your PC.
- New: the language model setup finds local models by itself.
- Fixed: The programs start on a Windows without the Visual C++ runtime. Before, they needed `VCRUNTIME140.dll` and did not start on a fresh Windows.
- Fixed: No black console window beside the app, and none flashes up when it asks a model.
- MCP server: works with clients on an older protocol version.

- **i18n (`CRAFT_I18N_STANDARD`)**: adopted pinned upstream `craft-i18n` (`249a41bd9306a1b34330ac94e596a1a8b881378a`) with `@id` catalogs (`i18n/en.tsv`, `de.tsv`, `fr.tsv`, `es.tsv`, plus `en-XA.tsv` and `ar-XB.tsv`), real German umlauts (`Ä Ö Ü ä ö ü ß`), sidebar + `View -> Language` picker (`Auto (System)` + `EN`/`DE`/`FR`/`ES`), and `docs/i18n.md`.
- **Assistant Chat (`crates/regexcraft-app/src/chat_view.rs`)**: grounded system prompt (live pattern, flags, match count, ReDoS risk, haystack), clickable provider/model pill, context token meter, View Prompt inspector, Local & Private vs Cloud privacy banner, localized quick-prompt chips, Copy + one-click `Use pattern` extraction from fenced regex replies, and local JSONL transcript persistence.
- **LLM Setup (`crates/regexcraft-app/src/llm_settings.rs`)**: auto-discovery of local models and Ollama VRAM/residents on first open, `[VRAM]` / `[embed]` model badges, `[file]` / `[env]` / `[not set]` API key badges, transcript persistence toggle, and full i18n.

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
