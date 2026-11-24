//! Interactive 6-tab Help & User Guide for RegexCraft (`eframe` / `egui` 0.37).
//!
//! Each tab renders dedicated, plain-English documentation with real egui
//! typography, quick-reference tables, and one-click "Try example" actions
//! that load patterns/pipelines directly into the active workbench.

use crate::app::{HelpTab, Page, RegexCraftApp};
use eframe::egui::{self, Color32, RichText};
use regexcraft_core::APP_VERSION;

struct HelpColors {
    accent: Color32,
    muted: Color32,
    card_bg: Color32,
    border: Color32,
}

fn colors(dark_mode: bool) -> HelpColors {
    if dark_mode {
        HelpColors {
            accent: Color32::from_rgb(96, 165, 250),
            muted: Color32::from_rgb(148, 163, 184),
            card_bg: Color32::from_rgb(30, 41, 59),
            border: Color32::from_rgb(51, 65, 85),
        }
    } else {
        HelpColors {
            accent: Color32::from_rgb(29, 78, 216),
            muted: Color32::from_rgb(71, 85, 105),
            card_bg: Color32::from_rgb(241, 245, 249),
            border: Color32::from_rgb(203, 213, 225),
        }
    }
}

fn card(ui: &mut egui::Ui, c: &HelpColors, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(c.card_bg)
        .stroke(egui::Stroke::new(1.0, c.border))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width().min(760.0));
            add_contents(ui);
        });
    ui.add_space(8.0);
}

pub fn render_help_page(app: &mut RegexCraftApp, ui: &mut egui::Ui) {
    let c = colors(app.dark_mode);

    ui.heading("RegexCraft User Guide");
    ui.label(
        RichText::new("Plain-English guide to every tool in RegexCraft, with one-click examples.")
            .color(c.muted),
    );
    ui.add_space(6.0);

    ui.horizontal_wrapped(|ui| {
        for (tab, label) in [
            (HelpTab::GetStarted, "1. What Is This?"),
            (HelpTab::TracerGroups, "2. Tracer & Groups"),
            (HelpTab::BacktrackPipeline, "3. Backtrack & Pipeline"),
            (HelpTab::TestGenCli, "4. Test-Gen & Recipes"),
            (HelpTab::CliMcp, "5. LLM, CLI & MCP"),
            (HelpTab::TechnicalInfo, "6. Shortcuts & Info"),
        ] {
            if ui.selectable_label(app.help_tab == tab, label).clicked() {
                app.help_tab = tab;
            }
        }
    });
    ui.separator();
    ui.add_space(4.0);

    match app.help_tab {
        HelpTab::GetStarted => render_get_started(app, ui, &c),
        HelpTab::TracerGroups => render_tracer_groups(app, ui, &c),
        HelpTab::BacktrackPipeline => render_backtrack_pipeline(app, ui, &c),
        HelpTab::TestGenCli => render_testgen_recipes(app, ui, &c),
        HelpTab::CliMcp => render_llm_cli_mcp(app, ui, &c),
        HelpTab::TechnicalInfo => render_technical_info(ui, &c),
    }
}

