//! Every page of a project as a row, to change numbers, titles and paper of many pages at once.
//!
//! The rows are a copy: nothing in the project changes until [`apply`] writes the difference, in
//! one step. A page keeps its place, its drawing and its id, so cross references follow by
//! themselves.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{Page, PageFormat, PageId, PageKind, Project, Result, Tx};

/// One page as the table shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub page: PageId,
    /// The group and panel it is filed under (`=A1+CAB`), empty for none.
    pub place: String,
    pub name: String,
    pub title: String,
    pub format: PageFormat,
    /// Why the page cannot be changed here: made by the program, or locked with a revision.
    pub fixed: Option<String>,
}

/// The pages of `project` in reading order.
pub fn rows(project: &Project) -> Vec<Row> {
    project
        .pages_in_order()
        .into_iter()
        .map(|p| Row {
            page: p.id,
            place: p.structure.to_string(),
            name: p.name.clone(),
            title: p.title.clone(),
            format: p.format,
            fixed: match (&p.kind, &p.locked) {
                (PageKind::Generated { .. }, _) => Some("made by the program".to_owned()),
                (_, Some(revision)) => Some(format!("locked with revision {revision}")),
                _ => None,
            },
        })
        .collect()
}

/// How a run of pages is numbered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Numbering {
    /// Written before every number (`A` for `A1`, `A2`).
    pub before: String,
    pub first: u32,
    pub step: u32,
    /// The least number of digits: 2 writes `01`.
    pub digits: usize,
    /// Starts again at `first` in every group and panel.
    pub per_place: bool,
}

impl Default for Numbering {
    fn default() -> Self {
        Numbering {
            before: String::new(),
            first: 1,
            step: 1,
            digits: 1,
            per_place: true,
        }
    }
}

/// Numbers the rows in `wanted`, in the order of the table. A fixed row keeps its number.
pub fn number(rows: &mut [Row], wanted: &BTreeSet<PageId>, how: &Numbering) {
    let mut next: BTreeMap<String, u32> = BTreeMap::new();
    for row in rows {
        if row.fixed.is_some() || !wanted.contains(&row.page) {
            continue;
        }
        let place = if how.per_place {
            row.place.as_str()
        } else {
            ""
        };
        let at = next.entry(place.to_owned()).or_insert(how.first);
        row.name = format!("{}{:0width$}", how.before, at, width = how.digits.min(6));
        *at = at.saturating_add(how.step.max(1));
    }
}

/// What is wrong with a row as it stands, by page: no number, or a number that another page of the
/// same group and panel has.
pub fn problems(rows: &[Row]) -> BTreeMap<PageId, String> {
    let mut seen: BTreeMap<(&str, &str), Vec<&Row>> = BTreeMap::new();
    let mut out = BTreeMap::new();
    for row in rows {
        let name = row.name.trim();
        if name.is_empty() {
            out.insert(row.page, "A page needs a number".to_owned());
        } else {
            seen.entry((row.place.as_str(), name))
                .or_default()
                .push(row);
        }
    }
    for ((_, name), same) in seen {
        // Only what can be changed is pointed at, unless none of them can.
        if same.len() > 1 {
            for row in same.iter().filter(|r| r.fixed.is_none()) {
                out.insert(row.page, format!("Another page here has the number {name}"));
            }
        }
    }
    out
}

/// The rows that differ from the project.
pub fn changed<'a>(project: &Project, rows: &'a [Row]) -> Vec<&'a Row> {
    rows.iter()
        .filter(|r| {
            r.fixed.is_none()
                && project.page(r.page).is_some_and(|p| {
                    p.name != r.name.trim() || p.title != r.title.trim() || p.format != r.format
                })
        })
        .collect()
}

/// Writes the difference and returns how many pages changed.
pub fn apply(tx: &mut Tx<'_>, rows: &[Row]) -> Result<usize> {
    let changed: Vec<Row> = changed(tx.project(), rows).into_iter().cloned().collect();
    for row in &changed {
        tx.update::<Page>(row.page, |p| {
            p.name = row.name.trim().to_owned();
            p.title = row.title.trim().to_owned();
            p.format = row.format;
        })?;
    }
    Ok(changed.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{DeviceTag, Document};

    /// Three pages in `=A1`, two in `=A2`, the last of them locked.
    fn project() -> Document {
        let mut doc = Document::new(Project::new("T"));
        doc.transact("pages", |tx| {
            for (place, names) in [("=A1", &["1", "5", "7"][..]), ("=A2", &["1", "2"])] {
                for name in names {
                    let page = tx.add_page(*name)?;
                    let structure: DeviceTag = place.parse().unwrap();
                    tx.update::<Page>(page, |p| p.structure = structure)?;
                }
            }
            Ok(())
        })
        .unwrap();
        let last = doc.project().pages_in_order()[4].id;
        doc.transact("lock", |tx| tx.lock_page(last, "A")).unwrap();
        doc
    }

    fn names(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|r| r.name.as_str()).collect()
    }

    #[test]
    fn pages_are_numbered_per_group_and_a_locked_page_keeps_its_number() {
        let doc = project();
        let mut table = rows(doc.project());
        assert_eq!(names(&table), ["1", "5", "7", "1", "2"]);
        let all: BTreeSet<PageId> = table.iter().map(|r| r.page).collect();
        let mut how = Numbering {
            first: 10,
            step: 10,
            ..Default::default()
        };
        number(&mut table, &all, &how);
        assert_eq!(names(&table), ["10", "20", "30", "10", "2"]);
        how = Numbering {
            before: "P".into(),
            digits: 2,
            per_place: false,
            ..Default::default()
        };
        number(&mut table, &all, &how);
        assert_eq!(names(&table), ["P01", "P02", "P03", "P04", "2"]);
    }

    #[test]
    fn a_number_twice_in_one_group_is_a_problem_and_not_across_groups() {
        let doc = project();
        let mut table = rows(doc.project());
        assert!(problems(&table).is_empty(), "1 is in both groups");
        table[1].name = "1".into();
        table[3].name = " ".into();
        let found = problems(&table);
        let bad: Vec<PageId> = [0, 1, 3].map(|i| table[i].page).into();
        assert_eq!(found.keys().copied().collect::<Vec<_>>(), bad);
    }

    #[test]
    fn only_what_changed_is_written_in_one_step() {
        let mut doc = project();
        let mut table = rows(doc.project());
        table[0].title = "Supply ".into();
        table[2].name = "6".into();
        let (n, _) = doc.transact("table", |tx| apply(tx, &table)).unwrap();
        assert_eq!(n, 2);
        let now = rows(doc.project());
        assert_eq!(now[0].title, "Supply");
        assert_eq!(names(&now), ["1", "5", "6", "1", "2"]);
        assert!(changed(doc.project(), &now).is_empty());
        doc.undo().unwrap();
        assert_eq!(names(&rows(doc.project())), ["1", "5", "7", "1", "2"]);
    }
}
