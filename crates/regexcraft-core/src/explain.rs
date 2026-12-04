//! AST-based pattern explainer, regex flags, multi-match extractor,
//! capture-group substitution preview, and multi-language code export.

use crate::error::RegexError;
use crate::model::GroupEntry;
use regex_automata::meta::Regex;
use regex_syntax::ast::{
    parse::Parser as AstParser, AssertionKind, Ast, ClassBracketed, ClassPerlKind, ClassSet,
    ClassSetItem, ClassSetUnion, GroupKind, RepetitionKind, RepetitionRange,
};
use serde::{Deserialize, Serialize};

/// Regex compilation flags exposed in the Studio UI, CLI, and MCP.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegexFlags {
    pub case_insensitive: bool,
    pub multi_line: bool,
    pub dot_matches_new_line: bool,
    pub ignore_whitespace: bool,
}

impl RegexFlags {
    pub fn flag_string(self) -> String {
        let mut s = String::new();
        if self.case_insensitive {
            s.push('i');
        }
        if self.multi_line {
            s.push('m');
        }
        if self.dot_matches_new_line {
            s.push('s');
        }
        if self.ignore_whitespace {
            s.push('x');
        }
        s
    }

    pub fn from_str_flags(raw: &str) -> Self {
        let mut f = Self::default();
        for ch in raw.chars() {
            match ch {
                'i' | 'I' => f.case_insensitive = true,
                'm' | 'M' => f.multi_line = true,
                's' | 'S' => f.dot_matches_new_line = true,
                'x' | 'X' => f.ignore_whitespace = true,
                _ => {}
            }
        }
        f
    }

    /// Wrap a pattern with an inline `(?imsx)` flag prefix when any flag is set.
    pub fn apply_to(self, pattern: &str) -> String {
        let fs = self.flag_string();
        if fs.is_empty() {
            pattern.to_string()
        } else {
            format!("(?{fs}){pattern}")
        }
    }
}

/// One node in the human-readable AST breakdown of a regular expression.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExplainToken {
    pub depth: usize,
    pub token: String,
    pub kind: String,
    pub description: String,
    pub start: usize,
    pub end: usize,
}

/// All matches across a (possibly multiline) haystack with per-match groups.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchRecord {
    pub index: usize,
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub groups: Vec<GroupEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllMatchesResult {
    pub pattern: String,
    pub flags: String,
    pub match_count: usize,
    pub matches: Vec<MatchRecord>,
}

/// Live substitution preview result (`$0`, `$1`, `${name}`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplaceResult {
    pub pattern: String,
    pub replacement: String,
    pub flags: String,
    pub replace_all: bool,
    pub replacements_made: usize,
    pub output: String,
}

/// Supported target languages for ready-to-paste code export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CodeLang {
    Rust,
    Python,
    JavaScript,
    Go,
    PowerShell,
    Ripgrep,
}

impl CodeLang {
    pub const ALL: [Self; 6] = [
        Self::Rust,
        Self::Python,
        Self::JavaScript,
        Self::Go,
        Self::PowerShell,
        Self::Ripgrep,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::Python => "Python",
            Self::JavaScript => "JavaScript",
            Self::Go => "Go",
            Self::PowerShell => "PowerShell",
            Self::Ripgrep => "ripgrep (rg)",
        }
    }
}

/// Walk the regex AST and produce a plain-English explanation of each construct.
pub fn explain_pattern(pattern: &str) -> Result<Vec<ExplainToken>, RegexError> {
    let ast = AstParser::new()
        .parse(pattern)
        .map_err(|e| RegexError::InvalidPattern(e.to_string()))?;
    let mut out = Vec::new();
    walk_ast(&ast, pattern, 0, &mut out);
    Ok(out)
}

fn slice_span(pattern: &str, start: usize, end: usize) -> String {
    pattern.get(start..end).unwrap_or("").to_string()
}

