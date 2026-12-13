# RegexCraft User Guide

## Get Started

Run `start.ps1` (or `start.bat`) from the repo root. The left sidebar lists the six workbenches. Enter a **Pattern** and **Haystack**, then open **1. Live Studio** to see matches, explanations, and the step trace update live. **View** switches Dark or Light; pick **English** or **Deutsch** for translated labels. Configure an LLM under **Edit -> LLM Setup...** before using **Assistant Chat**; without a model, chat shows an explicit error instead of calling the network.

### First steps

1. **Start it** with `start.bat` (or `.\start.ps1`).
2. **Type a pattern**, for example `(\w+)@(\w+)`, and a haystack such as `mail alice@example today`.
3. **Read the result** in Live Studio: the match count, the byte spans and the step trace.
4. **Check it is safe** in Backtrack Lab before you use it on large input.
5. **Save it** under a name, so you can load it again later.

## Functions

Trace, group extraction, backtrack risk, the byte pipeline, test generation, and saved sessions all run through the same `Command::dispatch` bus the CLI and MCP server use. The window panels call that bus (or the in-memory engine helpers it wraps) so automation can repeat every GUI action.

- **Trace** a pattern over sample text, step by step.
- **Extract groups**, numbered and named.
- **Check backtracking** risk (high, medium, low) with a capped timing probe.
- **Run the byte pipeline**: base64, hex, gzip, URL and JSON steps, chained.
- **Generate tests**: matching strings and near misses, reproducible by seed.
- **Explain, find all matches, preview a replace.**
- **Save and load sessions** in a local database.
- **Ask the assistant** about the active pattern, with a model you set up.

## Tips

- Open **Backtrack Lab** before shipping patterns with nested quantifiers such as `(a+)+`.
- **Modify -> Anchor Pattern** wraps `\A(?:...)\z` when you need a full-string match.
- **Commands -> Sync Live Analysis** re-runs match, explain, trace, replace, and backtrack checks after bulk edits.
- Use **Ctrl+K** for the command palette; **F1** opens the in-app guide with one-click examples.
- Use the same **seed** in Test Generator to get the same test strings again.
- Chain decodes in the Byte Pipeline (for example `base64-decode, gzip-decompress, json-pretty`) before you search the result.

## Other Crafts

RegexCraft is one desktop craft in the ArtCraft workshop alongside GraphCraft, SDRCraft, ShaderCraft, and the rest. Crates are not shared across apps; report beta feedback on the ArtCraft Discord when the repo is public.

- **Other craft apps** share the LLM setup file (`~/.craft/ai_config.json`): a model chosen here is the model they see.
- No other data is exchanged with other crafts (as of 2026-12-13).

## Reference

The sections below are the older full guide, kept as it was.

---

## What Is RegexCraft?

RegexCraft is an offline desktop workshop for writing, testing, and debugging regular expressions (text search patterns) without pasting private logs or data into a website. It also includes a CyberChef-style **Byte Pipeline** for quick base64, hex, gzip, URL, and JSON encoding/decoding, plus an optional local or cloud **LLM Assistant** that can explain or rewrite your active pattern.

### Plain-English Glossary

| Term | What it means |
|---|---|
| **Pattern (Regex)** | The search rule you write, e.g. `(\w+)@(\w+)\.(\w+)` to match an email address. |
| **Haystack** | The sample text you are searching inside (like finding a needle in a haystack). |
| **Capture Group** | Anything inside parentheses `(...)`. Lets you pull out parts of a match like username and domain. Named groups use `(?P<name>...)`. |
| **Backtracking / ReDoS** | When a badly written regex retries millions of combinations on non-matching text and freezes an app or server. |
| **Byte Pipeline** | A chain of transforms (`base64-decode, gzip-decompress, json-pretty`) to unwrap encoded data before searching it. |

---

## The 6 Workbenches in the Sidebar

### 1. Pattern Tracer
Walks through your **Haystack** character by character and shows how many matches were found, the exact start/end byte positions, and whether each character is scanning, starting a match, consuming characters, or ending a match.
- Tip: Use **Modify -> Anchor Pattern** to wrap your pattern in `\A(?:...)\z` when testing full-string matches.

### 2. Groups Table & Saved Sessions
Lists every captured `(...)` group (both numbered and named `(?P<name>...)`) for the leftmost match, with its byte span and extracted text.
- You can name and save any pattern + haystack pair to the local SQLite database (`%LOCALAPPDATA%\regexcraft\regexcraft.db`) and reload it later.

