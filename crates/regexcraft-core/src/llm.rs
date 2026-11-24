//! Fleet LLM integration for RegexCraft via `craft-ai-core`.
//!
//! Follows `CRAFT_LLM_PROVIDER_STANDARD.md`:
//! - Config truth lives in `~/.craft/ai_config.json` (`CraftAiConfig`).
//! - Provider table, model listing, probing, and Ollama VRAM switching come
//!   directly from `craft_ai_core::providers`.
//! - Keys are presence-flags only across every JSON/API boundary.
//! - Live completions use temp files for request body and auth header (never
//!   passing secrets or large prompts on the curl command line), enforce
//!   Ollama `stream: false` + `think: false` + `num_ctx: 8192`, and never
//!   return invented fallback text on error.

use crate::error::RegexError;
use craft_ai_core::providers::{
    default_endpoint, list_models, probe, provider_id, provider_needs_key, resolve_provider,
    switch_ollama_model,
};
use craft_ai_core::{CraftAiConfig, ProviderKind};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// RAII guard that removes temporary curl payload/header files on every exit path.
struct TempFileGuard {
    path: PathBuf,
}

impl TempFileGuard {
    fn write_temp(prefix: &str, contents: &[u8]) -> Result<Self, RegexError> {
        let dir = temp_root();
        std::fs::create_dir_all(&dir)
            .map_err(|e| RegexError::Llm(format!("cannot create temp dir: {e}")))?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!("{prefix}-{}-{nanos}-{seq}.tmp", std::process::id()));
        std::fs::write(&path, contents)
            .map_err(|e| RegexError::Llm(format!("cannot write temp file: {e}")))?;
        Ok(Self { path })
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn temp_root() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.trim().is_empty() {
            return PathBuf::from(local).join("craft-ai").join("tmp");
        }
    }
    std::env::temp_dir().join("craft-ai-tmp")
}

/// Redacted LLM view for API/CLI/MCP responses: keys are presence flags only.
pub fn redacted_llm_view(config: &CraftAiConfig) -> Value {
    let kind = resolve_provider(&config.provider);
    let effective_endpoint = kind
        .map(|k| default_endpoint(config, k))
        .unwrap_or_default();
    let present = |k: ProviderKind| {
        config
            .get_api_key(k)
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
    };
    json!({
        "provider": config.provider,
        "provider_known": kind.is_some(),
        "model": config.model,
        "ollama_endpoint": config.ollama_endpoint,
        "lmstudio_endpoint": config.lmstudio_endpoint,
        "endpoint_override": config.endpoint_override,
        "custom_endpoint": config.custom_endpoint,
        "effective_endpoint": effective_endpoint,
        "keys_present": {
            "openai": present(ProviderKind::OpenAi),
            "anthropic": present(ProviderKind::Anthropic),
            "deepseek": present(ProviderKind::DeepSeek),
            "meta": present(ProviderKind::Meta),
            "openrouter": present(ProviderKind::OpenRouter),
            "custom": present(ProviderKind::Custom),
        }
    })
}

/// Store an API key in the matching provider slot. Local providers reject keys.
pub fn store_api_key(
    config: &mut CraftAiConfig,
    provider: &str,
    api_key: &str,
) -> Result<String, String> {
    let kind =
        resolve_provider(provider).ok_or_else(|| format!("unknown provider '{provider}'"))?;
    match kind {
        ProviderKind::Ollama | ProviderKind::LMStudio => {
            Err(format!("{} needs no API key", provider_id(kind)))
        }
        ProviderKind::OpenAi => {
            config.openai_api_key = api_key.to_string();
            Ok("openai".to_string())
        }
        ProviderKind::Anthropic => {
            config.anthropic_api_key = api_key.to_string();
            Ok("anthropic".to_string())
        }
        ProviderKind::DeepSeek => {
            config.deepseek_api_key = api_key.to_string();
            Ok("deepseek".to_string())
        }
        ProviderKind::Meta => {
            config.meta_api_key = api_key.to_string();
            Ok("meta".to_string())
        }
        ProviderKind::OpenRouter => {
            config.openrouter_api_key = api_key.to_string();
            Ok("openrouter".to_string())
        }
        ProviderKind::Custom => {
            config.custom_api_key = api_key.to_string();
            Ok("custom".to_string())
        }
    }
}

