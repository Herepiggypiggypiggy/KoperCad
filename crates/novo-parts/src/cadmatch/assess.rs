//! Part of the former single-file `cadmatch.rs`; no behaviour change.

use super::*;

/// How a verdict reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    /// Nothing ties the file to this part.
    Unmatched,
    /// Something ties it, but another fact speaks against it (the size).
    Check,
    /// A family, type number or download set ties it to the part.
    Likely,
    /// The file names the part's order number and nothing speaks against it.
    Verified,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Verified => "Checked",
            Verdict::Likely => "Probably this part",
            Verdict::Check => "Please check",
            Verdict::Unmatched => "No part found",
        }
    }
}

/// One part a file may belong to, with the reasons in plain words.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub key: PartKey,
    pub label: String,
    pub verdict: Verdict,
    pub score: i32,
    /// What speaks for it.
    pub evidence: Vec<String>,
    /// What speaks against it.
    pub warnings: Vec<String>,
    /// What could not be checked or is only worth knowing (the size could
    /// not be compared; the file was made by a CAD service). Not a reason
    /// to doubt the match.
    pub notes: Vec<String>,
}

pub(super) const ORDER: i32 = 100;
pub(super) const TYPE_NUMBER: i32 = 80;
pub(super) const LINKED: i32 = 85;
/// The maker's own catalog lists this very file name for the part: below the
/// order number, above a set you matched by hand.
pub(super) const LISTED_FILE: i32 = 90;
/// The catalog lists files of this download set for the part.
pub(super) const LISTED_SET: i32 = 75;
pub(super) const FAMILY: i32 = 70;

pub(super) struct NameHit {
    pub(super) score: i32,
    pub(super) evidence: Vec<String>,
}

/// What does not depend on the part, worked out once per file: the
/// normalized names and the family ranges written in them. A catalog of tens
/// of thousands of parts is matched against one file without reading the
/// file's names again for each part.
pub(super) struct Prepared {
    pub(super) hays: Vec<String>,
    /// Per name, where the file wrote a separator (see [`holds_code_at`]).
    pub(super) breaks: Vec<Vec<bool>>,
    /// Per name, the words that are family ranges.
    pub(super) families: Vec<Vec<(String, Family)>>,
}

pub(super) fn prepare(id: &CadIdentity) -> Prepared {
    let (hays, breaks): (Vec<String>, Vec<Vec<bool>>) = id
        .names
        .iter()
        .map(|n| normalize_with_breaks(&n.text))
        .unzip();
    Prepared {
        hays,
        breaks,
        families: id
            .names
            .iter()
            .map(|n| {
                n.text
                    .split(|c: char| c.is_whitespace() || ",;:()/".contains(c))
                    .filter_map(|w| family_of(w).map(|f| (w.to_owned(), f)))
                    .collect()
            })
            .collect(),
    }
}