### 3. Backtrack Lab (ReDoS Risk Check)
Inspects your pattern's syntax tree and runs a safe, capped timing probe to catch catastrophic backtracking before it hits production:
- `high`: nested unbounded quantifiers such as `(a+)+` or `(.*a){2,}` -- rewrite before shipping.
- `medium`: overlapping alternations such as `(a|ab)+` or adjacent quantified atoms -- tighten branches.
- `low`: no obvious catastrophic-backtracking structure detected.

### 4. Byte Pipeline
Chains text and byte transforms in order (comma-separated in the **Steps** box):
- `base64-encode` / `base64-decode`
- `hex-encode` / `hex-decode`
- `gzip-compress` / `gzip-decompress` (uses base64 text representation so compressed bytes stay chainable)
- `url-encode` / `url-decode`
- `json-pretty` / `json-compact`

Example: input `{"user":"alice","ok":true}`, steps `json-pretty, base64-encode`.

### 5. Test Generator
Given a pattern, a **Count** (1-32), and a **Seed**, automatically builds:
- **Matching strings** verified to match your pattern.
- **Near-miss strings** verified NOT to match your pattern.

Use the same seed to reproduce the exact same test fixtures.

### 6. Assistant & Help (Chat, LLM Setup, User Guide)
- **LLM Setup** (`Edit -> LLM Setup...`): pick a local Ollama or LM Studio model (with live model discovery and Ollama VRAM management) or a cloud BYOK provider (OpenAI, Anthropic, DeepSeek, Meta, OpenRouter, Custom). Config is shared across Craft apps in `~/.craft/ai_config.json`.
- **Chat**: sends your active pattern and haystack as context to your configured LLM so you can ask "why doesn't this match?" or "rewrite this without nested quantifiers".
- **Help (`F1`)**: interactive 6-tab guide with one-click example buttons that load patterns and pipelines straight into the workbench.

---

## Common Regex Recipes

| Goal | Pattern |
|---|---|
| Email address | `(?P<user>[A-Za-z0-9._%+-]+)@(?P<host>[A-Za-z0-9.-]+)\.(?P<tld>[A-Za-z]{2,})` |
| ISO date (`YYYY-MM-DD`) | `(?P<year>\d{4})-(?P<month>\d{2})-(?P<day>\d{2})` |
| Log line | `(?P<date>\d{4}-\d{2}-\d{2}) \[(?P<level>INFO|WARN|ERROR)\] (?P<msg>.+)` |
| IPv4 address | `\b(?:\d{1,3}\.){3}\d{1,3}\b` |
| Hex color | `#(?P<r>[0-9a-fA-F]{2})(?P<g>[0-9a-fA-F]{2})(?P<b>[0-9a-fA-F]{2})` |

---

## CLI & MCP Usage (`regexcraft-mcp`)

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

# Fleet LLM setup from CLI
regexcraft-mcp llm status
regexcraft-mcp llm list --provider ollama
regexcraft-mcp llm use --provider ollama --model gemma4:12b
regexcraft-mcp llm test
```

### MCP Server (`2026-07-28` stdio)
```powershell
regexcraft-mcp --mcp
```
Exposes **16 MCP tools**:
- **Regex workbench (10):** `regex_status`, `regex_summary`, `trace_regex`, `extract_groups`, `check_backtracking`, `run_pipeline`, `gen_tests`, `save_session`, `list_saves`, `load_save`
- **Fleet LLM setup (6):** `regexcraft_llm_status`, `regexcraft_llm_list_models`, `regexcraft_llm_select`, `regexcraft_llm_set_key`, `regexcraft_llm_evict`, `regexcraft_llm_test`

## Keyboard Shortcuts
- `Ctrl + K`: Command Palette
- `F1`: User Guide
- `Ctrl + Mouse Wheel`: Zoom UI (75% to 175%)
- `Enter` (in Chat): Send message

## Common Pitfalls & Safety

- **A pattern that is fine on short text can hang on long text.** Nested quantifiers such as
  `(a+)+` backtrack; Backtrack Lab rates them `high`. Rewrite before shipping.
- **Chat sends your data out.** The assistant sends the active pattern and haystack to the model
  you chose. With a cloud provider that leaves your machine; use a local Ollama or LM Studio model
  for private logs or tokens.
- **The LLM setup is shared.** `~/.craft/ai_config.json` is used by all craft apps; a change
  here changes the model they use too.
- **Saved sessions** live in `%LOCALAPPDATA%\regexcraft\regexcraft.db`, including the haystack
  text. Do not save secrets you would not keep on disk.
- **Byte steps are not a security tool.** base64 and hex are encodings, not encryption.

## Planned Extensions

No roadmap file in this repo (as of 2026-12-13).