fn walk_ast(ast: &Ast, src: &str, depth: usize, out: &mut Vec<ExplainToken>) {
    match ast {
        Ast::Empty(_) => {}
        Ast::Flags(sf) => {
            let s = sf.span.start.offset;
            let e = sf.span.end.offset;
            out.push(ExplainToken {
                depth,
                token: slice_span(src, s, e),
                kind: "flags".to_string(),
                description:
                    "Modify inline matching flags (e.g. i=ignore case, m=multiline, s=dotall)"
                        .to_string(),
                start: s,
                end: e,
            });
        }
        Ast::Literal(lit) => {
            let s = lit.span.start.offset;
            let e = lit.span.end.offset;
            out.push(ExplainToken {
                depth,
                token: slice_span(src, s, e),
                kind: "literal".to_string(),
                description: format!("Matches the literal character {:?}", lit.c),
                start: s,
                end: e,
            });
        }
        Ast::Dot(sp) => {
            let s = sp.start.offset;
            let e = sp.end.offset;
            out.push(ExplainToken {
                depth,
                token: ".".to_string(),
                kind: "wildcard".to_string(),
                description:
                    "Matches any single character (except newline unless `s` flag is enabled)"
                        .to_string(),
                start: s,
                end: e,
            });
        }
        Ast::Assertion(a) => {
            let s = a.span.start.offset;
            let e = a.span.end.offset;
            let desc = match a.kind {
                AssertionKind::StartLine => "Start of line (or start of text without `m` flag)",
                AssertionKind::EndLine => "End of line (or end of text without `m` flag)",
                AssertionKind::StartText => "Absolute start of text (\\A)",
                AssertionKind::EndText => "Absolute end of text (\\z)",
                AssertionKind::WordBoundary => "Word boundary (between word and non-word char)",
                AssertionKind::NotWordBoundary => "Not a word boundary",
                _ => "Zero-width position assertion",
            };
            out.push(ExplainToken {
                depth,
                token: slice_span(src, s, e),
                kind: "anchor".to_string(),
                description: desc.to_string(),
                start: s,
                end: e,
            });
        }
        Ast::ClassPerl(cp) => {
            let s = cp.span.start.offset;
            let e = cp.span.end.offset;
            let base = match cp.kind {
                ClassPerlKind::Digit => "digit (0-9)",
                ClassPerlKind::Space => "whitespace character (space, tab, newline)",
                ClassPerlKind::Word => "word character (letter, digit, or underscore)",
            };
            let desc = if cp.negated {
                format!("Matches any NON-{base}")
            } else {
                format!("Matches any {base}")
            };
            out.push(ExplainToken {
                depth,
                token: slice_span(src, s, e),
                kind: "class".to_string(),
                description: desc,
                start: s,
                end: e,
            });
        }
        Ast::ClassUnicode(cu) => {
            let s = cu.span.start.offset;
            let e = cu.span.end.offset;
            let prefix = if cu.negated { "NOT in" } else { "in" };
            out.push(ExplainToken {
                depth,
                token: slice_span(src, s, e),
                kind: "unicode".to_string(),
                description: format!("Matches a character {prefix} Unicode class"),
                start: s,
                end: e,
            });
        }
        Ast::ClassBracketed(cb) => {
            let s = cb.span.start.offset;
            let e = cb.span.end.offset;
            out.push(ExplainToken {
                depth,
                token: slice_span(src, s, e),
                kind: "class".to_string(),
                description: describe_bracketed_class(cb),
                start: s,
                end: e,
            });
        }
        Ast::Repetition(rep) => {
            let s = rep.span.start.offset;
            let e = rep.span.end.offset;
            let quant = match &rep.op.kind {
                RepetitionKind::ZeroOrOne => "0 or 1 times (optional)".to_string(),
                RepetitionKind::ZeroOrMore => "0 or more times".to_string(),
                RepetitionKind::OneOrMore => "1 or more times".to_string(),
                RepetitionKind::Range(r) => match r {
                    RepetitionRange::Exactly(n) => format!("exactly {n} times"),
                    RepetitionRange::AtLeast(n) => format!("at least {n} times"),
                    RepetitionRange::Bounded(lo, hi) => format!("between {lo} and {hi} times"),
                },
            };
            let greed = if rep.greedy {
                "greedy"
            } else {
                "lazy / non-greedy"
            };
            out.push(ExplainToken {
                depth,
                token: slice_span(src, s, e),
                kind: "quantifier".to_string(),
                description: format!("Repeat inner expression {quant} ({greed})"),
                start: s,
                end: e,
            });
            walk_ast(&rep.ast, src, depth + 1, out);
        }
        Ast::Group(g) => {
            let s = g.span.start.offset;
            let e = g.span.end.offset;
            let (kind, desc) = match &g.kind {
                GroupKind::CaptureIndex(idx) => (
                    "group",
                    format!("Capturing group #{idx} (extractable as ${idx})"),
                ),
                GroupKind::CaptureName { name, .. } => (
                    "named_group",
                    format!(
                        "Named capturing group '{}' (group #{}, extractable as ${{{}}})",
                        name.name, name.index, name.name
                    ),
                ),
                GroupKind::NonCapturing(_) => (
                    "non_cap_group",
                    "Non-capturing group (groups tokens without creating a capture)".to_string(),
                ),
            };
            out.push(ExplainToken {
                depth,
                token: slice_span(src, s, e),
                kind: kind.to_string(),
                description: desc,
                start: s,
                end: e,
            });
            walk_ast(&g.ast, src, depth + 1, out);
        }
        Ast::Alternation(alt) => {
            let s = alt.span.start.offset;
            let e = alt.span.end.offset;
            out.push(ExplainToken {
                depth,
                token: slice_span(src, s, e),
                kind: "alternation".to_string(),
                description: format!(
                    "Match any 1 of {} alternatives (left to right)",
                    alt.asts.len()
                ),
                start: s,
                end: e,
            });
            for (idx, branch) in alt.asts.iter().enumerate() {
                let bs = branch.span().start.offset;
                let be = branch.span().end.offset;
                out.push(ExplainToken {
                    depth: depth + 1,
                    token: slice_span(src, bs, be),
                    kind: "branch".to_string(),
                    description: format!("Alternative #{}", idx + 1),
                    start: bs,
                    end: be,
                });
                walk_ast(branch, src, depth + 2, out);
            }
        }
        Ast::Concat(cat) => {
            // Merge runs of consecutive plain literals into one readable token!
            let mut idx = 0;
            while idx < cat.asts.len() {
                if let Ast::Literal(first) = &cat.asts[idx] {
                    let mut text = String::new();
                    text.push(first.c);
                    let start = first.span.start.offset;
                    let mut end = first.span.end.offset;
                    let mut next = idx + 1;
                    while next < cat.asts.len() {
                        if let Ast::Literal(lit) = &cat.asts[next] {
                            text.push(lit.c);
                            end = lit.span.end.offset;
                            next += 1;
                        } else {
                            break;
                        }
                    }
                    let desc = if text.chars().count() == 1 {
                        format!("Matches the literal character {text:?}")
                    } else {
                        format!("Matches the literal text {text:?}")
                    };
                    out.push(ExplainToken {
                        depth,
                        token: slice_span(src, start, end),
                        kind: "literal".to_string(),
                        description: desc,
                        start,
                        end,
                    });
                    idx = next;
                } else {
                    walk_ast(&cat.asts[idx], src, depth, out);
                    idx += 1;
                }
            }
        }
    }
}

