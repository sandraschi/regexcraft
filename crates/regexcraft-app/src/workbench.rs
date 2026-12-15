//! Rich, live-evaluated studio workbenches for RegexCraft (`eframe` / `egui` 0.37).
//!
//! - Live-as-you-type matching with color-highlighted `LayoutJob` match spans
//! - Pattern Bar with `VALID` / `SYNTAX ERROR` badge, `i/m/s/x` flag pills, and presets
//! - Split-pane Studio: AST Pattern Explainer | All Matches & Groups | Step Trace
//! - Live Find & Replace (`$0`, `$1`, `${name}`), 6-language Code Export, and SQLite Sessions
//! - Visual Backtrack / ReDoS Lab with timing bar chart
//! - CyberChef-style Byte Pipeline with clickable step chips and Send-to-Haystack
//! - Two-column Test Generator with Copy JSON and Send-to-Haystack

use crate::app::{InspectorTab, Page, RegexCraftApp};
use crate::theme::{card_frame, kpi_card, palette, pill_badge, risk_colors, Palette};
use eframe::egui::{self, text::LayoutJob, FontId, RichText, TextFormat};
use regexcraft_core::{
    generate_code_snippet, supported_pipeline_steps, tid, CodeLang, Command, MatchRecord,
};

struct Preset {
    name: &'static str,
    pattern: &'static str,
    haystack: &'static str,
    replacement: &'static str,
}

const PRESETS: &[Preset] = &[
    Preset {
        name: "Email addresses",
        pattern: r"(?P<user>[A-Za-z0-9._%+-]+)@(?P<host>[A-Za-z0-9.-]+)\.(?P<tld>[A-Za-z]{2,})",
        haystack: "From: alice.ops@example.com\nCc: bob@studio.org, invalid@@nope\nReply-To: sandra@vienna.at",
        replacement: "${user} [at] ${host}.${tld}",
    },
    Preset {
        name: "Server log lines",
        pattern: r"(?P<date>\d{4}-\d{2}-\d{2}) \[(?P<level>INFO|WARN|ERROR)\] (?P<msg>.+)",
        haystack: "2026-12-04 [INFO] worker pool booted (8 threads)\n2026-12-04 [WARN] cache hit ratio dropped to 61%\n2026-12-04 [ERROR] upstream timeout after 5000ms",
        replacement: "[$level] $date -> $msg",
    },
    Preset {
        name: "ISO dates (YYYY-MM-DD)",
        pattern: r"(?P<year>\d{4})-(?P<month>\d{2})-(?P<day>\d{2})",
        haystack: "Sprint: 2026-11-24 to 2026-12-04 (release 2026-12-15)",
        replacement: "$day.$month.$year",
    },
    Preset {
        name: "IPv4 + Port",
        pattern: r"(?P<ip>(?:\d{1,3}\.){3}\d{1,3}):(?P<port>\d{1,5})",
        haystack: "Listening on 127.0.0.1:11434 and 192.168.1.42:8080 (fallback 10.0.0.5:443)",
        replacement: "https://${ip}:${port}",
    },
    Preset {
        name: "Key=Value config",
        pattern: r"(?P<key>[A-Za-z_][A-Za-z0-9_]*)=(?P<val>[^\s]+)",
        haystack: "env=prod retries=3 region=eu-central timeout_ms=5000",
        replacement: "\"${key}\": \"${val}\"",
    },
    Preset {
        name: "Evil ReDoS demo (a+)+$",
        pattern: r"(a+)+$",
        haystack: "aaaaaaaaaaaaaaaaaaaa!",
        replacement: "MATCH",
    },
];

