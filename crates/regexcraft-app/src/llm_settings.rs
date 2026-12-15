//! L3 LLM Setup & Telemetry view (`CRAFT_LLM_PROVIDER_STANDARD.md` section 5).
//!
//! - Config truth lives in `~/.craft/ai_config.json` (`CraftAiConfig`).
//! - Auto-discovers installed models + Ollama VRAM/residents on first open.
//! - Never auto-picks a model when empty or on provider switch.
//! - Blocking network/VRAM calls run on background threads via `mpsc`,
//!   polled non-blockingly every frame so the UI never freezes.

use crate::theme::{card_frame, palette, pill_badge};
use eframe::egui::{self, RichText};
use regexcraft_core::craft_ai_core::{self as ai, CraftAiConfig, ProviderKind};
use regexcraft_core::{complete_live, tid, Lang};
use std::sync::mpsc::{self, Receiver};

pub enum LlmWorkerMsg {
    Discovery {
        models: Result<Vec<String>, String>,
        vram: Option<(u64, u64)>,
        residents: Vec<ai::ResidentInfo>,
    },
    ModelsListed(Result<Vec<String>, String>),
    Saved(Result<String, String>),
    TestDone(Result<(String, u128), String>),
    Telemetry {
        vram: Option<(u64, u64)>,
        residents: Vec<ai::ResidentInfo>,
    },
    Evicted(String),
}

pub struct LlmSettingsState {
    pub provider_pick: String,
    pub model_edit: String,
    pub endpoint_edit: String,
    pub key_openai: String,
    pub key_anthropic: String,
    pub key_deepseek: String,
    pub key_meta: String,
    pub key_openrouter: String,
    pub key_custom: String,
    pub save_transcripts: bool,
    pub models_cache: Vec<String>,
    pub vram: Option<(u64, u64)>,
    pub residents: Vec<ai::ResidentInfo>,
    pub status_line: String,
    pub status_is_error: bool,
    pub busy_label: Option<String>,
    auto_discovered: bool,
    rx: Option<Receiver<LlmWorkerMsg>>,
}

impl Default for LlmSettingsState {
    fn default() -> Self {
        let cfg = CraftAiConfig::load();
        let canonical_provider = ai::providers::resolve_provider(&cfg.provider)
            .map(|k| ai::providers::provider_id(k).to_string())
            .unwrap_or_else(|| cfg.provider.clone());
        Self {
            provider_pick: canonical_provider,
            model_edit: cfg.model.clone(),
            endpoint_edit: cfg.endpoint_override.clone(),
            key_openai: String::new(),
            key_anthropic: String::new(),
            key_deepseek: String::new(),
            key_meta: String::new(),
            key_openrouter: String::new(),
            key_custom: String::new(),
            save_transcripts: true,
            models_cache: Vec::new(),
            vram: None,
            residents: Vec::new(),
            status_line: String::new(),
            status_is_error: false,
            busy_label: None,
            auto_discovered: false,
            rx: None,
        }
    }
}

fn env_key_set(kind: ProviderKind) -> bool {
    let var = match kind {
        ProviderKind::OpenAi => "OPENAI_API_KEY",
        ProviderKind::Anthropic => "ANTHROPIC_API_KEY",
        ProviderKind::DeepSeek => "DEEPSEEK_API_KEY",
        ProviderKind::Meta => "META_API_KEY",
        ProviderKind::OpenRouter => "OPENROUTER_API_KEY",
        ProviderKind::Custom => "CUSTOM_API_KEY",
        ProviderKind::Ollama | ProviderKind::LMStudio => return false,
    };
    std::env::var(var)
        .ok()
        .is_some_and(|v| !v.trim().is_empty())
}

impl LlmSettingsState {
    pub fn reload_from_file(&mut self) {
        let cfg = CraftAiConfig::load();
        self.provider_pick = ai::providers::resolve_provider(&cfg.provider)
            .map(|k| ai::providers::provider_id(k).to_string())
            .unwrap_or_else(|| cfg.provider.clone());
        self.model_edit = cfg.model;
        self.endpoint_edit = cfg.endpoint_override;
        self.status_line = "Reloaded ~/.craft/ai_config.json".to_string();
        self.status_is_error = false;
    }