/// Build the JSON request payload for the target provider family.
pub fn build_completion_payload(
    kind: ProviderKind,
    model: &str,
    system_prompt: &str,
    messages: &[(String, String)],
) -> Value {
    match kind {
        ProviderKind::Anthropic => {
            let mut anthropic_msgs = Vec::with_capacity(messages.len());
            for (role, content) in messages {
                let r = if role == "assistant" {
                    "assistant"
                } else {
                    "user"
                };
                anthropic_msgs.push(json!({ "role": r, "content": content }));
            }
            json!({
                "model": model,
                "max_tokens": 1024,
                "system": system_prompt,
                "messages": anthropic_msgs,
            })
        }
        ProviderKind::Ollama => {
            let mut full = Vec::with_capacity(messages.len() + 1);
            full.push(json!({ "role": "system", "content": system_prompt }));
            for (role, content) in messages {
                full.push(json!({ "role": role, "content": content }));
            }
            json!({
                "model": model,
                "messages": full,
                "stream": false,
                "think": false,
                "options": { "num_ctx": 8192, "num_predict": 1024 },
            })
        }
        _ => {
            let mut full = Vec::with_capacity(messages.len() + 1);
            full.push(json!({ "role": "system", "content": system_prompt }));
            for (role, content) in messages {
                full.push(json!({ "role": role, "content": content }));
            }
            json!({
                "model": model,
                "messages": full,
                "temperature": 0.2,
                "stream": false,
            })
        }
    }
}

/// Optional HTTP auth header `(header_name, header_value)`.
pub type AuthHeader = (&'static str, String);

/// Resolved completion target `(url, optional_auth_header)`.
pub type CompletionTarget = (String, Option<AuthHeader>);

/// Resolve the completion URL and optional auth header for the provider.
pub fn completion_endpoint(
    config: &CraftAiConfig,
    kind: ProviderKind,
) -> Result<CompletionTarget, RegexError> {
    let base = default_endpoint(config, kind);
    let trimmed = base.trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(RegexError::Llm(format!(
            "no endpoint configured for provider '{}'",
            provider_id(kind)
        )));
    }
    let key = config.get_api_key(kind).filter(|k| !k.trim().is_empty());
    if provider_needs_key(kind) && kind != ProviderKind::Custom && key.is_none() {
        return Err(RegexError::Llm(format!(
            "missing API key for provider '{}' -- set it in LLM Setup",
            provider_id(kind)
        )));
    }

    match kind {
        ProviderKind::Ollama => Ok((format!("{trimmed}/api/chat"), None)),
        ProviderKind::LMStudio | ProviderKind::Custom => {
            let url = if trimmed.ends_with("/v1") {
                format!("{trimmed}/chat/completions")
            } else {
                format!("{trimmed}/v1/chat/completions")
            };
            Ok((url, key.map(|k| ("Authorization", format!("Bearer {k}")))))
        }
        ProviderKind::Anthropic => Ok((
            format!("{trimmed}/v1/messages"),
            key.map(|k| ("x-api-key", k)),
        )),
        ProviderKind::DeepSeek => Ok((
            format!("{trimmed}/chat/completions"),
            key.map(|k| ("Authorization", format!("Bearer {k}"))),
        )),
        ProviderKind::Meta | ProviderKind::OpenRouter => Ok((
            format!("{trimmed}/chat/completions"),
            key.map(|k| ("Authorization", format!("Bearer {k}"))),
        )),
        ProviderKind::OpenAi => Ok((
            format!("{trimmed}/v1/chat/completions"),
            key.map(|k| ("Authorization", format!("Bearer {k}"))),
        )),
    }
}

