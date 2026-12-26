//! Device tags and connection numbers given without asking (DESIGN.md §2
//! and §7: numbering is a rule, applied on placement).

use novo_core::{DeviceId, DeviceTag, PageId, Point, Project, SymbolRole};

/// The function and location aspects of new devices on a page: the page's
/// structure ([`novo_core::Page::structure`], such as `=A1+CAB1`), or none.
pub fn page_structure(project: &Project, page: PageId) -> DeviceTag {
    project
        .page(page)
        .map(|p| {
            let mut t = p.structure.clone();
            t.product.clear();
            t
        })
        .unwrap_or_default()
}

/// A tag typed without function or location (`-K1`) completed with the
/// page's structure (`=A1+CAB1-K1`); typed aspects are kept.
pub fn complete_tag(project: &Project, page: PageId, tag: &DeviceTag) -> DeviceTag {
    let structure = page_structure(project, page);
    let mut tag = tag.clone();
    if tag.function.is_empty() {
        tag.function = structure.function;
    }
    if tag.location.is_empty() {
        tag.location = structure.location;
    }
    tag
}

/// How new devices are numbered: a project rule (DESIGN.md §7), so other
/// schemes such as page based `-K301` (§6) are added here without touching
/// placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Numbering {
    /// `-K1`, `-K2`, ... per letter code within the page's structure.
    #[default]
    PerLetter,
}

/// The tag a new device with `letter` gets on `page` under `scheme`.
pub fn new_device_tag(
    project: &Project,
    page: PageId,
    letter: &str,
    scheme: Numbering,
) -> DeviceTag {
    match scheme {
        Numbering::PerLetter => next_device_tag(project, page, letter),
    }
}

/// How close (mm) a device of the same letter must be for a new one to join its location.
const NEIGHBOUR_MM: f64 = 48.0;