    fn spawn<F>(&mut self, label: &str, f: F)
    where
        F: FnOnce() -> LlmWorkerMsg + Send + 'static,
    {
        if self.busy_label.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.busy_label = Some(label.to_string());
        self.status_line = format!("{label}...");
        self.status_is_error = false;
        std::thread::spawn(move || {
            let _ = tx.send(f());
        });
    }

    fn trigger_initial_discovery(&mut self) {
        if self.auto_discovered || self.busy_label.is_some() {
            return;
        }
        self.auto_discovered = true;
        let provider = self.provider_pick.clone();
        let endpoint = self.endpoint_edit.trim().to_string();
        self.spawn("Discovering local models & VRAM", move || {
            let mut cfg = CraftAiConfig::load();
            cfg.provider = provider.clone();
            if !endpoint.is_empty() {
                cfg.endpoint_override = endpoint;
            }
            let models = match ai::providers::resolve_provider(&provider) {
                Some(k) => ai::providers::list_models(&cfg, k).map_err(|e| e.to_string()),
                None => Err(format!("unknown provider '{provider}'")),
            };
            let vram = ai::providers::gpu_vram();
            let residents = ai::providers::ollama_residents(&cfg);
            LlmWorkerMsg::Discovery {
                models,
                vram,
                residents,
            }
        });
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        if self.busy_label.is_some() {
            ctx.request_repaint();
        }
        let Some(rx) = self.rx.as_ref() else {
            return;
        };
        if let Ok(msg) = rx.try_recv() {
            self.rx = None;
            self.busy_label = None;
            match msg {
                LlmWorkerMsg::Discovery {
                    models,
                    vram,
                    residents,
                } => {
                    self.vram = vram;
                    self.residents = residents;
                    match models {
                        Ok(list) => {
                            let count = list.len();
                            self.models_cache = list;
                            self.status_line = format!(
                                "Discovered {count} model(s) ({} in VRAM)",
                                self.residents.len()
                            );
                            self.status_is_error = false;
                        }
                        Err(e) => {
                            self.status_line = format!("Discovery: {e}");
                            self.status_is_error = true;
                        }
                    }
                }
                LlmWorkerMsg::ModelsListed(Ok(models)) => {
                    let count = models.len();
                    self.models_cache = models;
                    self.status_line = format!("{count} models available (click one to select)");
                    self.status_is_error = false;
                }
                LlmWorkerMsg::ModelsListed(Err(e)) => {
                    self.models_cache.clear();
                    self.status_line = format!("Model list failed: {e}");
                    self.status_is_error = true;
                }
                LlmWorkerMsg::Saved(Ok(summary)) => {
                    self.key_openai.clear();
                    self.key_anthropic.clear();
                    self.key_deepseek.clear();
                    self.key_meta.clear();
                    self.key_openrouter.clear();
                    self.key_custom.clear();
                    self.status_line = summary;
                    self.status_is_error = false;
                }
                LlmWorkerMsg::Saved(Err(e)) => {
                    self.status_line = format!("Save failed: {e}");
                    self.status_is_error = true;
                }
                LlmWorkerMsg::TestDone(Ok((reply, ms))) => {
                    let short: String = reply.chars().take(160).collect();
                    self.status_line = format!("OK ({ms} ms): {short}");
                    self.status_is_error = false;
                }
                LlmWorkerMsg::TestDone(Err(e)) => {
                    self.status_line = format!("Test failed: {e}");
                    self.status_is_error = true;
                }
                LlmWorkerMsg::Telemetry { vram, residents } => {
                    self.vram = vram;
                    self.residents = residents;
                    self.status_line = "VRAM telemetry refreshed".to_string();
                    self.status_is_error = false;
                }
                LlmWorkerMsg::Evicted(summary) => {
                    self.residents.clear();
                    self.status_line = summary;
                    self.status_is_error = false;
                }
            }
        }
    }

