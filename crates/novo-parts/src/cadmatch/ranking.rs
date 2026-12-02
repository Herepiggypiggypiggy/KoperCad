//! Part of the former single-file `cadmatch.rs`; no behaviour change.

use super::*;

/// The parts a file may be for, best first. Parts with no tie to the file
/// are left out. At most `limit` are returned.
pub fn rank(id: &CadIdentity, catalog: &Catalog, links: &CadLinks, limit: usize) -> Vec<Candidate> {
    rank_in(id, &Index::new(catalog), links, limit)
}

pub(super) fn rank_in(
    id: &CadIdentity,
    index: &Index,
    links: &CadLinks,
    limit: usize,
) -> Vec<Candidate> {
    let prep = prepare(id);
    let mut out: Vec<Candidate> = index
        .candidates(id, &prep, links)
        .into_iter()
        .map(|p| (p, name_hit(id, &prep, p, links)))
        .filter(|(_, h)| h.score > 0)
        .map(|(p, h)| assess_with(id, &prep, p, h, Some(&index.longer)))
        .filter(|c| c.score > 0)
        .collect();
    out.sort_by(|a, b| {
        b.verdict
            .cmp(&a.verdict)
            .then(b.score.cmp(&a.score))
            .then(a.label.cmp(&b.label))
    });
    out.truncate(limit);
    out
}

/// What to do with a file the user dropped on a chosen part.
#[derive(Debug, Clone, PartialEq)]
pub enum DropDecision {
    /// The file belongs to the part: import it, and say why.
    Import { notes: Vec<String> },
    /// The file says nothing that could be checked (no article number
    /// anywhere in it): import as before, and say that nothing was checked.
    ImportUnchecked { why: String },
    /// The file looks like it is for something else: ask first.
    Ask {
        reasons: Vec<String>,
        /// A better home for the file, when the catalog has one.
        better: Option<Candidate>,
    },
}

/// Decides for a file dropped on `part`.
pub fn decide_drop(
    id: &CadIdentity,
    part: &CatalogPart,
    catalog: &Catalog,
    links: &CadLinks,
) -> DropDecision {
    let c = assess_part(id, part, Some(catalog), links);
    match c.verdict {
        Verdict::Verified | Verdict::Likely => {
            let mut notes = c.evidence;
            notes.extend(c.warnings);
            notes.extend(c.notes);
            DropDecision::Import { notes }
        }
        Verdict::Check => {
            let mut reasons = c.warnings;
            reasons.extend(c.evidence);
            DropDecision::Ask {
                reasons,
                better: rank(id, catalog, links, 1)
                    .into_iter()
                    .find(|b| b.key != c.key && b.verdict >= Verdict::Likely),
            }
        }
        Verdict::Unmatched if !id.identifies() => DropDecision::ImportUnchecked {
            why: format!(
                "{} does not say which article it is for (no article number in its name or inside), so it was not checked.",
                id.file_name
            ),
        },
        Verdict::Unmatched => {
            let names: Vec<String> = id
                .names
                .iter()
                .filter(|n| identifying(&n.text))
                .take(3)
                .map(|n| format!("\u{201c}{}\u{201d}", n.text))
                .collect();
            DropDecision::Ask {
                reasons: vec![format!(
                    "The file is called {}; that does not name {part} or a range that includes it.",
                    names.join(" / ")
                )],
                better: rank(id, catalog, links, 1)
                    .into_iter()
                    .find(|b| b.key != c.key && b.verdict >= Verdict::Likely),
            }
        }
    }
}

/// One file of a batch with the parts it may belong to.
#[derive(Debug, Clone, PartialEq)]
pub struct FileMatch {
    pub identity: CadIdentity,
    pub candidates: Vec<Candidate>,
}

/// Matches a batch of files. A file that names nothing but arrived with one
/// that does (same document id) takes its candidates.
pub fn match_batch(
    ids: Vec<CadIdentity>,
    catalog: &Catalog,
    links: &CadLinks,
    limit: usize,
) -> Vec<FileMatch> {
    let index = Index::new(catalog);
    let mut out: Vec<FileMatch> = ids
        .into_iter()
        .map(|identity| FileMatch {
            candidates: rank_in(&identity, &index, links, limit),
            identity,
        })
        .collect();
    let mut by_doc: BTreeMap<String, (String, Vec<Candidate>)> = BTreeMap::new();
    for m in &out {
        if let Some(doc) = &m.identity.doc_id
            && !m.candidates.is_empty()
        {
            by_doc
                .entry(doc.clone())
                .or_insert_with(|| (m.identity.file_name.clone(), m.candidates.clone()));
        }
    }
    for m in &mut out {
        if !m.candidates.is_empty() {
            continue;
        }
        let Some(doc) = &m.identity.doc_id else {
            continue;
        };
        if let Some((from, cands)) = by_doc.get(doc) {
            m.candidates = cands
                .iter()
                .map(|c| Candidate {
                    verdict: Verdict::Likely,
                    score: LINKED,
                    evidence: vec![format!(
                        "It is in the same download set ({doc}) as {from}, which is for {}.",
                        c.label
                    )],
                    warnings: Vec::new(),
                    notes: Vec::new(),
                    ..c.clone()
                })
                .collect();
        }
    }
    out
}

// ---------------------------------------------------------------------
// Download sets learned from files the user confirmed.
// ---------------------------------------------------------------------
