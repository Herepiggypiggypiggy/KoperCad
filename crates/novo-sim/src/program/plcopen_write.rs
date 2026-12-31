//! Writing PLCopen XML (TC6 v2.01) from the interpreter's Structured Text: the data types
//! (structures and enumerations), every function block and function, and the program, each with
//! its interface (inputs, outputs, in-outs, locals, constants, retain, direct addresses, STRING,
//! arrays, derived types, initial values) and its ST body.
//!
//! The source is read as text, not through the compiled program, so a structure stays a
//! structure and a block stays a block. Ladder, instruction list, text FBD and SFC bodies are not
//! written: the file would claim a body the exporter did not carry, so they are refused with the
//! reason.

use std::fmt::Write as _;

use super::lexer::ParseError;
use super::model::Program;
use super::plcopen::{escape, xml_err};

/// A word of the source (letters, digits, underscore) outside comments and strings, upper case,
/// with its byte range.
struct Word {
    upper: String,
    start: usize,
    end: usize,
}

/// Blanks out comments and string literals (keeping the length and the newlines) so a scan for
/// words and `;` cannot be fooled by text inside them.
fn masked(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = b.to_vec();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'(' && b.get(i + 1) == Some(&b'*') {
            let mut j = i + 2;
            while j + 1 < b.len() && !(b[j] == b'*' && b[j + 1] == b')') {
                j += 1;
            }
            let end = (j + 2).min(b.len());
            for c in &mut out[i..end] {
                if *c != b'\n' {
                    *c = b' ';
                }
            }
            i = end;
        } else if b[i] == b'/' && b.get(i + 1) == Some(&b'/') {
            let mut j = i;
            while j < b.len() && b[j] != b'\n' {
                out[j] = b' ';
                j += 1;
            }
            i = j;
        } else if b[i] == b'\'' {
            let mut j = i + 1;
            while j < b.len() && b[j] != b'\'' && b[j] != b'\n' {
                if b[j] == b'$' {
                    j += 1;
                }
                j += 1;
            }
            let end = (j + 1).min(b.len());
            for c in &mut out[i..end] {
                if *c != b'\n' {
                    *c = b' ';
                }
            }
            i = end;
        } else {
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

/// The text without its comments (`(* .. *)` and `//`), string literals kept. A comment behind a
/// declaration must not become the start of the next declaration's name.
pub(crate) fn strip_comments(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'(' && b.get(i + 1) == Some(&b'*') {
            let mut j = i + 2;
            while j + 1 < b.len() && !(b[j] == b'*' && b[j + 1] == b')') {
                j += 1;
            }
            i = (j + 2).min(b.len());
            out.push(b' ');
        } else if b[i] == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if b[i] == b'\'' {
            let start = i;
            i += 1;
            while i < b.len() && b[i] != b'\'' && b[i] != b'\n' {
                if b[i] == b'$' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(b.len());
            out.extend_from_slice(&b[start..i]);
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

/// Where ` AT ` stands in `head` (any blank, also a tab, on both sides), if it does.
fn find_at(head_masked_upper: &str) -> Option<usize> {
    let b = head_masked_upper.as_bytes();
    (1..b.len().saturating_sub(2)).find(|&i| {
        b[i].is_ascii_whitespace()
            && b[i + 1] == b'A'
            && b[i + 2] == b'T'
            && b.get(i + 3).is_some_and(|c| c.is_ascii_whitespace())
    })
}

fn words(masked: &str) -> Vec<Word> {
    let b = masked.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_alphabetic() || b[i] == b'_' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Word {
                upper: masked[start..i].to_ascii_uppercase(),
                start,
                end: i,
            });
        } else {
            i += 1;
        }
    }
    out
}

fn line_of(source: &str, at: usize) -> u32 {
    1 + source[..at.min(source.len())].matches('\n').count() as u32
}

/// One unit of the source: its keyword, name and byte range.
struct Unit {
    keyword: &'static str,
    name: String,
    start: usize,
    end: usize,
}

fn split_units(source: &str, m: &str) -> Result<Vec<Unit>, ParseError> {
    let ws = words(m);
    let mut units = Vec::new();
    let mut i = 0;
    while i < ws.len() {
        let (keyword, close): (&'static str, &str) = match ws[i].upper.as_str() {
            "TYPE" => ("TYPE", "END_TYPE"),
            "FUNCTION_BLOCK" => ("FUNCTION_BLOCK", "END_FUNCTION_BLOCK"),
            "FUNCTION" => ("FUNCTION", "END_FUNCTION"),
            "PROGRAM" => ("PROGRAM", "END_PROGRAM"),
            _ => {
                i += 1;
                continue;
            }
        };
        let Some(name) = ws.get(i + 1) else { break };
        let Some(j) = (i + 1..ws.len()).find(|&j| ws[j].upper == close) else {
            return Err(xml_err(
                line_of(source, ws[i].start),
                format!("`{keyword} {}` is never closed with {close}", name.upper),
            ));
        };
        units.push(Unit {
            keyword,
            name: source[name.start..name.end].to_owned(),
            start: ws[i].start,
            end: ws[j].end,
        });
        i = j + 1;
    }
    Ok(units)
}

/// One declared variable or field.
struct Decl {
    name: String,
    address: Option<String>,
    ty: String,
    init: Option<String>,
}

/// Splits `text` at top-level `;` (the masked copy decides where; the original text is returned).
fn statements<'a>(text: &'a str, m: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut from = 0;
    for (i, c) in m.char_indices() {
        if c == ';' {
            out.push(&text[from..i]);
            from = i + 1;
        }
    }
    let rest = text[from..].trim();
    if !rest.is_empty() && !masked(rest).trim().is_empty() {
        out.push(&text[from..]);
    }
    out
}

fn parse_decls(source: &str, text: &str) -> Result<Vec<Decl>, ParseError> {
    let m = masked(text);
    let mut out = Vec::new();
    for st_raw in statements(text, &m) {
        let st_clean = strip_comments(st_raw);
        let st = st_clean.as_str();
        let sm = masked(st);
        if sm.trim().is_empty() {
            continue;
        }
        let colon = sm
            .char_indices()
            .find(|&(i, c)| c == ':' && sm.as_bytes().get(i + 1) != Some(&b'='))
            .map(|(i, _)| i);
        let Some(colon) = colon else {
            return Err(xml_err(
                line_of(source, source.find(st_raw.trim()).unwrap_or(0)),
                format!("cannot read the declaration `{}`", st.trim()),
            ));
        };
        let head = &st[..colon];
        let tail = &st[colon + 1..];
        let tm = masked(tail);
        let (ty, init) = match tm.find(":=") {
            Some(p) => (
                tail[..p].trim().to_owned(),
                Some(tail[p + 2..].trim().to_owned()),
            ),
            None => (tail.trim().to_owned(), None),
        };
        // `a, b AT %IX0.0` : names and an optional address.
        let (names_part, address) = match find_at(&masked(head).to_ascii_uppercase()) {
            Some(p) => (&head[..p], Some(head[p + 4..].trim().to_owned())),
            None => (head, None),
        };
        for n in names_part.split(',') {
            let n = n.trim();
            if !n.is_empty() {
                out.push(Decl {
                    name: n.to_owned(),
                    address: address.clone(),
                    ty: ty.clone(),
                    init: init.clone(),
                });
            }
        }
    }
    Ok(out)
}

/// The XML of a type written as text: `INT`, `STRING`, `ARRAY [1..3] OF INT`, a derived name. A
/// type it cannot read is refused with a reason, never written as another type.
fn type_xml(ty: &str) -> Result<String, String> {
    let t = ty.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.as_str();
    let upper = t.to_ascii_uppercase();
    let is_array = upper
        .strip_prefix("ARRAY")
        .is_some_and(|r| r.chars().next().is_some_and(|c| c == ' ' || c == '['));
    if is_array {
        let rest = &t[5..];
        let Some(p) = rest.to_ascii_uppercase().find(" OF ") else {
            return Err(format!("the array type `{t}` has no `OF`"));
        };
        let dims = rest[..p].trim();
        let base = rest[p + 4..].trim();
        let dims = dims
            .strip_prefix('[')
            .and_then(|d| d.strip_suffix(']'))
            .ok_or_else(|| format!("the array type `{t}` has no `[low..high]`"))?;
        let Some((lo, hi)) = dims.split_once("..").filter(|_| !dims.contains(',')) else {
            return Err(format!(
                "the array type `{t}` is not one `[low..high]` range (several ranges are not written)"
            ));
        };
        return Ok(format!(
            "<array><dimension lower=\"{}\" upper=\"{}\"/><baseType>{}</baseType></array>",
            escape(lo.trim()),
            escape(hi.trim()),
            type_xml(base)?
        ));
    }
    if upper == "STRING" || upper.starts_with("STRING[") || upper.starts_with("STRING(") {
        return Ok("<string/>".to_owned());
    }
    const ELEMENTARY: [&str; 18] = [
        "BOOL", "SINT", "INT", "DINT", "LINT", "USINT", "UINT", "UDINT", "ULINT", "REAL", "LREAL",
        "BYTE", "WORD", "DWORD", "LWORD", "TIME", "DATE", "TOD",
    ];
    if ELEMENTARY.contains(&upper.as_str()) {
        return Ok(format!("<{upper}/>"));
    }
    Ok(format!("<derived name=\"{}\"/>", escape(t)))
}

fn variable_xml(d: &Decl) -> Result<String, String> {
    let at = d
        .address
        .as_ref()
        .map(|a| format!(" address=\"{}\"", escape(a)))
        .unwrap_or_default();
    let init = d
        .init
        .as_ref()
        .map(|i| {
            format!(
                "<initialValue><simpleValue value=\"{}\"/></initialValue>",
                escape(i)
            )
        })
        .unwrap_or_default();
    Ok(format!(
        "<variable name=\"{}\"{at}><type>{}</type>{init}</variable>",
        escape(&d.name),
        type_xml(&d.ty)?
    ))
}

/// `TYPE name : STRUCT ... END_STRUCT END_TYPE` or `TYPE name : (a, b := 5); END_TYPE`.
fn data_type_xml(source: &str, u: &Unit) -> Result<String, ParseError> {
    let text = &source[u.start..u.end];
    let m = masked(text);
    let colon = m
        .find(':')
        .ok_or_else(|| xml_err(line_of(source, u.start), "a type has no `:`"))?;
    let after = &text[colon + 1..];
    let am = &m[colon + 1..];
    let au = am.to_ascii_uppercase();
    let mut x = format!(
        "      <dataType name=\"{}\">\n        <baseType>",
        escape(&u.name)
    );
    if let Some(p) = au.find("STRUCT") {
        let inner_start = p + "STRUCT".len();
        let inner_end = au.rfind("END_STRUCT").ok_or_else(|| {
            xml_err(
                line_of(source, u.start),
                format!("`{}` is never closed with END_STRUCT", u.name),
            )
        })?;
        let decls = parse_decls(source, &after[inner_start..inner_end])?;
        x.push_str("<struct>");
        for d in &decls {
            x.push_str(&variable_xml(d).map_err(|e| xml_err(line_of(source, u.start), e))?);
        }
        x.push_str("</struct>");
    } else if let Some(open) = am.find('(') {
        let close = am.rfind(')').unwrap_or(am.len());
        x.push_str("<enum><values>");
        for item in strip_comments(&after[open + 1..close]).split(',') {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            match item.split_once(":=") {
                Some((n, v)) => {
                    let _ = write!(
                        x,
                        "<value name=\"{}\" value=\"{}\"/>",
                        escape(n.trim()),
                        escape(v.trim())
                    );
                }
                None => {
                    let _ = write!(x, "<value name=\"{}\"/>", escape(item));
                }
            }
        }
        x.push_str("</values></enum>");
    } else {
        return Err(xml_err(
            line_of(source, u.start),
            format!(
                "`{}`: only STRUCT and enumeration types are written",
                u.name
            ),
        ));
    }
    x.push_str("</baseType>\n      </dataType>\n");
    Ok(x)
}

fn pou_xml(source: &str, u: &Unit) -> Result<String, ParseError> {
    let text = &source[u.start..u.end];
    let m = masked(text);
    let ws = words(&m);
    let kind = match u.keyword {
        "PROGRAM" => "program",
        "FUNCTION_BLOCK" => "functionBlock",
        _ => "function",
    };
    // Declarations: every VAR section; the body follows the last END_VAR.
    let mut sections: Vec<(String, bool, bool, String)> = Vec::new();
    let mut i = 2.min(ws.len());
    let mut body_from = ws.get(1).map_or(0, |w| w.end);
    let mut return_type = None;
    if u.keyword == "FUNCTION" {
        // `FUNCTION name : type`
        let after = &text[body_from..];
        // The head ends at the line end or, when `VAR_INPUT ...` follows on the same line, there.
        let first_var = ws
            .iter()
            .find(|w| w.start >= body_from && w.upper.starts_with("VAR"))
            .map_or(after.len(), |w| w.start - body_from);
        let line_end = after.find('\n').unwrap_or(after.len()).min(first_var);
        let head_clean = strip_comments(&after[..line_end]);
        let head = head_clean.trim();
        if let Some(t) = head.strip_prefix(':') {
            return_type = Some(t.trim().trim_end_matches(';').trim().to_owned());
            body_from += line_end;
            i = ws
                .iter()
                .position(|w| w.start >= body_from)
                .unwrap_or(ws.len());
        }
    }
    while i < ws.len() {
        let w = &ws[i];
        let section = match w.upper.as_str() {
            "VAR" => Some("localVars"),
            "VAR_INPUT" => Some("inputVars"),
            "VAR_OUTPUT" => Some("outputVars"),
            "VAR_IN_OUT" => Some("inOutVars"),
            "VAR_GLOBAL" | "VAR_EXTERNAL" | "VAR_TEMP" => {
                return Err(xml_err(
                    line_of(source, u.start + w.start),
                    format!("`{}` sections are not written", w.upper),
                ));
            }
            _ => None,
        };
        let Some(section) = section else { break };
        let mut j = i + 1;
        let (mut constant, mut retain) = (false, false);
        while let Some(f) = ws.get(j) {
            match f.upper.as_str() {
                "CONSTANT" => constant = true,
                "RETAIN" => retain = true,
                _ => break,
            }
            j += 1;
        }
        let Some(e) = (j..ws.len()).find(|&e| ws[e].upper == "END_VAR") else {
            return Err(xml_err(
                line_of(source, u.start + w.start),
                "a VAR section is never closed with END_VAR",
            ));
        };
        sections.push((
            section.to_owned(),
            constant,
            retain,
            text[ws[j - 1].end..ws[e].start].to_owned(),
        ));
        body_from = ws[e].end;
        i = e + 1;
    }
    let close_at = ws.last().map_or(text.len(), |w| w.start);
    let body = text[body_from.min(close_at)..close_at].trim_matches('\n');
    let body_upper = masked(body).to_ascii_uppercase();
    // A body of another language starts a line with its own word: `IL`, `SFC`, `FBD` or `RUNG ...`
    // (indented or with CRLF line ends too), never an ST statement that begins with such letters.
    if body_upper.lines().any(|l| {
        let t = l.trim();
        let mut words = t.split_whitespace();
        let first = words.next().unwrap_or("");
        // `IL LD a` has its instruction behind the word; `il := 1` is a statement.
        let other_language = matches!(first, "IL" | "SFC" | "FBD")
            && words
                .next()
                .is_none_or(|w| !w.starts_with([':', '=', '.', '[', '(']));
        other_language || t == "RUNG" || t.starts_with("RUNG ")
    }) {
        return Err(xml_err(
            line_of(source, u.start),
            format!(
                "`{}`: only Structured Text bodies are written (ladder, FBD, IL and SFC text are not)",
                u.name
            ),
        ));
    }
    let mut x = format!(
        "      <pou name=\"{}\" pouType=\"{kind}\">\n        <interface>\n",
        escape(&u.name)
    );
    if let Some(rt) = &return_type {
        let t = type_xml(rt).map_err(|e| xml_err(line_of(source, u.start), e))?;
        let _ = writeln!(x, "          <returnType>{t}</returnType>");
    }
    for (section, constant, retain, decl_text) in &sections {
        let decls = parse_decls(source, decl_text)?;
        if decls.is_empty() {
            continue;
        }
        let mut attrs = String::new();
        if *constant {
            attrs.push_str(" constant=\"true\"");
        }
        if *retain {
            attrs.push_str(" retain=\"true\"");
        }
        let _ = writeln!(x, "          <{section}{attrs}>");
        for d in &decls {
            let v = variable_xml(d).map_err(|e| xml_err(line_of(source, u.start), e))?;
            let _ = writeln!(x, "            {v}");
        }
        let _ = writeln!(x, "          </{section}>");
    }
    let _ = write!(
        x,
        "        </interface>\n        <body>\n          <ST><xhtml xmlns=\"http://www.w3.org/1999/xhtml\">{}</xhtml></ST>\n        </body>\n      </pou>\n",
        escape(body)
    );
    Ok(x)
}

/// Writes `source` as PLCopen XML: data types, blocks, functions and the program.
pub(super) fn write(source: &str) -> Result<String, ParseError> {
    // The program must be valid on its own terms before it is exported.
    let program = Program::parse(source)?;
    let m = masked(source);
    let units = split_units(source, &m)?;
    let mut types = String::new();
    let mut pous = String::new();
    for u in &units {
        if u.keyword == "TYPE" {
            types.push_str(&data_type_xml(source, u)?);
        }
    }
    // Blocks and functions first, then the program, as the reader writes them back.
    for keyword in ["FUNCTION_BLOCK", "FUNCTION", "PROGRAM"] {
        for u in units.iter().filter(|u| u.keyword == keyword) {
            pous.push_str(&pou_xml(source, u)?);
        }
    }
    let data_types = if types.is_empty() {
        "<dataTypes/>".to_owned()
    } else {
        format!("<dataTypes>\n{types}    </dataTypes>")
    };
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<project xmlns=\"http://www.plcopen.org/xml/tc6_0201\">\n  <fileHeader companyName=\"\" productName=\"KoperCAD\" productVersion=\"1\" creationDateTime=\"2000-01-01T00:00:00\"/>\n  <contentHeader name=\"{}\">\n    <coordinateInfo><fbd><scaling x=\"1\" y=\"1\"/></fbd><ld><scaling x=\"1\" y=\"1\"/></ld><sfc><scaling x=\"1\" y=\"1\"/></sfc></coordinateInfo>\n  </contentHeader>\n  <types>\n    {data_types}\n    <pous>\n{pous}    </pous>\n  </types>\n  <instances><configurations/></instances>\n</project>\n",
        escape(&program.name)
    ))
}
