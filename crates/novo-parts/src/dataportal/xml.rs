//! Part of the former single-file `dataportal.rs`; no behaviour change.

use super::*;

#[derive(Debug, Default)]
pub(super) struct Node {
    /// Lower-case local name.
    pub(super) name: String,
    /// Lower-case local names with their values.
    pub(super) attrs: Vec<(String, String)>,
    pub(super) children: Vec<Node>,
    pub(super) text: String,
    pub(super) line: usize,
}

impl Node {
    pub(super) fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// Elements below this one (not itself) that have no element children.
    pub(super) fn leaves<'a>(&'a self, out: &mut Vec<&'a Node>) {
        for c in &self.children {
            if c.children.is_empty() {
                out.push(c);
            } else {
                c.leaves(out);
            }
        }
    }
}

pub(super) fn local_lower(name: &[u8]) -> String {
    let s = String::from_utf8_lossy(name);
    s.rsplit(':').next().unwrap_or("").to_ascii_lowercase()
}

pub(super) fn start_node(e: &BytesStart, line: usize) -> Node {
    let mut attrs = Vec::new();
    for a in e.attributes().flatten() {
        let key = local_lower(a.key.as_ref());
        if let Ok(v) = quick_xml::escape::unescape(&String::from_utf8_lossy(&a.value)) {
            attrs.push((key, v.trim().to_owned()));
        }
    }
    Node {
        name: local_lower(e.name().as_ref()),
        attrs,
        line,
        ..Node::default()
    }
}

pub(super) fn parse_tree(text: &str) -> Result<Node, String> {
    if text.len() > MAX_FILE_BYTES {
        return Err("the file is larger than 32 MB".into());
    }
    let text = text.trim_start_matches('\u{feff}');
    let mut reader = Reader::from_str(text);
    reader.config_mut().check_end_names = false;
    let mut stack: Vec<Node> = Vec::new();
    let mut root: Option<Node> = None;
    let mut elements = 0usize;
    let line_at = |pos: usize| {
        text.as_bytes()[..pos.min(text.len())]
            .iter()
            .filter(|b| **b == b'\n')
            .count()
            + 1
    };
    loop {
        let pos = usize::try_from(reader.buffer_position()).unwrap_or(0);
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) => {
                elements += 1;
                if elements > MAX_ELEMENTS {
                    return Err("the file has more than 400000 elements".into());
                }
                if stack.len() >= MAX_DEPTH {
                    return Err(format!("the XML nests deeper than {MAX_DEPTH} levels"));
                }
                stack.push(start_node(&e, line_at(pos)));
            }
            Event::Empty(e) => {
                elements += 1;
                if elements > MAX_ELEMENTS {
                    return Err("the file has more than 400000 elements".into());
                }
                let node = start_node(&e, line_at(pos));
                match stack.last_mut() {
                    Some(parent) => parent.children.push(node),
                    None if root.is_none() => root = Some(node),
                    None => {}
                }
            }
            Event::End(_) => {
                let Some(node) = stack.pop() else {
                    return Err("an end tag without a start tag".into());
                };
                match stack.last_mut() {
                    Some(parent) => parent.children.push(node),
                    None => root = Some(node),
                }
            }
            Event::Text(t) => {
                if let (Some(top), Ok(s)) = (stack.last_mut(), t.decode()) {
                    let s = s.trim();
                    if !s.is_empty() {
                        if !top.text.is_empty() {
                            top.text.push(' ');
                        }
                        top.text.push_str(s);
                    }
                }
            }
            Event::CData(t) => {
                if let Some(top) = stack.last_mut() {
                    top.text
                        .push_str(String::from_utf8_lossy(&t.into_inner()).trim());
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !stack.is_empty() {
        return Err("the XML is cut off".into());
    }
    root.ok_or_else(|| "the file has no XML element".into())
}

// ----------------------------------------------------------------- helpers

/// An attribute name reduced to what it says: lower case letters and digits,
/// without the program prefix some makers put in front.
pub(super) fn norm(key: &str) -> String {
    let k: String = key
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    for prefix in [
        "particleterminal",
        "particleconnection",
        "particleconstruction",
        "particle",
    ] {
        if let Some(rest) = k.strip_prefix(prefix)
            && !rest.is_empty()
        {
            return rest.to_owned();
        }
    }
    k
}
