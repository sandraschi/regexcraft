//! RegexCraft L3 Native Desktop Studio (`eframe` / `egui` 0.37).

use crate::llm_settings::LlmSettingsState;
use crate::subapps;
use eframe::egui::{self, Color32, RichText};
use regexcraft_core::craft_ai_core::CraftAiConfig;
use regexcraft_core::{
    complete_live, default_db_path, supported_pipeline_steps, BacktrackReport, Command,
    GenTestsResult, GroupTable, PipelineResult, RegexEngine, TraceResult, APP_VERSION,
};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

const HELP_MD: &str = include_str!("../../../HELP.md");
const ATTRIBUTION_MD: &str = include_str!("../../../ATTRIBUTION.md");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppLocale {
    En,
    De,
}

impl AppLocale {
    pub fn label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::De => "Deutsch",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Tracer,
    Groups,
    Backtrack,
    Pipeline,
    TestGen,
    Chat,
    LlmSettings,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpTab {
    GetStarted,
    TracerGroups,
    BacktrackPipeline,
    TestGenCli,
    CliMcp,
    TechnicalInfo,
}

pub struct RegexCraftApp {
    pub engine: RegexEngine,
    pub db_path: PathBuf,
    pub page: Page,
    pub subpage: usize,
    pub locale: AppLocale,
    pub dark_mode: bool,
    pub zoom_factor: f32,
    pub status_line: String,
    // Shared pattern / haystack inputs
    pub pattern: String,
    pub haystack: String,
    // Workbench results
    pub trace: Option<TraceResult>,
    pub groups: Option<GroupTable>,
    pub backtrack: Option<BacktrackReport>,
    pub pipeline_input: String,
    pub pipeline_steps: String,
    pub pipeline: Option<PipelineResult>,
    pub gen_count: usize,
    pub gen_seed: u64,
    pub gen_tests: Option<GenTestsResult>,
    // Sessions
    pub session_name: String,
    pub saves_line: String,
    // Assistant & modals
    pub chat_input: String,
    pub chat_history: Vec<(String, String)>,
    pub chat_busy: bool,
    pub chat_error: Option<String>,
    chat_rx: Option<Receiver<Result<(String, u128), String>>>,
    pub llm_settings: LlmSettingsState,
    pub help_tab: HelpTab,
    pub show_palette: bool,
    pub palette_query: String,
    pub show_shortcuts: bool,
    pub show_licenses: bool,
    pub show_about: bool,
}

impl Default for RegexCraftApp {
    fn default() -> Self {
        Self::with_db_path(default_db_path())
    }
}

impl RegexCraftApp {
    pub fn with_db_path(db_path: PathBuf) -> Self {
        let engine = RegexEngine::open_or_seed(&db_path).unwrap_or_default();
        let pattern = engine.active_pattern.clone();
        let haystack = engine.active_haystack.clone();
        Self {
            engine,
            db_path,
            page: Page::Tracer,
            subpage: 0,
            locale: AppLocale::En,
            dark_mode: true,
            zoom_factor: 1.0,
            status_line: format!("RegexCraft v{APP_VERSION} ready -- pattern loaded"),
            pattern,
            haystack,
            trace: None,
            groups: None,
            backtrack: None,
            pipeline_input: "hello pipeline".to_string(),
            pipeline_steps: "base64-encode, gzip-compress".to_string(),
            pipeline: None,
            gen_count: 5,
            gen_seed: 42,
            gen_tests: None,
            session_name: "welcome-mail".to_string(),
            saves_line: String::new(),
            chat_input: String::new(),
            chat_history: Vec::new(),
            chat_busy: false,
            chat_error: None,
            chat_rx: None,
            llm_settings: LlmSettingsState::default(),
            help_tab: HelpTab::GetStarted,
            show_palette: false,
            palette_query: String::new(),
            show_shortcuts: false,
            show_licenses: false,
            show_about: false,
        }
    }

    pub fn goto(&mut self, page: Page, sub: usize) {
        self.page = page;
        self.subpage = sub;
    }

    fn persist(&mut self) {
        let _ = self.engine.save_db(&self.db_path);
    }

    fn run(&mut self, cmd: Command) {
        match cmd.dispatch(&mut self.engine, &self.db_path) {
            Ok(_) => {
                self.persist();
                self.status_line = format!("{} ok", cmd.name());
            }
            Err(e) => {
                self.status_line = format!("error: {e}");
            }
        }
    }

