//! RegexCraft L3 Native Desktop Studio (`eframe` / `egui` 0.37).

use crate::chat_view;
use crate::help_view;
use crate::llm_settings::LlmSettingsState;
use crate::subapps;
use crate::theme::{apply_app_theme, palette};
use crate::workbench;
use eframe::egui::{self, Color32, RichText};
use regexcraft_core::{
    default_db_path, explain_pattern, find_all_matches, i18n, i18n_fmt, list_sessions,
    replace_preview, tid, AllMatchesResult, BacktrackReport, CodeLang, Command, ExplainToken,
    GenTestsResult, Lang, PipelineResult, RegexEngine, RegexFlags, ReplaceResult, SavedSession,
    TraceResult, APP_VERSION,
};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

const ATTRIBUTION_MD: &str = include_str!("../../../ATTRIBUTION.md");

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
pub enum InspectorTab {
    Explain,
    Matches,
    Trace,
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
    pub inspector_tab: InspectorTab,
    pub locale: Lang,
    pub dark_mode: bool,
    pub zoom_factor: f32,
    pub status_line: String,
    // Shared pattern / haystack / flags / replace inputs
    pub pattern: String,
    pub haystack: String,
    pub flags: RegexFlags,
    pub replacement: String,
    pub replace_all: bool,
    pub code_lang: CodeLang,
    // Live cached analysis
    last_eval_key: String,
    pub live_error: Option<String>,
    pub live_matches: Option<AllMatchesResult>,
    pub live_explain: Vec<ExplainToken>,
    pub live_replace: Option<ReplaceResult>,
    pub trace: Option<TraceResult>,
    pub backtrack: Option<BacktrackReport>,
    // Byte pipeline
    pub pipeline_input: String,
    pub pipeline_steps: String,
    pub pipeline: Option<PipelineResult>,
    // Test generator
    pub gen_count: usize,
    pub gen_seed: u64,
    pub gen_tests: Option<GenTestsResult>,
    // Sessions
    pub session_name: String,
    pub saved_sessions: Vec<SavedSession>,
    // Assistant & modals
    pub chat_input: String,
    pub chat_history: Vec<(String, String)>,
    pub chat_busy: bool,
    pub chat_show_prompt: bool,
    pub chat_error: Option<String>,
    pub chat_rx: Option<Receiver<Result<(String, u128), String>>>,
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
        i18n::init();
        let engine = RegexEngine::open_or_seed(&db_path).unwrap_or_default();
        let saved_sessions = list_sessions(&db_path).unwrap_or_default();
        let pattern = engine.active_pattern.clone();
        let haystack = engine.active_haystack.clone();
        let mut app = Self {
            engine,
            db_path,
            page: Page::Tracer,
            subpage: 0,
            inspector_tab: InspectorTab::Explain,
            locale: Lang::En,
            dark_mode: true,
            zoom_factor: 1.0,
            status_line: format!("RegexCraft Studio v{APP_VERSION} ready -- live evaluation on"),
            pattern,
            haystack,
            flags: RegexFlags::default(),
            replacement: "$1 [at] $2.$3".to_string(),
            replace_all: true,
            code_lang: CodeLang::Rust,
            last_eval_key: String::new(),
            live_error: None,
            live_matches: None,
            live_explain: Vec::new(),
            live_replace: None,
            trace: None,
            backtrack: None,
            pipeline_input: r#"{"service":"regexcraft","ok":true}"#.to_string(),
            pipeline_steps: "json-pretty, base64-encode".to_string(),
            pipeline: None,
            gen_count: 5,
            gen_seed: 42,
            gen_tests: None,
            session_name: "welcome-mail".to_string(),
            saved_sessions,
            chat_input: String::new(),
            chat_history: Vec::new(),
            chat_busy: false,
            chat_show_prompt: false,
            chat_error: None,
            chat_rx: None,
            llm_settings: LlmSettingsState::default(),
            help_tab: HelpTab::GetStarted,
            show_palette: false,
            palette_query: String::new(),
            show_shortcuts: false,
            show_licenses: false,
            show_about: false,
        };
        app.sync_live_analysis();
        app.run_pipeline();
        app
    }

    pub fn goto(&mut self, page: Page, sub: usize) {
        self.page = page;
        self.subpage = sub;
        if page == Page::Tracer {
            self.inspector_tab = match sub {
                1 => InspectorTab::Matches,
                2 => InspectorTab::Trace,
                _ => InspectorTab::Explain,
            };
        }
    }

    pub fn persist(&mut self) {
        self.engine.active_pattern = self.pattern.clone();
        self.engine.active_haystack = self.haystack.clone();
        let _ = self.engine.save_db(&self.db_path);
    }

    pub fn refresh_saved_sessions(&mut self) {
        self.saved_sessions = list_sessions(&self.db_path).unwrap_or_default();
    }

    pub fn run(&mut self, cmd: Command) {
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

    /// Re-evaluate matches, AST explanation, step trace, replace preview, and
    /// backtracking risk automatically whenever inputs change.
    pub fn sync_live_analysis(&mut self) {
        let key = format!(
            "{}\0{}\0{}\0{}\0{}",
            self.pattern,
            self.haystack,
            self.flags.flag_string(),
            self.replacement,
            self.replace_all
        );
        if key == self.last_eval_key {
            return;
        }
        self.last_eval_key = key;

        match find_all_matches(&self.pattern, &self.haystack, self.flags) {
            Ok(all) => {
                self.live_error = None;
                self.live_matches = Some(all);
                self.live_explain = explain_pattern(&self.pattern).unwrap_or_default();
                self.live_replace = replace_preview(
                    &self.pattern,
                    &self.haystack,
                    &self.replacement,
                    self.flags,
                    self.replace_all,
                )
                .ok();
                let effective = self.flags.apply_to(&self.pattern);
                self.trace = self
                    .engine
                    .trace_regex(&effective, &self.haystack, 512)
                    .ok();
                self.backtrack = self.engine.check_backtrack(&self.pattern).ok();
            }
            Err(e) => {
                self.live_error = Some(e.to_string());
                self.live_matches = None;
                self.live_explain.clear();
                self.live_replace = None;
                self.trace = None;
                self.backtrack = None;
            }
        }
    }

    pub fn run_pipeline(&mut self) {
        if self.pipeline_steps.trim().is_empty() {
            self.pipeline = None;
            return;
        }
        let cmd = Command::RunPipeline {
            input: self.pipeline_input.clone(),
            steps: self.pipeline_steps.clone(),
        };
        match cmd.dispatch(&mut self.engine, &self.db_path) {
            Ok(v) => {
                self.pipeline = serde_json::from_value(v).ok();
                self.status_line = "pipeline ok".to_string();
            }
            Err(e) => self.status_line = format!("pipeline error: {e}"),
        }
    }

    pub fn run_gen_tests(&mut self) {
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

    pub fn poll_chat(&mut self, ctx: &egui::Context) {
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
        let l = self.locale;
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(tid(l, "menu.file", "File"), |ui| {
                if ui
                    .button(tid(l, "menu.file.save_sqlite", "Save Sessions to SQLite"))
                    .clicked()
                {
                    self.persist();
                    self.status_line = format!("Saved to {}", self.db_path.display());
                    ui.close();
                }
                if ui
                    .button(tid(l, "menu.file.reset_demo", "Reset Demo Pattern"))
                    .clicked()
                {
                    self.pattern = regexcraft_core::DEFAULT_PATTERN.to_string();
                    self.haystack = regexcraft_core::DEFAULT_HAYSTACK.to_string();
                    self.flags = RegexFlags::default();
                    self.sync_live_analysis();
                    ui.close();
                }
            });
            ui.menu_button(tid(l, "menu.edit", "Edit"), |ui| {
                if ui
                    .button(tid(l, "menu.edit.clear_haystack", "Clear Haystack"))
                    .clicked()
                {
                    self.haystack.clear();
                    ui.close();
                }
                ui.separator();
                if ui
                    .button(tid(l, "menu.edit.llm_setup", "LLM Setup..."))
                    .clicked()
                {
                    self.goto(Page::LlmSettings, 0);
                    ui.close();
                }
            });
            ui.menu_button(tid(l, "menu.view", "View"), |ui| {
                let theme_btn = if self.dark_mode {
                    tid(l, "menu.view.light_theme", "Switch to Light Theme")
                } else {
                    tid(l, "menu.view.dark_theme", "Switch to Dark Theme")
                };
                if ui.button(theme_btn).clicked() {
                    self.dark_mode = !self.dark_mode;
                    ui.close();
                }
                ui.separator();
                ui.label(RichText::new(tid(l, "menu.view.language", "Language")).strong());
                if ui
                    .button(tid(l, "menu.view.auto_locale", "Auto (System)"))
                    .clicked()
                {
                    self.locale = i18n::system_lang();
                    ui.close();
                }
                for loc in Lang::OFFERED {
                    if ui
                        .selectable_label(self.locale == loc, loc.display_name())
                        .clicked()
                    {
                        self.locale = loc;
                        ui.close();
                    }
                }
            });
            ui.menu_button(tid(l, "menu.insert", "Insert"), |ui| {
                if ui
                    .button(tid(l, "menu.insert.email", "Email Snippet"))
                    .clicked()
                {
                    self.pattern =
                        r"(?P<user>[A-Za-z0-9._%+-]+)@(?P<host>[A-Za-z0-9.-]+)\.(?P<tld>[A-Za-z]{2,})"
                            .to_string();
                    self.haystack =
                        "From: alice@example.com\nCc: bob@studio.org".to_string();
                    ui.close();
                }
                if ui
                    .button(tid(l, "menu.insert.log_line", "Log-Line Snippet"))
                    .clicked()
                {
                    self.pattern =
                        r"(?P<date>\d{4}-\d{2}-\d{2}) \[(?P<level>INFO|WARN|ERROR)\] (?P<msg>.+)"
                            .to_string();
                    self.haystack =
                        "2026-12-15 [INFO] booted\n2026-12-15 [ERROR] timeout".to_string();
                    ui.close();
                }
                if ui
                    .button(tid(l, "menu.insert.evil_redos", "Evil ReDoS Demo (a+)+$"))
                    .clicked()
                {
                    self.pattern = r"(a+)+$".to_string();
                    self.goto(Page::Backtrack, 0);
                    ui.close();
                }
            });
            ui.menu_button(tid(l, "menu.modify", "Modify"), |ui| {
                if ui
                    .button(tid(l, "menu.modify.anchor", "Anchor Pattern (\\A...\\z)"))
                    .clicked()
                {
                    if !self.pattern.starts_with("\\A") {
                        self.pattern = format!("\\A(?:{})\\z", self.pattern);
                    }
                    ui.close();
                }
            });
            ui.menu_button(tid(l, "menu.commands", "Commands"), |ui| {
                if ui
                    .button(tid(l, "menu.commands.palette", "Command Palette (Ctrl+K)"))
                    .clicked()
                {
                    self.show_palette = true;
                    ui.close();
                }
                if ui
                    .button(tid(l, "menu.commands.refresh_status", "Refresh Status"))
                    .clicked()
                {
                    self.run(Command::Status);
                    ui.close();
                }
                if ui
                    .button(tid(
                        l,
                        "menu.commands.check_backtrack",
                        "Check Backtracking Risk",
                    ))
                    .clicked()
                {
                    self.run(Command::CheckBacktrack {
                        pattern: self.pattern.clone(),
                    });
                    self.sync_live_analysis();
                    self.goto(Page::Backtrack, 0);
                    ui.close();
                }
                if ui
                    .button(tid(l, "menu.commands.sync_live", "Sync Live Analysis"))
                    .clicked()
                {
                    self.last_eval_key.clear();
                    self.sync_live_analysis();
                    self.status_line = "Live analysis refreshed.".to_string();
                    ui.close();
                }
                if ui
                    .button(tid(
                        l,
                        "menu.commands.refresh_saves",
                        "Refresh Saved Sessions",
                    ))
                    .clicked()
                {
                    self.run(Command::ListSaves);
                    self.refresh_saved_sessions();
                    ui.close();
                }
            });
            ui.menu_button(tid(l, "menu.window", "Window"), |ui| {
                for (id, fallback, page) in [
                    ("sidebar.studio", "1. Live Studio", Page::Tracer),
                    ("sidebar.replace", "2. Replace & Export", Page::Groups),
                    ("sidebar.backtrack", "3. Backtrack Lab", Page::Backtrack),
                    ("sidebar.pipeline", "4. Byte Pipeline", Page::Pipeline),
                    ("sidebar.testgen", "5. Test Generator", Page::TestGen),
                    ("sidebar.assistant.chat", "Assistant Chat", Page::Chat),
                    (
                        "sidebar.assistant.llm_setup",
                        "LLM Setup",
                        Page::LlmSettings,
                    ),
                ] {
                    if ui.button(tid(l, id, fallback)).clicked() {
                        self.goto(page, 0);
                        ui.close();
                    }
                }
            });
            ui.menu_button(tid(l, "menu.help", "Help"), |ui| {
                if ui
                    .button(tid(l, "menu.help.guide", "User Guide (F1)"))
                    .clicked()
                {
                    self.goto(Page::Help, 0);
                    ui.close();
                }
                if ui
                    .button(tid(l, "menu.commands.palette", "Command Palette (Ctrl+K)"))
                    .clicked()
                {
                    self.show_palette = true;
                    ui.close();
                }
                if ui
                    .button(tid(l, "menu.help.shortcuts", "Keyboard Shortcuts"))
                    .clicked()
                {
                    self.show_shortcuts = true;
                    ui.close();
                }
                if ui
                    .button(tid(l, "menu.help.licenses", "Licenses"))
                    .clicked()
                {
                    self.show_licenses = true;
                    ui.close();
                }
                if ui.button(tid(l, "menu.help.about", "About")).clicked() {
                    self.show_about = true;
                    ui.close();
                }
            });
        });
    }

    fn render_help(&mut self, ui: &mut egui::Ui) {
        help_view::render_help_page(self, ui);
    }
}