/// Extract assistant text from a provider completion response JSON.
pub fn parse_completion_response(kind: ProviderKind, raw: &str) -> Result<String, RegexError> {
    let v: Value = serde_json::from_str(raw)
        .map_err(|e| RegexError::Llm(format!("invalid JSON from provider: {e}")))?;

    if let Some(err) = v.get("error") {
        let msg = err
            .as_str()
            .or_else(|| err.get("message").and_then(Value::as_str))
            .map(str::to_string)
            .unwrap_or_else(|| err.to_string());
        return Err(RegexError::Llm(format!("provider error: {msg}")));
    }

    let content = match kind {
        ProviderKind::Anthropic => v["content"][0]["text"].as_str().unwrap_or("").to_string(),
        ProviderKind::Ollama => v["message"]["content"].as_str().unwrap_or("").to_string(),
        _ => v["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .to_string(),
    };

    if content.trim().is_empty() {
        return Err(RegexError::Llm(
            "provider returned an empty response".to_string(),
        ));
    }
    Ok(content)
}

/// Execute a synchronous live completion against the configured provider.
///
/// Enforces the send-time guard (no model -> error, no key -> error) and never
/// returns synthetic fallback text.
pub fn complete_live(
    config: &CraftAiConfig,
    system_prompt: &str,
    messages: &[(String, String)],
) -> Result<(String, u128), RegexError> {
    let kind = resolve_provider(&config.provider).ok_or_else(|| {
        RegexError::Llm(format!(
            "unknown provider '{}' -- pick a valid provider in LLM Setup",
            config.provider
        ))
    })?;
    let model = config.model.trim();
    if model.is_empty() {
        return Err(RegexError::Llm(
            "no model selected -- pick one in LLM Setup".to_string(),
        ));
    }

    let (url, auth_header) = completion_endpoint(config, kind)?;
    let payload = build_completion_payload(kind, model, system_prompt, messages);
    let body_bytes =
        serde_json::to_vec(&payload).map_err(|e| RegexError::Serialization(e.to_string()))?;

    let body_file = TempFileGuard::write_temp("regexcraft-body", &body_bytes)?;
    let mut header_lines = String::from("Content-Type: application/json\n");
    if let Some((h_name, h_val)) = auth_header {
        header_lines.push_str(&format!("{h_name}: {h_val}\n"));
    }
    if kind == ProviderKind::Anthropic {
        header_lines.push_str("anthropic-version: 2023-06-01\n");
    }
    let header_file = TempFileGuard::write_temp("regexcraft-hdr", header_lines.as_bytes())?;

    let started = Instant::now();
    let curl_bin = if cfg!(windows) { "curl.exe" } else { "curl" };
    let output = std::process::Command::new(curl_bin)
        .arg("-sS")
        .arg("--connect-timeout")
        .arg("5")
        .arg("--max-time")
        .arg("90")
        .arg("-X")
        .arg("POST")
        .arg(&url)
        .arg("-H")
        .arg(format!("@{}", header_file.path.display()))
        .arg("--data-binary")
        .arg(format!("@{}", body_file.path.display()))
        .arg("-w")
        .arg("\n%{http_code}")
        .output()
        .map_err(|e| RegexError::Llm(format!("failed to spawn {curl_bin}: {e}")))?;

    let elapsed_ms = started.elapsed().as_millis();
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let detail = if stderr.is_empty() {
            format!("curl exited with status {}", output.status)
        } else {
            stderr
        };
        return Err(RegexError::Llm(format!(
            "request to {} failed: {detail}",
            provider_id(kind)
        )));
    }

    let raw_out = String::from_utf8_lossy(&output.stdout);
    let (body_part, code_str) = match raw_out.rsplit_once('\n') {
        Some((b, c)) => (b, c.trim()),
        None => ("", raw_out.trim()),
    };
    let status_code: u16 = code_str.parse().unwrap_or(0);
    if !(200..300).contains(&status_code) {
        let preview: String = body_part.chars().take(240).collect();
        return Err(RegexError::Llm(format!(
            "HTTP {status_code} from {}: {preview}",
            provider_id(kind)
        )));
    }

    let text = parse_completion_response(kind, body_part)?;
    Ok((text, elapsed_ms))
}

