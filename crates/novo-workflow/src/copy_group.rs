//! Copy a group of pages: the drawn pages of one function or location once more under another
//! name, such as `=A2` after `=A1` for a second, equal machine. The devices keep their numbers and
//! get the new name in front (`=A1-K1` becomes `=A2-K1`), links between the pages stay inside the
//! copy, and the whole copy is one undo step.

use novo_core::{DeviceTag, Document, ModelError, PageId, PageKind, Project, Result, Tx};

use crate::insert_pages::{Inserted, Options, insert_pages};

/// The drawn pages of one structure, in reading order.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub structure: DeviceTag,
    pub pages: Vec<PageId>,
}

/// Every structure that has drawn pages, in the order of the pages. Pages without a structure are
/// no group: nothing could keep a copy of them apart.
pub fn groups(project: &Project) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for page in project.pages_in_order() {
        if matches!(page.kind, PageKind::Generated { .. }) || page.structure.is_empty() {
            continue;
        }
        // A function is one machine, wherever its parts stand: its pages are copied together.
        let mut structure = page.structure.clone();
        if !structure.function.is_empty() {
            structure.location.clear();
        }
        match out.iter_mut().find(|g| g.structure == structure) {
            Some(g) => g.pages.push(page.id),
            None => out.push(Group {
                structure,
                pages: vec![page.id],
            }),
        }
    }
    out
}

/// `A1` gives `A2`, `A09` gives `A10`, `Pump` gives `Pump2`.
fn next(name: &str) -> String {
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &name[stem.len()..];
    match digits.parse::<u64>() {
        Ok(n) => format!("{stem}{:0width$}", n + 1, width = digits.len()),
        Err(_) => format!("{name}2"),
    }
}

/// Whether a page or a device of the project is named with this function (or, without one, with
/// this location).
fn in_use(project: &Project, structure: &DeviceTag) -> bool {
    let same = |t: &DeviceTag| match structure.function.is_empty() {
        true => t.location == structure.location && t.function.is_empty(),
        false => t.function == structure.function,
    };
    project.pages().any(|p| same(&p.structure)) || project.devices().any(|d| same(&d.tag))
}

/// The first free name after `from`: the function counts on, or the location where there is no
/// function.
pub fn free_name(project: &Project, from: &DeviceTag) -> DeviceTag {
    let mut to = from.clone();
    loop {
        let level = match to.function.is_empty() {
            true => to.location.last_mut(),
            false => to.function.last_mut(),
        };
        let Some(level) = level else {
            return to;
        };
        *level = next(level);
        if !in_use(project, &to) {
            return to;
        }
    }
}

fn refused(reason: String) -> ModelError {
    ModelError::Refused {
        what: "Copy a group of pages".into(),
        reason,
    }
}

/// Why the group cannot be copied to `to`, if so.
pub fn problem(project: &Project, from: &DeviceTag, to: &DeviceTag) -> Option<String> {
    if to.is_empty() || !to.product.is_empty() {
        return Some("write a function or a location, such as =A2 or +CAB2".into());
    }
    if from.function.is_empty() != to.function.is_empty() {
        return Some(format!("{from} is not the same kind of name as {to}"));
    }
    in_use(project, to).then(|| format!("{to} is in use already"))
}

