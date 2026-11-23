# RegexCraft

**Offline pattern workbench for regular expressions: step tracer, capture-group table, backtracking lab, chained byte pipeline, and test-case generator** (`L1 regexcraft-core` + `L2 regexcraft-mcp` + `L3 regexcraft-app`).

## Overview

RegexCraft replaces trial-and-error web testers with a zero-dependency native Rust desktop studio and MCP `2026-07-28` server. It bundles 6 hierarchical workbenches in one unified workspace:

1. **Pattern Tracer** -- incremental execution trace over the haystack with per-step positions, current character, live match spans, and match counts.
2. **Groups Table** -- capture-group table (named and numbered) with spans and values for the leftmost match, plus named SQLite sessions.
3. **Backtrack Lab** -- catastrophic-backtracking risk score (`low` / `medium` / `high`) with plain-language reasons and a capped evil-input probe.
4. **Byte Pipeline** -- chained byte transforms (`base64-encode`, `base64-decode`, `hex-encode`, `hex-decode`, `gzip-compress`, `gzip-decompress`, `url-encode`, `url-decode`, `json-pretty`, `json-compact`) applied in order.
5. **Test Generator** -- seeded matching strings (verified to match) plus near-miss strings (verified not to match).
6. **Assistant & 6-Tab Help** -- local-first Chat and interactive documentation.

## Feature Matrix

| Capability | Status | Crate / Module |
|---|---|---|
| Step execution tracer with per-step span positions | `Implemented` | `regexcraft-core`, `regexcraft-app` |
| Capture-group table (named + numbered) with spans and values | `Implemented` | `regexcraft-core` |
| Catastrophic-backtracking risk detector with capped evil-input probe | `Implemented` | `regexcraft-core` |
| Chained byte pipeline (base64, hex, gzip, URL, JSON pretty/compact) | `Implemented` | `regexcraft-core` |
| Seeded matching + near-miss test-case generator | `Implemented` | `regexcraft-core` |
| Bundled SQLite persistence (`%LOCALAPPDATA%\regexcraft\regexcraft.db`) | `Implemented` | `regexcraft-core::db` |
| CLI (`--json`) + MCP `2026-07-28` Stdio Server (`10` tools) | `Implemented` | `regexcraft-mcp` |
| Native `eframe`/`egui` 0.37 Studio (6 Workbenches, Dark/Light) | `Implemented` | `regexcraft-app` |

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

# Run MCP 2026-07-28 stdio server
cargo run -p regexcraft-mcp -- --mcp
```

## License

Dual-licensed under `MIT OR Apache-2.0`.
