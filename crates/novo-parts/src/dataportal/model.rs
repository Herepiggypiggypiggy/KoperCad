//! Part of the former single-file `dataportal.rs`; no behaviour change.

use super::*;

/// Source tag in a part's provenance.
pub const PORTAL_SOURCE: &str = "import:partsxml";

pub(super) const MAX_FILE_BYTES: usize = 32 * 1024 * 1024;
pub(super) const MAX_DEPTH: usize = 48;
pub(super) const MAX_ELEMENTS: usize = 400_000;
/// Longest drill repeat taken at face value.
pub(super) const MAX_REPEAT: u32 = 1000;
/// Notes of one kind listed before the rest are only counted.
pub(super) const NOTES_PER_KIND: usize = 8;

#[derive(Debug, Error)]
pub enum PortalError {
    #[error("none of the {0} file(s) is a maker parts XML (root element `partsmanagement`)")]
    NoPortalFiles(usize),
    #[error(
        "the files hold no parts: add the part files (`...part.xml`), not only companion files"
    )]
    NoParts,
}

/// One file as the user picked it.
#[derive(Debug, Clone)]
pub struct PortalFile {
    /// The file name, which also names the part a companion file belongs to.
    pub name: String,
    pub text: String,
}

/// How many things were read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PortalCounts {
    pub files: usize,
    pub parts: usize,
    pub parts_with_terminals: usize,
    pub terminals: usize,
    /// Terminals that have a wire range.
    pub with_wire_range: usize,
    /// Terminals that have a torque.
    pub with_torque: usize,
    pub parts_with_drilling: usize,
    pub holes: usize,
    pub parts_with_accessories: usize,
    pub accessories: usize,
}

/// What a set of maker parts XML files held.
#[derive(Debug, Clone, Default)]
pub struct PortalRead {
    pub parts: Vec<CatalogPart>,
    pub counts: PortalCounts,
    /// `file (line n): why` for files and records that were left out.
    pub skipped: Vec<String>,
    /// What the reader assumed, for the screen to show next to what it read.
    pub assumed: Vec<String>,
    /// Attributes and elements it kept as written without understanding
    /// them, as `kind/name` with how often they came up.
    pub unrecognised: BTreeMap<String, usize>,
    /// Companion files whose part is not among the files.
    pub unattached: Vec<String>,
}

impl PortalRead {
    /// A text with names only, never values, that says what the files
    /// looked like. It is what to send when a maker's file reads badly.
    pub fn format_report(&self) -> String {
        let mut out = String::from("Maker parts XML read report (names only)\n");
        out.push_str(&format!(
            "files {}, parts {}, terminals {}, holes {}, accessories {}\n",
            self.counts.files,
            self.counts.parts,
            self.counts.terminals,
            self.counts.holes,
            self.counts.accessories
        ));
        out.push_str("Kept as written, not understood:\n");
        if self.unrecognised.is_empty() {
            out.push_str("  (nothing)\n");
        }
        for (name, n) in &self.unrecognised {
            out.push_str(&format!("  {name} x{n}\n"));
        }
        for a in &self.assumed {
            out.push_str(&format!("Assumed: {a}\n"));
        }
        out
    }
}

/// Whether `text` looks like a maker parts XML: the root element is
/// `partsmanagement`.
pub fn looks_like_portal(text: &str) -> bool {
    let head: String = text.chars().take(4096).collect();
    let lower = head.to_ascii_lowercase();
    lower.contains("<partsmanagement")
}

// ---------------------------------------------------------------- XML tree
