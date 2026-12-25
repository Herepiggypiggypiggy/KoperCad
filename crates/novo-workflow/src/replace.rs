//! Find and replace across the project: page names and titles, device descriptions and the
//! free texts on pages. Tags, wire numbers and terminal names are not touched: they have
//! their own renumbering tools.

use novo_core::{AnyId, Command, PageId, Project, Record, Result, TextContent, TextId, Tx};

/// Where a found text lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    PageName,
    PageTitle,
    DeviceDescription,
    Text,
}

impl Field {
    pub fn label(self) -> &'static str {
        match self {
            Field::PageName => "Page name",
            Field::PageTitle => "Page title",
            Field::DeviceDescription => "Description",
            Field::Text => "Text",
        }
    }
}

/// One text that would change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub field: Field,
    pub id: AnyId,
    /// The page to open for it, when it is on one.
    pub page: Option<PageId>,
    /// Which object it is (`-K1`, the page's name).
    pub what: String,
    pub before: String,
    pub after: String,
}

/// `text` with every occurrence of `find` replaced by `with`, or `None` when there is none.
pub fn replaced(text: &str, find: &str, with: &str, match_case: bool) -> Option<String> {
    if find.is_empty() {
        return None;
    }
    let same = |a: char, b: char| a == b || (!match_case && a.to_lowercase().eq(b.to_lowercase()));
    let wanted: Vec<char> = find.chars().collect();
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut found = false;
    let mut i = 0;
    while i < chars.len() {
        let here = chars.get(i..i + wanted.len());
        if here.is_some_and(|h| h.iter().zip(&wanted).all(|(a, b)| same(*a, *b))) {
            out.push_str(with);
            i += wanted.len();
            found = true;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    (found && out != text).then_some(out)
}

/// Everything that would change, pages first in reading order, then devices, then texts.
pub fn plan(project: &Project, find: &str, with: &str, match_case: bool) -> Vec<Hit> {
    let mut hits = Vec::new();
    let change = |text: &str| replaced(text, find, with, match_case);
    for page in project.pages_in_order() {
        let fields = [
            (Field::PageName, &page.name),
            (Field::PageTitle, &page.title),
        ];
        for (field, before) in fields {
            let Some(after) = change(before) else {
                continue;
            };
            // A page cannot be left without a name.
            if field == Field::PageName && after.trim().is_empty() {
                continue;
            }
            hits.push(Hit {
                field,
                id: page.id.into(),
                page: Some(page.id),
                what: page.name.clone(),
                before: before.clone(),
                after,
            });
        }
    }
    let mut devices: Vec<_> = project.devices().collect();
    devices.sort_by_key(|d| (d.tag.to_string(), d.id));
    for device in devices {
        if let Some(after) = change(&device.description) {
            hits.push(Hit {
                field: Field::DeviceDescription,
                id: device.id.into(),
                page: None,
                what: device.tag.to_string(),
                before: device.description.clone(),
                after,
            });
        }
    }
    let mut texts: Vec<_> = project.texts().collect();
    texts.sort_by_key(|t| t.id);
    for text in texts {
        let TextContent::Literal { text: before } = &text.content else {
            continue;
        };
        if let Some(after) = change(before) {
            hits.push(Hit {
                field: Field::Text,
                id: text.id.into(),
                page: Some(text.page),
                what: project
                    .page(text.page)
                    .map(|p| p.name.clone())
                    .unwrap_or_default(),
                before: before.clone(),
                after,
            });
        }
    }
    hits
}

/// Writes the chosen hits. Page names go first, so a title change keeps the new name.
pub fn apply(tx: &mut Tx<'_>, hits: &[Hit]) -> Result<()> {
    for hit in hits {
        match (hit.field, hit.id) {
            (Field::PageName, AnyId::Page(page)) => {
                tx.execute(Command::RenamePage {
                    page,
                    name: hit.after.clone(),
                })?;
            }
            (Field::PageTitle, AnyId::Page(page)) => {
                if let Some(mut record) = tx.project().page(page).cloned() {
                    record.title.clone_from(&hit.after);
                    tx.replace(Record::Page(record))?;
                }
            }
            (Field::DeviceDescription, AnyId::Device(device)) => {
                if let Some(mut record) = tx.project().device(device).cloned() {
                    record.description.clone_from(&hit.after);
                    tx.replace(Record::Device(record))?;
                }
            }
            (Field::Text, AnyId::Text(text)) => set(tx, text, &hit.after)?,
            _ => {}
        }
    }
    Ok(())
}

fn set(tx: &mut Tx<'_>, text: TextId, after: &str) -> Result<()> {
    tx.execute(Command::SetText {
        text,
        content: Some(TextContent::Literal {
            text: after.to_owned(),
        }),
        height_mm: None,
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::replaced;

    #[test]
    fn replacing_ignores_case_unless_asked() {
        let r = |t, f, w, c| replaced(t, f, w, c);
        assert_eq!(
            r("Pump pump PUMP", "pump", "fan", false).as_deref(),
            Some("fan fan fan")
        );
        assert_eq!(
            r("Pump pump", "pump", "fan", true).as_deref(),
            Some("Pump fan")
        );
        assert_eq!(r("Motor", "pump", "fan", false), None);
        assert_eq!(r("Motor", "", "fan", false), None);
        assert_eq!(r("Motor", "Motor", "Motor", false), None);
        assert_eq!(
            r("Ölpumpe", "öl", "Wasser", false).as_deref(),
            Some("Wasserpumpe")
        );
    }
}