    fn apply_theme(&self, ctx: &egui::Context) {
        let theme = if self.dark_mode {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        ctx.set_theme(theme);
        let mut style = (*ctx.style_of(theme)).clone();
        if self.dark_mode {
            style.visuals.override_text_color = Some(Color32::from_rgb(241, 245, 249));
            style.visuals.panel_fill = Color32::from_rgb(15, 23, 42);
        } else {
            style.visuals.override_text_color = Some(Color32::from_rgb(15, 23, 42));
            style.visuals.panel_fill = Color32::from_rgb(248, 250, 252);
        }
        ctx.set_style_of(theme, style);
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let zoom_delta = ctx.input(|i| {
            if i.modifiers.ctrl {
                i.smooth_scroll_delta.y
            } else {
                0.0
            }
        });
        if zoom_delta.abs() > 0.1 {
            let step = if zoom_delta > 0.0 { 0.1 } else { -0.1 };
            self.zoom_factor = (self.zoom_factor + step).clamp(0.75, 1.75);
            ctx.set_zoom_factor(self.zoom_factor);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.goto(Page::Help, 0);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::K)) {
            self.show_palette = !self.show_palette;
        }
    }

    pub fn render_menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("Save Sessions to SQLite").clicked() {
                    self.persist();
                    self.status_line = format!("Saved to {}", self.db_path.display());
                    ui.close();
                }
                if ui.button("Reset Demo Pattern").clicked() {
                    self.pattern = regexcraft_core::DEFAULT_PATTERN.to_string();
                    self.haystack = regexcraft_core::DEFAULT_HAYSTACK.to_string();
                    self.run(Command::TraceRegex {
                        pattern: self.pattern.clone(),
                        haystack: self.haystack.clone(),
                        max_steps: 512,
                    });
                    ui.close();
                }
            });
            ui.menu_button("Edit", |ui| {
                if ui.button("Clear Results").clicked() {
                    self.trace = None;
                    self.groups = None;
                    self.backtrack = None;
                    self.pipeline = None;
                    self.gen_tests = None;
                    ui.close();
                }
                ui.separator();
                if ui.button("LLM Setup...").clicked() {
                    self.goto(Page::LlmSettings, 0);
                    ui.close();
                }
            });
            ui.menu_button("View", |ui| {
                if ui
                    .button(if self.dark_mode { "Light" } else { "Dark" })
                    .clicked()
                {
                    self.dark_mode = !self.dark_mode;
                    ui.close();
                }
                if ui.button("English").clicked() {
                    self.locale = AppLocale::En;
                    ui.close();
                }
                if ui.button("Deutsch").clicked() {
                    self.locale = AppLocale::De;
                    ui.close();
                }
            });
            ui.menu_button("Insert", |ui| {
                if ui.button("Insert Email Snippet").clicked() {
                    self.pattern = r"(\w+)@(\w+)\.(\w+)".to_string();
                    ui.close();
                }
                if ui.button("Insert Evil Demo (a+)+$").clicked() {
                    self.pattern = r"(a+)+$".to_string();
                    ui.close();
                }
            });
            ui.menu_button("Modify", |ui| {
                if ui.button("Anchor Pattern").clicked() {
                    if !self.pattern.starts_with("\\A") {
                        self.pattern = format!("\\A(?:{})\\z", self.pattern);
                    }
                    ui.close();
                }
            });
            ui.menu_button("Commands", |ui| {
                if ui.button("Trace Pattern").clicked() {
                    self.run_trace();
                    ui.close();
                }
                if ui.button("Check Backtracking").clicked() {
                    self.run_backtrack();
                    ui.close();
                }
                if ui.button("Run Pipeline").clicked() {
                    self.run_pipeline();
                    ui.close();
                }
            });
            ui.menu_button("Window", |ui| {
                for (idx, page) in [
                    Page::Tracer,
                    Page::Groups,
                    Page::Backtrack,
                    Page::Pipeline,
                    Page::TestGen,
                ]
                .iter()
                .enumerate()
                {
                    if ui.button(format!("Workbench {}", idx + 1)).clicked() {
                        self.goto(*page, 0);
                        ui.close();
                    }
                }
                ui.separator();
                if ui.button("Assistant Chat").clicked() {
                    self.goto(Page::Chat, 0);
                    ui.close();
                }
                if ui.button("LLM Setup").clicked() {
                    self.goto(Page::LlmSettings, 0);
                    ui.close();
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("Command Palette").clicked() {
                    self.show_palette = true;
                    ui.close();
                }
                if ui.button("Keyboard Shortcuts").clicked() {
                    self.show_shortcuts = true;
                    ui.close();
                }
                if ui.button("Licenses").clicked() {
                    self.show_licenses = true;
                    ui.close();
                }
                if ui.button("About").clicked() {
                    self.show_about = true;
                    ui.close();
                }
            });
        });
    }

    fn run_trace(&mut self) {
        let cmd = Command::TraceRegex {
            pattern: self.pattern.clone(),
            haystack: self.haystack.clone(),
            max_steps: 512,
        };
        match cmd.dispatch(&mut self.engine, &self.db_path) {
            Ok(v) => {
                self.persist();
                self.trace = serde_json::from_value(v).ok();
                self.status_line = "trace ok".to_string();
            }
            Err(e) => self.status_line = format!("error: {e}"),
        }
    }

    fn run_groups(&mut self) {
        let cmd = Command::ExtractGroups {
            pattern: self.pattern.clone(),
            haystack: self.haystack.clone(),
        };
        match cmd.dispatch(&mut self.engine, &self.db_path) {
            Ok(v) => {
                self.persist();
                self.groups = serde_json::from_value(v).ok();
                self.status_line = "extract ok".to_string();
            }
            Err(e) => self.status_line = format!("error: {e}"),
        }
    }

    fn run_backtrack(&mut self) {
        let cmd = Command::CheckBacktrack {
            pattern: self.pattern.clone(),
        };
        match cmd.dispatch(&mut self.engine, &self.db_path) {
            Ok(v) => {
                self.persist();
                self.backtrack = serde_json::from_value(v).ok();
                self.status_line = "backtrack ok".to_string();
            }
            Err(e) => self.status_line = format!("error: {e}"),
        }
    }

    fn run_pipeline(&mut self) {
        let cmd = Command::RunPipeline {
            input: self.pipeline_input.clone(),
            steps: self.pipeline_steps.clone(),
        };
        match cmd.dispatch(&mut self.engine, &self.db_path) {
            Ok(v) => {
                self.persist();
                self.pipeline = serde_json::from_value(v).ok();
                self.status_line = "pipeline ok".to_string();
            }
            Err(e) => self.status_line = format!("error: {e}"),
        }
    }

    fn run_gen_tests(&mut self) {
        let cmd = Command::GenTests {
            pattern: self.pattern.clone(),
            count: self.gen_count,
            seed: self.gen_seed,
        };
        match cmd.dispatch(&mut self.engine, &self.db_path) {
            Ok(v) => {
                self.persist();
                self.gen_tests = serde_json::from_value(v).ok();
                self.status_line = "gen-tests ok".to_string();
            }
            Err(e) => self.status_line = format!("error: {e}"),
        }
    }

    fn pattern_haystack_editor(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Pattern:");
            ui.text_edit_singleline(&mut self.pattern);
        });
        ui.horizontal(|ui| {
            ui.label("Haystack:");
            ui.text_edit_singleline(&mut self.haystack);
        });
    }

    fn render_tracer(&mut self, ui: &mut egui::Ui) {
        ui.heading("Pattern Tracer");
        self.pattern_haystack_editor(ui);
        if ui.button("Trace execution").clicked() {
            self.run_trace();
        }
        if let Some(t) = self.trace.clone() {
            ui.label(format!(
                "matches: {} first: {:?} steps: {}{}",
                t.match_count,
                t.matched_text,
                t.step_count,
                if t.truncated { " (truncated)" } else { "" }
            ));
            egui::ScrollArea::vertical()
                .max_height(320.0)
                .show(ui, |ui| {
                    egui::Grid::new("trace_grid").striped(true).show(ui, |ui| {
                        ui.label("step");
                        ui.label("pos");
                        ui.label("char");
                        ui.label("action");
                        ui.label("in match");
                        ui.end_row();
                        for s in &t.steps {
                            ui.label(s.step.to_string());
                            ui.label(s.pos.to_string());
                            ui.label(s.current_char.clone().unwrap_or_default());
                            ui.label(&s.action);
                            ui.label(if s.in_match { "yes" } else { "no" });
                            ui.end_row();
                        }
                    });
                });
        }
    }

    fn render_groups(&mut self, ui: &mut egui::Ui) {
        ui.heading("Capture-Group Table");
        self.pattern_haystack_editor(ui);
        ui.horizontal(|ui| {
            if ui.button("Extract groups").clicked() {
                self.run_groups();
            }
            ui.label("Session name:");
            ui.text_edit_singleline(&mut self.session_name);
            if ui.button("Save session").clicked() {
                self.run(Command::SaveSession {
                    name: self.session_name.clone(),
                    pattern: self.pattern.clone(),
                    haystack: self.haystack.clone(),
                });
            }
            if ui.button("List saves").clicked() {
                match Command::ListSaves.dispatch(&mut self.engine, &self.db_path) {
                    Ok(v) => self.saves_line = v.to_string(),
                    Err(e) => self.status_line = format!("error: {e}"),
                }
            }
        });
        if !self.saves_line.is_empty() {
            ui.label(&self.saves_line);
        }
        if let Some(g) = self.groups.clone() {
            ui.label(format!("matched: {} full: {:?}", g.matched, g.full_match));
            egui::Grid::new("groups_grid").striped(true).show(ui, |ui| {
                ui.label("index");
                ui.label("name");
                ui.label("span");
                ui.label("value");
                ui.end_row();
                for entry in &g.groups {
                    ui.label(entry.index.to_string());
                    ui.label(entry.name.clone().unwrap_or_default());
                    let span = match (entry.start, entry.end) {
                        (Some(s), Some(e)) => format!("{s}..{e}"),
                        _ => "-".to_string(),
                    };
                    ui.label(span);
                    ui.label(entry.value.clone().unwrap_or_default());
                    ui.end_row();
                }
            });
        }
    }

    fn render_backtrack(&mut self, ui: &mut egui::Ui) {
        ui.heading("Backtracking Lab");
        self.pattern_haystack_editor(ui);
        if ui.button("Check backtracking risk").clicked() {
            self.run_backtrack();
        }
        if let Some(r) = self.backtrack.clone() {
            ui.label(RichText::new(format!("risk: {}", r.risk)).strong());
            for reason in &r.reasons {
                ui.label(format!("- {reason}"));
            }
            ui.label(format!("evil input: {}", r.evil_input));
            ui.label(format!(
                "probe steps: {} growth ratio: {:.2}",
                r.probe_steps, r.growth_ratio
            ));
            ui.label(format!("verdict: {}", r.verdict));
        }
    }

    fn render_pipeline(&mut self, ui: &mut egui::Ui) {
        ui.heading("Byte Pipeline");
        ui.horizontal(|ui| {
            ui.label("Input:");
            ui.text_edit_singleline(&mut self.pipeline_input);
        });
        ui.horizontal(|ui| {
            ui.label("Steps:");
            ui.text_edit_singleline(&mut self.pipeline_steps);
        });
        if ui.button("Run pipeline").clicked() {
            self.run_pipeline();
        }
        ui.label(format!(
            "supported: {}",
            supported_pipeline_steps().join(", ")
        ));
        if let Some(p) = self.pipeline.clone() {
            for (step, mid) in p.steps_applied.iter().zip(p.intermediate.iter()) {
                ui.label(format!("{step} -> {mid}"));
            }
            ui.label(RichText::new(format!("output: {}", p.output)).strong());
        }
    }

    fn render_testgen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Test-Case Generator");
        self.pattern_haystack_editor(ui);
        ui.horizontal(|ui| {
            ui.label("Count:");
            ui.add(egui::DragValue::new(&mut self.gen_count).range(1..=32));
            ui.label("Seed:");
            ui.add(egui::DragValue::new(&mut self.gen_seed));
            if ui.button("Generate").clicked() {
                self.run_gen_tests();
            }
        });
        if let Some(g) = self.gen_tests.clone() {
            ui.label("Matching strings:");
            for s in &g.matching {
                ui.monospace(s);
            }
            ui.label("Near-miss strings:");
            for s in &g.near_miss {
                ui.monospace(s);
            }
        }
    }

    fn poll_chat(&mut self, ctx: &egui::Context) {
        if self.chat_busy {
            ctx.request_repaint();
        }
        let Some(rx) = self.chat_rx.as_ref() else {
            return;
        };
        if let Ok(res) = rx.try_recv() {
            self.chat_rx = None;
            self.chat_busy = false;
            match res {
                Ok((reply, ms)) => {
                    self.chat_error = None;
                    self.chat_history.push(("assistant".to_string(), reply));
                    self.status_line = format!("LLM replied in {ms} ms");
                }
                Err(e) => {
                    self.chat_error = Some(e.clone());
                    self.status_line = format!("LLM error: {e}");
                }
            }
        }
    }

    fn send_chat_message(&mut self) {
        let q = std::mem::take(&mut self.chat_input);
        let trimmed = q.trim().to_string();
        if trimmed.is_empty() || self.chat_busy {
            return;
        }
        let cfg = CraftAiConfig::load();
        if cfg.model.trim().is_empty() {
            self.chat_input = trimmed;
            self.chat_error = Some("No model selected -- pick one in LLM Setup.".to_string());
            return;
        }
        self.chat_error = None;
        self.chat_history.push(("user".to_string(), trimmed));

        let system_prompt = format!(
            "You are the RegexCraft assistant. Help the user analyze, debug, and optimize regular expressions, capture groups, backtracking risk, and byte pipelines. Be concise and accurate.\nActive pattern: {}\nActive haystack: {}",
            self.pattern, self.haystack
        );
        let history = self.chat_history.clone();
        let (tx, rx) = mpsc::channel();
        self.chat_rx = Some(rx);
        self.chat_busy = true;
        self.status_line = format!("Querying {} / {}...", cfg.provider, cfg.model);
        std::thread::spawn(move || {
            let res = complete_live(&cfg, &system_prompt, &history).map_err(|e| e.to_string());
            let _ = tx.send(res);
        });
    }

    fn render_chat(&mut self, ui: &mut egui::Ui) {
        self.poll_chat(ui.ctx());
        let cfg = CraftAiConfig::load();
        let model_label = if cfg.model.trim().is_empty() {
            "(no model selected)".to_string()
        } else {
            cfg.model.clone()
        };
        let err_color = if self.dark_mode {
            Color32::from_rgb(248, 113, 113)
        } else {
            Color32::from_rgb(185, 28, 28)
        };

        ui.horizontal(|ui| {
            ui.heading("Assistant Chat");
            if ui
                .button(format!("{} / {}", cfg.provider, model_label))
                .on_hover_text("Open LLM Setup")
                .clicked()
            {
                self.goto(Page::LlmSettings, 0);
            }
            if ui.button("Clear").clicked() {
                self.chat_history.clear();
                self.chat_error = None;
            }
        });
        ui.label(format!(
            "Active context: pattern={:?} | haystack={:?}",
            self.pattern, self.haystack
        ));
        ui.separator();

        if cfg.model.trim().is_empty() {
            ui.horizontal(|ui| {
                ui.colored_label(err_color, "No model selected in ~/.craft/ai_config.json.");
                if ui.button("Open LLM Setup").clicked() {
                    self.goto(Page::LlmSettings, 0);
                }
            });
        }

        egui::ScrollArea::vertical()
            .id_salt("regexcraft_chat_scroll")
            .max_height(360.0)
            .show(ui, |ui| {
                if self.chat_history.is_empty() {
                    ui.label("Ask about the active pattern, capture groups, backtracking risk, or byte pipeline.");
                }
                for (who, msg) in &self.chat_history {
                    let label = if who == "user" { "You" } else { "Assistant" };
                    ui.label(RichText::new(format!("{label}:")).strong());
                    ui.label(msg);
                    ui.add_space(4.0);
                }
                if self.chat_busy {
                    ui.label(RichText::new("Thinking...").italics());
                }
            });

        if let Some(err) = self.chat_error.clone() {
            ui.horizontal(|ui| {
                ui.colored_label(err_color, format!("Error: {err}"));
                if ui.button("LLM Setup").clicked() {
                    self.goto(Page::LlmSettings, 0);
                }
            });
        }

        ui.separator();
        let mut trigger_send = false;
        ui.horizontal(|ui| {
            let resp = ui.add_enabled(
                !self.chat_busy,
                egui::TextEdit::singleline(&mut self.chat_input)
                    .hint_text("Ask about your regex pattern..."),
            );
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                trigger_send = true;
            }
            if ui
                .add_enabled(!self.chat_busy, egui::Button::new("Send"))
                .clicked()
            {
                trigger_send = true;
            }
        });
        if trigger_send {
            self.send_chat_message();
        }
    }

    fn render_help(&mut self, ui: &mut egui::Ui) {
        ui.heading("Assistant & Help");
        ui.horizontal(|ui| {
            for (tab, label) in [
                (HelpTab::GetStarted, "Get Started"),
                (HelpTab::TracerGroups, "Tracer & Groups"),
                (HelpTab::BacktrackPipeline, "Backtrack & Pipeline"),
                (HelpTab::TestGenCli, "Test-Gen"),
                (HelpTab::CliMcp, "CLI & MCP"),
                (HelpTab::TechnicalInfo, "Technical Info"),
            ] {
                if ui.selectable_label(self.help_tab == tab, label).clicked() {
                    self.help_tab = tab;
                }
            }
        });
        let body = match self.help_tab {
            HelpTab::GetStarted => HELP_MD,
            HelpTab::TechnicalInfo => ATTRIBUTION_MD,
            _ => HELP_MD,
        };
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(body);
        });
    }
}

