//! Pages of another project, put into this one (`file.import_pages`).
//!
//! All chosen pages are taken as one clip, so a contactor with its coil on one page and its
//! contacts on another stays one device. Tags and page numbers are kept where they are free here
//! and get the next free number where they are not. Interruption points are joined by name in the
//! whole project; a name that is already in use here is changed, so that no circuit gets connected
//! by accident ([`Options::join_links`] keeps the names instead). Potentials are joined by name:
//! the 24 V of the other project is the 24 V of this one.
//!
//! What does not come along: cables, the cabinet, and wire numbers (they are numbered again).

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    AnyId, Command, DeviceTag, ModelError, PageId, PageKind, Point, Project, Result, SymbolRole, Tx,
};

use crate::clipboard::{Clip, paste_on};
use crate::duplicate::TagMode;

/// How the pages are taken over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    /// Interruption points keep a name that is in use here, and are connected to those.
    pub join_links: bool,
}

/// What came in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inserted {
    /// The new pages, in the order they were asked for.
    pub pages: Vec<PageId>,
    /// Devices that got another tag: the old one and the new one.
    pub renamed: Vec<(DeviceTag, DeviceTag)>,
    /// Pages that got another name.
    pub pages_renamed: Vec<(String, String)>,
    /// Interruption points that got another name.
    pub links_renamed: Vec<(String, String)>,
    /// How many devices came along.
    pub devices: usize,
}

/// The pages that can be taken over: the drawn ones. Generated pages are made here again.
pub fn offered(from: &Project) -> Vec<PageId> {
    from.pages_in_order()
        .into_iter()
        .filter(|p| !matches!(p.kind, PageKind::Generated { .. }))
        .map(|p| p.id)
        .collect()
}

/// A project of its own with only `pages` of `from`: a page kept as a template.
pub fn extract(from: &Project, name: &str, pages: &[PageId]) -> Result<Project> {
    let mut doc = novo_core::Document::new(Project::new(name));
    let options = Options { join_links: true };
    doc.transact("Template", |tx| insert_pages(tx, from, pages, options))?;
    Ok(doc.project().clone())
}