/// Shared top Pattern Bar with live status pill, flag toggles (`i/m/s/x`), and presets.
pub fn render_pattern_bar(app: &mut RegexCraftApp, ui: &mut egui::Ui, pal: &Palette) {
    let l = app.locale;
    card_frame(pal).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tid(l, "studio.pattern", "Pattern")).strong());
            if app.live_error.is_none() {
                pill_badge(ui, tid(l, "studio.valid", "VALID"), pal.ok, pal.ok_bg);
            } else {
                pill_badge(
                    ui,
                    tid(l, "studio.syntax_error", "SYNTAX ERROR"),
                    pal.err,
                    pal.err_bg,
                );
            }

            ui.separator();
            ui.label(
                RichText::new(tid(l, "studio.flags", "Flags:"))
                    .color(pal.text_muted)
                    .size(12.0),
            );
            for (flag, tip, val) in [
                (
                    "i",
                    "Case-insensitive matching (?i)",
                    &mut app.flags.case_insensitive,
                ),
                (
                    "m",
                    "Multi-line ^ and $ match line boundaries (?m)",
                    &mut app.flags.multi_line,
                ),
                (
                    "s",
                    "Dot (.) also matches newlines (?s)",
                    &mut app.flags.dot_matches_new_line,
                ),
                (
                    "x",
                    "Ignore whitespace and allow # comments (?x)",
                    &mut app.flags.ignore_whitespace,
                ),
            ] {
                let btn =
                    egui::Button::new(RichText::new(flag).monospace().strong().color(if *val {
                        pal.accent
                    } else {
                        pal.text_muted
                    }))
                    .fill(if *val { pal.accent_bg } else { pal.surface_alt });
                if ui.add(btn).on_hover_text(tip).clicked() {
                    *val = !*val;
                }
            }

            ui.separator();
            egui::ComboBox::from_id_salt("regexcraft_presets_combo")
                .selected_text(tid(l, "studio.load_preset", "Load preset..."))
                .show_ui(ui, |ui| {
                    for p in PRESETS {
                        if ui.selectable_label(false, p.name).clicked() {
                            app.pattern = p.pattern.to_string();
                            app.haystack = p.haystack.to_string();
                            app.replacement = p.replacement.to_string();
                            app.status_line = format!("Loaded preset: {}", p.name);
                        }
                    }
                });

            if ui
                .button(tid(l, "studio.copy_pattern", "Copy pattern"))
                .clicked()
            {
                ui.ctx().copy_text(app.flags.apply_to(&app.pattern));
                app.status_line = "Pattern copied to clipboard".to_string();
            }
        });

        ui.add_space(4.0);
        let edit = egui::TextEdit::singleline(&mut app.pattern)
            .font(egui::TextStyle::Monospace)
            .desired_width(f32::INFINITY)
            .hint_text(r"Enter regular expression, e.g. (?P<user>\w+)@(?P<host>\w+)\.(\w+)");
        ui.add(edit);

        if let Some(err) = &app.live_error {
            ui.add_space(4.0);
            ui.colored_label(pal.err, format!("Pattern error: {err}"));
        }
    });
}

/// Build an `egui::text::LayoutJob` that paints every match span in the haystack.
fn highlighted_haystack_job(haystack: &str, matches: &[MatchRecord], pal: &Palette) -> LayoutJob {
    let mut job = LayoutJob::default();
    let base_fmt = TextFormat {
        font_id: FontId::monospace(13.5),
        color: pal.text,
        ..Default::default()
    };
    let mut cursor = 0usize;
    for (idx, m) in matches.iter().enumerate() {
        if m.start < cursor || m.end > haystack.len() || m.start > m.end {
            continue;
        }
        if let Some(before) = haystack.get(cursor..m.start) {
            if !before.is_empty() {
                job.append(before, 0.0, base_fmt.clone());
            }
        }
        if let Some(matched) = haystack.get(m.start..m.end) {
            let bg = if idx % 2 == 0 {
                pal.match_a_bg
            } else {
                pal.match_b_bg
            };
            let hl_fmt = TextFormat {
                font_id: FontId::monospace(13.5),
                color: pal.match_fg,
                background: bg,
                ..Default::default()
            };
            if matched.is_empty() {
                job.append("|", 0.0, hl_fmt);
            } else {
                job.append(matched, 0.0, hl_fmt);
            }
        }
        cursor = m.end;
    }
    if let Some(tail) = haystack.get(cursor..) {
        if !tail.is_empty() {
            job.append(tail, 0.0, base_fmt);
        }
    }
    if haystack.is_empty() {
        job.append(
            "(empty haystack -- paste text below to test live matching)",
            0.0,
            TextFormat {
                font_id: FontId::proportional(13.0),
                color: pal.text_muted,
                ..Default::default()
            },
        );
    }
    job
}

