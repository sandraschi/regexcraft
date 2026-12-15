//! In-app Assistant Chat (`CRAFT_SKILLS_AND_CHAT_STANDARD.md` section 3).
//!
//! Features:
//! - Grounded system prompt carrying live pattern, flags, match count, capture
//!   groups, ReDoS risk verdict, and haystack excerpt.
//! - Clickable provider/model pill, context token meter, and View Prompt toggle.
//! - Local & Private badge vs Cloud privacy warning banner.
//! - One-click localized quick-prompt chips.
//! - Styled message cards with Copy and one-click "Use pattern" extraction.
//! - Optional local JSONL transcript persistence (%LOCALAPPDATA%\regexcraft\chat).

use crate::app::{Page, RegexCraftApp};
use crate::theme::{card_frame, palette, pill_badge};
use eframe::egui::{self, RichText};
use regexcraft_core::craft_ai_core::{self as ai, CraftAiConfig, ProviderKind};
use regexcraft_core::{complete_live, i18n_fmt, tid};
use serde_json::json;
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc;

const CONTEXT_BUDGET_TOKENS: usize = 8192;

/// Build the grounded system prompt from the live workbench state.
pub fn build_system_prompt(app: &RegexCraftApp) -> String {
    let flags = app.flags.flag_string();
    let match_count = app
        .live_matches
        .as_ref()
        .map(|m| m.match_count)
        .unwrap_or(0);
    let risk = app
        .backtrack
        .as_ref()
        .map(|b| format!("{} ({})", b.risk, b.verdict))
        .unwrap_or_else(|| "unknown".to_string());
    let hay_preview: String = app.haystack.chars().take(1200).collect();
    let hay_suffix = if app.haystack.chars().count() > 1200 {
        "\n...[truncated]"
    } else {
        ""
    };
    let lang_hint = app.locale.display_name();

    format!(
        "You are the RegexCraft Studio assistant. Help the user analyze, debug, optimize, and test regular expressions, capture groups, ReDoS backtracking risk, and byte pipelines.\n\
         Rules:\n\
         - Reply concisely and accurately in {lang_hint} unless the user asks for another language.\n\
         - Answer from the active workbench context below; say when you do not know.\n\
         - When proposing an improved regex, put the exact pattern inside a fenced ```regex code block so the user can apply it with one click.\n\n\
         [Live Workbench Context]\n\
         Pattern: {pattern}\n\
         Flags: {flags_str}\n\
         Live Matches: {match_count}\n\
         ReDoS Risk: {risk}\n\
         Haystack:\n{hay_preview}{hay_suffix}",
        pattern = app.pattern,
        flags_str = if flags.is_empty() { "none" } else { &flags },
    )
}

fn estimate_tokens(system_prompt: &str, history: &[(String, String)]) -> usize {
    let mut chars = system_prompt.chars().count();
    for (_, msg) in history {
        chars += msg.chars().count();
    }
    (chars / 4).max(1)
}

/// Extract the first ```regex ... ``` (or any single-line fenced) pattern from a reply.
pub fn extract_fenced_regex(text: &str) -> Option<String> {
    let mut rest = text;
    while let Some(idx) = rest.find("```") {
        let after = &rest[idx + 3..];
        let Some(nl) = after.find('\n') else { break };
        let lang = after[..nl].trim().to_ascii_lowercase();
        let body_start = &after[nl + 1..];
        let Some(close) = body_start.find("```") else {
            break;
        };
        let candidate = body_start[..close].trim();
        if (lang == "regex" || lang == "re" || lang.is_empty())
            && !candidate.is_empty()
            && !candidate.contains('\n')
        {
            return Some(candidate.to_string());
        }
        rest = &body_start[close + 3..];
    }
    None
}

fn append_transcript(role: &str, content: &str, provider: &str, model: &str) {
    let base = std::env::var("LOCALAPPDATA")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("regexcraft").join("chat");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("transcript.jsonl");
    let line = json!({
        "role": role,
        "provider": provider,
        "model": model,
        "content": content,
    });
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        if let Ok(serialized) = serde_json::to_string(&line) {
            let _ = writeln!(file, "{serialized}");
        }
    }
}

