//! Domain models for RegexCraft: execution traces, capture-group tables,
//! backtracking risk reports, byte pipelines, and generated test cases.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Execution trace
// ---------------------------------------------------------------------------

/// One position of the incremental execution trace over the haystack.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceStep {
    pub step: usize,
    pub pos: usize,
    pub current_char: Option<String>,
    pub in_match: bool,
    pub match_start: Option<usize>,
    pub match_end: Option<usize>,
    pub action: String,
}

/// Full execution trace of a pattern run against one haystack.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceResult {
    pub pattern: String,
    pub haystack: String,
    pub match_count: usize,
    pub first_match_start: Option<usize>,
    pub first_match_end: Option<usize>,
    pub matched_text: Option<String>,
    pub steps: Vec<TraceStep>,
    pub step_count: usize,
    pub truncated: bool,
}

// ---------------------------------------------------------------------------
// Capture groups
// ---------------------------------------------------------------------------

/// One row of the capture-group table.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupEntry {
    pub index: usize,
    pub name: Option<String>,
    pub start: Option<usize>,
    pub end: Option<usize>,
    pub value: Option<String>,
}

/// Capture-group table for the leftmost match of a pattern.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupTable {
    pub pattern: String,
    pub haystack: String,
    pub matched: bool,
    pub full_match: Option<String>,
    pub match_start: Option<usize>,
    pub match_end: Option<usize>,
    pub groups: Vec<GroupEntry>,
}

// ---------------------------------------------------------------------------
// Backtracking risk lab
// ---------------------------------------------------------------------------

/// Timed probe over a crafted evil input, capped at a small step budget.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeSample {
    pub pump_len: usize,
    pub haystack_len: usize,
    pub micros: u128,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktrackReport {
    pub pattern: String,
    pub risk: String,
    pub reasons: Vec<String>,
    pub evil_input: String,
    pub probes: Vec<ProbeSample>,
    pub probe_steps: usize,
    pub growth_ratio: f64,
    pub verdict: String,
}

// ---------------------------------------------------------------------------
// Byte pipeline
// ---------------------------------------------------------------------------

/// Result of running a chained byte pipeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineResult {
    pub input: String,
    pub steps_applied: Vec<String>,
    pub intermediate: Vec<String>,
    pub output: String,
}

// ---------------------------------------------------------------------------
// Test-case generator
// ---------------------------------------------------------------------------

/// Matching and near-miss strings generated for one pattern.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenTestsResult {
    pub pattern: String,
    pub seed: u64,
    pub matching: Vec<String>,
    pub near_miss: Vec<String>,
}

// ---------------------------------------------------------------------------
// Saved sessions
// ---------------------------------------------------------------------------

/// One named pattern/haystack session stored in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSession {
    pub name: String,
    pub pattern: String,
    pub haystack: String,
}

/// Parse a pipeline step list such as "base64-encode, gzip-compress".
pub fn parse_pipeline_steps(raw: &str) -> Vec<String> {
    raw.split([',', '+', '|', '>'])
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Canonical list of pipeline steps this engine supports.
pub fn supported_pipeline_steps() -> Vec<&'static str> {
    vec![
        "base64-encode",
        "base64-decode",
        "hex-encode",
        "hex-decode",
        "gzip-compress",
        "gzip-decompress",
        "url-encode",
        "url-decode",
        "json-pretty",
        "json-compact",
    ]
}
