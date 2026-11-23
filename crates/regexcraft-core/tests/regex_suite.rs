//! Integration suite for RegexCraft L1 core.

use regexcraft_core::{RegexEngine, DEFAULT_HAYSTACK, DEFAULT_PATTERN};
use std::path::PathBuf;

fn temp_db(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("regexcraft_core_{tag}_{}.db", std::process::id()));
    p
}

#[test]
fn tracer_reports_spans_for_email_pattern() {
    let mut eng = RegexEngine::default();
    let trace = eng.trace_regex(DEFAULT_PATTERN, DEFAULT_HAYSTACK, 512);
    assert!(trace.is_ok());
    if let Ok(t) = trace {
        assert_eq!(t.match_count, 1);
        assert_eq!(t.first_match_start, Some(8));
        assert_eq!(t.first_match_end, Some(25));
        assert_eq!(t.matched_text.as_deref(), Some("alice@example.com"));
        assert!(!t.truncated);
        for s in &t.steps {
            assert!(DEFAULT_HAYSTACK.is_char_boundary(s.pos));
        }
        assert!(t.steps.iter().any(|s| s.in_match));
        assert_eq!(t.step_count, t.steps.len());
    }
}

#[test]
fn group_table_extracts_named_and_numbered_groups() {
    let mut eng = RegexEngine::default();
    let table = eng.extract_groups(r"(?P<user>\w+)@(?P<host>\w+)", "alice@example");
    assert!(table.is_ok());
    if let Ok(t) = table {
        assert!(t.matched);
        assert_eq!(t.full_match.as_deref(), Some("alice@example"));
        assert_eq!(t.groups.len(), 2);
        assert_eq!(t.groups[0].name.as_deref(), Some("user"));
        assert_eq!(t.groups[0].value.as_deref(), Some("alice"));
        assert_eq!(t.groups[1].name.as_deref(), Some("host"));
        assert_eq!(t.groups[1].value.as_deref(), Some("example"));
    }
}

#[test]
fn group_table_reports_no_match_cleanly() {
    let mut eng = RegexEngine::default();
    let table = eng.extract_groups(r"\d+", "no digits here");
    assert!(table.is_ok());
    if let Ok(t) = table {
        assert!(!t.matched);
        assert!(t.groups.is_empty());
    }
}

#[test]
fn backtrack_detector_flags_nested_quantifier_but_clears_plain_pattern() {
    let mut eng = RegexEngine::default();
    let evil = eng.check_backtrack(r"(a+)+$");
    assert!(evil.is_ok());
    if let Ok(r) = evil {
        assert_eq!(r.risk, "high");
        assert!(!r.reasons.is_empty());
        assert!(r.evil_input.ends_with('!'));
        assert_eq!(r.probes.len(), 5);
        assert!(!r.verdict.is_empty());
    }

    let mut eng2 = RegexEngine::default();
    let plain = eng2.check_backtrack(r"hello \w+");
    assert!(plain.is_ok());
    if let Ok(r) = plain {
        assert_eq!(r.risk, "low");
        assert!(r.reasons.is_empty());
    }
}

#[test]
fn backtrack_detector_flags_overlapping_alternation() {
    let mut eng = RegexEngine::default();
    let report = eng.check_backtrack(r"(a|a)+b");
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert!(r.risk == "medium" || r.risk == "high");
        assert!(!r.reasons.is_empty());
    }
}

#[test]
fn pipeline_round_trips_base64_hex_gzip_url_and_json() {
    let mut eng = RegexEngine::default();
    let b64 = eng.run_pipeline("hello", "base64-encode, base64-decode");
    assert!(b64.is_ok());
    if let Ok(r) = b64 {
        assert_eq!(r.output, "hello");
    }

    let hexed = eng.run_pipeline("hello", "hex-encode, hex-decode");
    assert!(hexed.is_ok());
    if let Ok(r) = hexed {
        assert_eq!(r.output, "hello");
        assert_eq!(r.steps_applied.len(), 2);
    }

    let gz = eng.run_pipeline("hello gzip world", "gzip-compress, gzip-decompress");
    assert!(gz.is_ok());
    if let Ok(r) = gz {
        assert_eq!(r.output, "hello gzip world");
    }

    let url = eng.run_pipeline("a b+c", "url-encode, url-decode");
    assert!(url.is_ok());
    if let Ok(r) = url {
        assert_eq!(r.output, "a b+c");
    }

    let pretty = eng.run_pipeline(r#"{"a":1}"#, "json-pretty");
    assert!(pretty.is_ok());
    if let Ok(r) = pretty {
        assert!(r.output.contains('\n'));
        let compact = eng.run_pipeline(&r.output, "json-compact");
        assert!(compact.is_ok());
        if let Ok(c) = compact {
            assert_eq!(c.output, r#"{"a":1}"#);
        }
    }
}

#[test]
fn pipeline_rejects_unknown_steps() {
    let mut eng = RegexEngine::default();
    assert!(eng.run_pipeline("x", "frobnicate").is_err());
    assert!(eng.run_pipeline("x", "").is_err());
}

#[test]
fn generator_emits_matching_strings_that_match_and_near_miss_strings_that_do_not() {
    let mut eng = RegexEngine::default();
    let gena = eng.gen_tests(r"[a-z]+@[a-z]+\.[a-z]+", 5, 42);
    assert!(gena.is_ok());
    if let Ok(g) = gena {
        assert_eq!(g.matching.len(), 5);
        for s in &g.matching {
            let check = eng.extract_groups(r"[a-z]+@[a-z]+\.[a-z]+", s);
            assert!(check.is_ok());
            if let Ok(c) = check {
                assert!(c.matched);
            }
        }
        assert!(!g.near_miss.is_empty());
        let anchored = format!("\\A(?:{})\\z", r"[a-z]+@[a-z]+\.[a-z]+");
        for s in &g.near_miss {
            let check = eng.extract_groups(&anchored, s);
            assert!(check.is_ok());
            if let Ok(c) = check {
                assert!(!c.matched);
            }
        }
    }
}

#[test]
fn sessions_save_list_and_load_round_trip() {
    let db = temp_db("sessions");
    let mut eng = RegexEngine::open_or_seed(&db).unwrap_or_default();
    let saved = eng.save_session(&db, "welcome-mail", DEFAULT_PATTERN, DEFAULT_HAYSTACK);
    assert!(saved.is_ok());

    let listed = regexcraft_core::list_sessions(&db).unwrap_or_default();
    assert!(listed.iter().any(|s| s.name == "welcome-mail"));

    let mut eng2 = RegexEngine::open_or_seed(&db).unwrap_or_default();
    let loaded = regexcraft_core::Command::LoadSave {
        name: "welcome-mail".to_string(),
    }
    .dispatch(&mut eng2, &db);
    assert!(loaded.is_ok());
    if let Ok(v) = loaded {
        assert_eq!(v["pattern"].as_str(), Some(DEFAULT_PATTERN));
    }
    assert!(regexcraft_core::Command::LoadSave {
        name: "missing".to_string(),
    }
    .dispatch(&mut eng2, &db)
    .is_err());
    let _ = std::fs::remove_file(&db);
}