pub fn send_prompt(app: &mut RegexCraftApp, prompt: String) {
    let trimmed = prompt.trim().to_string();
    if trimmed.is_empty() || app.chat_busy {
        return;
    }
    let cfg = CraftAiConfig::load();
    if cfg.model.trim().is_empty() {
        app.chat_input = trimmed;
        app.chat_error = Some(
            tid(
                app.locale,
                "chat.no_model",
                "No model selected in ~/.craft/ai_config.json.",
            )
            .to_string(),
        );
        return;
    }

    app.chat_error = None;
    app.chat_history.push(("user".to_string(), trimmed.clone()));
    if app.llm_settings.save_transcripts {
        append_transcript("user", &trimmed, &cfg.provider, &cfg.model);
    }

    let system_prompt = build_system_prompt(app);
    let history = app.chat_history.clone();
    let provider_name = cfg.provider.clone();
    let model_name = cfg.model.clone();
    let save_tx = app.llm_settings.save_transcripts;

    let (tx, rx) = mpsc::channel();
    app.chat_rx = Some(rx);
    app.chat_busy = true;
    app.status_line = format!("Querying {} / {}...", cfg.provider, cfg.model);
    std::thread::spawn(move || {
        let res = complete_live(&cfg, &system_prompt, &history).map_err(|e| e.to_string());
        if let Ok((ref reply, _)) = res {
            if save_tx {
                append_transcript("assistant", reply, &provider_name, &model_name);
            }
        }
        let _ = tx.send(res);
    });
}