/// Names against a part; `score` 0 when nothing ties them.
pub(super) fn name_hit(
    id: &CadIdentity,
    prep: &Prepared,
    part: &CatalogPart,
    links: &CadLinks,
) -> NameHit {
    let codes = recipe_for(&part.manufacturer).map_or_else(
        || vec![normalize_code(&part.order_number)],
        |r| r.file_codes(&part.order_number),
    );
    let type_code = normalize_code(&part.type_number);
    let part_code = normalize_code(&part.order_number);
    let mut best = NameHit {
        score: 0,
        evidence: Vec::new(),
    };
    let mut consider = |score: i32, text: String| {
        if score > best.score {
            best = NameHit {
                score,
                evidence: vec![text],
            };
        }
    };
    for (n, name) in id.names.iter().enumerate() {
        let hay = &prep.hays[n];
        let breaks = &prep.breaks[n];
        if codes
            .iter()
            .any(|c| c.len() >= 5 && holds_code_at(hay, breaks, c))
        {
            consider(
                ORDER,
                format!(
                    "{} says \u{201c}{}\u{201d}, which holds the order number {}.",
                    cap(name.from.words()),
                    name.text,
                    part.order_number
                ),
            );
        } else if type_code.len() >= 4 && holds_code_at(hay, breaks, &type_code) {
            consider(
                TYPE_NUMBER,
                format!(
                    "{} says \u{201c}{}\u{201d}, which holds the type {}.",
                    cap(name.from.words()),
                    name.text,
                    part.type_number
                ),
            );
        }
        // Family ranges are written with dashes, so look at each word of the name.
        for (word, f) in &prep.families[n] {
            if f.covers(&part_code) {
                let mut text = format!(
                    "{} says \u{201c}{word}\u{201d}, a model for {}{:0w$} to {}{:0w$}; {} is in that range.",
                    cap(name.from.words()),
                    f.stem.to_uppercase(),
                    f.lo,
                    f.stem.to_uppercase(),
                    f.hi,
                    part.order_number,
                    w = f.width
                );
                let said = variant_words(f, part);
                if !said.is_empty() {
                    text.push_str(&format!(
                        " The part's description also says {}.",
                        said.join(", ")
                    ));
                }
                consider(FAMILY + if said.is_empty() { 0 } else { 5 }, text);
            }
        }
    }
    if let Some(doc) = &id.doc_id
        && links.keys_for(doc).contains(&part.key())
    {
        // Counts for more than a family, less than the order number.
        if LINKED > best.score {
            best = NameHit {
                score: LINKED,
                evidence: vec![format!(
                    "It belongs to the download set {doc}, which you already matched to {part}."
                )],
            };
        }
    }
    if LISTED_FILE > best.score && links.listed_file(&id.file_name).contains(&part.key()) {
        best = NameHit {
            score: LISTED_FILE,
            evidence: vec![format!(
                "The maker's catalog lists the file \u{201c}{}\u{201d} for {part}.",
                id.file_name
            )],
        };
    }
    if let Some(doc) = &id.doc_id
        && LISTED_SET > best.score
        && links.listed_set(doc).contains(&part.key())
    {
        best = NameHit {
            score: LISTED_SET,
            evidence: vec![format!(
                "The maker's catalog lists files of the download set {doc} for {part}."
            )],
        };
    }
    best
}

pub(super) fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| {
        f.to_uppercase().collect::<String>() + c.as_str()
    })
}

/// Words after a family range (`DC`) that the part's own text repeats.
pub(super) fn variant_words(f: &Family, part: &CatalogPart) -> Vec<String> {
    let mut hay = format!(" {} {} ", part.description, part.keywords.join(" ")).to_lowercase();
    for v in part.data.values() {
        if let novo_core::Value::Text(t) = v {
            hay.push_str(&format!("{} ", t.to_lowercase()));
        }
    }
    let words: Vec<&str> = hay
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    f.rest
        .iter()
        .filter(|w| (2..=4).contains(&w.len()) && w.chars().all(char::is_alphabetic))
        .filter(|w| words.contains(&w.to_lowercase().as_str()))
        .cloned()
        .collect()
}

/// The size of a model against a part's dimensions, axes sorted so the
/// model's orientation does not matter.
/// Returns what speaks for the part, what speaks against it, and a note
/// when the size could not be compared.
pub(super) fn size_view(
    size: &SizeMeasure,
    part: &CatalogPart,
) -> (Option<String>, Option<String>, Option<String>) {
    let Some(d) = part.dimensions else {
        return (
            None,
            None,
            Some("The part has no dimensions to compare the model's size with.".into()),
        );
    };
    let mut want = [d.width_mm, d.height_mm, d.depth_mm];
    let mut have = size.size_mm;
    want.sort_by(f64::total_cmp);
    have.sort_by(f64::total_cmp);
    let text = |s: [f64; 3]| format!("{:.0} \u{d7} {:.0} \u{d7} {:.0} mm", s[0], s[1], s[2]);
    if want.iter().any(|w| *w <= 0.0) {
        return (None, None, None);
    }
    if size.exact {
        let worst = (0..3)
            .map(|k| ((have[k] - want[k]) / want[k]).abs())
            .fold(0.0, f64::max);
        if worst <= 0.15 {
            (
                Some(format!(
                    "The model is {}; the part is {}: the size fits.",
                    text(have),
                    text(want)
                )),
                None,
                None,
            )
        } else if worst <= 0.30 {
            (
                None,
                Some(format!(
                    "The model is {} and the part {}: a bit different (simplified models often are).",
                    text(have),
                    text(want)
                )),
                None,
            )
        } else {
            (
                None,
                Some(format!(
                    "SIZE: the model is {} but the part is {}. This is probably another part.",
                    text(have),
                    text(want)
                )),
                None,
            )
        }
    } else {
        // The box around all points is at least the solid's box: a model
        // that is already too small along an axis cannot be this part.
        let too_small = (0..3).any(|k| have[k] < want[k] * 0.70);
        if too_small {
            (
                None,
                Some(format!(
                    "SIZE: all points of the model fit in {} but the part is {}. This is probably another part.",
                    text(have),
                    text(want)
                )),
                None,
            )
        } else {
            (
                None,
                None,
                Some(
                    "The size was not compared: the file's size could only be estimated from all its points."
                        .into(),
                ),
            )
        }
    }
}

