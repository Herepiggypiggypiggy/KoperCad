//! "Why is it like this?": for a variable, the statements of the program text that write it and
//! the current value of everything each one reads. It works on the text and the running values, so
//! it needs no extra bookkeeping in the scan, and it answers the first question a learner asks of
//! an output that is off: which of the conditions is holding it.
//!
//! Limits: it finds every plain `name := expression;` in Structured Text (also several on one
//! line, after THEN, ELSE, DO, OF, REPEAT, FOR or a label), a coil `(name)`, `(S name)`, `(R name)`
//! or `(/name)` in a ladder rung line (also the second coil of a rung, with or without dashes) and
//! an IL store `ST`, `STN`, `S`, `R` (with a label or tabs in front). A variable written only
//! through a block call (`t(IN := x)`, then `t.Q`) shows the call's inputs when asked for the
//! instance; a variable written through an array index is not followed. It reads the program
//! text, so a statement it cannot read as one of these can be missed.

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

/// The source with every comment blanked, also one that runs over several lines; line breaks stay,
/// so the line numbers do not move.
fn strip_comments(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let (mut i, mut in_text) = (0, false);
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            in_text = !in_text;
        }
        if !in_text && c == '(' && chars.get(i + 1) == Some(&'*') {
            let mut j = i + 2;
            while j < chars.len() && !(chars[j] == '*' && chars.get(j + 1) == Some(&')')) {
                j += 1;
            }
            let end = (j + 2).min(chars.len());
            for &k in &chars[i..end] {
                out.push(if k == '\n' { '\n' } else { ' ' });
            }
            i = end;
            continue;
        }
        if !in_text && c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                out.push(' ');
                i += 1;
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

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