fn render_get_started(app: &mut RegexCraftApp, ui: &mut egui::Ui, c: &HelpColors) {
    card(ui, c, |ui| {
        ui.label(
            RichText::new("What is RegexCraft?")
                .strong()
                .color(c.accent),
        );
        ui.label(
            "RegexCraft is an offline desktop workshop for building, testing, and debugging \
             regular expressions (text search patterns) without pasting private logs or data \
             into a website. It also includes a CyberChef-style Byte Pipeline for decoding \
             base64, hex, gzip, URLs, and JSON.",
        );
    });

    card(ui, c, |ui| {
        ui.label(
            RichText::new("Plain-English Glossary")
                .strong()
                .color(c.accent),
        );
        egui::Grid::new("help_glossary_grid")
            .num_columns(2)
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
                for (term, meaning) in [
                    (
                        "Pattern (Regex)",
                        "The search rule you write, e.g. (\\w+)@(\\w+)\\.(\\w+) to match an email address.",
                    ),
                    (
                        "Haystack",
                        "The sample text you are searching inside (like finding a needle in a haystack).",
                    ),
                    (
                        "Capture Group",
                        "Anything inside parentheses (...) in your pattern. Lets you pull out sub-parts like username and domain.",
                    ),
                    (
                        "Backtracking / ReDoS",
                        "When a badly written pattern retries millions of combinations on non-matching text and freezes your app.",
                    ),
                    (
                        "Byte Pipeline",
                        "A chain of text/byte transforms (e.g. base64-decode -> gzip-decompress -> json-pretty) to unwrap encoded data.",
                    ),
                ] {
                    ui.label(RichText::new(term).strong());
                    ui.label(meaning);
                    ui.end_row();
                }
            });
    });

    card(ui, c, |ui| {
        ui.label(
            RichText::new("What Each Sidebar Workbench Does")
                .strong()
                .color(c.accent),
        );
        for (name, desc) in [
            ("1. Pattern Tracer", "Walks through your text character by character and shows exactly where matches start and end."),
            ("2. Groups Table", "Shows every captured (...) group (numbered or named) for the first match, plus lets you save/load named patterns."),
            ("3. Backtrack Lab", "Checks if your pattern can hang on hostile input and scores risk as low, medium, or high."),
            ("4. Byte Pipeline", "Chains base64, hex, gzip, URL, and JSON encode/decode steps in order."),
            ("5. Test Generator", "Automatically creates sample strings that match your pattern and near-miss strings that fail."),
            ("6. Assistant & Help", "Ask a local Ollama/LM Studio or cloud LLM to explain or fix your active pattern, configure LLM Setup, or read this guide."),
        ] {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(name).strong());
                ui.label(format!("-- {desc}"));
            });
        }
    });

    card(ui, c, |ui| {
        ui.label(
            RichText::new("Try It Now (One-Click Examples)")
                .strong()
                .color(c.accent),
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("Try Email Tracer").clicked() {
                app.pattern = r"(?P<user>\w+)@(?P<domain>\w+)\.(?P<tld>\w+)".to_string();
                app.haystack = "Contact alice@example.com or bob@studio.org today.".to_string();
                app.goto(Page::Tracer, 0);
            }
            if ui.button("Try Evil Backtrack Demo").clicked() {
                app.pattern = r"(a+)+$".to_string();
                app.goto(Page::Backtrack, 0);
            }
            if ui.button("Try Base64 + Gzip Pipeline").clicked() {
                app.pipeline_input = r#"{"user":"alice","ok":true}"#.to_string();
                app.pipeline_steps = "json-pretty, base64-encode".to_string();
                app.goto(Page::Pipeline, 0);
            }
            if ui.button("Open LLM Setup").clicked() {
                app.goto(Page::LlmSettings, 0);
            }
        });
    });
}

fn render_tracer_groups(app: &mut RegexCraftApp, ui: &mut egui::Ui, c: &HelpColors) {
    card(ui, c, |ui| {
        ui.label(RichText::new("1. Pattern Tracer").strong().color(c.accent));
        ui.label(
            "Enter a Pattern and a Haystack (the text to search), then click Run Trace. \
             RegexCraft reports how many matches it found, the exact byte span of the first match, \
             and a step-by-step table showing whether each character position is scanning, starting \
             a match, consuming characters, or ending a match.",
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("Tip: Use Modify -> Anchor Pattern to wrap your pattern in \\A(?:...)\\z when you want to test full-string matching.")
                .color(c.muted),
        );
    });

    card(ui, c, |ui| {
        ui.label(
            RichText::new("2. Capture-Group Table")
                .strong()
                .color(c.accent),
        );
        ui.label(
            "Parentheses (...) capture parts of a match. You can name a group with (?P<name>...) \
             so it appears with a clear label in the table alongside its byte span and extracted value.",
        );
        ui.add_space(4.0);
        ui.monospace(
            r"Pattern:  (?P<date>\d{4}-\d{2}-\d{2}) \[(?P<level>INFO|WARN|ERROR)\] (?P<msg>.+)",
        );
        ui.monospace(r"Haystack: 2026-11-24 [ERROR] connection timed out");
        ui.add_space(4.0);
        if ui.button("Load Log-Line Example in Groups Table").clicked() {
            app.pattern = r"(?P<date>\d{4}-\d{2}-\d{2}) \[(?P<level>INFO|WARN|ERROR)\] (?P<msg>.+)"
                .to_string();
            app.haystack = "2026-11-24 [ERROR] connection timed out".to_string();
            app.goto(Page::Groups, 0);
        }
    });

    card(ui, c, |ui| {
        ui.label(
            RichText::new("Saved Sessions (SQLite)")
                .strong()
                .color(c.accent),
        );
        ui.label(
            "On the Groups Table page you can name and save any pattern + haystack pair into \
             RegexCraft's local SQLite database. Saved sessions persist across restarts and can \
             also be listed or loaded from the CLI and MCP.",
        );
    });
}