/// Workbench 1: Live Regex Studio (Highlighter + Multiline Haystack + AST Explainer / Matches / Trace).
pub fn render_live_studio(app: &mut RegexCraftApp, ui: &mut egui::Ui) {
    let pal = palette(app.dark_mode);
    app.sync_live_analysis();

    // Header + KPI strip
    let match_count = app
        .live_matches
        .as_ref()
        .map(|m| m.match_count)
        .unwrap_or(0);
    let group_count = app
        .live_matches
        .as_ref()
        .and_then(|m| m.matches.first())
        .map(|first| first.groups.len())
        .unwrap_or(0);
    let risk_str = app
        .backtrack
        .as_ref()
        .map(|b| b.risk.as_str())
        .unwrap_or("low");
    let (risk_fg, _) = risk_colors(&pal, risk_str);
    let flags_disp = {
        let fs = app.flags.flag_string();
        if fs.is_empty() {
            "none".to_string()
        } else {
            format!("(?{fs})")
        }
    };

    let l = app.locale;
    ui.horizontal_wrapped(|ui| {
        kpi_card(
            ui,
            &pal,
            tid(l, "studio.kpi.matches", "LIVE MATCHES"),
            &match_count.to_string(),
            if match_count > 0 {
                pal.ok
            } else {
                pal.text_muted
            },
        );
        kpi_card(
            ui,
            &pal,
            tid(l, "studio.kpi.groups", "CAPTURE GROUPS"),
            &group_count.to_string(),
            pal.accent,
        );
        kpi_card(
            ui,
            &pal,
            tid(l, "studio.kpi.risk", "REDOS RISK"),
            &risk_str.to_uppercase(),
            risk_fg,
        );
        kpi_card(
            ui,
            &pal,
            tid(l, "studio.kpi.flags", "ACTIVE FLAGS"),
            &flags_disp,
            pal.text,
        );
    });
    ui.add_space(6.0);

    render_pattern_bar(app, ui, &pal);
    ui.add_space(6.0);

    // Split-pane studio: Left = Highlighted Preview + Multiline Haystack; Right = Inspector
    ui.columns(2, |cols| {
        // LEFT PANE
        card_frame(&pal).show(&mut cols[0], |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tid(l, "studio.live_highlights", "Live Highlighted Matches"))
                        .strong(),
                );
                ui.label(
                    RichText::new(format!("({match_count})"))
                        .color(pal.text_muted)
                        .size(12.0),
                );
            });
            ui.add_space(4.0);
            let empty_vec: Vec<MatchRecord> = Vec::new();
            let slice = app
                .live_matches
                .as_ref()
                .map(|m| m.matches.as_slice())
                .unwrap_or(&empty_vec);
            let job = highlighted_haystack_job(&app.haystack, slice, &pal);
            egui::Frame::new()
                .fill(pal.surface_alt)
                .stroke(egui::Stroke::new(1.0, pal.border))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    egui::ScrollArea::vertical()
                        .id_salt("studio_highlight_scroll")
                        .max_height(180.0)
                        .show(ui, |ui| {
                            ui.label(job);
                        });
                });
        });

        cols[0].add_space(6.0);

        card_frame(&pal).show(&mut cols[0], |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tid(
                        l,
                        "studio.haystack",
                        "Test Text (Haystack -- multiline)",
                    ))
                    .strong(),
                );
                if ui
                    .small_button(tid(l, "ui.common.clear", "Clear"))
                    .clicked()
                {
                    app.haystack.clear();
                }
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .id_salt("studio_haystack_scroll")
                .max_height(210.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut app.haystack)
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(8)
                            .desired_width(f32::INFINITY)
                            .hint_text("Paste log lines, emails, JSON, or any text here..."),
                    );
                });
        });

        // RIGHT PANE: Tabbed Inspector
        card_frame(&pal).show(&mut cols[1], |ui| {
            ui.horizontal_wrapped(|ui| {
                for (tab, id, fallback) in [
                    (
                        InspectorTab::Explain,
                        "studio.tab.explain",
                        "Explain Pattern",
                    ),
                    (
                        InspectorTab::Matches,
                        "studio.tab.matches",
                        "All Matches & Groups",
                    ),
                    (InspectorTab::Trace, "studio.tab.trace", "Step Trace"),
                ] {
                    let selected = app.inspector_tab == tab;
                    let btn = egui::Button::new(
                        RichText::new(tid(l, id, fallback))
                            .strong()
                            .color(if selected { pal.accent } else { pal.text }),
                    )
                    .fill(if selected {
                        pal.accent_bg
                    } else {
                        pal.surface_alt
                    });
                    if ui.add(btn).clicked() {
                        app.inspector_tab = tab;
                    }
                }
            });
            ui.separator();

            match app.inspector_tab {
                InspectorTab::Explain => render_explain_tab(app, ui, &pal),
                InspectorTab::Matches => render_matches_tab(app, ui, &pal),
                InspectorTab::Trace => render_trace_tab(app, ui, &pal),
            }
        });
    });
}

