//! PLCopen XML (TC6 v2.01), the vendor-neutral program exchange format: read it into the
//! interpreter's source text, and write a program back.
//!
//! Read: every `<pou>` with its interface (input, output, local variables with types, direct
//! addresses and initial values) and a body in Structured Text (`<ST>`) or Ladder Diagram (`<LD>`
//! made of power rails, contacts, coils and wires). A ladder body becomes one ST assignment per
//! coil, a series chain `AND`, converging wires `OR`. Function Block Diagram, Sequential Function
//! Chart and Instruction List bodies, ladder blocks and edge contacts are listed in
//! [`Imported::skipped`] with the reason, never silently dropped. No vendor tool runs and nothing
//! is executed from the file: it is data, read with bounds on size and depth.
//!
//! Write: a program in the interpreter's ST (variables and one body) as one `<pou>`.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::ast::{VarClass, VarType};
use super::lexer::ParseError;
use super::model::Program;
use super::value::Value;

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_DEPTH: usize = 64;

// ---- a small XML reader ---------------------------------------------------

#[derive(Debug, Default, Clone)]
struct Node {
    name: String,
    attrs: BTreeMap<String, String>,
    children: Vec<Node>,
    text: String,
    line: u32,
}

impl Node {
    fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |c| c.name == name)
    }

    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.get(name).map(String::as_str)
    }

    fn flag(&self, name: &str) -> bool {
        self.attr(name)
            .is_some_and(|v| v.eq_ignore_ascii_case("true"))
    }
}

struct Xml<'a> {
    s: &'a [u8],
    text: &'a str,
    pos: usize,
    line: u32,
}

fn xml_err(line: u32, message: impl Into<String>) -> ParseError {
    ParseError::new(line, 1, message)
}

fn local(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_string()
}

fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        rest = &rest[p..];
        let Some(end) = rest.find(';') else { break };
        let ent = &rest[1..end];
        match ent {
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "amp" => out.push('&'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            e if e.starts_with("#x") => {
                if let Some(c) = u32::from_str_radix(&e[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
                {
                    out.push(c);
                }
            }
            e if e.starts_with('#') => {
                if let Some(c) = e[1..].parse::<u32>().ok().and_then(char::from_u32) {
                    out.push(c);
                }
            }
            _ => out.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

impl<'a> Xml<'a> {
    fn starts(&self, p: &str) -> bool {
        self.s[self.pos..].starts_with(p.as_bytes())
    }

    fn skip_until(&mut self, end: &str) -> Result<(), ParseError> {
        match self.text[self.pos..].find(end) {
            Some(p) => {
                self.line += self.text[self.pos..self.pos + p].matches('\n').count() as u32;
                self.pos += p + end.len();
                Ok(())
            }
            None => Err(xml_err(
                self.line,
                format!("`{end}` never comes: the file is cut off"),
            )),
        }
    }

    fn element(&mut self, depth: usize) -> Result<Node, ParseError> {
        if depth > MAX_DEPTH {
            return Err(xml_err(
                self.line,
                format!("nested deeper than {MAX_DEPTH} levels"),
            ));
        }
        // at '<'
        self.pos += 1;
        let start = self.pos;
        while self.pos < self.s.len() && !b" \t\r\n/>".contains(&self.s[self.pos]) {
            self.pos += 1;
        }
        let mut node = Node {
            name: local(&self.text[start..self.pos]),
            line: self.line,
            ..Default::default()
        };
        loop {
            while self.pos < self.s.len() && self.s[self.pos].is_ascii_whitespace() {
                if self.s[self.pos] == b'\n' {
                    self.line += 1;
                }
                self.pos += 1;
            }
            if self.pos >= self.s.len() {
                return Err(xml_err(self.line, "the file is cut off inside a tag"));
            }
            if self.starts("/>") {
                self.pos += 2;
                return Ok(node);
            }
            if self.starts(">") {
                self.pos += 1;
                break;
            }
            let k = self.pos;
            while self.pos < self.s.len() && !b"= \t\r\n/>".contains(&self.s[self.pos]) {
                self.pos += 1;
            }
            let key = local(&self.text[k..self.pos]);
            while self.pos < self.s.len() && self.s[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
            if !self.starts("=") {
                return Err(xml_err(
                    self.line,
                    format!("attribute `{key}` has no value"),
                ));
            }
            self.pos += 1;
            while self.pos < self.s.len() && self.s[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
            let q = *self
                .s
                .get(self.pos)
                .ok_or_else(|| xml_err(self.line, "cut off"))?;
            if q != b'"' && q != b'\'' {
                return Err(xml_err(
                    self.line,
                    format!("attribute `{key}` needs quotes"),
                ));
            }
            self.pos += 1;
            let v = self.pos;
            while self.pos < self.s.len() && self.s[self.pos] != q {
                self.pos += 1;
            }
            if self.pos >= self.s.len() {
                return Err(xml_err(
                    self.line,
                    "the file is cut off inside an attribute",
                ));
            }
            let value = unescape(&self.text[v..self.pos]);
            self.pos += 1;
            // Namespace declarations are not data.
            if key != "xmlns" {
                node.attrs.insert(key, value);
            }
        }
        // children and text until the closing tag
        loop {
            if self.pos >= self.s.len() {
                return Err(xml_err(
                    node.line,
                    format!("`<{}>` is never closed", node.name),
                ));
            }
            if self.starts("<!--") {
                self.skip_until("-->")?;
            } else if self.starts("<![CDATA[") {
                self.pos += 9;
                let p = self.text[self.pos..]
                    .find("]]>")
                    .ok_or_else(|| xml_err(self.line, "CDATA never ends"))?;
                node.text.push_str(&self.text[self.pos..self.pos + p]);
                self.line += self.text[self.pos..self.pos + p].matches('\n').count() as u32;
                self.pos += p + 3;
            } else if self.starts("<?") {
                self.skip_until("?>")?;
            } else if self.starts("</") {
                let k = self.pos + 2;
                self.skip_until(">")?;
                let close = local(self.text[k..self.pos - 1].trim());
                if close != node.name {
                    return Err(xml_err(
                        self.line,
                        format!("`</{close}>` closes `<{}>`", node.name),
                    ));
                }
                return Ok(node);
            } else if self.starts("<") {
                let child = self.element(depth + 1)?;
                node.children.push(child);
            } else {
                let p = self.text[self.pos..]
                    .find('<')
                    .unwrap_or(self.s.len() - self.pos);
                let chunk = &self.text[self.pos..self.pos + p];
                self.line += chunk.matches('\n').count() as u32;
                node.text.push_str(&unescape(chunk));
                self.pos += p;
            }
        }
    }
}

fn read_xml(text: &str) -> Result<Node, ParseError> {
    if text.len() > MAX_BYTES {
        return Err(xml_err(
            1,
            format!("the file is larger than {} MB", MAX_BYTES >> 20),
        ));
    }
    let mut x = Xml {
        s: text.as_bytes(),
        text,
        pos: 0,
        line: 1,
    };
    loop {
        while x.pos < x.s.len() && x.s[x.pos] != b'<' {
            if x.s[x.pos] == b'\n' {
                x.line += 1;
            }
            x.pos += 1;
        }
        if x.pos >= x.s.len() {
            return Err(xml_err(1, "no XML element found"));
        }
        if x.starts("<?") {
            x.skip_until("?>")?;
        } else if x.starts("<!--") {
            x.skip_until("-->")?;
        } else if x.starts("<!") {
            x.skip_until(">")?;
        } else {
            return x.element(0);
        }
    }
}

// ---- reading PLCopen --------------------------------------------------------

/// What the file held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PouKind {
    Program,
    FunctionBlock,
    Function,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedPou {
    pub name: String,
    pub kind: PouKind,
    /// The unit in the interpreter's source text, ready for [`Program::parse`] (a program) or to
    /// sit in front of one (a block or function).
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Imported {
    pub pous: Vec<ImportedPou>,
    /// What could not be read, one line each: the unit and the reason.
    pub skipped: Vec<String>,
}

impl Imported {
    /// The source of program `name` (or the only program) with every block and function in front
    /// of it, to hand to [`Program::parse`].
    pub fn program_source(&self, name: Option<&str>) -> Option<String> {
        let program = self.pous.iter().find(|p| {
            p.kind == PouKind::Program && name.is_none_or(|n| p.name.eq_ignore_ascii_case(n))
        })?;
        let mut out = String::new();
        for p in self.pous.iter().filter(|p| p.kind != PouKind::Program) {
            out.push_str(&p.source);
            out.push('\n');
        }
        out.push_str(&program.source);
        Some(out)
    }
}

fn type_text(ty: &Node) -> Result<String, String> {
    let Some(t) = ty.children.first() else {
        return Err("a variable has no type".into());
    };
    Ok(match t.name.as_str() {
        "derived" => t.attr("name").unwrap_or("?").to_string(),
        "array" => {
            let dim = t.child("dimension").ok_or("an array has no dimension")?;
            if t.all("dimension").count() > 1 {
                return Err("a multi-dimensional array is not supported".into());
            }
            let lo = dim.attr("lower").unwrap_or("0");
            let hi = dim.attr("upper").unwrap_or("0");
            let base = t.child("baseType").ok_or("an array has no base type")?;
            format!("ARRAY [{lo}..{hi}] OF {}", type_text(base)?)
        }
        "string" | "wstring" => return Err("STRING variables are not supported".into()),
        "struct" | "enum" | "subrangeSigned" | "subrangeUnsigned" => {
            return Err(format!("`{}` types are not supported", t.name));
        }
        other => other.to_ascii_uppercase(),
    })
}

fn initial(var: &Node) -> Option<String> {
    let v = var.child("initialValue")?;
    let s = v.child("simpleValue")?;
    s.attr("value").map(str::to_string)
}

fn interface(pou: &Node, program: bool) -> Result<String, String> {
    let Some(iface) = pou.child("interface") else {
        return Ok(String::new());
    };
    let mut out = String::new();
    for section in &iface.children {
        let kw = match section.name.as_str() {
            "inputVars" => "VAR_INPUT",
            "outputVars" => "VAR_OUTPUT",
            "localVars" | "tempVars" => "VAR",
            "inOutVars" => return Err("VAR_IN_OUT is not supported".into()),
            "externalVars" | "globalVars" => {
                return Err("external and global variables are not supported".into());
            }
            "returnType" => continue,
            _ => continue,
        };
        let mut head = kw.to_string();
        if section.flag("constant") {
            head.push_str(" CONSTANT");
        }
        if section.flag("retain") || section.flag("persistent") {
            head.push_str(" RETAIN");
        }
        let _ = writeln!(out, "{head}");
        for v in section.all("variable") {
            let name = v.attr("name").ok_or("a variable has no name")?;
            let ty = type_text(v.child("type").ok_or("a variable has no type")?)?;
            let at = v
                .attr("address")
                .map(|a| format!(" AT {a}"))
                .unwrap_or_default();
            let init = initial(v).map(|i| format!(" := {i}")).unwrap_or_default();
            let _ = writeln!(out, "    {name}{at} : {ty}{init};");
        }
        out.push_str("END_VAR\n");
    }
    let _ = program;
    Ok(out)
}

fn expr_of_inputs(
    node: &Node,
    by_id: &BTreeMap<String, &Node>,
    depth: usize,
) -> Result<String, String> {
    if depth > 128 {
        return Err("the ladder network is nested too deep or loops".into());
    }
    let Some(cp) = node.child("connectionPointIn") else {
        return Err(format!("`{}` has no input wire", node.name));
    };
    let mut terms = Vec::new();
    for c in cp.all("connection") {
        let id = c.attr("refLocalId").ok_or("a wire has no source")?;
        let src = by_id.get(id).ok_or_else(|| {
            format!("a wire comes from element {id}, which is not in the network")
        })?;
        terms.push(element_expr(src, by_id, depth + 1)?);
    }
    match terms.len() {
        0 => Err(format!("`{}` has no input wire", node.name)),
        1 => Ok(terms.pop().unwrap()),
        _ => Ok(terms
            .into_iter()
            .map(|t| format!("({t})"))
            .collect::<Vec<_>>()
            .join(" OR ")),
    }
}

fn element_expr(
    node: &Node,
    by_id: &BTreeMap<String, &Node>,
    depth: usize,
) -> Result<String, String> {
    match node.name.as_str() {
        "leftPowerRail" => Ok("TRUE".into()),
        "contact" => {
            if let Some(e) = node.attr("edge")
                && e != "none"
            {
                return Err(format!(
                    "an edge contact ({e}) is not supported; use R_TRIG in ST"
                ));
            }
            let var = node.attr("variable").ok_or("a contact has no variable")?;
            let leg = if node.flag("negated") {
                format!("NOT {var}")
            } else {
                var.to_string()
            };
            let before = expr_of_inputs(node, by_id, depth)?;
            Ok(if before == "TRUE" {
                leg
            } else {
                format!("({before}) AND {leg}")
            })
        }
        "block" => Err(format!(
            "the ladder block `{}` is not supported; call it in ST",
            node.attr("typeName").unwrap_or("?")
        )),
        other => Err(format!("`{other}` in a ladder network is not supported")),
    }
}

fn ladder_body(ld: &Node) -> Result<String, String> {
    let mut by_id = BTreeMap::new();
    for n in &ld.children {
        if let Some(id) = n.attr("localId") {
            by_id.insert(id.to_string(), n);
        }
    }
    let mut out = String::new();
    let mut coils = 0;
    for n in &ld.children {
        if n.name != "coil" {
            continue;
        }
        coils += 1;
        let var = n.attr("variable").ok_or("a coil has no variable")?;
        let power = expr_of_inputs(n, &by_id, 0)?;
        let storage = n.attr("storage").unwrap_or("none");
        match storage {
            "set" => {
                let _ = writeln!(out, "IF {power} THEN {var} := TRUE; END_IF;");
            }
            "reset" => {
                let _ = writeln!(out, "IF {power} THEN {var} := FALSE; END_IF;");
            }
            "none" => {
                let value = if n.flag("negated") {
                    format!("NOT ({power})")
                } else {
                    power
                };
                let _ = writeln!(out, "{var} := {value};");
            }
            other => return Err(format!("the coil storage `{other}` is not supported")),
        }
    }
    if coils == 0 {
        return Err("the ladder body has no coil".into());
    }
    Ok(out)
}

fn body_text(pou: &Node) -> Result<String, String> {
    let body = pou.child("body").ok_or("the unit has no body")?;
    if let Some(st) = body.child("ST") {
        let x = st.child("xhtml").unwrap_or(st);
        return Ok(x.text.trim_matches('\n').to_string());
    }
    if let Some(ld) = body.child("LD") {
        return ladder_body(ld);
    }
    let kind = body.children.first().map_or("empty", |c| c.name.as_str());
    Err(format!("a {kind} body is not read yet (ST and LD are)"))
}

/// Reads PLCopen XML.
pub fn read(text: &str) -> Result<Imported, ParseError> {
    let root = read_xml(text)?;
    if root.name != "project" {
        return Err(xml_err(
            root.line,
            format!("this is `<{}>`, not a PLCopen `<project>`", root.name),
        ));
    }
    let pous = root
        .child("types")
        .and_then(|t| t.child("pous"))
        .ok_or_else(|| xml_err(root.line, "the project has no `<pous>`"))?;
    let mut out = Imported::default();
    for pou in pous.all("pou") {
        let name = pou.attr("name").unwrap_or("").to_string();
        if name.is_empty() {
            out.skipped.push("a unit without a name".into());
            continue;
        }
        let kind = match pou.attr("pouType") {
            Some("program") => PouKind::Program,
            Some("functionBlock") => PouKind::FunctionBlock,
            Some("function") => PouKind::Function,
            other => {
                out.skipped
                    .push(format!("{name}: unit type {other:?} is not supported"));
                continue;
            }
        };
        let built = interface(pou, kind == PouKind::Program).and_then(|iface| {
            let body = body_text(pou)?;
            Ok((iface, body))
        });
        let (iface, body) = match built {
            Ok(x) => x,
            Err(why) => {
                out.skipped.push(format!("{name}: {why}"));
                continue;
            }
        };
        let (open, close, ret) = match kind {
            PouKind::Program => ("PROGRAM", "END_PROGRAM", String::new()),
            PouKind::FunctionBlock => ("FUNCTION_BLOCK", "END_FUNCTION_BLOCK", String::new()),
            PouKind::Function => {
                let rt = pou
                    .child("interface")
                    .and_then(|i| i.child("returnType"))
                    .map(type_text)
                    .transpose()
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| "INT".into());
                ("FUNCTION", "END_FUNCTION", format!(" : {rt}"))
            }
        };
        out.pous.push(ImportedPou {
            name: name.clone(),
            kind,
            source: format!("{open} {name}{ret}\n{iface}{body}\n{close}\n"),
        });
    }
    if out.pous.is_empty() && out.skipped.is_empty() {
        return Err(xml_err(pous.line, "the project holds no units"));
    }
    Ok(out)
}

// ---- writing PLCopen --------------------------------------------------------

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn type_xml(ty: &VarType) -> String {
    match ty {
        VarType::Elem(t) => format!("<{}/>", t.to_string().to_ascii_uppercase()),
        VarType::Block(k) => format!("<derived name=\"{}\"/>", k.name()),
    }
}

/// Writes `source` (a program in the interpreter's ST, one `PROGRAM` unit, no user blocks) as
/// PLCopen XML.
pub fn write(source: &str) -> Result<String, ParseError> {
    let program = Program::parse(source)?;
    let upper = source.to_ascii_uppercase();
    if upper.contains("FUNCTION_BLOCK") || upper.contains("\nFUNCTION ") {
        return Err(xml_err(
            1,
            "writing user function blocks and functions is not supported yet",
        ));
    }
    if upper.contains("\nSFC")
        || upper.contains("\nFBD")
        || upper.contains("\nIL\n")
        || upper.contains("\nRUNG")
    {
        return Err(xml_err(
            1,
            "only Structured Text bodies are written (ladder, FBD, IL and SFC text are not)",
        ));
    }
    // The body is what follows the last END_VAR.
    let end_var = upper.rfind("END_VAR").map_or(0, |p| p + "END_VAR".len());
    let end_prog = upper.rfind("END_PROGRAM").unwrap_or(source.len());
    let body = source[end_var..end_prog.max(end_var)].trim_matches('\n');
    let mut x = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<project xmlns=\"http://www.plcopen.org/xml/tc6_0201\">\n  <fileHeader companyName=\"\" productName=\"KoperCAD\" productVersion=\"1\" creationDateTime=\"2000-01-01T00:00:00\"/>\n  <contentHeader name=\"",
    );
    x.push_str(&escape(&program.name));
    x.push_str("\">\n    <coordinateInfo><fbd><scaling x=\"1\" y=\"1\"/></fbd><ld><scaling x=\"1\" y=\"1\"/></ld><sfc><scaling x=\"1\" y=\"1\"/></sfc></coordinateInfo>\n  </contentHeader>\n  <types>\n    <dataTypes/>\n    <pous>\n");
    let _ = writeln!(
        x,
        "      <pou name=\"{}\" pouType=\"program\">\n        <interface>",
        escape(&program.name)
    );
    for (section, class) in [
        ("inputVars", VarClass::Input),
        ("outputVars", VarClass::Output),
        ("localVars", VarClass::Local),
    ] {
        let vars: Vec<_> = program
            .vars
            .iter()
            .filter(|v| !v.hidden && v.class == class)
            .collect();
        if vars.is_empty() {
            continue;
        }
        let _ = writeln!(x, "          <{section}>");
        for v in vars {
            let at = v
                .address
                .map(|a| format!(" address=\"{a}\""))
                .unwrap_or_default();
            let _ = write!(
                x,
                "            <variable name=\"{}\"{at}><type>{}</type>",
                escape(&v.name),
                type_xml(&v.ty)
            );
            if let (VarType::Elem(_), false) =
                (&v.ty, matches!(v.init, Value::Bool(false) | Value::Int(0)))
            {
                let _ = write!(
                    x,
                    "<initialValue><simpleValue value=\"{}\"/></initialValue>",
                    escape(&v.init.to_string())
                );
            }
            x.push_str("</variable>\n");
        }
        let _ = writeln!(x, "          </{section}>");
    }
    let _ = write!(
        x,
        "        </interface>\n        <body>\n          <ST><xhtml xmlns=\"http://www.w3.org/1999/xhtml\">{}</xhtml></ST>\n        </body>\n      </pou>\n    </pous>\n  </types>\n  <instances><configurations/></instances>\n</project>\n",
        escape(body)
    );
    Ok(x)
}