/// Index in `line` of every statement that assigns `target`: `target := ...` at the start of the
/// line or after `;`, `THEN`, `ELSE`, `DO`, `OF` or a case label's `:` (several statements on a line).
fn st_assignments(line: &str, target: &str) -> Vec<usize> {
    let b = line.as_bytes();
    let lower = line.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(p) = lower[from..].find(":=") {
        let at = from + p;
        from = at + 2;
        // The identifier just before `:=` (blanks allowed between), with an index `[..]` behind it.
        let mut end = at;
        while end > 0 && b[end - 1] == b' ' {
            end -= 1;
        }
        let mut start = end;
        if start > 0 && b[start - 1] == b']' {
            // Back to the matching `[`.
            let mut depth = 0;
            while start > 0 {
                start -= 1;
                match b[start] {
                    b']' => depth += 1,
                    b'[' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
        while start > 0
            && (b[start - 1].is_ascii_alphanumeric()
                || b[start - 1] == b'_'
                || b[start - 1] == b'.')
        {
            start -= 1;
        }
        let written: String = lower[start..end].chars().filter(|c| *c != ' ').collect();
        let wanted: String = target.chars().filter(|c| *c != ' ').collect();
        if start == end || written != wanted {
            continue;
        }
        // What stands before it: nothing, `;`, a label `:` or one of the words that open a statement.
        let before = lower[..start].trim_end();
        let opens = before.is_empty()
            || before.ends_with(';')
            || before.ends_with(':')
            || ["then", "else", "do", "of", "repeat", "for"]
                .iter()
                .any(|w| {
                    before.ends_with(w)
                        && !before[..before.len() - w.len()]
                            .ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
                });
        if opens {
            found.push(start);
        }
    }
    found
}

/// Where in a ladder rung line the coil of `target` starts: `(name)`, `( name )`, `(S name)`,
/// `(R name)`, `(/name)`. Only after the first contact or `--` of the line, so a function call such as
/// `y := NOT (x);` in Structured Text is not taken for a coil.
fn ladder_coil(line: &str, target: &str) -> Option<usize> {
    let lower = line.to_ascii_lowercase();
    // Only a line that starts as a rung: `[`, `{` or `--`. A `]` inside a Structured Text
    // statement (`y := tab[1] * (x);`) is an array index, not a contact.
    let mut head = lower.trim_start();
    // A one-line rung: `RUNG "Main contactor" [running] -- (k_main);`. Take the header off.
    if head.starts_with("rung") {
        head = match head.rfind('"') {
            Some(q) if head.matches('"').count() >= 2 => head[q + 1..].trim_start(),
            _ => head["rung".len()..].trim_start(),
        };
    }
    if !(head.starts_with('[')
        || head.starts_with('{')
        || head.starts_with('|')
        || head.starts_with("--"))
    {
        return None;
    }
    // Positions are reported in the whole line, not in the part after the title.
    let base = lower.len() - head.len();
    let lower = head.to_owned();
    // A rung line has contacts `[..]` or `{..}` or dashes; the coils stand after the first of
    // them. (Several coils may follow one another, with or without dashes.)
    let from_contact = lower.find([']', '}']).map(|p| p + 1);
    let from_dash = lower.find("--").map(|p| p + 2);
    let mut from = match (from_contact, from_dash) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => return None,
    };
    while let Some(p) = lower[from..].find('(') {
        let open = from + p;
        let rest = &lower[open + 1..];
        let close = rest.find(')')?;
        let inner = rest[..close].trim();
        let inner = inner
            .strip_prefix("s ")
            .or_else(|| inner.strip_prefix("r "))
            .or_else(|| inner.strip_prefix('/'))
            .unwrap_or(inner)
            .trim();
        if inner == target {
            return Some(base + open);
        }
        from = open + 1;
    }
    None
}

/// Where the title of a one-line `RUNG "title" ...` ends, 0 for any other line.
fn rung_title_end(line: &str) -> usize {
    let lower = line.to_ascii_lowercase();
    if lower.starts_with("rung") && lower.matches('"').count() >= 2 {
        lower.rfind('"').map_or(0, |q| q + 1)
    } else {
        0
    }
}

/// The operator and operand of an Instruction List line, a label in front and `;` behind left
/// off: `again: ST q` is `("st", "q")`. None when the line is not `OP operand`.
fn il_op(line: &str) -> Option<(String, String)> {
    let t = line.trim().to_ascii_lowercase();
    let t = t.trim_end_matches(';').trim();
    // A label in front (`again: ST x`) is not part of the instruction.
    let t = match t.split_once(':') {
        Some((label, rest)) if !rest.starts_with('=') && !label.contains(char::is_whitespace) => {
            rest.trim()
        }
        _ => t,
    };
    let mut words = t.split_whitespace();
    let (Some(op), Some(operand), None) = (words.next(), words.next(), words.next()) else {
        return None;
    };
    Some((op.to_owned(), operand.to_owned()))
}

/// Instruction List stores of `target`: `ST name`, `STN name`, `S name`, `R name`.
fn il_store(line: &str, target: &str) -> bool {
    il_op(line).is_some_and(|(op, operand)| {
        ["st", "stn", "s", "r"].contains(&op.as_str()) && operand == target
    })
}

/// Where the word `DO` stands in `text` (as a word of its own), if it does.
fn do_word(text: &str) -> Option<usize> {
    let lower = text.to_ascii_lowercase();
    lower.match_indices("do").map(|(p, _)| p).find(|&p| {
        let before = lower[..p].chars().next_back();
        let after = lower[p + 2..].chars().next();
        before.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'))
            && after.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'))
    })
}

/// The statements of `source` that write `name`, with the value of each operand in `rt` now.
/// Empty when the program text has none.
pub fn why(source: &str, rt: &Runtime, name: &str) -> Vec<WhyLine> {
    let lines: Vec<String> = strip_comments(source).lines().map(strip).collect();
    let target = name.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut in_var = false;
    let mut in_unit = false;
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim();
        let upper = t.to_ascii_uppercase();
        // Declarations are not statements: skip a VAR ... END_VAR section.
        let opens_var = upper == "VAR"
            || [
                "VAR ",
                "VAR_INPUT",
                "VAR_OUTPUT",
                "VAR_IN_OUT",
                "VAR_GLOBAL",
            ]
            .iter()
            .any(|k| upper.starts_with(k));
        // The body of a function or a function block is another unit: a variable of the same name
        // in it is not the program's.
        if upper.starts_with("FUNCTION") {
            in_unit = true;
        }
        if in_unit {
            in_unit = !(upper.starts_with("END_FUNCTION"));
            i += 1;
            continue;
        }
        if opens_var || in_var {
            in_var = !upper.contains("END_VAR");
            i += 1;
            continue;
        }
        let starts = st_assignments(t, &target);
        if !starts.is_empty() {
            let first = i;
            let last = starts.len() - 1;
            for (k, start) in starts.into_iter().enumerate() {
                let mut text = t[start..].to_owned();
                // `FOR i := 1 TO 3 DO ...`: the statement of the loop variable ends at DO.
                let is_for = t[..start].trim_end().to_ascii_lowercase().ends_with("for");
                if is_for && k == last {
                    // The DO may stand on a later line.
                    while do_word(&text).is_none() && !text.contains(';') && i + 1 < lines.len() {
                        i += 1;
                        text.push(' ');
                        text.push_str(lines[i].trim());
                    }
                }
                if is_for && let Some(d) = do_word(&text) {
                    text.truncate(d);
                    text.push(';');
                }
                // Only the last one on the line may continue on the next lines.
                while k == last && !text.contains(';') && i + 1 < lines.len() {
                    i += 1;
                    text.push(' ');
                    text.push_str(lines[i].trim());
                }
                let stmt = text.split(';').next().unwrap_or("").to_owned();
                let rhs = stmt.split_once(":=").map_or("", |p| p.1).to_owned();
                out.push(WhyLine {
                    line: first as u32 + 1,
                    operands: operands(rt, &rhs),
                    text: stmt.trim().to_owned(),
                });
            }
        } else if let Some(coil) = ladder_coil(t, &target) {
            out.push(WhyLine {
                line: i as u32 + 1,
                // What the rung reads stands between its title and the coil.
                operands: operands(rt, &t[rung_title_end(t).min(coil)..coil]),
                text: t.to_owned(),
            });
        } else if il_store(t, &target) {
            // The instructions since the previous store or blank line produce the stored value.
            let mut from = i;
            while from > 0 {
                let prev = lines[from - 1].trim();
                let up = prev.to_ascii_uppercase();
                // The previous store, with a label or tabs in front too, ends the chain.
                let stored = il_op(prev).is_some_and(|(op, _)| op == "st" || op == "stn");
                if prev.is_empty()
                    || up == "IL"
                    || stored
                    || up.starts_with("RUNG")
                    || up.starts_with("END_")
                {
                    break;
                }
                from -= 1;
            }
            let chain: Vec<&str> = lines[from..=i].iter().map(|l| l.trim()).collect();
            out.push(WhyLine {
                line: i as u32 + 1,
                operands: operands(rt, &chain[..chain.len() - 1].join(" ")),
                text: chain.join("; ").trim_end_matches(';').to_owned(),
            });
        }
        i += 1;
    }
    out
}