fn render_explain_tab(app: &RegexCraftApp, ui: &mut egui::Ui, pal: &Palette) {
    if app.live_explain.is_empty() {
        ui.label(
            RichText::new("Enter a valid pattern to see its token-by-token explanation.")
                .color(pal.text_muted),
        );
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("studio_explain_scroll")
        .max_height(410.0)
        .show(ui, |ui| {
            for tok in &app.live_explain {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space((tok.depth as f32) * 14.0);
                    let color = match tok.kind.as_str() {
                        "named_group" | "group" => pal.group_colors[0],
                        "quantifier" => pal.group_colors[2],
                        "class" | "unicode" => pal.group_colors[1],
                        "anchor" | "flags" => pal.group_colors[4],
                        "alternation" | "branch" => pal.group_colors[3],
                        _ => pal.text,
                    };
                    egui::Frame::new()
                        .fill(pal.surface_alt)
                        .corner_radius(4.0)
                        .inner_margin(egui::Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(RichText::new(&tok.token).monospace().strong().color(color));
                        });
                    ui.label(&tok.description);
                });
                ui.add_space(2.0);
            }
        });
}

fn render_matches_tab(app: &RegexCraftApp, ui: &mut egui::Ui, pal: &Palette) {
    let Some(all) = &app.live_matches else {
        ui.label(RichText::new("No valid matches.").color(pal.text_muted));
        return;
    };
    if all.matches.is_empty() {
        ui.label(
            RichText::new("Pattern is valid, but matched 0 times in the current haystack.")
                .color(pal.text_muted),
        );
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("studio_matches_scroll")
        .max_height(410.0)
        .show(ui, |ui| {
            for m in &all.matches {
                egui::Frame::new()
                    .fill(pal.surface_alt)
                    .stroke(egui::Stroke::new(1.0, pal.border))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            let bg = if m.index % 2 == 1 {
                                pal.match_a_bg
                            } else {
                                pal.match_b_bg
                            };
                            pill_badge(ui, &format!("Match #{}", m.index), pal.match_fg, bg);
                            ui.label(
                                RichText::new(format!("{}..{}", m.start, m.end))
                                    .color(pal.text_muted)
                                    .monospace()
                                    .size(11.5),
                            );
                            ui.monospace(&m.text);
                        });
                        if !m.groups.is_empty() {
                            ui.add_space(4.0);
                            egui::Grid::new(format!("match_groups_grid_{}", m.index))
                                .num_columns(3)
                                .spacing([10.0, 3.0])
                                .show(ui, |ui| {
                                    for g in &m.groups {
                                        let gcol = pal.group_colors
                                            [(g.index.saturating_sub(1)) % pal.group_colors.len()];
                                        let label = match &g.name {
                                            Some(n) => format!("${} ({n})", g.index),
                                            None => format!("${}", g.index),
                                        };
                                        ui.label(
                                            RichText::new(label).monospace().strong().color(gcol),
                                        );
                                        let span = match (g.start, g.end) {
                                            (Some(s), Some(e)) => format!("{s}..{e}"),
                                            _ => "-".to_string(),
                                        };
                                        ui.label(
                                            RichText::new(span)
                                                .monospace()
                                                .color(pal.text_muted)
                                                .size(11.5),
                                        );
                                        ui.monospace(g.value.as_deref().unwrap_or("(unmatched)"));
                                        ui.end_row();
                                    }
                                });
                        }
                    });
                ui.add_space(4.0);
            }
        });
}