/// Everything the file says about one part.
pub fn assess_part(
    id: &CadIdentity,
    part: &CatalogPart,
    catalog: Option<&Catalog>,
    links: &CadLinks,
) -> Candidate {
    let prep = prepare(id);
    let hit = name_hit(id, &prep, part, links);
    // The index of longer article numbers is worth building only for a part
    // the file is tied to, and only once.
    let index = (hit.score > 0)
        .then(|| catalog.map(LongerIndex::new))
        .flatten();
    assess_with(id, &prep, part, hit, index.as_ref())
}

/// How a file name holds an order number.
pub(super) enum Held {
    /// The code ends where the file's own word ends (or at a separator).
    Standalone,
    /// Letters or digits follow the code with no separator: the file says a
    /// longer word, shown here, that merely starts with the code.
    Glued(String),
}

/// How `text` holds `code` (a normalized order number), or `None` when it
/// does not hold it at all. A standalone hold wins over a glued one.
pub(super) fn held_in(text: &str, code: &str) -> Option<Held> {
    // The letters and digits of the text, each with whether a separator came before it.
    let mut hay: Vec<char> = Vec::new();
    let mut sep: Vec<bool> = Vec::new();
    // Where each of those characters sits in the text, to show the word as written.
    let mut span: Vec<(usize, usize)> = Vec::new();
    let mut pending = true;
    for (i, c) in text.char_indices() {
        if c.is_alphanumeric() {
            for l in c.to_lowercase() {
                hay.push(l);
                sep.push(std::mem::take(&mut pending));
                span.push((i, i + c.len_utf8()));
            }
            pending = false;
        } else {
            pending = true;
        }
    }
    let code: Vec<char> = code.chars().collect();
    if code.is_empty() || code.len() > hay.len() {
        return None;
    }
    let first_digit = code[0].is_ascii_digit();
    let last_digit = code[code.len() - 1].is_ascii_digit();
    let mut glued = None;
    for at in 0..=(hay.len() - code.len()) {
        if hay[at..at + code.len()] != code[..] {
            continue;
        }
        let end = at + code.len();
        let before_ok = at == 0 || hay[at - 1].is_ascii_digit() != first_digit;
        let after_ok = end == hay.len() || hay[end].is_ascii_digit() != last_digit;
        if !(before_ok && after_ok) {
            continue;
        }
        if end == hay.len() || sep[end] {
            return Some(Held::Standalone);
        }
        let start = (0..=at).rev().find(|i| sep[*i]).unwrap_or(0);
        let stop = (end..hay.len()).find(|i| sep[*i]).unwrap_or(hay.len());
        glued = Some(Held::Glued(
            text[span[start].0..span[stop - 1].1].to_uppercase(),
        ));
    }
    glued
}

/// A longer word of the file's names that starts with this part's order
/// number, when no name holds the order number on its own: `LC1D09BDX`
/// says an article that is not `LC1D09`, even if the catalog does not know it.
pub(super) fn glued_longer(id: &CadIdentity, part: &CatalogPart) -> Option<String> {
    let codes = recipe_for(&part.manufacturer).map_or_else(
        || vec![normalize_code(&part.order_number)],
        |r| r.file_codes(&part.order_number),
    );
    let mut found = None;
    for name in &id.names {
        // Articles of digits only (WAGO 2002-1201) are followed by letters in the
        // makers' own file names (`..._20021201HI.zip`), so only mixed ones count.
        let mixed = |c: &&String| {
            c.chars().any(|ch| ch.is_ascii_digit()) && c.chars().any(char::is_alphabetic)
        };
        for code in codes.iter().filter(|c| c.len() >= 5).filter(mixed) {
            match held_in(&name.text, code) {
                Some(Held::Standalone) => return None,
                Some(Held::Glued(word)) => found = Some(word),
                None => {}
            }
        }
    }
    found
}

