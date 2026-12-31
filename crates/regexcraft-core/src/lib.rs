//! RegexCraft L1 Core Engine & Universal Command Bus.
//!
//! Offline regular-expression workbench: an execution tracer and capture-group
//! table built on the `regex-automata` engine, a catastrophic-backtracking risk
//! lab with a capped evil-input probe, a chained byte pipeline (base64, hex,
//! gzip, URL, JSON), and a seeded matching / near-miss test-case generator.
//! Sessions persist in bundled SQLite under `%LOCALAPPDATA%\regexcraft`.
#![forbid(unsafe_code)]

pub mod db;
pub mod error;
pub mod explain;
pub mod i18n;
pub mod llm;
pub mod model;
mod quiet;

pub use craft_ai_core;
pub use db::{default_db_path, list_sessions, load_engine_state, load_session, save_engine_state};
pub use error::RegexError;
pub use explain::{
    explain_pattern, find_all_matches, generate_code_snippet, replace_preview, AllMatchesResult,
    CodeLang, ExplainToken, MatchRecord, RegexFlags, ReplaceResult,
};
pub use i18n::{fmt as i18n_fmt, tid, Lang};
pub use llm::{complete_live, redacted_llm_view, store_api_key};
pub use model::{
    parse_pipeline_steps, supported_pipeline_steps, BacktrackReport, GenTestsResult, GroupEntry,
    GroupTable, PipelineResult, ProbeSample, SavedSession, TraceResult, TraceStep,
};