fn render_trace_tab(app: &RegexCraftApp, ui: &mut egui::Ui, pal: &Palette) {
    let Some(t) = &app.trace else {
        ui.label(RichText::new("No trace available.").color(pal.text_muted));
        return;
    };
    ui.label(
        RichText::new(format!(
            "{} steps recorded{} | first match: {:?}",
            t.step_count,
            if t.truncated { " (capped)" } else { "" },
            t.matched_text
        ))
        .color(pal.text_muted)
        .size(12.0),
    );
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .id_salt("studio_trace_scroll")
        .max_height(385.0)
        .show(ui, |ui| {
            egui::Grid::new("studio_trace_grid")
                .striped(true)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    let l = app.locale;
                    ui.label(RichText::new(tid(l, "studio.trace.step", "Step")).strong());
                    ui.label(RichText::new(tid(l, "studio.trace.byte", "Byte")).strong());
                    ui.label(RichText::new(tid(l, "studio.trace.char", "Char")).strong());
                    ui.label(RichText::new(tid(l, "studio.trace.action", "Action")).strong());
                    ui.end_row();
                    for s in &t.steps {
                        ui.monospace(s.step.to_string());
                        ui.monospace(s.pos.to_string());
                        let ch_disp = match s.current_char.as_deref() {
                            Some("\n") => "\\n".to_string(),
                            Some("\r") => "\\r".to_string(),
                            Some("\t") => "\\t".to_string(),
                            Some(" ") => "<space>".to_string(),
                            Some(c) => c.to_string(),
                            None => "<EOF>".to_string(),
                        };
                        ui.monospace(ch_disp);
                        let (fg, bg) = match s.action.as_str() {
                            "match_start" => (pal.ok, pal.ok_bg),
                            "consume" => (pal.accent, pal.accent_bg),
                            "match_end" => (pal.warn, pal.warn_bg),
                            _ => (pal.text_muted, pal.surface_alt),
                        };
                        pill_badge(ui, &s.action, fg, bg);
                        ui.end_row();
                    }
                });
        });
}

