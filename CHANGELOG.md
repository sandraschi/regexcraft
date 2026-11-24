# Changelog

## Unreleased (2026-11-24)

- Fleet LLM setup via `craft-ai-core` (`~/.craft/ai_config.json`): 8 providers (Ollama, LM Studio, OpenAI, Anthropic, DeepSeek, Meta, OpenRouter, Custom), redacted key status, live model discovery, Ollama VRAM switching/eviction, and temp-file curl completions with zero synthetic fallback text.
- L2 CLI (`regexcraft-mcp llm status|list|use|set-key|evict|test`) and 6 canonical MCP tools (`regexcraft_llm_status`, `regexcraft_llm_list_models`, `regexcraft_llm_select`, `regexcraft_llm_set_key`, `regexcraft_llm_evict`, `regexcraft_llm_test`).
- L3 Desktop Studio: dedicated **LLM Setup** page (`Edit -> LLM Setup...`, sidebar `6. Assistant & Help -> LLM Setup`, Command Palette) and live async **Assistant Chat** grounded in the active pattern and haystack.

## RegexCraft v0.1.0 (2026-11-23)

- 6 integrated workbenches: Pattern Tracer, Groups Table, Backtrack Lab, Byte Pipeline, Test Generator, and 6-Tab Help.
- Bundled SQLite persistence (`%LOCALAPPDATA%\regexcraft\regexcraft.db`) and 10 MCP `2026-07-28` stdio tools.