fn render_backtrack_pipeline(app: &mut RegexCraftApp, ui: &mut egui::Ui, c: &HelpColors) {
    card(ui, c, |ui| {
        ui.label(
            RichText::new("3. Backtrack Lab (ReDoS Risk)")
                .strong()
                .color(c.accent),
        );
        ui.label(
            "Some regexes look harmless but explode exponentially in backtracking engines \
             (JavaScript, Python, PCRE, Java) when fed a crafted non-matching string. \
             Backtrack Lab inspects your pattern's syntax tree and runs a safe, capped timing probe.",
        );
        ui.add_space(4.0);
        egui::Grid::new("help_risk_grid")
            .num_columns(2)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                ui.label(RichText::new("high").strong());
                ui.label("Nested unbounded quantifiers like (a+)+ or (.*a){2,}. Rewrite before shipping.");
                ui.end_row();
                ui.label(RichText::new("medium").strong());
                ui.label("Overlapping alternations like (a|ab)+ or adjacent quantified atoms. Tighten branches.");
                ui.end_row();
                ui.label(RichText::new("low").strong());
                ui.label("No obvious catastrophic-backtracking structure detected.");
                ui.end_row();
            });
        ui.add_space(4.0);
        if ui.button("Test (a+)+$ in Backtrack Lab").clicked() {
            app.pattern = r"(a+)+$".to_string();
            app.goto(Page::Backtrack, 0);
        }
    });

    card(ui, c, |ui| {
        ui.label(
            RichText::new("4. Byte Pipeline (Encode / Decode Chain)")
                .strong()
                .color(c.accent),
        );
        ui.label(
            "Type comma-separated step names in the Steps box to transform text in order. \
             Useful for unwrapping base64/gzip/URL-encoded log payloads before writing a regex.",
        );
        ui.add_space(4.0);
        egui::Grid::new("help_pipeline_grid")
            .num_columns(2)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                for (step, desc) in [
                    (
                        "base64-encode / base64-decode",
                        "Standard Base64 text encoding and decoding.",
                    ),
                    (
                        "hex-encode / hex-decode",
                        "Lowercase hexadecimal byte encoding and decoding.",
                    ),
                    (
                        "gzip-compress / gzip-decompress",
                        "Gzip compression represented as Base64 so steps stay chainable.",
                    ),
                    (
                        "url-encode / url-decode",
                        "Percent-encoding for query strings and URLs.",
                    ),
                    (
                        "json-pretty / json-compact",
                        "Pretty-print or minify valid JSON text.",
                    ),
                ] {
                    ui.monospace(step);
                    ui.label(desc);
                    ui.end_row();
                }
            });
        ui.add_space(4.0);
        if ui
            .button("Try Pipeline: json-pretty -> base64-encode")
            .clicked()
        {
            app.pipeline_input = r#"{"service":"auth","status":503}"#.to_string();
            app.pipeline_steps = "json-pretty, base64-encode".to_string();
            app.goto(Page::Pipeline, 0);
        }
    });
}

fn render_testgen_recipes(app: &mut RegexCraftApp, ui: &mut egui::Ui, c: &HelpColors) {
    card(ui, c, |ui| {
        ui.label(RichText::new("5. Test Generator").strong().color(c.accent));
        ui.label(
            "Give Test Generator a pattern, a Count (1-32), and a Seed number. It walks the \
             compiled pattern to produce strings guaranteed to match, plus mutated near-miss \
             strings guaranteed NOT to match. Same seed = reproducible test fixtures.",
        );
    });

    card(ui, c, |ui| {
        ui.label(
            RichText::new("Ready-to-Use Regex Recipes")
                .strong()
                .color(c.accent),
        );
        let recipes = [
            (
                "Email address",
                r"(?P<user>[A-Za-z0-9._%+-]+)@(?P<host>[A-Za-z0-9.-]+)\.(?P<tld>[A-Za-z]{2,})",
                "Send reports to ops.team@example.org",
            ),
            (
                "ISO-8601 Date (YYYY-MM-DD)",
                r"(?P<year>\d{4})-(?P<month>\d{2})-(?P<day>\d{2})",
                "Release cut on 2026-11-24 in Vienna",
            ),
            (
                "IPv4 address",
                r"\b(?:\d{1,3}\.){3}\d{1,3}\b",
                "Gateway 192.168.1.1 forwarded to 10.0.0.42",
            ),
            (
                "Hex color code",
                r"#(?P<r>[0-9a-fA-F]{2})(?P<g>[0-9a-fA-F]{2})(?P<b>[0-9a-fA-F]{2})",
                "accent: #3B82F6; background: #0F172A;",
            ),
            (
                "Key=Value pairs",
                r"(?P<key>[A-Za-z_][A-Za-z0-9_]*)=(?P<val>[^\s]+)",
                "env=prod retries=3 timeout_ms=5000",
            ),
        ];

        for (title, pat, sample) in recipes {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Load").clicked() {
                    app.pattern = pat.to_string();
                    app.haystack = sample.to_string();
                    app.goto(Page::Tracer, 0);
                }
                ui.label(RichText::new(title).strong());
                ui.monospace(pat);
            });
        }
    });
}

