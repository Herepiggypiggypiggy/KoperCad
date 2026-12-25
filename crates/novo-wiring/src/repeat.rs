//! The same words, frame, table or picture at the same place on other pages: a general note, a
//! logo, a legend. The copies know the text they came from, so a second round renews them.

use std::collections::BTreeSet;

use novo_core::{AnyId, PageId, PageKind, Project, Result, Text, TextId, Tx, Value};

/// The property of a copy: the number of the text it was made from.
pub const REPEAT_KEY: &str = "repeat_of";

/// The free texts among `items`, the only things that can be repeated. A tag, a number or a note
/// on a symbol says something about one place.
pub fn repeatable(project: &Project, items: &[AnyId]) -> Vec<TextId> {
    items
        .iter()
        .filter_map(|id| match id {
            AnyId::Text(t) => project.text(*t),
            _ => None,
        })
        .filter(|t| t.attached_to.is_none())
        .map(|t| source_of(project, t).unwrap_or(t.id))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The text `copy` was made from, while that one is still there.
pub fn source_of(project: &Project, copy: &Text) -> Option<TextId> {
    let Some(Value::Text(raw)) = copy.properties.get(REPEAT_KEY) else {
        return None;
    };
    let id = TextId::from(raw.parse::<u64>().ok()?);
    // Pages that came from another project carry its numbers: a copy is never a source.
    project
        .text(id)
        .filter(|t| t.attached_to.is_none() && !t.properties.contains_key(REPEAT_KEY))
        .map(|t| t.id)
}

/// The copies of `source`.
pub fn copies_of(project: &Project, source: TextId) -> Vec<TextId> {
    project
        .texts()
        .filter(|t| source_of(project, t) == Some(source))
        .map(|t| t.id)
        .collect()
}

/// The pages a text can be put on: drawn, not locked, and not the one it is on.
pub fn pages_for(project: &Project, sources: &[TextId]) -> Vec<PageId> {
    let on: BTreeSet<PageId> = sources
        .iter()
        .filter_map(|t| project.text(*t).map(|t| t.page))
        .collect();
    project
        .pages_in_order()
        .into_iter()
        .filter(|p| !matches!(p.kind, PageKind::Generated { .. }))
        .filter(|p| p.locked.is_none() && !on.contains(&p.id))
        .map(|p| p.id)
        .collect()
}

/// Makes `pages` the pages that have a copy of each of `sources`: copies are renewed, added and
/// taken away. The copies on locked pages stay as they are. Returns how many copies there are now
/// on `pages`.
pub fn repeat(tx: &mut Tx<'_>, sources: &[TextId], pages: &BTreeSet<PageId>) -> Result<usize> {
    let mut made = 0;
    for &source in sources {
        let project = tx.project();
        let Some(text) = project.text(source).cloned() else {
            continue;
        };
        let free: BTreeSet<PageId> = pages_for(project, &[source]).into_iter().collect();
        let old: Vec<TextId> = copies_of(project, source)
            .into_iter()
            .filter(|t| project.text(*t).is_some_and(|t| free.contains(&t.page)))
            .collect();
        for copy in old {
            tx.remove(copy)?;
        }
        for &page in pages.intersection(&free) {
            let copy = tx.add_text(page, text.content.clone(), text.placement, None)?;
            tx.update::<Text>(copy, |t| {
                let id = t.id;
                *t = Text {
                    id,
                    page,
                    ..text.clone()
                };
                let from = Value::Text(source.raw().to_string());
                t.properties.insert(REPEAT_KEY.into(), from);
            })?;
            made += 1;
        }
    }
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{Document, Page, Point, TextContent, TextPlacement};

    fn words(text: &str) -> TextContent {
        TextContent::Literal { text: text.into() }
    }

    fn note_on_first_of_four() -> (Document, Vec<PageId>, TextId) {
        let mut doc = Document::new(Project::new("T"));
        let ((pages, note), _) = doc
            .transact("pages", |tx| {
                let pages = ["1", "2", "3", "4"]
                    .into_iter()
                    .map(|n| tx.add_page(n))
                    .collect::<Result<Vec<_>>>()?;
                let place = TextPlacement {
                    offset: Point::new(30.0, 250.0),
                    ..Default::default()
                };
                let note = tx.add_text(pages[0], words("All wires 1.5"), place, None)?;
                tx.update::<Page>(pages[3], |p| p.locked = Some("A".into()))?;
                Ok((pages, note))
            })
            .unwrap();
        (doc, pages, note)
    }

    #[test]
    fn a_note_is_put_on_pages_renewed_and_taken_off() {
        let (mut doc, pages, note) = note_on_first_of_four();
        assert_eq!(pages_for(doc.project(), &[note]), pages[1..3]);
        let both: BTreeSet<PageId> = pages.iter().copied().collect();
        let (n, _) = doc
            .transact("repeat", |tx| repeat(tx, &[note], &both))
            .unwrap();
        assert_eq!(n, 2, "not on its own page and not on the locked one");
        let copy = copies_of(doc.project(), note)[0];
        let text = doc.project().text(copy).unwrap();
        assert_eq!(text.placement.offset, Point::new(30.0, 250.0));
        assert_eq!(repeatable(doc.project(), &[copy.into()]), [note]);

        doc.transact("other words", |tx| {
            tx.update::<Text>(note, |t| t.content = words("All wires 2.5"))
        })
        .unwrap();
        let one: BTreeSet<PageId> = [pages[2]].into();
        doc.transact("repeat", |tx| repeat(tx, &[note], &one))
            .unwrap();
        let p = doc.project();
        let left = copies_of(p, note);
        assert_eq!(left.len(), 1);
        let text = p.text(left[0]).unwrap();
        assert_eq!(
            (text.page, &text.content),
            (pages[2], &words("All wires 2.5"))
        );
        doc.transact("off", |tx| repeat(tx, &[note], &BTreeSet::new()))
            .unwrap();
        assert!(copies_of(doc.project(), note).is_empty());
    }
}
