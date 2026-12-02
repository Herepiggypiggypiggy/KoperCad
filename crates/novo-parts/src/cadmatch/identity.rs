//! Part of the former single-file `cadmatch.rs`; no behaviour change.

use super::*;

/// Where a name came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameFrom {
    FileName,
    ZipMember,
    StepHeader,
    StepProduct,
    Dxf,
}

impl NameFrom {
    pub(super) fn words(self) -> &'static str {
        match self {
            NameFrom::FileName => "the file name",
            NameFrom::ZipMember => "a file inside the ZIP",
            NameFrom::StepHeader => "the STEP header",
            NameFrom::StepProduct => "the model inside the STEP file",
            NameFrom::Dxf => "a comment in the DXF file",
        }
    }
}

/// One name a file gives itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CadName {
    pub text: String,
    pub from: NameFrom,
}

/// A size read from the model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SizeMeasure {
    pub size_mm: [f64; 3],
    /// True when measured from the solid's geometry. False for the box
    /// around every point of a STEP file, which holds construction geometry
    /// and can be several times too large: a lower bound only.
    pub exact: bool,
}

/// What a CAD file says about itself.
#[derive(Debug, Clone, PartialEq)]
pub struct CadIdentity {
    pub file_name: String,
    pub kind: FileKind,
    pub names: Vec<CadName>,
    /// The maker named in a STEP header, if any.
    pub maker: Option<String>,
    /// The download-set id at the start of the file name (`MCADPP0003371`).
    pub doc_id: Option<String>,
    pub size: Option<SizeMeasure>,
    /// Whether the file is, or holds, a STEP or DXF model (a ZIP may hold
    /// only a catalog).
    pub holds_model: bool,
}

/// Most names kept from one file: a STEP assembly can hold thousands.
pub(super) const MAX_NAMES: usize = 24;

impl CadIdentity {
    /// What the file name alone says.
    pub fn from_file_name(file_name: &str) -> Self {
        let mut id = CadIdentity {
            file_name: file_name.to_owned(),
            kind: FileKind::of_file_name(file_name),
            names: Vec::new(),
            maker: None,
            doc_id: doc_id_of(file_name),
            size: None,
            holds_model: false,
        };
        id.holds_model = matches!(id.kind, FileKind::Step | FileKind::Dxf | FileKind::Edz);
        id.push(stem_of(file_name), NameFrom::FileName);
        id
    }

    /// Reads the identity of a file from its bytes. Never fails: a file that
    /// cannot be read just says less about itself.
    pub fn read(file_name: &str, bytes: &[u8]) -> Self {
        let mut id = Self::from_file_name(file_name);
        match id.kind {
            FileKind::Step => id.add_step(&String::from_utf8_lossy(bytes)),
            FileKind::Dxf => id.add_dxf(&String::from_utf8_lossy(bytes)),
            FileKind::Zip | FileKind::Edz => {
                if let Ok(z) = read_zip(bytes) {
                    id.holds_model |= z.step.is_some() || !z.dxf.is_empty();
                    for member in &z.names {
                        let base = member.rsplit(['/', '\\']).next().unwrap_or(member);
                        id.push(stem_of(base), NameFrom::ZipMember);
                        if id.doc_id.is_none() {
                            id.doc_id = doc_id_of(base);
                        }
                    }
                    if let Some((_, text)) = &z.step {
                        id.add_step(text);
                    }
                    for (_, text) in &z.dxf {
                        id.add_dxf(text);
                    }
                }
            }
            _ => {}
        }
        id
    }

    #[must_use]
    pub fn with_size(mut self, size: SizeMeasure) -> Self {
        self.size = Some(size);
        self
    }

    pub(super) fn push(&mut self, text: &str, from: NameFrom) {
        let text = text.trim();
        if text.is_empty()
            || is_generic(text)
            || self.names.len() >= MAX_NAMES
            || self.names.iter().any(|n| n.text.eq_ignore_ascii_case(text))
        {
            return;
        }
        self.names.push(CadName {
            text: text.to_owned(),
            from,
        });
    }