fn render_llm_cli_mcp(app: &mut RegexCraftApp, ui: &mut egui::Ui, c: &HelpColors) {
    card(ui, c, |ui| {
        ui.label(
            RichText::new("In-App Assistant Chat & LLM Setup")
                .strong()
                .color(c.accent),
        );
        ui.label(
            "Assistant Chat sends your active pattern and haystack as context to whatever local \
             (Ollama, LM Studio) or cloud (OpenAI, Anthropic, DeepSeek, Meta, OpenRouter, Custom) \
             model you pick in LLM Setup. Settings are shared fleet-wide in ~/.craft/ai_config.json.",
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button("Open LLM Setup").clicked() {
                app.goto(Page::LlmSettings, 0);
            }
            if ui.button("Open Assistant Chat").clicked() {
                app.goto(Page::Chat, 0);
            }
        });
    });

    card(ui, c, |ui| {
        ui.label(
            RichText::new("CLI Quick Reference (regexcraft-mcp)")
                .strong()
                .color(c.accent),
        );
        for cmd in [
            r#"regexcraft-mcp status"#,
            r#"regexcraft-mcp trace --pattern "(\w+)@(\w+)" --haystack "mail alice@example""#,
            r#"regexcraft-mcp extract --pattern "(?P<user>\w+)@(?P<host>\w+)" --haystack "alice@example""#,
            r#"regexcraft-mcp backtrack --pattern "(a+)+$""#,
            r#"regexcraft-mcp pipeline --input "hello" --steps "base64-encode, gzip-compress""#,
            r#"regexcraft-mcp gen-tests --pattern "[a-z]+@[a-z]+" --count 5 --seed 42"#,
            r#"regexcraft-mcp llm status"#,
            r#"regexcraft-mcp llm list --provider ollama"#,
            r#"regexcraft-mcp llm use --provider ollama --model gemma4:12b"#,
            r#"regexcraft-mcp llm test"#,
        ] {
            ui.monospace(cmd);
        }
    });

    card(ui, c, |ui| {
        ui.label(
            RichText::new("MCP Server (16 Tools over stdio)")
                .strong()
                .color(c.accent),
        );
        ui.label("Launch with `regexcraft-mcp --mcp` or `.\\start.ps1 -Mcp` to use RegexCraft directly from Antigravity, Claude, or Cursor:");
        ui.add_space(4.0);
        ui.monospace(
            "Regex tools (10): regex_status, regex_summary, trace_regex, extract_groups, \
             check_backtracking, run_pipeline, gen_tests, save_session, list_saves, load_save",
        );
        ui.monospace(
            "LLM tools (6):    regexcraft_llm_status, regexcraft_llm_list_models, \
             regexcraft_llm_select, regexcraft_llm_set_key, regexcraft_llm_evict, regexcraft_llm_test",
        );
    });
}

fn render_technical_info(ui: &mut egui::Ui, c: &HelpColors) {
    card(ui, c, |ui| {
        ui.label(RichText::new("Keyboard Shortcuts").strong().color(c.accent));
        egui::Grid::new("help_shortcuts_grid")
            .num_columns(2)
            .spacing([16.0, 4.0])
            .show(ui, |ui| {
                for (key, action) in [
                    ("Ctrl + K", "Open or close Command Palette"),
                    ("F1", "Jump to this User Guide"),
                    ("Ctrl + Mouse Wheel", "Zoom UI in or out (75% to 175%)"),
                    ("Enter (in Chat)", "Send message to configured LLM"),
                ] {
                    ui.monospace(key);
                    ui.label(action);
                    ui.end_row();
                }
            });
    });

    card(ui, c, |ui| {
        ui.label(
            RichText::new("Files, Storage & Version")
                .strong()
                .color(c.accent),
        );
        egui::Grid::new("help_info_grid")
            .num_columns(2)
            .spacing([16.0, 4.0])
            .show(ui, |ui| {
                for (k, v) in [
                    ("Version", APP_VERSION),
                    ("License", "MIT OR Apache-2.0"),
                    ("Author", "Sandra Schipal (sandraschi)"),
                    (
                        "Sessions DB",
                        "%LOCALAPPDATA%\\regexcraft\\regexcraft.db (override with --db)",
                    ),
                    (
                        "LLM Config",
                        "~/.craft/ai_config.json (shared across Craft apps)",
                    ),
                    (
                        "Regex Engine",
                        "regex-automata 0.4 + regex-syntax 0.8 (linear-time Rust engine)",
                    ),
                    ("UI Framework", "eframe / egui 0.37 (native GPU rendering)"),
                ] {
                    ui.label(RichText::new(k).strong());
                    ui.monospace(v);
                    ui.end_row();
                }
            });
    });
}
