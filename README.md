# RegexCraft

**Offline desktop workshop for regular expressions and encoded text: trace matches step by step, inspect capture groups, catch ReDoS backtracking bugs, decode base64/hex/gzip/URL/JSON chains, generate test strings, and ask a local or cloud LLM about your pattern.**

## What Is This?

Instead of pasting private log lines or tokens into online regex testers and CyberChef tabs, RegexCraft gives you one fast, offline native desktop app (`regexcraft-app`) plus a matching CLI and MCP server (`regexcraft-mcp`):

1. **Pattern Tracer** -- enter a regex pattern and sample text ("haystack") to see match counts, byte spans, and a step-by-step character trace.
2. **Groups Table & Saved Sessions** -- inspect numbered and named `(?P<name>...)` capture groups for the first match, and save/load named patterns in local SQLite (`%LOCALAPPDATA%\regexcraft\regexcraft.db`).
3. **Backtrack Lab** -- check whether a pattern is vulnerable to catastrophic backtracking (ReDoS) with a `low` / `medium` / `high` risk score, plain reasons, and a safe capped timing probe.
4. **Byte Pipeline** -- chain `base64`, `hex`, `gzip`, `url`, and `json` encode/decode/format steps in order to unwrap encoded payloads before regexing them.
5. **Test Generator** -- generate verified matching strings and near-miss non-matching strings from your pattern using a reproducible seed.
6. **Assistant Chat, LLM Setup & Interactive Help** -- connect local Ollama / LM Studio or cloud BYOK providers (`~/.craft/ai_config.json`) to discuss your active pattern, or open the 6-tab User Guide (`F1`) with one-click example buttons.

## Feature Matrix

| Capability | Status | Crate / Module |
|---|---|---|
| Step execution tracer with per-step span positions | `Implemented` | `regexcraft-core`, `regexcraft-app` |
| Capture-group table (named + numbered) with spans and values | `Implemented` | `regexcraft-core` |
| Catastrophic-backtracking (ReDoS) risk detector + capped probe | `Implemented` | `regexcraft-core` |
| Chained byte pipeline (base64, hex, gzip, URL, JSON pretty/compact) | `Implemented` | `regexcraft-core` |
| Seeded matching + near-miss test-case generator | `Implemented` | `regexcraft-core` |
| Bundled SQLite session persistence (`%LOCALAPPDATA%\regexcraft\regexcraft.db`) | `Implemented` | `regexcraft-core::db` |
| Fleet LLM setup (`craft-ai-core`, 8 providers, live discovery, Ollama VRAM) | `Implemented` | `regexcraft-core::llm`, `regexcraft-app::llm_settings` |
| Live async Assistant Chat grounded in active pattern and haystack | `Implemented` | `regexcraft-app` |
| CLI (`--json`) + MCP `2026-07-28` Stdio Server (`16` tools) | `Implemented` | `regexcraft-mcp` |
| Native `eframe`/`egui` 0.37 Studio (6 Workbenches, 6-Tab Interactive Help, Dark/Light) | `Implemented` | `regexcraft-app` |

## Quick Start

```powershell
# Launch desktop studio
.\start.ps1

# Run headless smoke test
.\start.ps1 -Smoke

# Run CLI commands
cargo run -p regexcraft-mcp -- status
cargo run -p regexcraft-mcp -- trace --pattern "(\w+)@(\w+)" --haystack "mail alice@example today"
cargo run -p regexcraft-mcp -- extract --pattern "(?P<user>\w+)@(?P<host>\w+)" --haystack "alice@example"
cargo run -p regexcraft-mcp -- backtrack --pattern "(a+)+$"
cargo run -p regexcraft-mcp -- pipeline --input "hello" --steps "base64-encode, gzip-compress"
cargo run -p regexcraft-mcp -- gen-tests --pattern "[a-z]+@[a-z]+" --count 5 --seed 42

# Configure or test fleet LLM from CLI
cargo run -p regexcraft-mcp -- llm status
cargo run -p regexcraft-mcp -- llm list --provider ollama
cargo run -p regexcraft-mcp -- llm use --provider ollama --model gemma4:12b
cargo run -p regexcraft-mcp -- llm test

# Run MCP 2026-07-28 stdio server (16 tools)
cargo run -p regexcraft-mcp -- --mcp
```

See [HELP.md](./HELP.md) for the full user guide, glossary, and ready-to-use regex recipes.

## License

Dual-licensed under `MIT OR Apache-2.0`.