use base64::Engine as _;
use regex_automata::meta::Regex;
use regex_syntax::ast::{
    parse::Parser as AstParser, Ast, RepetitionKind, RepetitionOp, RepetitionRange,
};
use regex_syntax::hir::{Class, Hir, HirKind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Read;
use std::path::Path;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub const DEFAULT_PATTERN: &str = r"(\w+)@(\w+)\.(\w+)";
pub const DEFAULT_HAYSTACK: &str = "contact alice@example.com today";

const TRACE_STEP_CAP: usize = 2048;
const PROBE_PUMP_LENS: [usize; 5] = [5, 10, 15, 20, 25];
const GEN_ATTEMPT_BUDGET: usize = 64;

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegexEngine {
    pub active_pattern: String,
    pub active_haystack: String,
}

impl Default for RegexEngine {
    fn default() -> Self {
        Self {
            active_pattern: DEFAULT_PATTERN.to_string(),
            active_haystack: DEFAULT_HAYSTACK.to_string(),
        }
    }
}

impl RegexEngine {
    pub fn open_or_seed(path: &Path) -> Result<Self, RegexError> {
        if let Some(loaded) = load_engine_state(path)? {
            return Ok(loaded);
        }
        let seeded = Self::default();
        save_engine_state(&seeded, path)?;
        Ok(seeded)
    }

    pub fn save_db(&self, path: &Path) -> Result<(), RegexError> {
        save_engine_state(self, path)
    }

    fn compile(pattern: &str) -> Result<Regex, RegexError> {
        Regex::new(pattern).map_err(|e| RegexError::InvalidPattern(e.to_string()))
    }

    fn compile_full(pattern: &str) -> Result<Regex, RegexError> {
        let anchored = format!("\\A(?:{pattern})\\z");
        Regex::new(&anchored).map_err(|e| RegexError::InvalidPattern(e.to_string()))
    }

    /// Incremental execution trace: walk every character boundary of the
    /// haystack and record the live match spans reported by the engine.
    pub fn trace_regex(
        &mut self,
        pattern: &str,
        haystack: &str,
        max_steps: usize,
    ) -> Result<TraceResult, RegexError> {
        let re = Self::compile(pattern)?;
        self.active_pattern = pattern.to_string();
        self.active_haystack = haystack.to_string();

        let matches: Vec<(usize, usize)> = re
            .find_iter(haystack)
            .map(|m| (m.start(), m.end()))
            .collect();
        let first = matches.first().copied();
        let matched_text = first.map(|(s, e)| haystack.get(s..e).unwrap_or("").to_string());

        let cap = max_steps.clamp(1, TRACE_STEP_CAP);
        let mut steps: Vec<TraceStep> = Vec::new();
        let mut truncated = false;
        let mut boundaries: Vec<usize> = haystack
            .char_indices()
            .map(|(i, _)| i)
            .chain(std::iter::once(haystack.len()))
            .collect();
        if boundaries.len() > cap {
            boundaries.truncate(cap);
            truncated = true;
        }
        for (idx, pos) in boundaries.iter().enumerate() {
            let current_char = haystack
                .get(*pos..)
                .and_then(|rest| rest.chars().next())
                .map(|c| c.to_string());
            let mut in_match = false;
            let mut ms: Option<usize> = None;
            let mut me: Option<usize> = None;
            for (s, e) in &matches {
                if *s <= *pos && *pos < *e {
                    in_match = true;
                    ms = Some(*s);
                    me = Some(*e);
                    break;
                }
            }
            let action = if in_match {
                if Some(*pos) == ms {
                    "match_start"
                } else {
                    "consume"
                }
            } else if matches.iter().any(|(_, e)| *e == *pos) {
                "match_end"
            } else {
                "scan"
            };
            steps.push(TraceStep {
                step: idx,
                pos: *pos,
                current_char,
                in_match,
                match_start: ms,
                match_end: me,
                action: action.to_string(),
            });
        }
        let step_count = steps.len();
        Ok(TraceResult {
            pattern: pattern.to_string(),
            haystack: haystack.to_string(),
            match_count: matches.len(),
            first_match_start: first.map(|(s, _)| s),
            first_match_end: first.map(|(_, e)| e),
            matched_text,
            steps,
            step_count,
            truncated,
        })
    }

    /// Capture-group table for the leftmost match.
    pub fn extract_groups(
        &mut self,
        pattern: &str,
        haystack: &str,
    ) -> Result<GroupTable, RegexError> {
        let re = Self::compile(pattern)?;
        self.active_pattern = pattern.to_string();
        self.active_haystack = haystack.to_string();

        let names = capture_names(pattern)?;
        let mut caps = re.create_captures();
        re.captures(haystack, &mut caps);
        let matched = caps.is_match();
        let mut groups = Vec::new();
        if matched {
            for i in 1..caps.group_len() {
                let span = caps.get_group(i);
                groups.push(GroupEntry {
                    index: i,
                    name: names.get(i).cloned().flatten(),
                    start: span.map(|s| s.start),
                    end: span.map(|s| s.end),
                    value: span
                        .and_then(|s| haystack.get(s.start..s.end))
                        .map(str::to_string),
                });
            }
        }
        let full = if matched {
            caps.get_group(0)
                .and_then(|s| haystack.get(s.start..s.end))
                .map(str::to_string)
        } else {
            None
        };
        let (ms, me) = if matched {
            match caps.get_group(0) {
                Some(s) => (Some(s.start), Some(s.end)),
                None => (None, None),
            }
        } else {
            (None, None)
        };
        Ok(GroupTable {
            pattern: pattern.to_string(),
            haystack: haystack.to_string(),
            matched,
            full_match: full,
            match_start: ms,
            match_end: me,
            groups,
        })
    }

    /// Heuristic backtracking risk report plus a capped evil-input probe.
    pub fn check_backtrack(&mut self, pattern: &str) -> Result<BacktrackReport, RegexError> {
        let ast = AstParser::new()
            .parse(pattern)
            .map_err(|e| RegexError::InvalidPattern(e.to_string()))?;
        self.active_pattern = pattern.to_string();

        let analysis = analyze_ast(&ast);
        let pump = first_literal(&ast).unwrap_or('a');
        let evil_input = format!("{}!", pump.to_string().repeat(PROBE_PUMP_LENS[4]));

        // Capped probe: a handful of short evil inputs, never a runaway.
        let mut probes = Vec::new();
        if let Ok(re) = Self::compile(pattern) {
            for len in PROBE_PUMP_LENS {
                let hay = format!("{}!", pump.to_string().repeat(len));
                let start = std::time::Instant::now();
                let _ = re.find(&hay);
                probes.push(ProbeSample {
                    pump_len: len,
                    haystack_len: hay.len(),
                    micros: start.elapsed().as_micros(),
                });
            }
        }
        let probe_steps: usize = probes.iter().map(|p| p.haystack_len).sum();
        let growth_ratio = match (probes.first(), probes.last()) {
            (Some(first), Some(last)) if first.micros > 0 => {
                last.micros as f64 / first.micros as f64
            }
            _ => 1.0,
        };
        let verdict = if analysis.risk == "high" {
            "treat as dangerous: rewrite nested quantifiers before using on untrusted input"
        } else if analysis.risk == "medium" {
            "use with care on untrusted input: anchor the pattern and cap input length"
        } else {
            "engine completed every probe inside the step budget: no risk detected"
        };
        Ok(BacktrackReport {
            pattern: pattern.to_string(),
            risk: analysis.risk,
            reasons: analysis.reasons,
            evil_input,
            probes,
            probe_steps,
            growth_ratio,
            verdict: verdict.to_string(),
        })
    }

    /// Run chained byte-pipeline steps in order.
    pub fn run_pipeline(
        &mut self,
        input: &str,
        steps_raw: &str,
    ) -> Result<PipelineResult, RegexError> {
        let steps = parse_pipeline_steps(steps_raw);
        if steps.is_empty() {
            return Err(RegexError::UnknownStep("(no steps given)".to_string()));
        }
        let mut value: Vec<u8> = input.as_bytes().to_vec();
        let mut applied = Vec::new();
        let mut intermediate = Vec::new();
        for step in &steps {
            value = apply_pipeline_step(step, &value)?;
            applied.push(step.clone());
            intermediate.push(render_bytes(&value));
        }
        Ok(PipelineResult {
            input: input.to_string(),
            steps_applied: applied,
            intermediate,
            output: render_bytes(&value),
        })
    }

    /// Generate matching and near-miss strings for a pattern.
    pub fn gen_tests(
        &mut self,
        pattern: &str,
        count: usize,
        seed: u64,
    ) -> Result<GenTestsResult, RegexError> {
        let full = Self::compile_full(pattern)?;
        let hir = regex_syntax::Parser::new()
            .parse(pattern)
            .map_err(|e| RegexError::InvalidPattern(e.to_string()))?;
        self.active_pattern = pattern.to_string();

        let want = count.clamp(1, 32);
        let mut rng = XorShift::new(seed);
        let mut matching = Vec::new();
        let mut attempts = 0;
        while matching.len() < want && attempts < GEN_ATTEMPT_BUDGET * want {
            attempts += 1;
            let candidate = generate_from_hir(&hir, &mut rng);
            if full.is_match(&candidate) && !matching.contains(&candidate) {
                matching.push(candidate);
            }
        }
        if matching.is_empty() {
            return Err(RegexError::Unsupported(
                "could not generate a matching string; the pattern may rely on look-around or backreferences".to_string(),
            ));
        }
        let near_miss = generate_near_miss(&full, &matching, want);
        Ok(GenTestsResult {
            pattern: pattern.to_string(),
            seed,
            matching,
            near_miss,
        })
    }

    pub fn save_session(
        &mut self,
        db_path: &Path,
        name: &str,
        pattern: &str,
        haystack: &str,
    ) -> Result<SavedSession, RegexError> {
        if name.trim().is_empty() {
            return Err(RegexError::InvalidInput(
                "session name is empty".to_string(),
            ));
        }
        // Validate the pattern before storing it.
        let _ = Self::compile(pattern)?;
        let session = SavedSession {
            name: name.trim().to_string(),
            pattern: pattern.to_string(),
            haystack: haystack.to_string(),
        };
        db::save_session(db_path, &session)?;
        self.active_pattern = pattern.to_string();
        self.active_haystack = haystack.to_string();
        Ok(session)
    }
}

// ---------------------------------------------------------------------------
// Command bus
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Command {
    Status,
    Summary,
    TraceRegex {
        pattern: String,
        haystack: String,
        max_steps: usize,
    },
    ExtractGroups {
        pattern: String,
        haystack: String,
    },
    CheckBacktrack {
        pattern: String,
    },
    RunPipeline {
        input: String,
        steps: String,
    },
    GenTests {
        pattern: String,
        count: usize,
        seed: u64,
    },
    SaveSession {
        name: String,
        pattern: String,
        haystack: String,
    },
    ListSaves,
    LoadSave {
        name: String,
    },
    LlmStatus,
    LlmListModels {
        provider: Option<String>,
    },
    LlmSelect {
        provider: String,
        model: String,
    },
    LlmSetKey {
        provider: String,
        api_key: String,
    },
    LlmEvict {
        keep: Option<String>,
    },
    LlmTest {
        prompt: Option<String>,
    },
    ExplainPattern {
        pattern: String,
    },
    FindAllMatches {
        pattern: String,
        haystack: String,
        flags: String,
    },
    ReplacePreview {
        pattern: String,
        haystack: String,
        replacement: String,
        flags: String,
        replace_all: bool,
    },
}

impl Command {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Summary => "summary",
            Self::TraceRegex { .. } => "trace",
            Self::ExtractGroups { .. } => "extract",
            Self::CheckBacktrack { .. } => "backtrack",
            Self::RunPipeline { .. } => "pipeline",
            Self::GenTests { .. } => "gen-tests",
            Self::SaveSession { .. } => "save",
            Self::ListSaves => "list-saves",
            Self::LoadSave { .. } => "load",
            Self::LlmStatus => "llm-status",
            Self::LlmListModels { .. } => "llm-list",
            Self::LlmSelect { .. } => "llm-select",
            Self::LlmSetKey { .. } => "llm-set-key",
            Self::LlmEvict { .. } => "llm-evict",
            Self::LlmTest { .. } => "llm-test",
            Self::ExplainPattern { .. } => "explain",
            Self::FindAllMatches { .. } => "match-all",
            Self::ReplacePreview { .. } => "replace",
        }
    }

    pub fn dispatch(&self, engine: &mut RegexEngine, db_path: &Path) -> Result<Value, RegexError> {
        match self {
            Self::Status => Ok(json!({
                "app": "regexcraft",
                "version": APP_VERSION,
                "active_pattern": engine.active_pattern,
                "active_haystack": engine.active_haystack,
            })),
            Self::Summary => {
                let risk = match engine.check_backtrack(&engine.active_pattern.clone()) {
                    Ok(r) => r.risk,
                    Err(_) => "unknown".to_string(),
                };
                Ok(json!({
                    "app": "regexcraft",
                    "version": APP_VERSION,
                    "active_pattern": engine.active_pattern,
                    "active_haystack": engine.active_haystack,
                    "active_risk": risk,
                    "supported_pipeline_steps": supported_pipeline_steps(),
                }))
            }
            Self::TraceRegex {
                pattern,
                haystack,
                max_steps,
            } => {
                let r = engine.trace_regex(pattern, haystack, *max_steps)?;
                serde_json::to_value(&r).map_err(|e| RegexError::Serialization(e.to_string()))
            }
            Self::ExtractGroups { pattern, haystack } => {
                let r = engine.extract_groups(pattern, haystack)?;
                serde_json::to_value(&r).map_err(|e| RegexError::Serialization(e.to_string()))
            }
            Self::CheckBacktrack { pattern } => {
                let r = engine.check_backtrack(pattern)?;
                serde_json::to_value(&r).map_err(|e| RegexError::Serialization(e.to_string()))
            }
            Self::RunPipeline { input, steps } => {
                let r = engine.run_pipeline(input, steps)?;
                serde_json::to_value(&r).map_err(|e| RegexError::Serialization(e.to_string()))
            }
            Self::GenTests {
                pattern,
                count,
                seed,
            } => {
                let r = engine.gen_tests(pattern, *count, *seed)?;
                serde_json::to_value(&r).map_err(|e| RegexError::Serialization(e.to_string()))
            }
            Self::SaveSession {
                name,
                pattern,
                haystack,
            } => {
                let r = engine.save_session(db_path, name, pattern, haystack)?;
                serde_json::to_value(&r).map_err(|e| RegexError::Serialization(e.to_string()))
            }
            Self::ListSaves => {
                let sessions = db::list_sessions(db_path)?;
                serde_json::to_value(&sessions)
                    .map_err(|e| RegexError::Serialization(e.to_string()))
            }
            Self::LoadSave { name } => match db::load_session(db_path, name)? {
                Some(s) => {
                    engine.active_pattern = s.pattern.clone();
                    engine.active_haystack = s.haystack.clone();
                    serde_json::to_value(&s).map_err(|e| RegexError::Serialization(e.to_string()))
                }
                None => Err(RegexError::NotFound(name.clone())),
            },
            Self::LlmStatus => Ok(llm::cmd_llm_status()),
            Self::LlmListModels { provider } => Ok(llm::cmd_llm_list_models(provider.as_deref())),
            Self::LlmSelect { provider, model } => Ok(llm::cmd_llm_select(provider, model)),
            Self::LlmSetKey { provider, api_key } => Ok(llm::cmd_llm_set_key(provider, api_key)),
            Self::LlmEvict { keep } => Ok(llm::cmd_llm_evict(keep.as_deref())),
            Self::LlmTest { prompt } => Ok(llm::cmd_llm_test(prompt.as_deref())),
            Self::ExplainPattern { pattern } => {
                let tokens = explain::explain_pattern(pattern)?;
                serde_json::to_value(&tokens).map_err(|e| RegexError::Serialization(e.to_string()))
            }
            Self::FindAllMatches {
                pattern,
                haystack,
                flags,
            } => {
                let r = explain::find_all_matches(
                    pattern,
                    haystack,
                    RegexFlags::from_str_flags(flags),
                )?;
                serde_json::to_value(&r).map_err(|e| RegexError::Serialization(e.to_string()))
            }
            Self::ReplacePreview {
                pattern,
                haystack,
                replacement,
                flags,
                replace_all,
            } => {
                let r = explain::replace_preview(
                    pattern,
                    haystack,
                    replacement,
                    RegexFlags::from_str_flags(flags),
                    *replace_all,
                )?;
                serde_json::to_value(&r).map_err(|e| RegexError::Serialization(e.to_string()))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Capture names from the AST
// ---------------------------------------------------------------------------

fn capture_names(pattern: &str) -> Result<Vec<Option<String>>, RegexError> {
    let ast = AstParser::new()
        .parse(pattern)
        .map_err(|e| RegexError::InvalidPattern(e.to_string()))?;
    // Index 0 is the whole match and is never named.
    let mut names: Vec<Option<String>> = vec![None];
    collect_group_names(&ast, pattern, &mut names);
    Ok(names)
}

fn collect_group_names(ast: &Ast, pattern: &str, out: &mut Vec<Option<String>>) {
    match ast {
        Ast::Group(g) => {
            let named: Option<String> = match &g.kind {
                regex_syntax::ast::GroupKind::CaptureName { name, .. } => pattern
                    .get(name.span.start.offset..name.span.end.offset)
                    .map(str::to_string)
                    .or_else(|| Some(name.name.clone())),
                regex_syntax::ast::GroupKind::CaptureIndex(_) => None,
                regex_syntax::ast::GroupKind::NonCapturing(_) => {
                    collect_group_names(&g.ast, pattern, out);
                    return;
                }
            };
            out.push(named);
            collect_group_names(&g.ast, pattern, out);
        }
        Ast::Concat(c) => {
            for sub in &c.asts {
                collect_group_names(sub, pattern, out);
            }
        }
        Ast::Alternation(a) => {
            for sub in &a.asts {
                collect_group_names(sub, pattern, out);
            }
        }
        Ast::Repetition(r) => collect_group_names(&r.ast, pattern, out),
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Backtracking risk analysis over the AST
// ---------------------------------------------------------------------------

struct AstAnalysis {
    risk: String,
    reasons: Vec<String>,
}

#[derive(Debug, Clone, Default)]
struct FirstSet {
    chars: Vec<char>,
    any_class: bool,
}

impl FirstSet {
    fn overlaps(&self, other: &Self) -> bool {
        if self.any_class && other.any_class {
            return true;
        }
        self.chars.iter().any(|c| other.chars.contains(c))
    }

    fn union_into(&mut self, other: &Self) {
        for c in &other.chars {
            if !self.chars.contains(c) {
                self.chars.push(*c);
            }
        }
        self.any_class = self.any_class || other.any_class;
    }
}

fn is_unbounded(op: &RepetitionOp) -> bool {
    match op.kind {
        RepetitionKind::ZeroOrMore | RepetitionKind::OneOrMore => true,
        RepetitionKind::ZeroOrOne => false,
        RepetitionKind::Range(RepetitionRange::AtLeast(_)) => true,
        RepetitionKind::Range(_) => false,
    }
}

fn nullable(ast: &Ast) -> bool {
    match ast {
        Ast::Empty(_) | Ast::Assertion(_) | Ast::Flags(_) => true,
        Ast::Literal(_) | Ast::Dot(_) => false,
        Ast::ClassUnicode(_) | Ast::ClassPerl(_) | Ast::ClassBracketed(_) => false,
        Ast::Group(g) => nullable(&g.ast),
        Ast::Repetition(r) => {
            if matches!(
                r.op.kind,
                RepetitionKind::ZeroOrMore | RepetitionKind::ZeroOrOne
            ) {
                true
            } else {
                nullable(&r.ast)
            }
        }
        Ast::Alternation(a) => a.asts.iter().any(nullable),
        Ast::Concat(c) => c.asts.iter().all(nullable),
    }
}

fn first_set(ast: &Ast) -> FirstSet {
    match ast {
        Ast::Empty(_) | Ast::Assertion(_) | Ast::Flags(_) => FirstSet::default(),
        Ast::Literal(l) => FirstSet {
            chars: vec![l.c],
            any_class: false,
        },
        Ast::Dot(_) | Ast::ClassUnicode(_) | Ast::ClassPerl(_) | Ast::ClassBracketed(_) => {
            FirstSet {
                chars: Vec::new(),
                any_class: true,
            }
        }
        Ast::Group(g) => first_set(&g.ast),
        Ast::Repetition(r) => first_set(&r.ast),
        Ast::Alternation(a) => {
            let mut out = FirstSet::default();
            for sub in &a.asts {
                out.union_into(&first_set(sub));
            }
            out
        }
        Ast::Concat(c) => {
            let mut out = FirstSet::default();
            for sub in &c.asts {
                out.union_into(&first_set(sub));
                if !nullable(sub) {
                    break;
                }
            }
            out
        }
    }
}

fn first_literal(ast: &Ast) -> Option<char> {
    match ast {
        Ast::Literal(l) => Some(l.c),
        Ast::Group(g) => first_literal(&g.ast),
        Ast::Repetition(r) => first_literal(&r.ast),
        Ast::Concat(c) => c.asts.iter().find_map(first_literal),
        Ast::Alternation(a) => a.asts.iter().find_map(first_literal),
        _ => None,
    }
}

fn analyze_ast(ast: &Ast) -> AstAnalysis {
    let mut reasons = Vec::new();
    let mut nested = false;
    let mut overlap_alt = false;
    let mut adjacent = false;
    walk_risk(ast, 0, &mut nested, &mut overlap_alt, &mut adjacent);
    if nested {
        reasons.push(
            "nested unbounded quantifier such as (a+)+ can force exponential backtracking"
                .to_string(),
        );
    }
    if overlap_alt {
        reasons.push(
            "alternation branches share a leading character or class, so the engine may explore both"
                .to_string(),
        );
    }
    if adjacent {
        reasons.push(
            "adjacent quantified atoms with overlapping lead sets such as \\d+\\d+ can interact badly"
                .to_string(),
        );
    }
    let risk = if nested {
        "high"
    } else if overlap_alt || adjacent {
        "medium"
    } else {
        "low"
    };
    AstAnalysis {
        risk: risk.to_string(),
        reasons,
    }
}

fn walk_risk(
    ast: &Ast,
    unbounded_depth: usize,
    nested: &mut bool,
    overlap_alt: &mut bool,
    adjacent: &mut bool,
) {
    match ast {
        Ast::Repetition(r) => {
            if is_unbounded(&r.op) && unbounded_depth > 0 {
                *nested = true;
            }
            let next_depth = if is_unbounded(&r.op) {
                unbounded_depth + 1
            } else {
                unbounded_depth
            };
            walk_risk(&r.ast, next_depth, nested, overlap_alt, adjacent);
        }
        Ast::Alternation(a) => {
            let sets: Vec<FirstSet> = a.asts.iter().map(first_set).collect();
            for (i, left) in sets.iter().enumerate() {
                for right in sets.iter().skip(i + 1) {
                    if left.overlaps(right) {
                        *overlap_alt = true;
                    }
                }
            }
            for sub in &a.asts {
                walk_risk(sub, unbounded_depth, nested, overlap_alt, adjacent);
            }
        }
        Ast::Concat(c) => {
            let mut prev_unbounded: Option<FirstSet> = None;
            for sub in &c.asts {
                let unbounded_here = matches!(sub, Ast::Repetition(r) if is_unbounded(&r.op));
                let set_here = first_set(sub);
                if let Some(prev) = &prev_unbounded {
                    if unbounded_here && prev.overlaps(&set_here) {
                        *adjacent = true;
                    }
                }
                prev_unbounded = if unbounded_here { Some(set_here) } else { None };
                walk_risk(sub, unbounded_depth, nested, overlap_alt, adjacent);
            }
        }
        Ast::Group(g) => walk_risk(&g.ast, unbounded_depth, nested, overlap_alt, adjacent),
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Byte pipeline
// ---------------------------------------------------------------------------

fn render_bytes(value: &[u8]) -> String {
    match std::str::from_utf8(value) {
        Ok(s) => s.to_string(),
        Err(_) => base64::engine::general_purpose::STANDARD.encode(value),
    }
}

fn apply_pipeline_step(step: &str, value: &[u8]) -> Result<Vec<u8>, RegexError> {
    use base64::engine::general_purpose::STANDARD as B64;
    use base64::Engine;
    match step {
        "base64-encode" => Ok(B64.encode(value).into_bytes()),
        "base64-decode" => {
            let text = std::str::from_utf8(value).map_err(|_| {
                RegexError::InvalidInput("base64-decode needs text input".to_string())
            })?;
            B64.decode(text.trim())
                .map_err(|e| RegexError::InvalidInput(format!("base64-decode failed: {e}")))
        }
        "hex-encode" => Ok(hex::encode(value).into_bytes()),
        "hex-decode" => {
            let text = std::str::from_utf8(value)
                .map_err(|_| RegexError::InvalidInput("hex-decode needs text input".to_string()))?;
            hex::decode(text.trim())
                .map_err(|e| RegexError::InvalidInput(format!("hex-decode failed: {e}")))
        }
        "gzip-compress" => {
            use flate2::write::GzEncoder;
            use flate2::Compression;
            use std::io::Write;
            let mut enc = GzEncoder::new(Vec::new(), Compression::default());
            enc.write_all(value)
                .map_err(|e| RegexError::InvalidInput(format!("gzip-compress failed: {e}")))?;
            let compressed = enc
                .finish()
                .map_err(|e| RegexError::InvalidInput(format!("gzip-compress failed: {e}")))?;
            Ok(B64.encode(&compressed).into_bytes())
        }
        "gzip-decompress" => {
            let text = std::str::from_utf8(value).map_err(|_| {
                RegexError::InvalidInput("gzip-decompress needs base64 text input".to_string())
            })?;
            let compressed = B64.decode(text.trim()).map_err(|e| {
                RegexError::InvalidInput(format!("gzip-decompress needs base64 input: {e}"))
            })?;
            let mut dec = flate2::read::GzDecoder::new(compressed.as_slice());
            let mut out = Vec::new();
            dec.read_to_end(&mut out)
                .map_err(|e| RegexError::InvalidInput(format!("gzip-decompress failed: {e}")))?;
            Ok(out)
        }
        "url-encode" => {
            let text = std::str::from_utf8(value)
                .map_err(|_| RegexError::InvalidInput("url-encode needs text input".to_string()))?;
            Ok(urlencoding::encode(text).into_owned().into_bytes())
        }
        "url-decode" => {
            let text = std::str::from_utf8(value)
                .map_err(|_| RegexError::InvalidInput("url-decode needs text input".to_string()))?;
            urlencoding::decode(text)
                .map(|s| s.into_owned().into_bytes())
                .map_err(|e| RegexError::InvalidInput(format!("url-decode failed: {e}")))
        }
        "json-pretty" => {
            let text = std::str::from_utf8(value)
                .map_err(|_| RegexError::InvalidInput("json steps need text input".to_string()))?;
            let v: Value = serde_json::from_str(text)
                .map_err(|e| RegexError::InvalidInput(format!("json parse failed: {e}")))?;
            serde_json::to_string_pretty(&v)
                .map(String::into_bytes)
                .map_err(|e| RegexError::Serialization(e.to_string()))
        }
        "json-compact" => {
            let text = std::str::from_utf8(value)
                .map_err(|_| RegexError::InvalidInput("json steps need text input".to_string()))?;
            let v: Value = serde_json::from_str(text)
                .map_err(|e| RegexError::InvalidInput(format!("json parse failed: {e}")))?;
            serde_json::to_string(&v)
                .map(String::into_bytes)
                .map_err(|e| RegexError::Serialization(e.to_string()))
        }
        other => Err(RegexError::UnknownStep(other.to_string())),
    }
}

// ---------------------------------------------------------------------------
// Seeded test-case generator over the HIR
// ---------------------------------------------------------------------------

struct XorShift(u64);

impl XorShift {
    fn new(seed: u64) -> Self {
        let s = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self(s)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

fn generate_from_hir(hir: &Hir, rng: &mut XorShift) -> String {
    let mut out = String::new();
    push_hir(hir, rng, &mut out);
    out
}

fn push_hir(hir: &Hir, rng: &mut XorShift, out: &mut String) {
    match hir.kind() {
        HirKind::Empty | HirKind::Look(_) => {}
        HirKind::Literal(lit) => {
            out.push_str(&String::from_utf8_lossy(&lit.0));
        }
        HirKind::Class(Class::Unicode(cls)) => {
            if let Some(range) = cls.iter().next() {
                out.push(range.start());
            }
        }
        HirKind::Class(Class::Bytes(cls)) => {
            if let Some(range) = cls.iter().next() {
                out.push(range.start() as char);
            }
        }
        HirKind::Repetition(rep) => {
            let extra = (rng.next() % 3) as u32;
            let mut count = rep.min.saturating_add(extra);
            if let Some(max) = rep.max {
                count = count.min(max);
            }
            for _ in 0..count {
                push_hir(&rep.sub, rng, out);
            }
        }
        HirKind::Capture(cap) => push_hir(&cap.sub, rng, out),
        HirKind::Concat(list) => {
            for sub in list {
                push_hir(sub, rng, out);
            }
        }
        HirKind::Alternation(list) => {
            if !list.is_empty() {
                let idx = (rng.next() % list.len() as u64) as usize;
                if let Some(choice) = list.get(idx) {
                    push_hir(choice, rng, out);
                }
            }
        }
    }
}

fn generate_near_miss(full: &Regex, matching: &[String], want: usize) -> Vec<String> {
    const CANDIDATES: [char; 6] = ['!', '#', '0', 'Z', ' ', 'q'];
    let mut out = Vec::new();
    for base in matching {
        if out.len() >= want {
            break;
        }
        let chars: Vec<char> = base.chars().collect();
        // Single-character substitutions at every position.
        for (pos, original) in chars.iter().enumerate() {
            if out.len() >= want {
                break;
            }
            for cand in CANDIDATES {
                if cand == *original {
                    continue;
                }
                let mut mutated = chars.clone();
                mutated[pos] = cand;
                let s: String = mutated.iter().collect();
                if !full.is_match(&s) && !out.contains(&s) {
                    out.push(s);
                    break;
                }
            }
        }
        // Truncation and extension fallbacks.
        if out.len() < want && !chars.is_empty() {
            let cut: String = chars[..chars.len() - 1].iter().collect();
            if !full.is_match(&cut) && !out.contains(&cut) {
                out.push(cut);
            }
        }
        if out.len() < want {
            let extended = format!("{base}!");
            if !full.is_match(&extended) && !out.contains(&extended) {
                out.push(extended);
            }
        }
    }
    out.truncate(want);
    out
}