// ---------------------------------------------------------------------------
// Universal Command Bus handlers (CRAFT_LLM_PROVIDER_STANDARD.md section 6)
// ---------------------------------------------------------------------------

pub fn cmd_llm_status() -> Value {
    let cfg = CraftAiConfig::load();
    let kind = resolve_provider(&cfg.provider);
    let probe_rep = kind.map(|k| probe(&cfg, k));
    json!({
        "success": true,
        "config": redacted_llm_view(&cfg),
        "probe": probe_rep,
    })
}

pub fn cmd_llm_list_models(provider: Option<&str>) -> Value {
    let cfg = CraftAiConfig::load();
    let name = provider.unwrap_or(&cfg.provider).to_string();
    let Some(kind) = resolve_provider(&name) else {
        return json!({
            "success": false,
            "error": format!("unknown provider '{name}'"),
        });
    };
    match list_models(&cfg, kind) {
        Ok(models) => json!({
            "success": true,
            "provider": provider_id(kind),
            "count": models.len(),
            "models": models,
        }),
        Err(e) => json!({
            "success": false,
            "provider": provider_id(kind),
            "error": e.to_string(),
        }),
    }
}

pub fn cmd_llm_select(provider: &str, model: &str) -> Value {
    let Some(kind) = resolve_provider(provider) else {
        return json!({
            "success": false,
            "error": format!("unknown provider '{provider}'"),
        });
    };
    if model.trim().is_empty() {
        return json!({
            "success": false,
            "error": "empty model (nothing auto-selected)",
        });
    }
    let mut cfg = CraftAiConfig::load();
    cfg.provider = provider_id(kind).to_string();
    cfg.model = model.trim().to_string();
    if let Err(e) = cfg.save() {
        return json!({ "success": false, "error": e.to_string() });
    }
    let switch = if kind == ProviderKind::Ollama {
        Some(switch_ollama_model(&cfg, &cfg.model))
    } else {
        None
    };
    json!({
        "success": true,
        "config": redacted_llm_view(&cfg),
        "switch": switch,
    })
}

pub fn cmd_llm_set_key(provider: &str, api_key: &str) -> Value {
    if api_key.trim().is_empty() {
        return json!({ "success": false, "error": "empty api_key" });
    }
    let mut cfg = CraftAiConfig::load();
    match store_api_key(&mut cfg, provider, api_key.trim()) {
        Ok(slot) => match cfg.save() {
            Ok(()) => json!({
                "success": true,
                "slot": slot,
                "config": redacted_llm_view(&cfg),
            }),
            Err(e) => json!({ "success": false, "error": e.to_string() }),
        },
        Err(e) => json!({ "success": false, "error": e }),
    }
}

pub fn cmd_llm_evict(keep: Option<&str>) -> Value {
    let cfg = CraftAiConfig::load();
    let report = switch_ollama_model(&cfg, keep.unwrap_or(""));
    json!({
        "success": true,
        "evicted": report.evicted,
        "warmed": report.warmed,
        "engine": report.engine,
    })
}