/// Workbench 2: Live Find & Replace + 6-Language Code Export + SQLite Saved Sessions.
pub fn render_replace_export(app: &mut RegexCraftApp, ui: &mut egui::Ui) {
    let pal = palette(app.dark_mode);
    let l = app.locale;
    app.sync_live_analysis();

    render_pattern_bar(app, ui, &pal);
    ui.add_space(6.0);

    // Card 1: Live Find & Replace
    card_frame(&pal).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(tid(l, "replace.title", "Find & Replace Preview"))
                    .strong()
                    .size(15.0),
            );
            ui.checkbox(&mut app.replace_all, tid(l, "replace.all", "Replace all"));
            if let Some(rep) = &app.live_replace {
                pill_badge(
                    ui,
                    &format!("{}x", rep.replacements_made),
                    pal.ok,
                    pal.ok_bg,
                );
                if ui
                    .button(tid(l, "replace.copy_output", "Copy replaced output"))
                    .clicked()
                {
                    ui.ctx().copy_text(rep.output.clone());
                    app.status_line = "Replaced output copied to clipboard".to_string();
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(tid(l, "replace.label", "Replacement:"));
            ui.add(
                egui::TextEdit::singleline(&mut app.replacement)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY)
                    .hint_text("Use $0 (full match), $1..$N, or ${name} for named groups"),
            );
        });
        ui.add_space(4.0);
        if let Some(rep) = &app.live_replace {
            let mut preview = rep.output.clone();
            egui::ScrollArea::vertical()
                .id_salt("replace_preview_scroll")
                .max_height(140.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut preview)
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                });
        }
    });

    ui.add_space(6.0);

    // Card 2: Multi-Language Code Export
    card_frame(&pal).show(ui, |ui| {
        let code = generate_code_snippet(&app.pattern, app.flags, app.code_lang);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(tid(l, "replace.export_title", "Export Code Snippet"))
                    .strong()
                    .size(15.0),
            );
            for lang in CodeLang::ALL {
                let selected = app.code_lang == lang;
                let btn = egui::Button::new(RichText::new(lang.label()).color(if selected {
                    pal.accent
                } else {
                    pal.text
                }))
                .fill(if selected {
                    pal.accent_bg
                } else {
                    pal.surface_alt
                });
                if ui.add(btn).clicked() {
                    app.code_lang = lang;
                }
            }
            if ui
                .button(tid(l, "replace.copy_code", "Copy code"))
                .clicked()
            {
                ui.ctx().copy_text(code.clone());
                app.status_line = format!("Copied {} snippet", app.code_lang.label());
            }
        });
        ui.add_space(4.0);
        let mut code_buf = code;
        ui.add(
            egui::TextEdit::multiline(&mut code_buf)
                .font(egui::TextStyle::Monospace)
                .desired_rows(6)
                .desired_width(f32::INFINITY)
                .interactive(false),
        );
    });

    ui.add_space(6.0);

    // Card 3: Interactive Saved Sessions (SQLite)
    card_frame(&pal).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(tid(l, "replace.saves_title", "Saved Sessions (SQLite)"))
                    .strong()
                    .size(15.0),
            );
            ui.label(tid(l, "replace.session_name", "Name:"));
            ui.text_edit_singleline(&mut app.session_name);
            if ui
                .button(tid(l, "replace.save_current", "Save current"))
                .clicked()
            {
                app.run(Command::SaveSession {
                    name: app.session_name.clone(),
                    pattern: app.pattern.clone(),
                    haystack: app.haystack.clone(),
                });
                app.refresh_saved_sessions();
            }
            if ui.button(tid(l, "ui.common.refresh", "Refresh")).clicked() {
                app.refresh_saved_sessions();
            }
        });
        ui.add_space(4.0);
        if app.saved_sessions.is_empty() {
            ui.label(
                RichText::new(
                    "No saved sessions yet. Give your pattern a name and click Save current.",
                )
                .color(pal.text_muted),
            );
        } else {
            let sessions = app.saved_sessions.clone();
            for s in sessions {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tid(l, "ui.common.load", "Load")).clicked() {
                        app.pattern = s.pattern.clone();
                        app.haystack = s.haystack.clone();
                        app.session_name = s.name.clone();
                        app.status_line = format!("Loaded session '{}'", s.name);
                        app.goto(Page::Tracer, 0);
                    }
                    ui.label(RichText::new(&s.name).strong());
                    ui.monospace(&s.pattern);
                });
            }
        }
    });
}

/// Workbench 3: Visual Backtrack / ReDoS Lab with timing bar chart.
pub fn render_backtrack_lab(app: &mut RegexCraftApp, ui: &mut egui::Ui) {
    let pal = palette(app.dark_mode);
    app.sync_live_analysis();

    render_pattern_bar(app, ui, &pal);
    ui.add_space(6.0);

    let Some(r) = app.backtrack.clone() else {
        ui.label(
            RichText::new("Enter a valid pattern to analyze backtracking risk.")
                .color(pal.text_muted),
        );
        return;
    };

    let l = app.locale;
    let (fg, bg) = risk_colors(&pal, &r.risk);
    card_frame(&pal).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(tid(l, "backtrack.verdict", "ReDoS Risk Verdict"))
                    .strong()
                    .size(16.0),
            );
            pill_badge(ui, &r.risk.to_uppercase(), fg, bg);
            ui.label(
                RichText::new(format!(
                    "growth ratio: {:.2}x | probe steps: {}",
                    r.growth_ratio, r.probe_steps
                ))
                .color(pal.text_muted),
            );
        });
        ui.add_space(6.0);
        ui.label(&r.verdict);
        ui.add_space(6.0);
        ui.label(RichText::new(tid(l, "backtrack.findings", "Diagnostic findings:")).strong());
        for reason in &r.reasons {
            ui.label(format!("  * {reason}"));
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(tid(l, "backtrack.evil_input", "Generated evil input:")).strong(),
            );
            ui.monospace(&r.evil_input);
            if ui
                .button(tid(l, "backtrack.test_studio", "Test in Live Studio"))
                .clicked()
            {
                app.haystack = r.evil_input.clone();
                app.goto(Page::Tracer, 0);
            }
        });
    });

    ui.add_space(6.0);

    // Visual horizontal timing bar chart
    card_frame(&pal).show(ui, |ui| {
        ui.label(
            RichText::new(tid(
                l,
                "backtrack.probe_title",
                "Capped Evil-Input Timing Probe (Rust linear-time reference)",
            ))
            .strong(),
        );
        ui.label(
            RichText::new(
                "Note: Rust's regex-automata guarantees linear time; the AST risk verdict above warns about PCRE / JS / Python engines.",
            )
            .color(pal.text_muted)
            .size(12.0),
        );
        ui.add_space(6.0);
        let max_us = r.probes.iter().map(|p| p.micros).max().unwrap_or(1).max(1);
        for p in &r.probes {
            ui.horizontal(|ui| {
                ui.monospace(format!("len={:>2} ({:>2}B)", p.pump_len, p.haystack_len));
                let frac = (p.micros as f32 / max_us as f32).clamp(0.05, 1.0);
                let bar_w = 240.0 * frac;
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(bar_w, 14.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 3.0, fg);
                ui.monospace(format!("{} us", p.micros));
            });
        }
    });
}