pub fn render_chat_page(app: &mut RegexCraftApp, ui: &mut egui::Ui) {
    app.poll_chat(ui.ctx());
    let pal = palette(app.dark_mode);
    let lang = app.locale;
    let cfg = CraftAiConfig::load();
    let kind = ai::providers::resolve_provider(&cfg.provider);
    let is_local = matches!(kind, Some(ProviderKind::Ollama | ProviderKind::LMStudio));
    let model_label = if cfg.model.trim().is_empty() {
        "(no model)".to_string()
    } else {
        cfg.model.clone()
    };

    let system_prompt = build_system_prompt(app);
    let est_tokens = estimate_tokens(&system_prompt, &app.chat_history);
    let meter_tmpl = tid(lang, "chat.context_meter", "Context ~{used} / {budget} tok");
    let used_s = est_tokens.to_string();
    let budget_s = CONTEXT_BUDGET_TOKENS.to_string();
    let meter_text = i18n_fmt(meter_tmpl, &[("used", &used_s), ("budget", &budget_s)]);

    // Header card
    card_frame(&pal).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.heading(tid(lang, "chat.title", "Assistant Chat"));
            if ui
                .button(format!("{} / {}", cfg.provider, model_label))
                .on_hover_text(tid(lang, "chat.open_setup", "Open LLM Setup"))
                .clicked()
            {
                app.goto(Page::LlmSettings, 0);
            }
            if is_local {
                pill_badge(
                    ui,
                    tid(lang, "chat.local_private", "Local & Private"),
                    pal.ok,
                    pal.ok_bg,
                );
            } else {
                pill_badge(ui, "CLOUD", pal.warn, pal.warn_bg);
            }
            pill_badge(ui, &meter_text, pal.accent, pal.accent_bg);

            let prompt_lbl = if app.chat_show_prompt {
                tid(lang, "chat.hide_prompt", "Hide prompt")
            } else {
                tid(lang, "chat.view_prompt", "View prompt")
            };
            if ui.button(prompt_lbl).clicked() {
                app.chat_show_prompt = !app.chat_show_prompt;
            }
            if ui.button(tid(lang, "ui.common.clear", "Clear")).clicked() {
                app.chat_history.clear();
                app.chat_error = None;
            }
        });

        if !is_local && !cfg.provider.trim().is_empty() {
            ui.add_space(4.0);
            let banner = i18n_fmt(
                tid(
                    lang,
                    "chat.cloud_banner",
                    "Cloud provider active: chat sends your pattern and haystack to {provider}.",
                ),
                &[("provider", &cfg.provider)],
            );
            ui.colored_label(pal.warn, banner);
        }

        if app.chat_show_prompt {
            ui.add_space(6.0);
            let mut prompt_buf = system_prompt.clone();
            egui::ScrollArea::vertical()
                .id_salt("chat_prompt_inspector")
                .max_height(150.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut prompt_buf)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                });
        }

        // Quick-prompt chips
        ui.add_space(6.0);
        let mut quick_to_send: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            for (id, fallback) in [
                ("chat.quick.explain", "Explain my pattern"),
                ("chat.quick.redos", "Check ReDoS risk & fix"),
                ("chat.quick.tests", "Generate 5 test cases"),
                ("chat.quick.optimize", "Optimize & simplify"),
                ("chat.quick.replace", "Suggest replacement"),
            ] {
                let label = tid(lang, id, fallback);
                if ui
                    .add_enabled(!app.chat_busy, egui::Button::new(label).small())
                    .clicked()
                {
                    quick_to_send = Some(label.to_string());
                }
            }
        });
        if let Some(q) = quick_to_send {
            send_prompt(app, q);
        }
    });

    ui.add_space(6.0);

    if cfg.model.trim().is_empty() {
        card_frame(&pal).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    pal.err,
                    tid(
                        lang,
                        "chat.no_model",
                        "No model selected in ~/.craft/ai_config.json.",
                    ),
                );
                if ui
                    .button(tid(lang, "chat.open_setup", "Open LLM Setup"))
                    .clicked()
                {
                    app.goto(Page::LlmSettings, 0);
                }
            });
        });
        ui.add_space(6.0);
    }

    // Message thread
    let mut apply_pattern: Option<String> = None;
    card_frame(&pal).show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("regexcraft_chat_scroll")
            .max_height(360.0)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if app.chat_history.is_empty() {
                    ui.label(
                        RichText::new(tid(
                            lang,
                            "chat.empty_hint",
                            "Ask about your active pattern, capture groups, backtracking risk, or byte pipeline -- or click a quick prompt above.",
                        ))
                        .color(pal.text_muted),
                    );
                }
                for (who, msg) in &app.chat_history {
                    let is_user = who == "user";
                    let who_lbl = if is_user {
                        tid(lang, "chat.you", "You")
                    } else {
                        tid(lang, "chat.assistant", "Assistant")
                    };
                    egui::Frame::new()
                        .fill(if is_user {
                            pal.accent_bg
                        } else {
                            pal.surface_alt
                        })
                        .stroke(egui::Stroke::new(1.0, pal.border))
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(who_lbl).strong().color(if is_user {
                                    pal.accent
                                } else {
                                    pal.ok
                                }));
                                if !is_user {
                                    if ui
                                        .small_button(tid(lang, "ui.common.copy", "Copy"))
                                        .clicked()
                                    {
                                        ui.ctx().copy_text(msg.clone());
                                    }
                                    if let Some(pat) = extract_fenced_regex(msg) {
                                        if ui
                                            .small_button(tid(
                                                lang,
                                                "chat.use_pattern",
                                                "Use pattern",
                                            ))
                                            .clicked()
                                        {
                                            apply_pattern = Some(pat);
                                        }
                                    }
                                }
                            });
                            ui.label(msg);
                        });
                    ui.add_space(4.0);
                }
                if app.chat_busy {
                    ui.label(
                        RichText::new(tid(lang, "chat.thinking", "Thinking..."))
                            .italics()
                            .color(pal.accent),
                    );
                }
            });
    });

    if let Some(pat) = apply_pattern {
        app.pattern = pat;
        app.sync_live_analysis();
        app.status_line = "Applied pattern from Assistant Chat".to_string();
        app.goto(Page::Tracer, 0);
    }

    if let Some(err) = app.chat_error.clone() {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(pal.err, format!("Error: {err}"));
            if ui
                .button(tid(lang, "chat.open_setup", "Open LLM Setup"))
                .clicked()
            {
                app.goto(Page::LlmSettings, 0);
            }
        });
    }

    ui.add_space(6.0);
    let mut trigger_send = false;
    ui.horizontal(|ui| {
        let resp = ui.add_enabled(
            !app.chat_busy,
            egui::TextEdit::singleline(&mut app.chat_input)
                .desired_width((ui.available_width() - 80.0).max(160.0))
                .hint_text(tid(
                    lang,
                    "chat.input_hint",
                    "Ask about your regex pattern...",
                )),
        );
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            trigger_send = true;
        }
        if ui
            .add_enabled(
                !app.chat_busy,
                egui::Button::new(tid(lang, "ui.common.send", "Send")),
            )
            .clicked()
        {
            trigger_send = true;
        }
    });
    if trigger_send {
        let q = std::mem::take(&mut app.chat_input);
        send_prompt(app, q);
    }
}