/// Draws the pages of `group` once more as `to`.
pub fn copy_group(
    tx: &mut Tx<'_>,
    group: &Group,
    to: &DeviceTag,
    options: Options,
) -> Result<Inserted> {
    let from = &group.structure;
    if let Some(reason) = problem(tx.project(), from, to) {
        return Err(refused(reason));
    }
    // The pages as they would be in a project where the group has the new name; from there they
    // come in the way pages of another project do.
    let renamed = |tag: &DeviceTag| -> Option<DeviceTag> {
        let mut new = tag.clone();
        if !from.function.is_empty() {
            if tag.function != from.function {
                return None;
            }
            new.function.clone_from(&to.function);
            if tag.location == from.location {
                new.location.clone_from(&to.location);
            }
        } else {
            if tag.location != from.location || !tag.function.is_empty() {
                return None;
            }
            new.location.clone_from(&to.location);
        }
        Some(new)
    };
    let mut other = Document::new(tx.project().clone());
    other.transact("rename", |tx| {
        let devices: Vec<_> = tx
            .project()
            .devices()
            .filter_map(|d| Some((d.id, renamed(&d.tag)?)))
            .collect();
        for (device, tag) in devices {
            tx.set_tag(device, tag)?;
        }
        for &page in &group.pages {
            let Some(tag) = tx.project().page(page).and_then(|p| renamed(&p.structure)) else {
                continue;
            };
            tx.update::<novo_core::Page>(page, |p| p.structure = tag)?;
        }
        Ok(())
    })?;
    insert_pages(tx, other.project(), &group.pages, options)
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{Placement, Point, SymbolRole};
    use std::collections::BTreeSet;

    fn tag(t: &str) -> DeviceTag {
        DeviceTag::parse(t).unwrap()
    }

    /// Two pages of `=A1` with the coil and a contact of `=A1-K1`, and a link to a page of `=B`.
    fn project() -> Document {
        let mut doc = Document::new(Project::new("P"));
        doc.transact("draw", |tx| {
            let device = tx.add_device(tag("=A1-K1"), "Relay")?;
            let at = |y| Placement::at(Point::new(40.0, y));
            for (name, structure, key, main) in [
                ("1", "=A1", "iec/coils/relay", true),
                ("2", "=A1", "iec/contacts/no", false),
            ] {
                let page = tx.add_page(name)?;
                tx.update::<novo_core::Page>(page, |p| p.structure = tag(structure))?;
                let role = SymbolRole::Device { device, main };
                tx.place_symbol(page, key, at(40.0), vec![], role)?;
            }
            let other = tx.add_page("3")?;
            tx.update::<novo_core::Page>(other, |p| p.structure = tag("=B"))?;
            Ok(())
        })
        .unwrap();
        doc
    }

    #[test]
    fn a_second_machine_has_the_same_numbers_under_its_own_name() {
        let mut doc = project();
        let all = groups(doc.project());
        assert_eq!(all.len(), 2);
        let to = free_name(doc.project(), &all[0].structure);
        assert_eq!(to, tag("=A2"));
        let (done, _) = doc
            .transact("copy", |tx| {
                copy_group(tx, &all[0], &to, Options::default())
            })
            .unwrap();
        assert_eq!((done.pages.len(), done.devices), (2, 1));
        assert!(done.renamed.is_empty() && done.pages_renamed.is_empty());
        let p = doc.project();
        let tags: BTreeSet<String> = p.devices().map(|d| d.tag.to_string()).collect();
        let want = ["=A1-K1", "=A2-K1"].map(String::from);
        assert_eq!(tags, BTreeSet::from(want));
        let names: Vec<String> = groups(p)[1]
            .pages
            .iter()
            .map(|id| p.page(*id).unwrap().name.clone())
            .collect();
        assert_eq!(names, ["1", "2"], "the pages keep their numbers");
        assert_eq!(free_name(p, &tag("=A1")), tag("=A3"));
    }

    #[test]
    fn a_name_in_use_is_refused() {
        let mut doc = project();
        let group = groups(doc.project()).remove(0);
        let e = doc
            .transact("copy", |tx| {
                copy_group(tx, &group, &tag("=B"), Options::default())
            })
            .unwrap_err();
        assert!(e.to_string().contains("=B is in use already"), "{e}");
        assert_eq!(next("A09"), "A10");
        assert_eq!(next("Pump"), "Pump2");
        assert!(problem(doc.project(), &tag("=A1"), &tag("-K1")).is_some());
    }

    #[test]
    fn a_machine_in_two_places_is_copied_as_one() {
        let mut doc = project();
        let second = doc.project().pages_in_order()[1].id;
        doc.transact("move", |tx| {
            tx.update::<novo_core::Page>(second, |p| p.structure = tag("=A1+FLD"))
        })
        .unwrap();
        let group = groups(doc.project()).remove(0);
        assert_eq!(group.pages.len(), 2);
        doc.transact("copy", |tx| {
            copy_group(tx, &group, &tag("=A2"), Options::default())
        })
        .unwrap();
        let p = doc.project();
        let tags: BTreeSet<String> = p.devices().map(|d| d.tag.to_string()).collect();
        assert_eq!(tags, BTreeSet::from(["=A1-K1", "=A2-K1"].map(String::from)));
        assert!(p.pages().any(|page| page.structure == tag("=A2+FLD")));
    }
}