    pub(super) fn add_step(&mut self, text: &str) {
        // Only the first FILE_NAME counts: FILE_NAME(name, time, (authors), (organisations), ...)
        if let Some(args) = step_entities(text, "FILE_NAME", false).into_iter().next() {
            if let Some(Arg::Str(name)) = args.first() {
                self.push(name, NameFrom::StepHeader);
            }
            if let Some(Arg::List(orgs)) = args.get(3) {
                for o in orgs {
                    if let Arg::Str(s) = o
                        && !s.trim().is_empty()
                        && self.maker.is_none()
                    {
                        self.maker = Some(s.trim().to_owned());
                    }
                }
            }
        }
        // PRODUCT(id, name, description, frames)
        for args in step_entities(text, "PRODUCT", true) {
            for a in args.iter().take(3) {
                if let Arg::Str(s) = a {
                    self.push(s, NameFrom::StepProduct);
                }
            }
        }
    }

    pub(super) fn add_dxf(&mut self, text: &str) {
        // Group code 999 is a comment; CAD exports leave the source path there.
        let mut lines = text.lines().take(120);
        while let Some(code) = lines.next() {
            if code.trim() == "999"
                && let Some(value) = lines.next()
            {
                let value = value.trim();
                for part in value.split(['\\', '/']) {
                    if doc_id_of(part).is_some() {
                        if self.doc_id.is_none() {
                            self.doc_id = doc_id_of(part);
                        }
                        break;
                    }
                }
                self.push(
                    value.rsplit(['\\', '/']).next().unwrap_or(value),
                    NameFrom::Dxf,
                );
            }
        }
    }

    /// Whether any name could tie the file to one particular article.
    pub(super) fn identifies(&self) -> bool {
        self.names.iter().any(|n| identifying(&n.text))
    }
}

pub(super) fn stem_of(file_name: &str) -> &str {
    match file_name.rfind('.') {
        Some(i) if i > 0 => &file_name[..i],
        _ => file_name,
    }
}

/// Names that say nothing: CAD tools fill them in when the author did not.
pub(super) fn is_generic(text: &str) -> bool {
    let c = normalize_code(text);
    c.len() < 4
        || matches!(
            c.as_str(),
            "notspecified" | "unspecified" | "none" | "unknown" | "part" | "assembly" | "model"
        )
        || (c.starts_with("part") && c[4..].chars().all(|ch| ch.is_ascii_digit()))
        || (c.starts_with("assembly") && c[8..].chars().all(|ch| ch.is_ascii_digit()))
        || (c.starts_with("untitled"))
}

/// A name with both letters and digits, or six digits: something an article
/// number can be found in, as opposed to `drawing` or `model v2`.
pub(super) fn identifying(text: &str) -> bool {
    let c = normalize_code(text);
    let digits = c.chars().filter(char::is_ascii_digit).count();
    let letters = c.chars().filter(|ch| ch.is_alphabetic()).count();
    c.len() >= 5 && ((digits >= 1 && letters >= 1) || digits >= 6)
}

/// The id at the start of a file name that a whole download set shares:
/// the first `_` segment, eight characters or more with letters and five
/// digits or more (`MCADPP0003371`). A plain order number is not one.
pub fn doc_id_of(file_name: &str) -> Option<String> {
    let stem = stem_of(file_name);
    let seg = stem.split(['_', ' ']).next()?;
    let alnum = seg.chars().all(|c| c.is_ascii_alphanumeric());
    let letters = seg.chars().filter(char::is_ascii_alphabetic).count();
    let digits = seg.chars().filter(char::is_ascii_digit).count();
    (alnum && seg.len() >= 8 && letters >= 2 && digits >= 5).then(|| seg.to_ascii_uppercase())
}

// ---------------------------------------------------------------------
// A small reader for the parameter lists of STEP entities.
// ---------------------------------------------------------------------