    pub fn render(&mut self, ui: &mut egui::Ui, dark_mode: bool, lang: Lang) {
        self.trigger_initial_discovery();
        self.poll(ui.ctx());

        let pal = palette(dark_mode);
        let file_cfg = CraftAiConfig::load();
        let file_kind = ai::providers::resolve_provider(&file_cfg.provider);
        let active_model_label = if file_cfg.model.trim().is_empty() {
            "(none selected)".to_string()
        } else {
            file_cfg.model.clone()
        };

        ui.heading(tid(lang, "llm.title", "LLM Setup & Telemetry"));
        ui.label(
            RichText::new(tid(
                lang,
                "llm.subtitle",
                "Shared fleet configuration (~/.craft/ai_config.json). Local Ollama / LM Studio or cloud BYOK.",
            ))
            .color(pal.text_muted),
        );
        ui.add_space(6.0);

        let busy = self.busy_label.is_some();

        card_frame(&pal).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(tid(lang, "llm.active_config", "Active file config:")).strong(),
                );
                ui.monospace(format!("{} / {}", file_cfg.provider, active_model_label));
                if ui
                    .button(tid(lang, "llm.reload_file", "Reload file"))
                    .clicked()
                {
                    self.reload_from_file();
                }
            });
            if file_kind.is_none() {
                ui.colored_label(
                    pal.err,
                    "Unknown provider in ~/.craft/ai_config.json -- pick a valid provider below.",
                );
            }

            ui.separator();

            // Provider selector
            ui.horizontal(|ui| {
                ui.label(tid(lang, "llm.provider", "Provider:"));
                let prev = self.provider_pick.clone();
                egui::ComboBox::from_id_salt("regexcraft_llm_provider")
                    .selected_text(
                        ai::providers::resolve_provider(&self.provider_pick)
                            .map(ai::providers::provider_label)
                            .unwrap_or("(pick one)"),
                    )
                    .show_ui(ui, |ui| {
                        for id in ai::providers::PROVIDER_IDS {
                            let label = ai::providers::resolve_provider(id)
                                .map(ai::providers::provider_label)
                                .unwrap_or(*id);
                            ui.selectable_value(&mut self.provider_pick, (*id).to_string(), label);
                        }
                    });
                if self.provider_pick != prev {
                    self.model_edit.clear();
                    self.models_cache.clear();
                }
            });

            let picked_kind = ai::providers::resolve_provider(&self.provider_pick);
            let default_ep = picked_kind
                .map(|k| ai::providers::default_endpoint(&file_cfg, k))
                .unwrap_or_default();

            ui.horizontal(|ui| {
                ui.label(tid(lang, "llm.endpoint_override", "Endpoint override:"));
                ui.text_edit_singleline(&mut self.endpoint_edit)
                    .on_hover_text(format!(
                        "Leave empty to use default ({})",
                        if default_ep.is_empty() {
                            "(none)"
                        } else {
                            &default_ep
                        }
                    ));
            });
            let effective_ep = if self.endpoint_edit.trim().is_empty() {
                default_ep.clone()
            } else {
                self.endpoint_edit.trim().to_string()
            };
            ui.label(
                RichText::new(format!("Effective endpoint: {effective_ep}")).color(pal.text_muted),
            );

            // Model field + live discovery
            ui.horizontal(|ui| {
                ui.label(tid(lang, "llm.model", "Model:"));
                ui.text_edit_singleline(&mut self.model_edit);
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(tid(lang, "llm.refresh_models", "Refresh models")),
                    )
                    .clicked()
                {
                    let provider = self.provider_pick.clone();
                    let endpoint = self.endpoint_edit.trim().to_string();
                    self.spawn("Listing models", move || {
                        let mut cfg = CraftAiConfig::load();
                        cfg.provider = provider.clone();
                        if !endpoint.is_empty() {
                            cfg.endpoint_override = endpoint;
                        }
                        let Some(k) = ai::providers::resolve_provider(&provider) else {
                            return LlmWorkerMsg::ModelsListed(Err(format!(
                                "unknown provider '{provider}'"
                            )));
                        };
                        match ai::providers::list_models(&cfg, k) {
                            Ok(models) => LlmWorkerMsg::ModelsListed(Ok(models)),
                            Err(e) => LlmWorkerMsg::ModelsListed(Err(e.to_string())),
                        }
                    });
                }
            });

            if !self.models_cache.is_empty() {
                ui.label(
                    RichText::new(format!(
                        "Discovered models ({} -- click to pick):",
                        self.models_cache.len()
                    ))
                    .color(pal.text_muted),
                );
                egui::ScrollArea::vertical()
                    .id_salt("regexcraft_llm_models_scroll")
                    .max_height(150.0)
                    .show(ui, |ui| {
                        for m in self.models_cache.clone() {
                            let is_embed = m.to_ascii_lowercase().contains("embed");
                            let in_vram = self.residents.iter().any(|r| r.name == m);
                            ui.horizontal(|ui| {
                                let selected = self.model_edit == m;
                                if ui
                                    .add_enabled(!is_embed, egui::Button::selectable(selected, &m))
                                    .clicked()
                                {
                                    self.model_edit = m.clone();
                                }
                                if in_vram {
                                    pill_badge(ui, "VRAM", pal.ok, pal.ok_bg);
                                }
                                if is_embed {
                                    pill_badge(ui, "embed", pal.text_muted, pal.surface_alt);
                                }
                            });
                        }
                    });
            }

            ui.separator();

            // Write-only API key slots
            ui.label(
                RichText::new(tid(
                    lang,
                    "llm.api_keys_title",
                    "Cloud / Custom API keys (leave empty to keep stored key):",
                ))
                .strong(),
            );
            for (slot, kind, file_val, field) in [
                (
                    "openai",
                    ProviderKind::OpenAi,
                    &file_cfg.openai_api_key,
                    &mut self.key_openai,
                ),
                (
                    "anthropic",
                    ProviderKind::Anthropic,
                    &file_cfg.anthropic_api_key,
                    &mut self.key_anthropic,
                ),
                (
                    "deepseek",
                    ProviderKind::DeepSeek,
                    &file_cfg.deepseek_api_key,
                    &mut self.key_deepseek,
                ),
                (
                    "meta",
                    ProviderKind::Meta,
                    &file_cfg.meta_api_key,
                    &mut self.key_meta,
                ),
                (
                    "openrouter",
                    ProviderKind::OpenRouter,
                    &file_cfg.openrouter_api_key,
                    &mut self.key_openrouter,
                ),
                (
                    "custom",
                    ProviderKind::Custom,
                    &file_cfg.custom_api_key,
                    &mut self.key_custom,
                ),
            ] {
                let in_file = !file_val.trim().is_empty();
                let in_env = env_key_set(kind);
                ui.horizontal(|ui| {
                    ui.label(format!("{slot}:"));
                    if in_file {
                        pill_badge(ui, "file", pal.ok, pal.ok_bg);
                    } else if in_env {
                        pill_badge(ui, "env", pal.accent, pal.accent_bg);
                    } else {
                        pill_badge(ui, "not set", pal.text_muted, pal.surface_alt);
                    }
                    ui.add(egui::TextEdit::singleline(field).password(true));
                });
            }

            ui.add_space(4.0);
            ui.checkbox(
                &mut self.save_transcripts,
                tid(
                    lang,
                    "llm.save_transcripts",
                    "Save chat transcripts locally (%LOCALAPPDATA%\\regexcraft\\chat)",
                ),
            );

            ui.separator();

            // Action row: Save + Test
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(tid(lang, "llm.save_selection", "Save selection")),
                    )
                    .clicked()
                {
                    let provider = self.provider_pick.clone();
                    let model = self.model_edit.trim().to_string();
                    let endpoint = self.endpoint_edit.trim().to_string();
                    let keys = [
                        ("openai", self.key_openai.trim().to_string()),
                        ("anthropic", self.key_anthropic.trim().to_string()),
                        ("deepseek", self.key_deepseek.trim().to_string()),
                        ("meta", self.key_meta.trim().to_string()),
                        ("openrouter", self.key_openrouter.trim().to_string()),
                        ("custom", self.key_custom.trim().to_string()),
                    ];
                    self.spawn("Saving LLM config", move || {
                        let Some(kind) = ai::providers::resolve_provider(&provider) else {
                            return LlmWorkerMsg::Saved(Err(format!(
                                "unknown provider '{provider}'"
                            )));
                        };
                        if model.is_empty() {
                            return LlmWorkerMsg::Saved(Err(
                                "empty model -- pick a model before saving".to_string(),
                            ));
                        }
                        let mut cfg = CraftAiConfig::load();
                        cfg.provider = ai::providers::provider_id(kind).to_string();
                        cfg.model = model.clone();
                        cfg.endpoint_override = endpoint;
                        for (slot, val) in keys {
                            if !val.is_empty() {
                                let _ = regexcraft_core::store_api_key(&mut cfg, slot, &val);
                            }
                        }
                        if let Err(e) = cfg.save() {
                            return LlmWorkerMsg::Saved(Err(e.to_string()));
                        }
                        if kind == ProviderKind::Ollama {
                            let sw = ai::providers::switch_ollama_model(&cfg, &model);
                            LlmWorkerMsg::Saved(Ok(format!(
                                "Saved {}/{} (VRAM: evicted {}, warmed={})",
                                cfg.provider,
                                cfg.model,
                                sw.evicted.len(),
                                sw.warmed
                            )))
                        } else {
                            LlmWorkerMsg::Saved(Ok(format!("Saved {}/{}", cfg.provider, cfg.model)))
                        }
                    });
                }

                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(tid(lang, "llm.test_connection", "Test connection")),
                    )
                    .clicked()
                {
                    self.spawn("Testing connection", move || {
                        let cfg = CraftAiConfig::load();
                        let msgs = vec![("user".to_string(), "Reply with exactly: OK".to_string())];
                        match complete_live(
                            &cfg,
                            "You are a connectivity probe. Reply briefly.",
                            &msgs,
                        ) {
                            Ok(res) => LlmWorkerMsg::TestDone(Ok(res)),
                            Err(e) => LlmWorkerMsg::TestDone(Err(e.to_string())),
                        }
                    });
                }
            });

            if !self.status_line.is_empty() {
                let color = if self.status_is_error {
                    pal.err
                } else {
                    pal.ok
                };
                ui.colored_label(color, &self.status_line);
            }
        });

        ui.add_space(6.0);

        // VRAM & Ollama residents card
        card_frame(&pal).show(ui, |ui| {
            ui.heading(tid(lang, "llm.vram_title", "Ollama VRAM & Residents"));
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(tid(lang, "llm.refresh_vram", "Refresh VRAM")),
                    )
                    .clicked()
                {
                    self.spawn("Querying VRAM", move || {
                        let cfg = CraftAiConfig::load();
                        let vram = ai::providers::gpu_vram();
                        let residents = ai::providers::ollama_residents(&cfg);
                        LlmWorkerMsg::Telemetry { vram, residents }
                    });
                }
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(tid(lang, "llm.evict_all", "Evict all Ollama models")),
                    )
                    .clicked()
                {
                    self.spawn("Evicting Ollama models", move || {
                        let cfg = CraftAiConfig::load();
                        let rep = ai::providers::switch_ollama_model(&cfg, "");
                        LlmWorkerMsg::Evicted(format!(
                            "Evicted {} resident model(s)",
                            rep.evicted.len()
                        ))
                    });
                }
            });
            if let Some((used, total)) = self.vram {
                ui.label(format!("GPU VRAM: {used} MB / {total} MB"));
            } else {
                ui.label(
                    RichText::new("GPU VRAM: click Refresh VRAM to query nvidia-smi")
                        .color(pal.text_muted),
                );
            }
            if self.residents.is_empty() {
                ui.label(RichText::new("Ollama residents: none reported").color(pal.text_muted));
            } else {
                for r in &self.residents {
                    ui.monospace(format!("{} ({} MB VRAM)", r.name, r.size_vram_mb));
                }
            }
        });

        ui.add_space(6.0);

        // Agentic DE Coop (MCP) card
        card_frame(&pal).show(ui, |ui| {
            ui.heading(tid(lang, "llm.mcp_title", "Agentic DE Coop (MCP)"));
            ui.label(
                RichText::new(tid(
                    lang,
                    "llm.mcp_subtitle",
                    "Use RegexCraft tools directly from Antigravity, Claude, or Cursor without any separate LLM API key:",
                ))
                .color(pal.text_muted),
            );
            ui.monospace("regexcraft-mcp --mcp");
            ui.monospace(".\\start.ps1 -Mcp");
            ui.monospace("regexcraft-mcp llm status");
        });
    }
}