fn describe_bracketed_class(cb: &ClassBracketed) -> String {
    let mut parts = Vec::new();
    if let ClassSet::Item(ClassSetItem::Union(ClassSetUnion { items, .. })) = &cb.kind {
        for item in items.iter().take(6) {
            match item {
                ClassSetItem::Literal(l) => parts.push(format!("{:?}", l.c)),
                ClassSetItem::Range(r) => parts.push(format!("{}..{}", r.start.c, r.end.c)),
                ClassSetItem::Perl(p) => parts.push(format!("{:?}", p.kind).to_lowercase()),
                _ => parts.push("char-set".to_string()),
            }
        }
    }
    let summary = if parts.is_empty() {
        "the specified characters".to_string()
    } else {
        parts.join(", ")
    };
    if cb.negated {
        format!("Matches any single character EXCEPT: {summary}")
    } else {
        format!("Matches any single character in: {summary}")
    }
}

/// Find every match and its numbered + named capture groups across the haystack.
pub fn find_all_matches(
    pattern: &str,
    haystack: &str,
    flags: RegexFlags,
) -> Result<AllMatchesResult, RegexError> {
    let effective = flags.apply_to(pattern);
    let re = Regex::new(&effective).map_err(|e| RegexError::InvalidPattern(e.to_string()))?;
    let names = extract_capture_names(&effective)?;

    let mut matches = Vec::new();
    for (idx, caps) in re.captures_iter(haystack).enumerate() {
        let Some(full) = caps.get_group(0) else {
            continue;
        };
        let mut groups = Vec::new();
        for g in 1..caps.group_len() {
            let span = caps.get_group(g);
            groups.push(GroupEntry {
                index: g,
                name: names.get(g).cloned().flatten(),
                start: span.map(|s| s.start),
                end: span.map(|s| s.end),
                value: span
                    .and_then(|s| haystack.get(s.start..s.end))
                    .map(str::to_string),
            });
        }
        matches.push(MatchRecord {
            index: idx + 1,
            start: full.start,
            end: full.end,
            text: haystack.get(full.start..full.end).unwrap_or("").to_string(),
            groups,
        });
    }

    Ok(AllMatchesResult {
        pattern: pattern.to_string(),
        flags: flags.flag_string(),
        match_count: matches.len(),
        matches,
    })
}