impl eframe::App for RegexCraftApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.apply_theme(&ctx);
        self.handle_shortcuts(&ctx);

        egui::Panel::top("menu_bar").show(ui, |ui| {
            self.render_menu_bar(ui);
        });
        egui::Panel::bottom("status_bar").show(ui, |ui| {
            ui.label(&self.status_line);
        });

        egui::Panel::left("sidebar").show(ui, |ui| {
            ui.heading("RegexCraft");
            ui.label(format!("v{APP_VERSION}"));
            ui.label(self.locale.label());
            for bench in subapps::registry() {
                ui.push_id(bench.id(), |ui| {
                    ui.collapsing(bench.title(self.locale), |ui| {
                        for sub in bench.subpages() {
                            if ui.button(sub.label(self.locale)).clicked() {
                                self.goto(sub.page, sub.sub);
                            }
                        }
                    });
                });
            }
        });

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.page {
                Page::Tracer => self.render_tracer(ui),
                Page::Groups => self.render_groups(ui),
                Page::Backtrack => self.render_backtrack(ui),
                Page::Pipeline => self.render_pipeline(ui),
                Page::TestGen => self.render_testgen(ui),
                Page::Chat => self.render_chat(ui),
                Page::LlmSettings => self.llm_settings.render(ui, self.dark_mode),
                Page::Help => self.render_help(ui),
            });
        });

        if self.show_palette {
            egui::Window::new("Command Palette").show(&ctx, |ui| {
                ui.text_edit_singleline(&mut self.palette_query);
                let q = self.palette_query.to_ascii_lowercase();
                for (label, page) in [
                    ("Trace execution", Page::Tracer),
                    ("Extract groups", Page::Groups),
                    ("Check backtracking", Page::Backtrack),
                    ("Run pipeline", Page::Pipeline),
                    ("Generate tests", Page::TestGen),
                    ("Chat", Page::Chat),
                    ("LLM Setup", Page::LlmSettings),
                ] {
                    if (q.is_empty() || label.to_ascii_lowercase().contains(&q))
                        && ui.button(label).clicked()
                    {
                        self.goto(page, 0);
                        self.show_palette = false;
                    }
                }
                if ui.button("Close").clicked() {
                    self.show_palette = false;
                }
            });
        }
        if self.show_shortcuts {
            egui::Window::new("Keyboard Shortcuts").show(&ctx, |ui| {
                ui.label("Ctrl+K: Command Palette");
                ui.label("F1: Help");
                ui.label("Ctrl+MouseWheel: zoom the UI");
                if ui.button("Close").clicked() {
                    self.show_shortcuts = false;
                }
            });
        }
        if self.show_licenses {
            egui::Window::new("Licenses").show(&ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show(ui, |ui| {
                        ui.label(ATTRIBUTION_MD);
                    });
                if ui.button("Close").clicked() {
                    self.show_licenses = false;
                }
            });
        }
        if self.show_about {
            egui::Window::new("About").show(&ctx, |ui| {
                ui.label(format!("RegexCraft Studio v{APP_VERSION}"));
                ui.label("Offline regex, grammar, and log-dissector workbench.");
                if ui.button("Close").clicked() {
                    self.show_about = false;
                }
            });
        }
    }
}