fn links(project: &Project) -> BTreeSet<String> {
    project
        .symbols()
        .filter_map(|s| match &s.role {
            SymbolRole::Interruption { name } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

/// `name` with the lowest number behind it that nobody uses.
fn free_link(name: &str, used: &BTreeSet<String>) -> String {
    (2..)
        .map(|n| format!("{name}-{n}"))
        .find(|n| !used.contains(n))
        .unwrap_or_default()
}

/// Puts `pages` of `from` into the project of `tx`.
pub fn insert_pages(
    tx: &mut Tx<'_>,
    from: &Project,
    pages: &[PageId],
    options: Options,
) -> Result<Inserted> {
    let mut out = Inserted::default();
    let mut to: BTreeMap<PageId, PageId> = BTreeMap::new();
    let mut items: Vec<AnyId> = Vec::new();
    for &id in pages {
        let page = from.page(id).ok_or(ModelError::NotFound(id.into()))?;
        let taken = tx
            .project()
            .pages()
            .any(|p| p.name == page.name && p.structure.same_structure(&page.structure));
        let name = if taken {
            let name = tx.project().next_page_name(&page.structure);
            out.pages_renamed.push((page.name.clone(), name.clone()));
            name
        } else {
            page.name.clone()
        };
        let made = tx.execute(Command::AddPage {
            name,
            title: page.title.clone(),
            kind: page.kind.clone(),
            format: page.format,
            structure: page.structure.clone(),
        })?;
        let new = made
            .iter()
            .find_map(|id| match id {
                AnyId::Page(p) => Some(*p),
                _ => None,
            })
            .ok_or(ModelError::NotFound(id.into()))?;
        let properties = page.properties.clone();
        tx.update::<novo_core::Page>(new, |p| p.properties = properties)?;
        to.insert(id, new);
        out.pages.push(new);
        let on = from.page_contents(id);
        items.extend(on.symbols.iter().map(|&s| AnyId::from(s)));
        items.extend(on.junctions.iter().map(|&j| AnyId::from(j)));
        items.extend(on.wires.iter().map(|&w| AnyId::from(w)));
        items.extend(on.texts.iter().map(|&t| AnyId::from(t)));
    }
    let Some(mut clip) = Clip::capture(from, &items, "another project", false) else {
        return Ok(out);
    };

    if !options.join_links {
        let here = links(tx.project());
        let mut used: BTreeSet<String> = here.union(&links(from)).cloned().collect();
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        for s in &mut clip.symbols {
            let SymbolRole::Interruption { name } = &mut s.role else {
                continue;
            };
            if !here.contains(name) {
                continue;
            }
            let new = names.entry(name.clone()).or_insert_with(|| {
                let new = free_link(name, &used);
                used.insert(new.clone());
                new
            });
            *name = new.clone();
        }
        out.links_renamed = names.into_iter().collect();
    }

    let pasted = paste_on(
        tx,
        &clip,
        &|page| to.get(&page).copied().unwrap_or(page),
        None,
        Point::ZERO,
        TagMode::KeepIfFree,
        "this project",
    )?;
    out.renamed = pasted.renamed;
    out.devices = clip.devices.len();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{Document, Page, Placement};

    /// Two pages: the coil of -K1 and a link on the first, a contact of -K1 on the second.
    fn project() -> (Document, Vec<PageId>) {
        let mut doc = Document::new(Project::new("P"));
        let (pages, _) = doc
            .transact("draw", |tx| {
                let mut pages = Vec::new();
                for name in ["1", "2"] {
                    let page = tx.add_page(name)?;
                    tx.update::<Page>(page, |p| p.title = format!("Sheet {name}"))?;
                    pages.push(page);
                }
                let device = tx.add_device(DeviceTag::parse("-K1").unwrap(), "Relay")?;
                let at = |y| Placement::at(Point::new(40.0, y));
                let role = |main| SymbolRole::Device { device, main };
                tx.place_symbol(pages[0], "iec/coils/relay", at(40.0), vec![], role(true))?;
                tx.place_symbol(pages[1], "iec/contacts/no", at(40.0), vec![], role(false))?;
                let link = SymbolRole::Interruption { name: "Run".into() };
                let key = "iec/connectivity/interruption_point";
                tx.place_symbol(pages[0], key, at(80.0), vec![], link)?;
                Ok(pages)
            })
            .unwrap();
        (doc, pages)
    }

    #[test]
    fn a_device_on_two_pages_comes_in_as_one_device() {
        let (from, pages) = project();
        let mut doc = Document::new(Project::new("Empty"));
        let (done, _) = doc
            .transact("Insert pages", |tx| {
                insert_pages(tx, from.project(), &pages, Options::default())
            })
            .unwrap();
        let p = doc.project();
        assert_eq!(done.pages.len(), 2);
        assert_eq!(p.devices().count(), 1);
        assert!(done.renamed.is_empty() && done.pages_renamed.is_empty());
        assert!(done.links_renamed.is_empty());
        assert_eq!(p.page_contents(done.pages[0]).symbols.len(), 2);
        assert_eq!(p.page_contents(done.pages[1]).symbols.len(), 1);
        assert_eq!(p.page(done.pages[1]).unwrap().title, "Sheet 2");
    }

    #[test]
    fn what_is_in_use_here_gets_a_free_name_and_nothing_is_joined() {
        let (from, pages) = project();
        let (mut doc, _) = project();
        let before = doc.project().clone();
        let (done, _) = doc
            .transact("Insert pages", |tx| {
                insert_pages(tx, from.project(), &pages, Options::default())
            })
            .unwrap();
        let tags: BTreeSet<String> = doc.project().devices().map(|d| d.tag.to_string()).collect();
        assert_eq!(tags.len(), 2, "{tags:?}");
        assert_eq!(done.renamed.len(), 1);
        assert_eq!(
            done.pages_renamed,
            [("1".into(), "3".into()), ("2".into(), "4".into())]
        );
        assert_eq!(done.links_renamed, [("Run".into(), "Run-2".into())]);
        doc.undo().unwrap();
        assert_eq!(doc.project().symbols().count(), before.symbols().count());

        // Asked for, the links of the two projects are connected.
        let (done, _) = doc
            .transact("Insert pages", |tx| {
                insert_pages(tx, from.project(), &pages, Options { join_links: true })
            })
            .unwrap();
        assert!(done.links_renamed.is_empty());
        assert_eq!(links(doc.project()).len(), 1);
    }
}
