//! L3 LLM Setup & Telemetry view (`CRAFT_LLM_PROVIDER_STANDARD.md` section 5).
//!
//! - Config truth lives in `~/.craft/ai_config.json` (`CraftAiConfig`).
//! - Never auto-picks a model when empty or on provider switch.
//! - Blocking network/VRAM calls run on background threads via `mpsc`,
//!   polled non-blockingly every frame so the UI never freezes.

use eframe::egui::{self, Color32, RichText};
use regexcraft_core::complete_live;
use regexcraft_core::craft_ai_core::{self as ai, CraftAiConfig, ProviderKind};
use std::sync::mpsc::{self, Receiver};

pub enum LlmWorkerMsg {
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
    pub models_cache: Vec<String>,
    pub vram: Option<(u64, u64)>,
    pub residents: Vec<ai::ResidentInfo>,
    pub status_line: String,
    pub status_is_error: bool,
    pub busy_label: Option<String>,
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
            models_cache: Vec::new(),
            vram: None,
            residents: Vec::new(),
            status_line: String::new(),
            status_is_error: false,
            busy_label: None,
            rx: None,
        }
    }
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

    pub fn render(&mut self, ui: &mut egui::Ui, dark_mode: bool) {
        self.poll(ui.ctx());

        let accent_ok = if dark_mode {
            Color32::from_rgb(74, 222, 128)
        } else {
            Color32::from_rgb(21, 128, 61)
        };
        let accent_err = if dark_mode {
            Color32::from_rgb(248, 113, 113)
        } else {
            Color32::from_rgb(185, 28, 28)
        };
        let muted = if dark_mode {
            Color32::from_rgb(148, 163, 184)
        } else {
            Color32::from_rgb(71, 85, 105)
        };

        let file_cfg = CraftAiConfig::load();
        let file_kind = ai::providers::resolve_provider(&file_cfg.provider);
        let active_model_label = if file_cfg.model.trim().is_empty() {
            "(none selected)".to_string()
        } else {
            file_cfg.model.clone()
        };

        ui.heading("LLM Setup & Telemetry");
        ui.label(
            RichText::new(
                "Shared fleet configuration (~/.craft/ai_config.json). Local Ollama / LM Studio or cloud BYOK.",
            )
            .color(muted),
        );
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new("Active file config:").strong());
            ui.monospace(format!("{} / {}", file_cfg.provider, active_model_label));
            if ui.button("Reload file").clicked() {
                self.reload_from_file();
            }
        });
        if file_kind.is_none() {
            ui.colored_label(
                accent_err,
                "Unknown provider in ~/.craft/ai_config.json -- pick a valid provider below.",
            );
        }

        ui.separator();

        // Provider selector
        ui.horizontal(|ui| {
            ui.label("Provider:");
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
            // Never carry a stale model name across provider switches (rule 2).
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
            ui.label("Endpoint override:");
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
        ui.label(RichText::new(format!("Effective endpoint: {effective_ep}")).color(muted));

        // Model field + live discovery
        let busy = self.busy_label.is_some();
        ui.horizontal(|ui| {
            ui.label("Model:");
            ui.text_edit_singleline(&mut self.model_edit);
            if ui
                .add_enabled(!busy, egui::Button::new("Refresh models"))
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
                .color(muted),
            );
            egui::ScrollArea::vertical()
                .id_salt("regexcraft_llm_models_scroll")
                .max_height(130.0)
                .show(ui, |ui| {
                    for m in self.models_cache.clone() {
                        let selected = self.model_edit == m;
                        if ui.selectable_label(selected, &m).clicked() {
                            self.model_edit = m;
                        }
                    }
                });
        }

        ui.separator();

        // Write-only API key slots
        ui.label(
            RichText::new("Cloud / Custom API keys (leave empty to keep stored key):").strong(),
        );
        let key_present = |k: ProviderKind| -> bool {
            file_cfg
                .get_api_key(k)
                .map(|v| !v.trim().is_empty())
                .unwrap_or(false)
        };
        for (slot, kind, field) in [
            ("openai", ProviderKind::OpenAi, &mut self.key_openai),
            (
                "anthropic",
                ProviderKind::Anthropic,
                &mut self.key_anthropic,
            ),
            ("deepseek", ProviderKind::DeepSeek, &mut self.key_deepseek),
            ("meta", ProviderKind::Meta, &mut self.key_meta),
            (
                "openrouter",
                ProviderKind::OpenRouter,
                &mut self.key_openrouter,
            ),
            ("custom", ProviderKind::Custom, &mut self.key_custom),
        ] {
            let is_set = key_present(kind);
            ui.horizontal(|ui| {
                let badge = if is_set { "[set]" } else { "[not set]" };
                let color = if is_set { accent_ok } else { muted };
                ui.label(format!("{slot}:"));
                ui.label(RichText::new(badge).color(color));
                ui.add(egui::TextEdit::singleline(field).password(true));
            });
        }

        ui.separator();

        // Action row: Save + Test
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!busy, egui::Button::new("Save selection"))
                .on_hover_text(
                    "Writes ~/.craft/ai_config.json and switches Ollama VRAM (evicts other resident models and warms the pick).",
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
                        return LlmWorkerMsg::Saved(Err(format!("unknown provider '{provider}'")));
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
                .add_enabled(!busy, egui::Button::new("Test connection"))
                .on_hover_text("Runs a live short completion against the saved configuration.")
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
                accent_err
            } else {
                accent_ok
            };
            ui.colored_label(color, &self.status_line);
        }

        ui.separator();

        // VRAM & Ollama residents
        ui.heading("Ollama VRAM & Residents");
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!busy, egui::Button::new("Refresh VRAM"))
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
                .add_enabled(!busy, egui::Button::new("Evict all Ollama models"))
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
                RichText::new("GPU VRAM: click Refresh VRAM to query nvidia-smi").color(muted),
            );
        }
        if self.residents.is_empty() {
            ui.label(RichText::new("Ollama residents: none reported").color(muted));
        } else {
            for r in &self.residents {
                ui.monospace(format!("{} ({} MB VRAM)", r.name, r.size_vram_mb));
            }
        }

        ui.separator();

        // Agentic DE Coop (MCP) card
        ui.heading("Agentic DE Coop (MCP)");
        ui.label(
            RichText::new(
                "Use RegexCraft tools directly from Antigravity, Claude, or Cursor without any separate LLM API key:",
            )
            .color(muted),
        );
        ui.monospace("regexcraft-mcp --mcp");
        ui.monospace(".\\start.ps1 -Mcp");
        ui.monospace("regexcraft-mcp llm status");
    }
}