pub(super) fn assess_with(
    id: &CadIdentity,
    prep: &Prepared,
    part: &CatalogPart,
    hit: NameHit,
    index: Option<&LongerIndex>,
) -> Candidate {
    let mut c = Candidate {
        key: part.key(),
        label: part.to_string(),
        verdict: Verdict::Unmatched,
        score: hit.score,
        evidence: hit.evidence,
        warnings: Vec::new(),
        notes: Vec::new(),
    };
    if hit.score == 0 {
        return c;
    }
    if let Some(idx) = index
        && let Some(longer) = idx.named_by_longer(&prep.hays, &prep.breaks, part)
    {
        c.score = 0;
        c.evidence.clear();
        c.warnings.push(format!(
            "The file names {longer}, a longer article number that starts with {}; it is for that part.",
            part.order_number
        ));
        return c;
    }
    let mut against = false;
    if let Some(size) = &id.size {
        let (fits, warning, note) = size_view(size, part);
        if let Some(f) = fits {
            c.evidence.push(f);
        }
        if let Some(n) = warning {
            against |= n.starts_with("SIZE:");
            c.warnings.push(n.trim_start_matches("SIZE: ").to_owned());
        }
        c.notes.extend(note);
    }
    if let Some(m) = &id.maker {
        if maker_fits(m, &part.manufacturer) {
            c.evidence
                .push(format!("The file was made by {m}, the part's maker."));
        } else {
            c.notes.push(format!(
                "The file was made by {m}, not {} (this can be a CAD service, so it is only a note).",
                part.manufacturer
            ));
        }
    }
    let longer = (hit.score == ORDER)
        .then(|| glued_longer(id, part))
        .flatten();
    if let Some(word) = &longer {
        c.warnings.push(format!(
            "The file says {word}, which starts with {} but goes on: it may be another article, so check it.",
            part.order_number
        ));
    }
    c.verdict = if against {
        Verdict::Check
    } else if hit.score >= ORDER && longer.is_none() {
        Verdict::Verified
    } else {
        Verdict::Likely
    };
    c
}

pub(super) fn maker_fits(file_maker: &str, maker: &str) -> bool {
    let (a, b) = (normalize_code(file_maker), normalize_code(maker));
    let aliases = recipe_for(maker).map_or(&[][..], |r| r.aliases);
    (a.len() >= 4 && b.len() >= 4 && (a.contains(&b) || b.contains(&a)))
        || aliases.iter().any(|al| {
            let n = normalize_code(al);
            n.len() >= 4 && a.contains(&n)
        })
}

/// The normalized order numbers of a catalog per maker, sorted, so the
/// numbers that start with a given one are found by bisection instead of by
/// reading the whole catalog for each part.
pub(super) struct LongerIndex {
    pub(super) by_maker: std::collections::HashMap<String, Vec<(String, String)>>,
}

impl LongerIndex {
    pub(super) fn new(catalog: &Catalog) -> Self {
        let mut by_maker: std::collections::HashMap<String, Vec<(String, String)>> =
            std::collections::HashMap::new();
        for p in catalog.parts() {
            by_maker
                .entry(normalize_code(&p.manufacturer))
                .or_default()
                .push((normalize_code(&p.order_number), p.order_number.clone()));
        }
        for v in by_maker.values_mut() {
            v.sort();
        }
        LongerIndex { by_maker }
    }

    /// An order number of the same maker, longer than this part's and
    /// starting with it, that the file's names hold: `LC1D09BD` is not
    /// `LC1D09`.
    pub(super) fn named_by_longer(
        &self,
        hays: &[String],
        breaks: &[Vec<bool>],
        part: &CatalogPart,
    ) -> Option<String> {
        let code = normalize_code(&part.order_number);
        let list = self.by_maker.get(&normalize_code(&part.manufacturer))?;
        let start = list.partition_point(|(n, _)| n.as_str() < code.as_str());
        list[start..]
            .iter()
            .take_while(|(n, _)| n.starts_with(&code))
            .filter(|(n, _)| n.len() > code.len())
            .find(|(n, _)| hays.iter().zip(breaks).any(|(h, b)| holds_code_at(h, b, n)))
            .map(|(_, shown)| shown.clone())
    }
}