/// Workbench 4: CyberChef-style Byte Pipeline with clickable step chips.
pub fn render_byte_pipeline(app: &mut RegexCraftApp, ui: &mut egui::Ui) {
    let pal = palette(app.dark_mode);
    let l = app.locale;

    card_frame(&pal).show(ui, |ui| {
        ui.label(
            RichText::new(tid(
                l,
                "pipeline.title",
                "Byte Pipeline (CyberChef-style Transform Chain)",
            ))
            .strong()
            .size(15.0),
        );
        ui.label(
            RichText::new("Click any step chip below to append it to the pipeline, then run or send the output directly to the Regex Haystack.")
                .color(pal.text_muted)
                .size(12.0),
        );
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            for step in supported_pipeline_steps() {
                if ui.small_button(format!("+ {step}")).clicked() {
                    if app.pipeline_steps.trim().is_empty() {
                        app.pipeline_steps = (*step).to_string();
                    } else {
                        app.pipeline_steps.push_str(", ");
                        app.pipeline_steps.push_str(step);
                    }
                    app.run_pipeline();
                }
            }
        });
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label(tid(l, "pipeline.steps", "Steps:"));
            let resp = ui.add(
                egui::TextEdit::singleline(&mut app.pipeline_steps)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY),
            );
            if resp.changed() {
                app.run_pipeline();
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button(tid(l, "pipeline.run", "Run pipeline")).clicked() {
                app.run_pipeline();
            }
            if ui
                .button(tid(l, "pipeline.clear_steps", "Clear steps"))
                .clicked()
            {
                app.pipeline_steps.clear();
                app.pipeline = None;
            }
            if let Some(p) = app.pipeline.clone() {
                if ui
                    .button(tid(l, "pipeline.swap", "Swap output -> input"))
                    .clicked()
                {
                    app.pipeline_input = p.output.clone();
                    app.run_pipeline();
                }
                if ui
                    .button(tid(l, "pipeline.copy_output", "Copy output"))
                    .clicked()
                {
                    ui.ctx().copy_text(p.output.clone());
                    app.status_line = "Pipeline output copied".to_string();
                }
                if ui
                    .button(tid(
                        l,
                        "pipeline.send_haystack",
                        "Send output to Regex Haystack",
                    ))
                    .clicked()
                {
                    app.haystack = p.output;
                    app.goto(Page::Tracer, 0);
                }
            }
        });
    });

    ui.add_space(6.0);

    ui.columns(2, |cols| {
        card_frame(&pal).show(&mut cols[0], |ui| {
            ui.label(RichText::new(tid(l, "pipeline.input", "Input (multiline)")).strong());
            let resp = ui.add(
                egui::TextEdit::multiline(&mut app.pipeline_input)
                    .font(egui::TextStyle::Monospace)
                    .desired_rows(8)
                    .desired_width(f32::INFINITY),
            );
            if resp.changed() {
                app.run_pipeline();
            }
        });

        card_frame(&pal).show(&mut cols[1], |ui| {
            ui.label(RichText::new(tid(l, "pipeline.output", "Final Output")).strong());
            let mut out_text = app
                .pipeline
                .as_ref()
                .map(|p| p.output.clone())
                .unwrap_or_default();
            ui.add(
                egui::TextEdit::multiline(&mut out_text)
                    .font(egui::TextStyle::Monospace)
                    .desired_rows(8)
                    .desired_width(f32::INFINITY)
                    .interactive(false),
            );
        });
    });

    if let Some(p) = &app.pipeline {
        ui.add_space(6.0);
        card_frame(&pal).show(ui, |ui| {
            ui.label(
                RichText::new(tid(
                    l,
                    "pipeline.intermediate",
                    "Step-by-Step Intermediate Results",
                ))
                .strong(),
            );
            for (idx, (step, mid)) in p
                .steps_applied
                .iter()
                .zip(p.intermediate.iter())
                .enumerate()
            {
                ui.horizontal_wrapped(|ui| {
                    pill_badge(
                        ui,
                        &format!("{}. {step}", idx + 1),
                        pal.accent,
                        pal.accent_bg,
                    );
                    let preview: String = mid.chars().take(120).collect();
                    ui.monospace(preview);
                });
            }
        });
    }
}

