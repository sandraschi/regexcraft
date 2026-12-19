//! RegexCraft L2 CLI & MCP `2026-07-28` stdio server.
#![forbid(unsafe_code)]

use clap::{Parser, Subcommand};
use regexcraft_core::{default_db_path, Command, RegexEngine, APP_VERSION};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Parser)]
#[command(
    name = "regexcraft-mcp",
    version,
    about = "RegexCraft offline regex tracer, group table, backtracking lab, byte pipeline, and test-case generator"
)]
pub struct Cli {
    /// Emit structured JSON output
    #[arg(long, global = true, default_value_t = false)]
    pub json: bool,

    /// Optional SQLite database file path override
    #[arg(long, global = true)]
    pub db: Option<PathBuf>,

    /// Launch MCP 2026-07-28 JSON-RPC server on stdio
    #[arg(long, global = true, default_value_t = false)]
    pub mcp: bool,

    #[command(subcommand)]
    pub subcommand: Option<CliSub>,
}

#[derive(Debug, Subcommand)]
pub enum CliSub {
    /// Run MCP 2026-07-28 JSON-RPC server on stdio
    Mcp,
    /// Show RegexCraft engine status
    Status,
    /// Show full engine summary (active pattern, risk, supported pipeline steps)
    Summary,
    /// Trace pattern execution step by step with span positions
    Trace {
        #[arg(long)]
        pattern: String,
        #[arg(long, default_value = "")]
        haystack: String,
        #[arg(long, default_value_t = 512)]
        max_steps: usize,
    },
    /// Extract the capture-group table for the leftmost match
    Extract {
        #[arg(long)]
        pattern: String,
        #[arg(long, default_value = "")]
        haystack: String,
    },
    /// Check a pattern for catastrophic-backtracking risk with an evil-input probe
    Backtrack {
        #[arg(long)]
        pattern: String,
    },
    /// Run chained byte-pipeline steps (base64, hex, gzip, url, json)
    Pipeline {
        #[arg(long, default_value = "")]
        input: String,
        #[arg(long, default_value = "base64-encode")]
        steps: String,
    },
    /// Generate matching and near-miss test strings for a pattern
    GenTests {
        #[arg(long)]
        pattern: String,
        #[arg(long, default_value_t = 5)]
        count: usize,
        #[arg(long, default_value_t = 42)]
        seed: u64,
    },
    /// Save the active pattern and haystack under a name
    Save {
        #[arg(long)]
        name: String,
        #[arg(long)]
        pattern: String,
        #[arg(long, default_value = "")]
        haystack: String,
    },
    /// List saved pattern sessions
    ListSaves,
    /// Load a saved pattern session by name
    Load {
        #[arg(long)]
        name: String,
    },
    /// Configure and probe fleet LLM providers (Ollama, LM Studio, cloud)
    Llm {
        #[command(subcommand)]
        action: LlmCliSub,
    },
    /// Explain a regex pattern AST token by token in plain English
    Explain {
        #[arg(long)]
        pattern: String,
    },
    /// Find all matches and capture groups across a (multiline) haystack
    MatchAll {
        #[arg(long)]
        pattern: String,
        #[arg(long, default_value = "")]
        haystack: String,
        #[arg(long, default_value = "")]
        flags: String,
    },
    /// Preview regex find-and-replace substitution ($0, $1, ${name})
    Replace {
        #[arg(long)]
        pattern: String,
        #[arg(long, default_value = "")]
        haystack: String,
        #[arg(long, default_value = "")]
        replacement: String,
        #[arg(long, default_value = "")]
        flags: String,
        #[arg(long, default_value_t = true)]
        all: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum LlmCliSub {
    /// Show redacted LLM configuration and live provider probe
    Status,
    /// List available models for the configured or specified provider
    List {
        #[arg(long)]
        provider: Option<String>,
    },
    /// Persist active provider and model (and switch Ollama VRAM)
    Use {
        #[arg(long)]
        provider: String,
        #[arg(long)]
        model: String,
    },
    /// Store an API key for a cloud or custom provider (never echoed)
    SetKey {
        #[arg(long)]
        provider: String,
        #[arg(long)]
        api_key: String,
    },
    /// Evict resident Ollama models from VRAM (optionally keeping one)
    Evict {
        #[arg(long)]
        keep: Option<String>,
    },
    /// Run a live connectivity completion test against the active provider
    Test {
        #[arg(long)]
        prompt: Option<String>,
    },
}

fn main() {
    let cli = Cli::parse();
    let db_path = cli.db.unwrap_or_else(default_db_path);
    let mut engine = RegexEngine::open_or_seed(&db_path).unwrap_or_default();

    if cli.mcp || matches!(cli.subcommand, Some(CliSub::Mcp)) {
        run_mcp_stdio(&mut engine, &db_path);
        return;
    }

    let cmd = match cli.subcommand.unwrap_or(CliSub::Status) {
        CliSub::Mcp | CliSub::Status => Command::Status,
        CliSub::Summary => Command::Summary,
        CliSub::Trace {
            pattern,
            haystack,
            max_steps,
        } => Command::TraceRegex {
            pattern,
            haystack,
            max_steps,
        },
        CliSub::Extract { pattern, haystack } => Command::ExtractGroups { pattern, haystack },
        CliSub::Backtrack { pattern } => Command::CheckBacktrack { pattern },
        CliSub::Pipeline { input, steps } => Command::RunPipeline { input, steps },
        CliSub::GenTests {
            pattern,
            count,
            seed,
        } => Command::GenTests {
            pattern,
            count,
            seed,
        },
        CliSub::Save {
            name,
            pattern,
            haystack,
        } => Command::SaveSession {
            name,
            pattern,
            haystack,
        },
        CliSub::ListSaves => Command::ListSaves,
        CliSub::Load { name } => Command::LoadSave { name },
        CliSub::Llm { action } => match action {
            LlmCliSub::Status => Command::LlmStatus,
            LlmCliSub::List { provider } => Command::LlmListModels { provider },
            LlmCliSub::Use { provider, model } => Command::LlmSelect { provider, model },
            LlmCliSub::SetKey { provider, api_key } => Command::LlmSetKey { provider, api_key },
            LlmCliSub::Evict { keep } => Command::LlmEvict { keep },
            LlmCliSub::Test { prompt } => Command::LlmTest { prompt },
        },
        CliSub::Explain { pattern } => Command::ExplainPattern { pattern },
        CliSub::MatchAll {
            pattern,
            haystack,
            flags,
        } => Command::FindAllMatches {
            pattern,
            haystack,
            flags,
        },
        CliSub::Replace {
            pattern,
            haystack,
            replacement,
            flags,
            all,
        } => Command::ReplacePreview {
            pattern,
            haystack,
            replacement,
            flags,
            replace_all: all,
        },
    };

    match cmd.dispatch(&mut engine, &db_path) {
        Ok(val) => {
            let _ = engine.save_db(&db_path);
            let out = serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".to_string());
            println!("{out}");
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

/// Newest MCP revision this server speaks.
const PROTOCOL_VERSION: &str = "2026-07-28";
/// Revisions this server can answer in. On `initialize` the client's requested version is
/// echoed when listed, else [`PROTOCOL_VERSION`] (MCP version negotiation, as in devcraft).
/// Claude Code rejected a fixed 2026-07-28 reply ("protocol version is not supported"), BUG-098.
const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &[
    PROTOCOL_VERSION,
    "2025-11-25",
    "2025-06-18",
    "2025-03-26",
    "2024-11-05",
];

fn negotiate_protocol(params: Option<&serde_json::Value>) -> &'static str {
    let asked = params
        .and_then(|p| p.get("protocolVersion"))
        .and_then(serde_json::Value::as_str);
    SUPPORTED_PROTOCOL_VERSIONS
        .iter()
        .copied()
        .find(|v| Some(*v) == asked)
        .unwrap_or(PROTOCOL_VERSION)
}

pub fn handle_mcp_request(req: &Value, engine: &mut RegexEngine, db_path: &Path) -> Option<Value> {
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let id = req.get("id").cloned();

    if method.starts_with("notifications/") {
        return None;
    }
    let req_id = id?;

    match method {
        "initialize" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "protocolVersion": negotiate_protocol(req.get("params")),
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": {
                    "name": "regexcraft-mcp",
                    "version": APP_VERSION
                }
            }
        })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "tools": mcp_tools_schema()
            }
        })),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));

            let cmd_res = match name {
                "regex_status" => Command::Status.dispatch(engine, db_path),
                "regex_summary" => Command::Summary.dispatch(engine, db_path),
                "trace_regex" => {
                    let pattern = args
                        .get("pattern")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let haystack = args
                        .get("haystack")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let max_steps =
                        args.get("max_steps").and_then(Value::as_u64).unwrap_or(512) as usize;
                    Command::TraceRegex {
                        pattern,
                        haystack,
                        max_steps,
                    }
                    .dispatch(engine, db_path)
                }
                "extract_groups" => {
                    let pattern = args
                        .get("pattern")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let haystack = args
                        .get("haystack")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    Command::ExtractGroups { pattern, haystack }.dispatch(engine, db_path)
                }
                "check_backtracking" => {
                    let pattern = args
                        .get("pattern")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    Command::CheckBacktrack { pattern }.dispatch(engine, db_path)
                }
                "run_pipeline" => {
                    let input = args
                        .get("input")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let steps = args
                        .get("steps")
                        .and_then(Value::as_str)
                        .unwrap_or("base64-encode")
                        .to_string();
                    Command::RunPipeline { input, steps }.dispatch(engine, db_path)
                }
                "gen_tests" => {
                    let pattern = args
                        .get("pattern")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let count = args.get("count").and_then(Value::as_u64).unwrap_or(5) as usize;
                    let seed = args.get("seed").and_then(Value::as_u64).unwrap_or(42);
                    Command::GenTests {
                        pattern,
                        count,
                        seed,
                    }
                    .dispatch(engine, db_path)
                }
                "save_session" => {
                    let name = args
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let pattern = args
                        .get("pattern")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let haystack = args
                        .get("haystack")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    Command::SaveSession {
                        name,
                        pattern,
                        haystack,
                    }
                    .dispatch(engine, db_path)
                }
                "list_saves" => Command::ListSaves.dispatch(engine, db_path),
                "load_save" => {
                    let name = args
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    Command::LoadSave { name }.dispatch(engine, db_path)
                }
                "regexcraft_llm_status" => Command::LlmStatus.dispatch(engine, db_path),
                "regexcraft_llm_list_models" => {
                    let provider = args
                        .get("provider")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    Command::LlmListModels { provider }.dispatch(engine, db_path)
                }
                "regexcraft_llm_select" => {
                    let provider = args
                        .get("provider")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let model = args
                        .get("model")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    Command::LlmSelect { provider, model }.dispatch(engine, db_path)
                }
                "regexcraft_llm_set_key" => {
                    let provider = args
                        .get("provider")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let api_key = args
                        .get("api_key")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    Command::LlmSetKey { provider, api_key }.dispatch(engine, db_path)
                }
                "regexcraft_llm_evict" => {
                    let keep = args.get("keep").and_then(Value::as_str).map(str::to_string);
                    Command::LlmEvict { keep }.dispatch(engine, db_path)
                }
                "regexcraft_llm_test" => {
                    let prompt = args
                        .get("prompt")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    Command::LlmTest { prompt }.dispatch(engine, db_path)
                }
                "explain_pattern" => {
                    let pattern = args
                        .get("pattern")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    Command::ExplainPattern { pattern }.dispatch(engine, db_path)
                }
                "find_all_matches" => {
                    let pattern = args
                        .get("pattern")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let haystack = args
                        .get("haystack")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let flags = args
                        .get("flags")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    Command::FindAllMatches {
                        pattern,
                        haystack,
                        flags,
                    }
                    .dispatch(engine, db_path)
                }
                "replace_preview" => {
                    let pattern = args
                        .get("pattern")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let haystack = args
                        .get("haystack")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let replacement = args
                        .get("replacement")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let flags = args
                        .get("flags")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let replace_all = args
                        .get("replace_all")
                        .and_then(Value::as_bool)
                        .unwrap_or(true);
                    Command::ReplacePreview {
                        pattern,
                        haystack,
                        replacement,
                        flags,
                        replace_all,
                    }
                    .dispatch(engine, db_path)
                }
                other => Err(regexcraft_core::RegexError::InvalidInput(format!(
                    "Unknown tool '{other}'"
                ))),
            };

            match cmd_res {
                Ok(val) => {
                    let _ = engine.save_db(db_path);
                    let text = serde_json::to_string_pretty(&val).unwrap_or_default();
                    Some(json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "result": {
                            "content": [{ "type": "text", "text": text }],
                            "isError": false
                        }
                    }))
                }
                Err(e) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "content": [{ "type": "text", "text": e.to_string() }],
                        "isError": true
                    }
                })),
            }
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "error": { "code": -32601, "message": format!("Method not found: {method}") }
        })),
    }
}