/// A catalog read once for a whole batch of files: which parts each code
/// belongs to, and the order numbers in sorted order. A file then finds the
/// parts it may be for by looking up the codes written in its names and the
/// range of a family, not by testing every part of the catalog; the full
/// judgement ([`name_hit`]) is then made on those parts only.
pub(super) struct Index<'a> {
    pub(super) parts: &'a [CatalogPart],
    /// Normalized order codes (as the maker's recipe writes them in file
    /// names) and type numbers, to the parts that have them.
    pub(super) by_code: std::collections::HashMap<String, Vec<usize>>,
    pub(super) longest_code: usize,
    /// Normalized order number and part, sorted: the family range is a
    /// stretch of this list.
    pub(super) orders: Vec<(String, usize)>,
    pub(super) by_key: std::collections::HashMap<PartKey, usize>,
    pub(super) longer: LongerIndex,
}

/// Shortest code worth looking up (the judgement requires 5 for an order
/// code and 4 for a type number).
pub(super) const MIN_CODE: usize = 4;
/// Names longer than this are looked at only up to here when searching for
/// codes.
pub(super) const MAX_HAY: usize = 512;

impl<'a> Index<'a> {
    pub(super) fn new(catalog: &'a Catalog) -> Self {
        let parts = catalog.parts();
        let mut by_code: std::collections::HashMap<String, Vec<usize>> =
            std::collections::HashMap::new();
        let mut orders = Vec::with_capacity(parts.len());
        let mut by_key = std::collections::HashMap::with_capacity(parts.len());
        let mut longest_code = MIN_CODE;
        for (i, p) in parts.iter().enumerate() {
            let order = normalize_code(&p.order_number);
            let codes = recipe_for(&p.manufacturer)
                .map_or_else(|| vec![order.clone()], |r| r.file_codes(&p.order_number));
            let type_code = normalize_code(&p.type_number);
            for c in codes.into_iter().chain(Some(type_code)) {
                if c.chars().count() >= MIN_CODE {
                    longest_code = longest_code.max(c.chars().count());
                    let v = by_code.entry(c).or_default();
                    if v.last() != Some(&i) {
                        v.push(i);
                    }
                }
            }
            orders.push((order, i));
            by_key.insert(p.key(), i);
        }
        orders.sort();
        Index {
            parts,
            by_code,
            longest_code,
            orders,
            by_key,
            longer: LongerIndex::new(catalog),
        }
    }

    /// The parts a file may tie to: a superset of those [`name_hit`] scores
    /// above zero, in catalog order.
    pub(super) fn candidates(
        &self,
        id: &CadIdentity,
        prep: &Prepared,
        links: &CadLinks,
    ) -> Vec<&'a CatalogPart> {
        let mut found = std::collections::BTreeSet::new();
        for hay in &prep.hays {
            let chars: Vec<(usize, char)> = hay.char_indices().take(MAX_HAY).collect();
            for start in 0..chars.len() {
                let from = chars[start].0;
                for end in (start + MIN_CODE)..=(start + self.longest_code).min(chars.len()) {
                    let to = chars.get(end).map_or(hay.len(), |c| c.0);
                    if let Some(v) = self.by_code.get(&hay[from..to]) {
                        found.extend(v.iter().copied());
                    }
                }
            }
        }
        for fam in prep.families.iter().flatten().map(|(_, f)| f) {
            let first = self
                .orders
                .partition_point(|(n, _)| n.as_str() < fam.stem.as_str());
            found.extend(
                self.orders[first..]
                    .iter()
                    .take_while(|(n, _)| n.starts_with(&fam.stem))
                    .filter(|(n, _)| fam.covers(n))
                    .map(|(_, i)| *i),
            );
        }
        if let Some(doc) = &id.doc_id {
            found.extend(
                links
                    .keys_for(doc)
                    .iter()
                    .chain(links.listed_set(doc))
                    .filter_map(|k| self.by_key.get(k)),
            );
        }
        found.extend(
            links
                .listed_file(&id.file_name)
                .iter()
                .filter_map(|k| self.by_key.get(k)),
        );
        found.into_iter().map(|i| &self.parts[i]).collect()
    }
}