/// Workbench 5: Two-column Test Generator (Must Match vs Must Fail).
pub fn render_testgen_lab(app: &mut RegexCraftApp, ui: &mut egui::Ui) {
    let pal = palette(app.dark_mode);
    let l = app.locale;
    app.sync_live_analysis();

    render_pattern_bar(app, ui, &pal);
    ui.add_space(6.0);

    card_frame(&pal).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(tid(l, "testgen.title", "Test-Case Generator"))
                    .strong()
                    .size(15.0),
            );
            ui.label(tid(l, "testgen.count", "Count:"));
            ui.add(egui::DragValue::new(&mut app.gen_count).range(1..=32));
            ui.label(tid(l, "testgen.seed", "Seed:"));
            ui.add(egui::DragValue::new(&mut app.gen_seed));
            if ui.button(tid(l, "testgen.generate", "Generate")).clicked() {
                app.run_gen_tests();
            }
            if let Some(g) = app.gen_tests.clone() {
                if ui
                    .button(tid(l, "testgen.send_haystack", "Send all to Haystack"))
                    .clicked()
                {
                    let mut lines = g.matching.clone();
                    lines.extend(g.near_miss.clone());
                    app.haystack = lines.join("\n");
                    app.goto(Page::Tracer, 0);
                }
                if ui
                    .button(tid(l, "testgen.copy_json", "Copy JSON"))
                    .clicked()
                {
                    if let Ok(js) = serde_json::to_string_pretty(&g) {
                        ui.ctx().copy_text(js);
                        app.status_line = "Test fixtures copied as JSON".to_string();
                    }
                }
            }
        });
    });

    ui.add_space(6.0);

    if let Some(g) = &app.gen_tests {
        ui.columns(2, |cols| {
            card_frame(&pal).show(&mut cols[0], |ui| {
                ui.horizontal(|ui| {
                    pill_badge(
                        ui,
                        tid(l, "testgen.must_match", "MUST MATCH"),
                        pal.ok,
                        pal.ok_bg,
                    );
                    ui.label(
                        RichText::new(format!("({})", g.matching.len())).color(pal.text_muted),
                    );
                });
                ui.add_space(4.0);
                for s in &g.matching {
                    ui.monospace(s);
                }
            });

            card_frame(&pal).show(&mut cols[1], |ui| {
                ui.horizontal(|ui| {
                    pill_badge(
                        ui,
                        tid(l, "testgen.near_miss", "NEAR-MISS (MUST FAIL)"),
                        pal.err,
                        pal.err_bg,
                    );
                    ui.label(
                        RichText::new(format!("({})", g.near_miss.len())).color(pal.text_muted),
                    );
                });
                ui.add_space(4.0);
                for s in &g.near_miss {
                    ui.monospace(s);
                }
            });
        });
    } else {
        ui.label(
            RichText::new(
                "Click Generate to create verified matching strings and near-miss failure cases.",
            )
            .color(pal.text_muted),
        );
    }
}