fn mcp_tools_schema() -> Value {
    json!([
        { "name": "regex_status", "description": "Get RegexCraft engine status and the active pattern.", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "regex_summary", "description": "Return the active pattern, its backtracking risk, and supported pipeline steps.", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "trace_regex", "description": "Trace pattern execution step by step with per-step span positions.", "inputSchema": { "type": "object", "properties": { "pattern": { "type": "string" }, "haystack": { "type": "string" }, "max_steps": { "type": "integer" } }, "required": ["pattern", "haystack"] } },
        { "name": "extract_groups", "description": "Extract the capture-group table (names, spans, values) for the leftmost match.", "inputSchema": { "type": "object", "properties": { "pattern": { "type": "string" }, "haystack": { "type": "string" } }, "required": ["pattern", "haystack"] } },
        { "name": "check_backtracking", "description": "Score a pattern for catastrophic-backtracking risk with a capped evil-input probe.", "inputSchema": { "type": "object", "properties": { "pattern": { "type": "string" } }, "required": ["pattern"] } },
        { "name": "run_pipeline", "description": "Run chained byte-pipeline steps (base64, hex, gzip, url, json pretty/compact).", "inputSchema": { "type": "object", "properties": { "input": { "type": "string" }, "steps": { "type": "string" } }, "required": ["input", "steps"] } },
        { "name": "gen_tests", "description": "Generate matching and near-miss test strings for a pattern.", "inputSchema": { "type": "object", "properties": { "pattern": { "type": "string" }, "count": { "type": "integer" }, "seed": { "type": "integer" } }, "required": ["pattern"] } },
        { "name": "save_session", "description": "Save a named pattern and haystack session to SQLite.", "inputSchema": { "type": "object", "properties": { "name": { "type": "string" }, "pattern": { "type": "string" }, "haystack": { "type": "string" } }, "required": ["name", "pattern", "haystack"] } },
        { "name": "list_saves", "description": "List saved pattern sessions.", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "load_save", "description": "Load a saved pattern session by name.", "inputSchema": { "type": "object", "properties": { "name": { "type": "string" } }, "required": ["name"] } },
        { "name": "regexcraft_llm_status", "description": "Get redacted fleet LLM configuration (~/.craft/ai_config.json) and live provider probe.", "inputSchema": { "type": "object", "properties": {} } },
        { "name": "regexcraft_llm_list_models", "description": "List live models from the configured or specified LLM provider.", "inputSchema": { "type": "object", "properties": { "provider": { "type": "string" } } } },
        { "name": "regexcraft_llm_select", "description": "Persist active LLM provider and model, switching Ollama VRAM when applicable.", "inputSchema": { "type": "object", "properties": { "provider": { "type": "string" }, "model": { "type": "string" } }, "required": ["provider", "model"] } },
        { "name": "regexcraft_llm_set_key", "description": "Store an API key for a cloud or custom provider locally (never echoed).", "inputSchema": { "type": "object", "properties": { "provider": { "type": "string" }, "api_key": { "type": "string" } }, "required": ["provider", "api_key"] } },
        { "name": "regexcraft_llm_evict", "description": "Evict resident Ollama models from VRAM, optionally keeping one model.", "inputSchema": { "type": "object", "properties": { "keep": { "type": "string" } } } },
        { "name": "regexcraft_llm_test", "description": "Run a live short completion test against the active LLM provider.", "inputSchema": { "type": "object", "properties": { "prompt": { "type": "string" } } } },
        { "name": "explain_pattern", "description": "Break down a regular expression AST token by token in plain English.", "inputSchema": { "type": "object", "properties": { "pattern": { "type": "string" } }, "required": ["pattern"] } },
        { "name": "find_all_matches", "description": "Find all matches and numbered/named capture groups across a multiline haystack with optional flags (i, m, s, x).", "inputSchema": { "type": "object", "properties": { "pattern": { "type": "string" }, "haystack": { "type": "string" }, "flags": { "type": "string" } }, "required": ["pattern", "haystack"] } },
        { "name": "replace_preview", "description": "Preview regex find-and-replace substitution ($0, $1, ${name}) across a haystack.", "inputSchema": { "type": "object", "properties": { "pattern": { "type": "string" }, "haystack": { "type": "string" }, "replacement": { "type": "string" }, "flags": { "type": "string" }, "replace_all": { "type": "boolean" } }, "required": ["pattern", "haystack", "replacement"] } }
    ])
}

