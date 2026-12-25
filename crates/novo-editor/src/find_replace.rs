//! Find and replace over the whole project: the plain texts on the sheets, page titles,
//! device and cable descriptions and (when asked) wire numbers. Device and cable tags are
//! left to renaming and renumbering, which keep cross references right.

use novo_core::{
    AnyId, Cable, ChangeSet, Device, Document, Page, PageId, Project, Text, TextContent, Wire,
};

/// What to look for and what to put there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    pub find: String,
    pub replace: String,
    pub match_case: bool,
    /// Only where the text found is not part of a longer word or number.
    pub whole_word: bool,
    pub wire_numbers: bool,
}

/// One place that would change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// The object holding the value.
    pub item: AnyId,
    /// The page to show it on, when it sits on one.
    pub page: Option<PageId>,
    /// What kind of value it is, in the person's words.
    pub what: &'static str,
    pub before: String,
    pub after: String,
}

/// The text with every occurrence replaced, or `None` when there is none.
pub fn replaced(text: &str, q: &Query) -> Option<String> {
    let needle: Vec<char> = q.find.chars().collect();
    if needle.is_empty() {
        return None;
    }
    let hay: Vec<char> = text.chars().collect();
    let same =
        |a: char, b: char| a == b || (!q.match_case && a.to_lowercase().eq(b.to_lowercase()));
    let word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric());
    let mut out = String::new();
    let (mut i, mut hit) = (0, false);
    while i < hay.len() {
        let here = hay.len() - i >= needle.len()
            && needle.iter().zip(&hay[i..]).all(|(&n, &h)| same(n, h))
            && (!q.whole_word
                || (!word(i.checked_sub(1).and_then(|p| hay.get(p)))
                    && !word(hay.get(i + needle.len()))));
        if here {
            out.push_str(&q.replace);
            i += needle.len();
            hit = true;
        } else {
            out.push(hay[i]);
            i += 1;
        }
    }
    (hit && out != text).then_some(out)
}

/// Every place `q` would change, in page order and then the project lists.
pub fn matches(project: &Project, q: &Query) -> Vec<Match> {
    let mut found = Vec::new();
    let mut offer = |item: AnyId, page, what, before: &str| {
        if let Some(after) = replaced(before, q) {
            found.push(Match {
                item,
                page,
                what,
                before: before.to_owned(),
                after,
            });
        }
    };
    for p in project.pages() {
        offer(AnyId::Page(p.id), Some(p.id), "Page title", &p.title);
    }
    for t in project.texts() {
        if let TextContent::Literal { text } = &t.content {
            offer(AnyId::Text(t.id), Some(t.page), "Text", text);
        }
    }
    for d in project.devices() {
        offer(
            AnyId::Device(d.id),
            None,
            "Device description",
            &d.description,
        );
    }
    for c in project.cables() {
        offer(
            AnyId::Cable(c.id),
            None,
            "Cable description",
            &c.description,
        );
    }
    if q.wire_numbers {
        for w in project.wires() {
            if let Some(number) = &w.number {
                offer(AnyId::Wire(w.id), Some(w.page), "Wire number", number);
            }
        }
    }
    found
}

/// Writes the `after` of each match, as one undo step. A value that changed since the
/// search is left alone. Returns how many were written, and what changed for the canvas.
pub fn apply(doc: &mut Document, list: &[Match]) -> novo_core::Result<(usize, ChangeSet)> {
    doc.transact("Find and replace", |tx| {
        let mut count = 0;
        for m in list {
            match m.item {
                AnyId::Page(id) => {
                    if tx.project().page(id).is_some_and(|p| p.title == m.before) {
                        tx.update::<Page>(id, |p| p.title.clone_from(&m.after))?;
                        count += 1;
                    }
                }
                AnyId::Text(id) => {
                    let current = tx.project().text(id).is_some_and(|t| {
                        matches!(&t.content, TextContent::Literal { text } if *text == m.before)
                    });
                    if current {
                        tx.update::<Text>(id, |t| {
                            t.content = TextContent::Literal {
                                text: m.after.clone(),
                            };
                        })?;
                        count += 1;
                    }
                }
                AnyId::Device(id) => {
                    let current = tx.project().device(id);
                    if current.is_some_and(|d| d.description == m.before) {
                        tx.update::<Device>(id, |d| d.description.clone_from(&m.after))?;
                        count += 1;
                    }
                }
                AnyId::Cable(id) => {
                    let current = tx.project().cable(id);
                    if current.is_some_and(|c| c.description == m.before) {
                        tx.update::<Cable>(id, |c| c.description.clone_from(&m.after))?;
                        count += 1;
                    }
                }
                AnyId::Wire(id) => {
                    let current = tx.project().wire(id);
                    if current.is_some_and(|w| w.number.as_deref() == Some(m.before.as_str())) {
                        tx.update::<Wire>(id, |w| {
                            w.number = (!m.after.is_empty()).then(|| m.after.clone());
                        })?;
                        count += 1;
                    }
                }
                _ => {}
            }
        }
        Ok(count)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(find: &str, replace: &str) -> Query {
        Query {
            find: find.into(),
            replace: replace.into(),
            ..Query::default()
        }
    }

    #[test]
    fn replacing_ignores_case_unless_asked_and_keeps_longer_words_when_asked() {
        assert_eq!(
            replaced("Pump 1 and PUMP 2", &q("pump", "Fan")).as_deref(),
            Some("Fan 1 and Fan 2")
        );
        let exact = Query {
            match_case: true,
            ..q("pump", "fan")
        };
        assert_eq!(replaced("Pump 1", &exact), None);
        let word = Query {
            whole_word: true,
            ..q("K1", "K9")
        };
        assert_eq!(replaced("K1 K10 -K1", &word).as_deref(), Some("K9 K10 -K9"));
        assert_eq!(replaced("Pump", &q("", "x")), None);
    }

    #[test]
    fn apply_changes_titles_texts_and_numbers_in_one_undo_step() {
        let mut doc = Document::default();
        let (page, _) = doc
            .transact("Add page", |tx| {
                let id = tx.add_page("1")?;
                tx.update::<Page>(id, |p| p.title = "Pump starter".into())?;
                Ok(id)
            })
            .unwrap();
        let found = matches(doc.project(), &q("pump", "Fan"));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].after, "Fan starter");
        assert_eq!(apply(&mut doc, &found).unwrap().0, 1);
        assert_eq!(doc.project().page(page).unwrap().title, "Fan starter");
        // Applying a stale list does nothing.
        assert_eq!(apply(&mut doc, &found).unwrap().0, 0);
        let _ = doc.undo();
        assert_eq!(doc.project().page(page).unwrap().title, "Pump starter");
    }
}