impl eframe::App for RegexCraftApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        apply_app_theme(&ctx, self.dark_mode);
        self.handle_shortcuts(&ctx);
        let pal = palette(self.dark_mode);
        let l = self.locale;

        egui::Panel::top("menu_bar").show(ui, |ui| {
            self.render_menu_bar(ui);
        });
        egui::Panel::bottom("status_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status_line);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let pct = format!("{:.0}", self.zoom_factor * 100.0);
                    let zoom_lbl =
                        i18n_fmt(tid(l, "ui.common.zoom", "Zoom: {pct}%"), &[("pct", &pct)]);
                    ui.label(RichText::new(zoom_lbl).color(pal.text_muted).size(11.5));
                });
            });
        });

        egui::Panel::left("sidebar")
            .default_size(220.0)
            .min_size(190.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.sidebar_bg)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tid(l, "product.name", "RegexCraft"))
                            .strong()
                            .size(18.0)
                            .color(pal.accent),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let theme_lbl = if self.dark_mode {
                            tid(l, "ui.theme.light", "Light")
                        } else {
                            tid(l, "ui.theme.dark", "Dark")
                        };
                        if ui.small_button(theme_lbl).clicked() {
                            self.dark_mode = !self.dark_mode;
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("v{APP_VERSION}"))
                            .color(pal.text_muted)
                            .size(11.5),
                    );
                    egui::ComboBox::from_id_salt("sidebar_locale_picker")
                        .width(96.0)
                        .selected_text(self.locale.display_name())
                        .show_ui(ui, |ui| {
                            for loc in Lang::OFFERED {
                                ui.selectable_value(&mut self.locale, loc, loc.display_name());
                            }
                        });
                });
                ui.separator();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    for bench in subapps::registry() {
                        ui.push_id(bench.id(), |ui| {
                            egui::CollapsingHeader::new(
                                RichText::new(bench.title(self.locale)).strong(),
                            )
                            .default_open(true)
                            .show(ui, |ui| {
                                for sub in bench.subpages() {
                                    let active = self.page == sub.page && self.subpage == sub.sub;
                                    let btn =
                                        egui::Button::new(
                                            RichText::new(sub.label(self.locale))
                                                .color(if active { pal.accent } else { pal.text }),
                                        )
                                        .fill(if active {
                                            pal.accent_bg
                                        } else {
                                            Color32::TRANSPARENT
                                        })
                                        .min_size(egui::vec2(ui.available_width(), 24.0));
                                    if ui.add(btn).clicked() {
                                        self.goto(sub.page, sub.sub);
                                    }
                                }
                            });
                        });
                    }
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.page {
                Page::Tracer => workbench::render_live_studio(self, ui),
                Page::Groups => workbench::render_replace_export(self, ui),
                Page::Backtrack => workbench::render_backtrack_lab(self, ui),
                Page::Pipeline => workbench::render_byte_pipeline(self, ui),
                Page::TestGen => workbench::render_testgen_lab(self, ui),
                Page::Chat => chat_view::render_chat_page(self, ui),
                Page::LlmSettings => self.llm_settings.render(ui, self.dark_mode, self.locale),
                Page::Help => self.render_help(ui),
            });
        });

        let close_lbl = tid(l, "ui.common.close", "Close");
        if self.show_palette {
            egui::Window::new(tid(l, "dialog.palette", "Command Palette")).show(&ctx, |ui| {
                ui.text_edit_singleline(&mut self.palette_query);
                let q = self.palette_query.to_ascii_lowercase();
                for (id, fallback, page) in [
                    ("sidebar.studio", "1. Live Studio", Page::Tracer),
                    ("sidebar.replace", "2. Replace & Export", Page::Groups),
                    ("sidebar.backtrack", "3. Backtrack Lab", Page::Backtrack),
                    ("sidebar.pipeline", "4. Byte Pipeline", Page::Pipeline),
                    ("sidebar.testgen", "5. Test Generator", Page::TestGen),
                    ("sidebar.assistant.chat", "Assistant Chat", Page::Chat),
                    (
                        "sidebar.assistant.llm_setup",
                        "LLM Setup",
                        Page::LlmSettings,
                    ),
                    ("sidebar.assistant.help", "User Guide (F1)", Page::Help),
                ] {
                    let label = tid(l, id, fallback);
                    if (q.is_empty() || label.to_ascii_lowercase().contains(&q))
                        && ui.button(label).clicked()
                    {
                        self.goto(page, 0);
                        self.show_palette = false;
                    }
                }
                if ui.button(close_lbl).clicked() {
                    self.show_palette = false;
                }
            });
        }
        if self.show_shortcuts {
            egui::Window::new(tid(l, "dialog.shortcuts", "Keyboard Shortcuts")).show(&ctx, |ui| {
                ui.label("Ctrl+K: Command Palette");
                ui.label("F1: User Guide");
                ui.label("Ctrl+MouseWheel: zoom the UI (75% - 175%)");
                ui.label("Enter (in Chat): send message");
                if ui.button(close_lbl).clicked() {
                    self.show_shortcuts = false;
                }
            });
        }
        if self.show_licenses {
            egui::Window::new(tid(l, "dialog.licenses", "Licenses")).show(&ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show(ui, |ui| {
                        ui.label(ATTRIBUTION_MD);
                    });
                if ui.button(close_lbl).clicked() {
                    self.show_licenses = false;
                }
            });
        }
        if self.show_about {
            egui::Window::new(tid(l, "dialog.about", "About RegexCraft")).show(&ctx, |ui| {
                ui.heading(format!("RegexCraft Studio v{APP_VERSION}"));
                ui.label(tid(
                    l,
                    "product.tagline",
                    "Offline live regex studio, AST explainer, ReDoS lab, byte pipeline, and fleet LLM assistant.",
                ));
                ui.label("Dual-licensed under MIT OR Apache-2.0.");
                if ui.button(close_lbl).clicked() {
                    self.show_about = false;
                }
            });
        }
    }
}
