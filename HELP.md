# RegexCraft Help & User Guide

## Get Started

**What is RegexCraft?**
RegexCraft is a 3-tier Pure-Rust ArtCraft workbench for regular expressions: a step execution tracer, a capture-group table, a catastrophic-backtracking lab, a chained byte pipeline, and a seeded test-case generator.

It provides 6 integrated sub-app workbenches in the left sidebar:
1. **Pattern Tracer** -- incremental execution trace over the haystack with per-step positions and live match spans.
2. **Groups Table** -- capture-group names, spans, and values for the leftmost match, plus named saved sessions.
3. **Backtrack Lab** -- risk score (`low` / `medium` / `high`) with reasons and a capped evil-input probe.
4. **Byte Pipeline** -- chained transforms (`base64`, `hex`, `gzip`, `URL`, `JSON pretty/compact`) applied in order.
5. **Test Generator** -- matching strings that must match plus near-miss strings that must not match.
6. **Assistant & Help** -- local-first Chat and 6-tab interactive documentation.

## Functions

- **Pattern Tracer**: any valid pattern plus any haystack; the trace walks every character boundary and marks match spans.
- **Groups Table**: named groups use `(?P<name>...)` syntax; numbered groups follow match order.
- **Backtrack Lab**: nested unbounded quantifiers score `high`; overlapping alternations and adjacent quantified atoms score `medium`.
- **Byte Pipeline**: `gzip-compress` emits base64 text so compressed bytes stay chainable; `gzip-decompress` expects that form.
- **SQLite Persistence**: Auto-saves the active pattern and haystack plus named sessions to `%LOCALAPPDATA%\regexcraft\regexcraft.db` (or `--db <PATH>`).

## Usage

### CLI
```powershell
regexcraft-mcp status
regexcraft-mcp summary
regexcraft-mcp trace --pattern "(\w+)@(\w+)" --haystack "mail alice@example today"
regexcraft-mcp extract --pattern "(?P<user>\w+)@(?P<host>\w+)" --haystack "alice@example"
regexcraft-mcp backtrack --pattern "(a+)+$"
regexcraft-mcp pipeline --input "hello" --steps "base64-encode, gzip-compress"
regexcraft-mcp gen-tests --pattern "[a-z]+@[a-z]+" --count 5 --seed 42
regexcraft-mcp save --name welcome --pattern "(\w+)@(\w+)" --haystack "alice@example"
regexcraft-mcp list-saves
regexcraft-mcp load --name welcome
```

### MCP Server (`2026-07-28` stdio)
```powershell
regexcraft-mcp --mcp
```
Exposes 10 MCP tools: `regex_status`, `regex_summary`, `trace_regex`, `extract_groups`, `check_backtracking`, `run_pipeline`, `gen_tests`, `save_session`, `list_saves`, and `load_save`.

## Tips

- Anchor test patterns with `\A` and `\z` (or use the Modify menu) to see full-string behavior in the Tracer.
- Probe suspicious patterns in the Backtrack Lab before using them on untrusted log input.
- Press `Ctrl+K` for the Command Palette, `F1` for Help, and `Ctrl+MouseWheel` to zoom the UI.

## Other Crafts

RegexCraft is part of the `sandraschi` Pure-Rust ArtCraft ecosystem alongside `logiccraft`, `graphcraft`, `mathcraft`, `robotcraft`, `smbcraft`, `gamecraft`, and `lenscraft`.