fn run_mcp_stdio(engine: &mut RegexEngine, db_path: &Path) {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if let Some(resp) = handle_mcp_request(&req, engine, db_path) {
            if let Ok(s) = serde_json::to_string(&resp) {
                let _ = writeln!(stdout, "{s}");
                let _ = stdout.flush();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db() -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("regexcraft_mcp_test_{}.db", std::process::id()));
        p
    }

    #[test]
    fn mcp_initialize_and_tools_list_return_19_tools() {
        let mut eng = RegexEngine::default();
        let db = temp_db();
        let init = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize"}),
            &mut eng,
            &db,
        );
        assert!(init.is_some());

        let list = handle_mcp_request(
            &json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
            &mut eng,
            &db,
        )
        .unwrap_or_default();
        let tools = list["result"]["tools"]
            .as_array()
            .map(Vec::len)
            .unwrap_or(0);
        assert_eq!(tools, 19);
        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn mcp_llm_select_rejects_empty_model() {
        let mut eng = RegexEngine::default();
        let db = temp_db();
        let resp = handle_mcp_request(
            &json!({
                "jsonrpc": "2.0",
                "id": 9,
                "method": "tools/call",
                "params": { "name": "regexcraft_llm_select", "arguments": { "provider": "ollama", "model": "" } }
            }),
            &mut eng,
            &db,
        )
        .unwrap_or_default();
        assert_eq!(resp["result"]["isError"], false);
        let text = resp["result"]["content"][0]["text"].as_str().unwrap_or("");
        assert!(text.contains("\"success\": false"));
        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn mcp_tools_call_executes_trace_extract_and_backtrack() {
        let mut eng = RegexEngine::default();
        let db = temp_db();

        let trace = handle_mcp_request(
            &json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": { "name": "trace_regex", "arguments": { "pattern": "\\w+", "haystack": "hi 42" } }
            }),
            &mut eng,
            &db,
        )
        .unwrap_or_default();
        assert_eq!(trace["result"]["isError"], false);

        let extract = handle_mcp_request(
            &json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "tools/call",
                "params": { "name": "extract_groups", "arguments": { "pattern": "(\\w+)@(\\w+)", "haystack": "a@b" } }
            }),
            &mut eng,
            &db,
        )
        .unwrap_or_default();
        assert_eq!(extract["result"]["isError"], false);

        let backtrack = handle_mcp_request(
            &json!({
                "jsonrpc": "2.0",
                "id": 5,
                "method": "tools/call",
                "params": { "name": "check_backtracking", "arguments": { "pattern": "(a+)+$" } }
            }),
            &mut eng,
            &db,
        )
        .unwrap_or_default();
        assert_eq!(backtrack["result"]["isError"], false);
        let _ = std::fs::remove_file(&db);
    }
}

#[cfg(test)]
mod bug098_negotiate_tests {
    use super::*;

    #[test]
    fn initialize_echoes_a_supported_client_version() {
        let p = |v: &str| serde_json::json!({ "protocolVersion": v });
        assert_eq!(negotiate_protocol(Some(&p("2024-11-05"))), "2024-11-05");
        assert_eq!(negotiate_protocol(Some(&p("2025-06-18"))), "2025-06-18");
        assert_eq!(negotiate_protocol(Some(&p("1999-01-01"))), PROTOCOL_VERSION);
        assert_eq!(negotiate_protocol(None), PROTOCOL_VERSION);
    }
}