/// The tag for a device placed at `at`: the page's structure, except that next to a device of
/// the same letter in another location (push buttons at an operator station on a cabinet page)
/// the new one takes that location.
pub fn new_device_tag_at(
    project: &Project,
    page: PageId,
    letter: &str,
    at: Point,
    scheme: Numbering,
) -> DeviceTag {
    let nearest = project
        .symbols()
        .filter(|s| s.page == page)
        .filter_map(|s| match s.role {
            SymbolRole::Device { device, main: true } => Some((s.placement.origin, device)),
            _ => None,
        })
        .filter_map(|(o, device)| {
            let tag = &project.device(device)?.tag;
            let distance = (o.x - at.x).hypot(o.y - at.y);
            (tag.letter_code() == letter && distance <= NEIGHBOUR_MM).then_some((distance, tag))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let mut tag = new_device_tag(project, page, letter, scheme);
    if let Some((_, near)) = nearest
        && near.location != tag.location
    {
        let mut structure = page_structure(project, page);
        structure.location.clone_from(&near.location);
        let number = project.next_tag_number(&structure, letter);
        tag = structure;
        tag.product.push(format!("{letter}{number}"));
    }
    tag
}

/// The next free tag for a letter code on a page: `-K3` when `-K1` and `-K2`
/// exist in the page's structure.
pub fn next_device_tag(project: &Project, page: PageId, letter: &str) -> DeviceTag {
    let structure = page_structure(project, page);
    let number = project.next_tag_number(&structure, letter);
    let mut tag = structure;
    tag.product.push(format!("{letter}{number}"));
    tag
}

/// Function digit of an EN 50005 auxiliary contact designation: `13` and
/// `14` are the make contact of the first contact position, `21`/`22` the
/// break contact of the second.
fn split_contact(name: &str) -> Option<(u32, char)> {
    let mut chars = name.chars();
    let last = chars.next_back()?;
    let seq: u32 = chars.as_str().parse().ok()?;
    ('1'..='9').contains(&last).then_some((seq, last))
}

/// Connection names for a new auxiliary contact of `device`: the symbol's
/// default names (`13`, `14`) moved to the next free contact position
/// (`23`, `24`, then `33`, `34`) per EN 50005. `None` when the names are not
/// auxiliary contact numbers (main contacts `1`..`6`, overload `95`/`96`),
/// which are kept as drawn.
pub fn child_pin_names(
    project: &Project,
    device: DeviceId,
    defaults: &[&str],
) -> Option<Vec<String>> {
    let parsed: Vec<(u32, char)> = defaults
        .iter()
        .map(|n| split_contact(n))
        .collect::<Option<_>>()?;
    // Only one-digit positions with function digits 1 to 4 renumber.
    if parsed
        .iter()
        .any(|&(seq, f)| !(1..=9).contains(&seq) || !('1'..='4').contains(&f))
    {
        return None;
    }
    let used: std::collections::BTreeSet<u32> = project
        .symbols_of_device(device)
        .iter()
        .flat_map(|s| s.pins.iter())
        .filter_map(|p| split_contact(&p.name))
        .filter(|&(_, f)| ('1'..='4').contains(&f))
        .map(|(seq, _)| seq)
        .collect();
    let seq = (1..).find(|s| !used.contains(s))?;
    Some(parsed.iter().map(|&(_, f)| format!("{seq}{f}")).collect())
}

/// The longest device tag, in characters, that is taken.
pub const MAX_TAG_CHARS: usize = 60;

/// Parses what the user typed as a new tag for a device. Aspects that are
/// not typed are kept from the old tag, so typing `-K5` (or just `K5`) on
/// `=A1+CAB1-K1` gives `=A1+CAB1-K5`.
pub fn parse_tag_input(input: &str, old: &DeviceTag) -> Result<DeviceTag, String> {
    let text = input.trim();
    if text.is_empty() {
        return Err("A tag cannot be empty".into());
    }
    let text = if text.starts_with(['-', '=', '+']) {
        text.to_owned()
    } else {
        format!("-{text}")
    };
    let typed = DeviceTag::parse(&text).map_err(|e| e.to_string())?;
    let mut tag = old.clone();
    if !typed.function.is_empty() {
        tag.function = typed.function;
    }
    if !typed.location.is_empty() {
        tag.location = typed.location;
    }
    if !typed.product.is_empty() {
        tag.product = typed.product;
    }
    tag.validate().map_err(|e| e.to_string())?;
    // A tag that long cannot be drawn beside its symbol; the label would
    // be dropped without a word.
    let len = tag.to_string().chars().count();
    if len > MAX_TAG_CHARS {
        return Err(format!(
            "A tag can have at most {MAX_TAG_CHARS} characters ({len} typed): shorten the name or drop the function and location parts"
        ));
    }
    Ok(tag)
}

/// Why a tag cannot be given to `device`, if it cannot: it is already used
/// by another device or a cable.
pub fn tag_conflict(project: &Project, device: DeviceId, tag: &DeviceTag) -> Option<String> {
    if project.devices_by_tag(tag).iter().any(|&d| d != device) {
        return Some(format!("{tag} is already used by another device"));
    }
    if project.cables().any(|c| c.tag == *tag) {
        return Some(format!("{tag} is already used by a cable"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_product_keeps_structure() {
        let old = DeviceTag::parse("=A1+CAB1-K1").unwrap();
        assert_eq!(
            parse_tag_input("-K5", &old).unwrap().to_string(),
            "=A1+CAB1-K5"
        );
        assert_eq!(
            parse_tag_input("k5", &old).unwrap().to_string(),
            "=A1+CAB1-k5"
        );
        assert_eq!(
            parse_tag_input("=B2-K5", &old).unwrap().to_string(),
            "=B2+CAB1-K5"
        );
        assert!(parse_tag_input("", &old).is_err());
        let long = format!("-K{}", "1".repeat(218));
        assert!(
            parse_tag_input(&long, &old)
                .unwrap_err()
                .contains("at most 60")
        );
        assert!(parse_tag_input("-K 5!", &old).is_err());
    }

    #[test]
    fn contact_numbers_split() {
        assert_eq!(split_contact("13"), Some((1, '3')));
        assert_eq!(split_contact("A1"), None);
        assert_eq!(split_contact("95"), Some((9, '5')));
    }
}

#[cfg(test)]
mod neighbour_tests {
    use novo_core::{DeviceTag, Document, Page, Placement, Point, Project, SymbolRole};

    use super::{Numbering, new_device_tag_at};

    #[test]
    fn a_device_next_to_one_of_its_letter_takes_that_location() {
        let mut doc = Document::new(Project::new("p"));
        let (page, _) = doc
            .transact("set up", |tx| {
                let page = tx.add_page("1")?;
                tx.update::<Page>(page, |p| p.structure = "+CAB".parse().unwrap())?;
                let s1 = tx.add_device("+OP-S1".parse::<DeviceTag>().unwrap(), "Start")?;
                tx.place_symbol(
                    page,
                    "x",
                    Placement::at(Point::new(100.0, 100.0)),
                    Vec::new(),
                    SymbolRole::Device {
                        device: s1,
                        main: true,
                    },
                )?;
                Ok(page)
            })
            .unwrap();
        let tag = |at: Point, letter: &str| {
            new_device_tag_at(doc.project(), page, letter, at, Numbering::PerLetter).to_string()
        };
        assert_eq!(tag(Point::new(116.0, 100.0), "S"), "+OP-S2");
        // Far away, or another letter: the page's location.
        assert_eq!(tag(Point::new(300.0, 100.0), "S"), "+CAB-S1");
        assert_eq!(tag(Point::new(116.0, 100.0), "K"), "+CAB-K1");
    }
}