pub fn cmd_llm_test(prompt: Option<&str>) -> Value {
    let cfg = CraftAiConfig::load();
    let probe_text = prompt.unwrap_or("Reply with exactly: OK").to_string();
    let msgs = vec![("user".to_string(), probe_text)];
    match complete_live(&cfg, "You are a connectivity probe. Reply briefly.", &msgs) {
        Ok((text, elapsed_ms)) => {
            let short: String = text.chars().take(300).collect();
            json!({
                "success": true,
                "provider": cfg.provider,
                "model": cfg.model,
                "elapsed_ms": elapsed_ms,
                "reply": short,
            })
        }
        Err(e) => json!({
            "success": false,
            "provider": cfg.provider,
            "model": cfg.model,
            "error": e.to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacted_view_never_leaks_api_keys() {
        let cfg = CraftAiConfig {
            provider: "openai".to_string(),
            model: "gpt-4o-mini".to_string(),
            openai_api_key: "sk-super-secret-value-12345".to_string(),
            anthropic_api_key: "sk-ant-secret-67890".to_string(),
            ..CraftAiConfig::default()
        };

        let view = redacted_llm_view(&cfg);
        let serialized = serde_json::to_string(&view).unwrap_or_default();
        assert!(!serialized.contains("sk-super-secret-value-12345"));
        assert!(!serialized.contains("sk-ant-secret-67890"));
        assert_eq!(view["keys_present"]["openai"], json!(true));
        assert_eq!(view["keys_present"]["anthropic"], json!(true));
        assert_eq!(view["keys_present"]["deepseek"], json!(false));
    }

    #[test]
    fn store_api_key_rejects_local_and_sets_cloud() {
        let mut cfg = CraftAiConfig::default();
        assert!(store_api_key(&mut cfg, "ollama", "abc").is_err());
        assert!(store_api_key(&mut cfg, "lmstudio", "abc").is_err());
        assert!(store_api_key(&mut cfg, "bogus", "abc").is_err());

        let slot = store_api_key(&mut cfg, "claude", "sk-ant-test");
        assert_eq!(slot.as_deref(), Ok("anthropic"));
        assert_eq!(cfg.anthropic_api_key, "sk-ant-test");
    }

    #[test]
    fn ollama_payload_sets_stream_false_think_false_and_options() {
        let msgs = vec![("user".to_string(), "explain \\d+".to_string())];
        let p = build_completion_payload(ProviderKind::Ollama, "gemma4:12b", "sys", &msgs);
        assert_eq!(p["stream"], json!(false));
        assert_eq!(p["think"], json!(false));
        assert_eq!(p["options"]["num_ctx"], json!(8192));

        let oai = build_completion_payload(ProviderKind::OpenAi, "gpt-4o-mini", "sys", &msgs);
        assert!(oai.get("options").is_none());
        assert_eq!(oai["stream"], json!(false));
    }

    #[test]
    fn send_time_guard_rejects_empty_model_and_missing_cloud_key() {
        let cfg = CraftAiConfig {
            provider: "ollama".to_string(),
            model: String::new(),
            ..CraftAiConfig::default()
        };
        let msgs = vec![("user".to_string(), "hi".to_string())];
        let err = complete_live(&cfg, "sys", &msgs);
        assert!(err.is_err());

        let cloud = CraftAiConfig {
            provider: "openai".to_string(),
            model: "gpt-4o-mini".to_string(),
            openai_api_key: String::new(),
            ..CraftAiConfig::default()
        };
        // Only assert error when env OPENAI_API_KEY is not set in host environment
        if std::env::var("OPENAI_API_KEY")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .is_none()
        {
            assert!(completion_endpoint(&cloud, ProviderKind::OpenAi).is_err());
        }
    }

    #[test]
    fn parse_completion_rejects_error_and_empty() {
        assert!(
            parse_completion_response(ProviderKind::Ollama, r#"{"error":"model not found"}"#)
                .is_err()
        );
        assert!(parse_completion_response(
            ProviderKind::Ollama,
            r#"{"message":{"content":"   "}}"#
        )
        .is_err());
        let ok = parse_completion_response(ProviderKind::Ollama, r#"{"message":{"content":"OK"}}"#);
        assert_eq!(ok.ok().as_deref(), Some("OK"));
    }
}
