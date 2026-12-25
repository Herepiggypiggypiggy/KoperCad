//! "Why is it like this?": for a variable, the statements of the program text that write it and
//! the current value of everything each one reads. It works on the text and the running values, so
//! it needs no extra bookkeeping in the scan, and it answers the first question a learner asks of
//! an output that is off: which of the conditions is holding it.
//!
//! Limits: it finds a plain `name := expression;` in Structured Text and a coil `(name)`, `(S name)`,
//! `(R name)` or `(/name)` in a ladder rung line. A variable written only through a block call
//! (`t(IN := x)`, then `t.Q`) shows the call's inputs when asked for the instance; a variable
//! written through an array index is not followed.

use super::Runtime;

/// One statement that writes the variable.
#[derive(Debug, Clone, PartialEq)]
pub struct WhyLine {
    pub line: u32,
    /// The statement as written, comments removed, on one line.
    pub text: String,
    /// What it reads, in order of appearance, with the value now.
    pub operands: Vec<(String, String)>,
}

const WORDS: [&str; 22] = [
    "AND", "OR", "NOT", "XOR", "MOD", "TRUE", "FALSE", "IF", "THEN", "ELSE", "ELSIF", "END_IF",
    "CASE", "OF", "WHILE", "DO", "FOR", "TO", "BY", "RETURN", "EXIT", "S",
];

fn strip(line: &str) -> String {
    let mut s = line.to_owned();
    while let (Some(a), Some(b)) = (s.find("(*"), s.find("*)")) {
        if b < a {
            break;
        }
        s.replace_range(a..b + 2, " ");
    }
    if let Some(p) = s.find("//") {
        s.truncate(p);
    }
    s
}

/// Identifier tokens of `text` (letters, digits, underscore, dots between parts).
fn identifiers(text: &str) -> Vec<String> {
    let b: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let mut in_text = false;
    while i < b.len() {
        let c = b[i];
        if c == '\'' {
            in_text = !in_text;
            i += 1;
            continue;
        }
        if in_text {
            i += 1;
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == '_' || b[i] == '.') {
                i += 1;
            }
            let word: String = b[start..i].iter().collect();
            let word = word.trim_end_matches('.').to_owned();
            // A time literal (T#5s) or a typed literal starts after a `#`.
            let after_hash = start > 0 && b[start - 1] == '#';
            let type_prefix = b.get(i) == Some(&'#');
            if !after_hash && !type_prefix && !WORDS.contains(&word.to_ascii_uppercase().as_str()) {
                out.push(word);
            }
        } else if c == '#' {
            // Skip a literal such as T#1m30s or 16#FF.
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == '_') {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    out
}

fn operands(rt: &Runtime, text: &str) -> Vec<(String, String)> {
    let mut seen: Vec<(String, String)> = Vec::new();
    for id in identifiers(text) {
        if seen.iter().any(|(n, _)| n.eq_ignore_ascii_case(&id)) {
            continue;
        }
        if let Some(v) = rt.value_of(&id) {
            seen.push((id, v.to_string()));
        }
    }
    seen
}

/// The statements of `source` that write `name`, with the value of each operand in `rt` now.
/// Empty when the program text has none.
pub fn why(source: &str, rt: &Runtime, name: &str) -> Vec<WhyLine> {
    let lines: Vec<String> = source.lines().map(strip).collect();
    let target = name.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim();
        let lower = t.to_ascii_lowercase();
        // Structured Text: `name := ...;`, possibly over several lines.
        if let Some(rest) = lower.strip_prefix(&target)
            && rest.trim_start().starts_with(":=")
            && !t.contains("VAR")
        {
            let mut text = t.to_owned();
            let first = i;
            while !text.contains(';') && i + 1 < lines.len() {
                i += 1;
                text.push(' ');
                text.push_str(lines[i].trim());
            }
            let rhs = text
                .split_once(":=")
                .map_or("", |p| p.1)
                .trim_end_matches(';');
            out.push(WhyLine {
                line: first as u32 + 1,
                operands: operands(rt, rhs),
                text: text.trim_end_matches(';').to_owned(),
            });
        } else if let Some(coil) = ladder_coil(t, &target) {
            out.push(WhyLine {
                line: i as u32 + 1,
                operands: operands(rt, &t[..coil]),
                text: t.to_owned(),
            });
        }
        i += 1;
    }
    out
}

/// Where in a ladder line the coil of `target` starts: `(name)`, `(S name)`, `(R name)`, `(/name)`.
fn ladder_coil(line: &str, target: &str) -> Option<usize> {
    let lower = line.to_ascii_lowercase();
    for form in [
        format!("({target})"),
        format!("(s {target})"),
        format!("(r {target})"),
        format!("(/{target})"),
    ] {
        if let Some(p) = lower.find(&form) {
            return Some(p);
        }
    }
    None
}