/// Perform live regex substitution supporting `$$`, `$0`, `$1..$N`, and `${name}` / `$name`.
pub fn replace_preview(
    pattern: &str,
    haystack: &str,
    replacement: &str,
    flags: RegexFlags,
    replace_all: bool,
) -> Result<ReplaceResult, RegexError> {
    let all = find_all_matches(pattern, haystack, flags)?;
    let mut out = String::with_capacity(haystack.len());
    let mut cursor = 0usize;
    let mut made = 0usize;

    for m in &all.matches {
        if m.start < cursor {
            continue;
        }
        if let Some(prefix) = haystack.get(cursor..m.start) {
            out.push_str(prefix);
        }
        out.push_str(&expand_replacement(replacement, m));
        cursor = m.end;
        made += 1;
        if !replace_all {
            break;
        }
    }
    if let Some(tail) = haystack.get(cursor..) {
        out.push_str(tail);
    }

    Ok(ReplaceResult {
        pattern: pattern.to_string(),
        replacement: replacement.to_string(),
        flags: flags.flag_string(),
        replace_all,
        replacements_made: made,
        output: out,
    })
}

fn expand_replacement(template: &str, m: &MatchRecord) -> String {
    let mut out = String::with_capacity(template.len());
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' && i + 1 < bytes.len() {
            let next = bytes[i + 1];
            if next == b'$' {
                out.push('$');
                i += 2;
                continue;
            }
            if next == b'{' {
                if let Some(rel_close) = template[i + 2..].find('}') {
                    let key = &template[i + 2..i + 2 + rel_close];
                    append_capture(&mut out, key, m);
                    i = i + 2 + rel_close + 1;
                    continue;
                }
            }
            if next.is_ascii_digit() {
                let mut end = i + 2;
                while end < bytes.len() && bytes[end].is_ascii_digit() {
                    end += 1;
                }
                let key = &template[i + 1..end];
                append_capture(&mut out, key, m);
                i = end;
                continue;
            }
            if next.is_ascii_alphabetic() || next == b'_' {
                let mut end = i + 2;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
                {
                    end += 1;
                }
                let key = &template[i + 1..end];
                append_capture(&mut out, key, m);
                i = end;
                continue;
            }
        }
        if let Some(ch) = template[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn append_capture(out: &mut String, key: &str, m: &MatchRecord) {
    if key == "0" {
        out.push_str(&m.text);
        return;
    }
    if let Ok(idx) = key.parse::<usize>() {
        if let Some(g) = m.groups.iter().find(|g| g.index == idx) {
            if let Some(val) = &g.value {
                out.push_str(val);
            }
        }
        return;
    }
    if let Some(g) = m.groups.iter().find(|g| g.name.as_deref() == Some(key)) {
        if let Some(val) = &g.value {
            out.push_str(val);
        }
    }
}

fn extract_capture_names(pattern: &str) -> Result<Vec<Option<String>>, RegexError> {
    let ast = AstParser::new()
        .parse(pattern)
        .map_err(|e| RegexError::InvalidPattern(e.to_string()))?;
    let mut names: Vec<Option<String>> = vec![None];
    collect_names(&ast, &mut names);
    Ok(names)
}

fn collect_names(ast: &Ast, out: &mut Vec<Option<String>>) {
    match ast {
        Ast::Group(g) => {
            match &g.kind {
                GroupKind::CaptureIndex(_) => out.push(None),
                GroupKind::CaptureName { name, .. } => out.push(Some(name.name.clone())),
                GroupKind::NonCapturing(_) => {}
            }
            collect_names(&g.ast, out);
        }
        Ast::Concat(c) => {
            for a in &c.asts {
                collect_names(a, out);
            }
        }
        Ast::Alternation(a) => {
            for b in &a.asts {
                collect_names(b, out);
            }
        }
        Ast::Repetition(r) => collect_names(&r.ast, out),
        _ => {}
    }
}

/// Generate copy-ready code for the active pattern and flags in 6 languages/tools.
pub fn generate_code_snippet(pattern: &str, flags: RegexFlags, lang: CodeLang) -> String {
    let effective = flags.apply_to(pattern);
    let escaped_dq = pattern.replace('\\', "\\\\").replace('"', "\\\"");
    match lang {
        CodeLang::Rust => format!(
            "use regex::Regex;\n\n\
             let re = Regex::new(r#\"{effective}\"#)?;\n\
             for caps in re.captures_iter(haystack) {{\n\
             \x20   println!(\"match: {{}}\", &caps[0]);\n\
             }}"
        ),
        CodeLang::Python => {
            let mut py_flags = Vec::new();
            if flags.case_insensitive {
                py_flags.push("re.IGNORECASE");
            }
            if flags.multi_line {
                py_flags.push("re.MULTILINE");
            }
            if flags.dot_matches_new_line {
                py_flags.push("re.DOTALL");
            }
            if flags.ignore_whitespace {
                py_flags.push("re.VERBOSE");
            }
            let flag_arg = if py_flags.is_empty() {
                String::new()
            } else {
                format!(", {}", py_flags.join(" | "))
            };
            format!(
                "import re\n\n\
                 pattern = re.compile(r\"{}\"{flag_arg})\n\
                 for m in pattern.finditer(haystack):\n\
                 \x20   print(m.group(0), m.groupdict())",
                pattern.replace('"', "\\\"")
            )
        }
        CodeLang::JavaScript => {
            let js_pattern = pattern.replace("(?P<", "(?<").replace('/', "\\/");
            let mut js_flags = String::from("g");
            if flags.case_insensitive {
                js_flags.push('i');
            }
            if flags.multi_line {
                js_flags.push('m');
            }
            if flags.dot_matches_new_line {
                js_flags.push('s');
            }
            format!(
                "const re = /{js_pattern}/{js_flags};\n\
                 for (const m of haystack.matchAll(re)) {{\n\
                 \x20 console.log(m[0], m.groups);\n\
                 }}"
            )
        }
        CodeLang::Go => format!(
            "package main\n\n\
             import (\n\
             \x20   \"fmt\"\n\
             \x20   \"regexp\"\n\
             )\n\n\
             var re = regexp.MustCompile(`{effective}`)\n\
             // matches := re.FindAllStringSubmatch(haystack, -1)\n\
             // fmt.Println(matches)"
        ),
        CodeLang::PowerShell => {
            let op = if flags.case_insensitive {
                "-imatch"
            } else {
                "-cmatch"
            };
            format!(
                "$pattern = '{pattern}'\n\
                 if ($haystack {op} $pattern) {{\n\
                 \x20   $Matches\n\
                 }}"
            )
        }
        CodeLang::Ripgrep => {
            let mut rg_flags = Vec::new();
            if flags.case_insensitive {
                rg_flags.push("-i");
            }
            if flags.multi_line || flags.dot_matches_new_line {
                rg_flags.push("-U");
            }
            if flags.dot_matches_new_line {
                rg_flags.push("--multiline-dotall");
            }
            let prefix = if rg_flags.is_empty() {
                String::new()
            } else {
                format!("{} ", rg_flags.join(" "))
            };
            format!("rg {prefix}\"{escaped_dq}\" .")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explain_pattern_breaks_down_named_groups_and_quantifiers() {
        let tokens = explain_pattern(r"(?P<user>\w+)@(?P<host>\w+)").unwrap_or_default();
        assert!(tokens.len() >= 4);
        assert!(tokens
            .iter()
            .any(|t| t.kind == "named_group" && t.description.contains("user")));
        assert!(tokens.iter().any(|t| t.kind == "quantifier"));
    }

    #[test]
    fn find_all_matches_handles_multiline_and_flags() {
        let flags = RegexFlags {
            case_insensitive: true,
            ..RegexFlags::default()
        };
        let res = find_all_matches(
            r"(?P<level>error|warn): (?P<msg>.+)",
            "INFO: ok\nERROR: disk full\nwarn: high temp",
            flags,
        );
        assert!(res.is_ok());
        if let Ok(r) = res {
            assert_eq!(r.match_count, 2);
            assert_eq!(r.matches[0].groups[0].value.as_deref(), Some("ERROR"));
            assert_eq!(r.matches[1].groups[1].value.as_deref(), Some("high temp"));
        }
    }

    #[test]
    fn replace_preview_expands_numbered_and_named_groups() {
        let res = replace_preview(
            r"(?P<user>\w+)@(?P<host>\w+)\.(\w+)",
            "mail alice@example.com and bob@test.org",
            "${user} at $2 [.$3]",
            RegexFlags::default(),
            true,
        );
        assert!(res.is_ok());
        if let Ok(r) = res {
            assert_eq!(r.replacements_made, 2);
            assert_eq!(
                r.output,
                "mail alice at example [.com] and bob at test [.org]"
            );
        }
    }

    #[test]
    fn code_generator_emits_all_languages() {
        let flags = RegexFlags {
            case_insensitive: true,
            ..RegexFlags::default()
        };
        for lang in CodeLang::ALL {
            let code = generate_code_snippet(r"(?P<id>\d+)", flags, lang);
            assert!(!code.trim().is_empty());
        }
    }
}
