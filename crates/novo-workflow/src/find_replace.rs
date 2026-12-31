//! Find and replace over the drawings: free texts, page titles, descriptions, tags, link names,
//! potentials and wire numbers. [`plan`] lists every hit with its old and new text and what would
//! be wrong with it; [`apply`] writes the ticked ones as one undo step.
//!
//! A name that joins things is one row: the interruption points of a link, a wire number of a
//! potential. Replacing it renames all of them, so nothing comes apart.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    AnyId, Cable, Command, Device, DeviceTag, Page, PageId, Project, Result, SymbolId, SymbolRole,
    TextContent, TextId, Tx, Value, WireId,
};

/// Where a text was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Text,
    PageName,
    PageTitle,
    Description,
    Property,
    DeviceTag,
    CableTag,
    Link,
    Potential,
    WireNumber,
}

impl Kind {
    pub const ALL: [Kind; 10] = [
        Kind::Text,
        Kind::PageName,
        Kind::PageTitle,
        Kind::Description,
        Kind::Property,
        Kind::DeviceTag,
        Kind::CableTag,
        Kind::Link,
        Kind::Potential,
        Kind::WireNumber,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Text => "Free texts",
            Kind::PageName => "Page numbers",
            Kind::PageTitle => "Page titles",
            Kind::Description => "Descriptions",
            Kind::Property => "Properties",
            Kind::DeviceTag => "Device tags",
            Kind::CableTag => "Cable tags",
            Kind::Link => "Interruption points",
            Kind::Potential => "Potentials",
            Kind::WireNumber => "Wire numbers",
        }
    }
}

/// What to look for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub find: String,
    pub replace: String,
    pub match_case: bool,
    /// `K1` finds `K1` and not `K10`.
    pub whole_word: bool,
    pub kinds: BTreeSet<Kind>,
    /// Only what is drawn on this page.
    pub page: Option<PageId>,
}

impl Default for Query {
    fn default() -> Self {
        Query {
            find: String::new(),
            replace: String::new(),
            match_case: false,
            whole_word: false,
            kinds: Kind::ALL.into(),
            page: None,
        }
    }
}

/// What a hit is stored in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Spot {
    Text(TextId),
    Object(AnyId),
    Property(AnyId, String),
    Link(String),
    WireNumber(String),
}

/// One row of the preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub kind: Kind,
    pub spot: Spot,
    /// What to show and jump to: a page and, where there is one, the object on it.
    pub page: Option<PageId>,
    pub item: Option<AnyId>,
    pub old: String,
    pub new: String,
    /// Why it cannot be replaced.
    pub problem: Option<String>,
}

/// `text` with every match replaced; `None` without a match.
pub fn replaced(text: &str, query: &Query) -> Option<String> {
    if query.find.is_empty() {
        return None;
    }
    // Compared letter by letter: lower case can have another length than what was typed.
    let same =
        |a: char, b: char| a == b || !query.match_case && a.to_lowercase().eq(b.to_lowercase());
    let chars: Vec<char> = text.chars().collect();
    let find: Vec<char> = query.find.chars().collect();
    let word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric());
    let mut out = String::new();
    let (mut i, mut hits) = (0, 0);
    while i < chars.len() {
        let end = i + find.len();
        let hit = end <= chars.len()
            && chars[i..end].iter().zip(&find).all(|(a, b)| same(*a, *b))
            && !(query.whole_word
                && (word(find.first()) && i > 0 && word(chars.get(i - 1))
                    || word(find.last()) && word(chars.get(end))));
        if hit {
            out.push_str(&query.replace);
            i = end;
            hits += 1;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    (hits > 0).then_some(out)
}

/// Where an object is drawn: its first symbol on `on`, or anywhere without one.
fn drawn(
    project: &Project,
    symbols: impl IntoIterator<Item = SymbolId>,
    on: Option<PageId>,
) -> Option<(PageId, AnyId)> {
    symbols
        .into_iter()
        .filter_map(|s| project.symbol(s))
        .find(|s| on.is_none_or(|p| p == s.page))
        .map(|s| (s.page, s.id.into()))
}

struct Finder<'a> {
    project: &'a Project,
    query: &'a Query,
    hits: Vec<Hit>,
}

impl Finder<'_> {
    /// Lists `old` when it matches and is on a page that is looked at.
    fn look(
        &mut self,
        kind: Kind,
        old: &str,
        place: Option<(PageId, Option<AnyId>)>,
        spot: impl FnOnce() -> Spot,
    ) {
        if !self.query.kinds.contains(&kind) {
            return;
        }
        if let Some(only) = self.query.page
            && place.is_none_or(|(p, _)| p != only)
        {
            return;
        }
        let Some(new) = replaced(old, self.query).filter(|new| new != old) else {
            return;
        };
        self.hits.push(Hit {
            kind,
            spot: spot(),
            page: place.map(|p| p.0),
            item: place.and_then(|p| p.1),
            old: old.to_owned(),
            new,
            problem: None,
        });
    }

    fn all(&mut self) {
        let project = self.project;
        let on = self.query.page;
        for page in project.pages_in_order() {
            let place = Some((page.id, None));
            self.look(Kind::PageName, &page.name, place, || {
                Spot::Property(page.id.into(), String::new())
            });
            self.look(Kind::PageTitle, &page.title, place, || {
                Spot::Object(page.id.into())
            });
            for id in project.page_contents(page.id).texts {
                if let Some(text) = project.text(id)
                    && let TextContent::Literal { text } = &text.content
                {
                    let place = Some((page.id, Some(id.into())));
                    self.look(Kind::Text, text, place, || Spot::Text(id));
                }
            }
        }
        for device in project.devices() {
            let id: AnyId = device.id.into();
            let mut symbols: Vec<SymbolId> = project
                .symbols_of_device(device.id)
                .iter()
                .map(|s| s.id)
                .collect();
            for t in project.terminals_of_strip(device.id) {
                symbols.extend(project.symbols_of_terminal(t.id).iter().map(|s| s.id));
            }
            let place = drawn(project, symbols, on).map(|(p, s)| (p, Some(s)));
            self.look(Kind::DeviceTag, &device.tag.to_string(), place, || {
                Spot::Object(id)
            });
            self.look(Kind::Description, &device.description, place, || {
                Spot::Property(id, String::new())
            });
            for (key, value) in &device.properties {
                // A key with a dot is the program's own bookkeeping.
                if let Value::Text(text) = value
                    && !key.contains('.')
                {
                    self.look(Kind::Property, text, place, || {
                        Spot::Property(id, key.clone())
                    });
                }
            }
        }
        for cable in project.cables() {
            let wire = cable
                .cores
                .iter()
                .filter_map(|c| c.wire)
                .filter_map(|w| project.wire(w))
                .find(|w| on.is_none_or(|p| p == w.page));
            let place = wire.map(|w| (w.page, Some(w.id.into())));
            self.look(Kind::CableTag, &cable.tag.to_string(), place, || {
                Spot::Object(cable.id.into())
            });
        }
        let mut links: BTreeMap<&str, Vec<SymbolId>> = BTreeMap::new();
        for s in project.symbols() {
            if let SymbolRole::Interruption { name } = &s.role {
                links.entry(name).or_default().push(s.id);
            }
        }
        for (name, symbols) in links {
            let place = drawn(project, symbols, on).map(|(p, s)| (p, Some(s)));
            self.look(Kind::Link, name, place, || Spot::Link(name.to_owned()));
        }
        for potential in project.potentials() {
            let symbols = project
                .referrers(potential.id)
                .filter_map(|r| match r {
                    AnyId::Symbol(s) => Some(s),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let place = drawn(project, symbols, on).map(|(p, s)| (p, Some(s)));
            self.look(Kind::Potential, &potential.name, place, || {
                Spot::Object(potential.id.into())
            });
        }
        let mut numbers: BTreeMap<&str, Vec<WireId>> = BTreeMap::new();
        for w in project.wires() {
            if let Some(n) = &w.number {
                numbers.entry(n).or_default().push(w.id);
            }
        }
        for (number, wires) in numbers {
            let place = wires
                .into_iter()
                .filter_map(|w| project.wire(w))
                .find(|w| on.is_none_or(|p| p == w.page))
                .map(|w| (w.page, Some(w.id.into())));
            self.look(Kind::WireNumber, number, place, || {
                Spot::WireNumber(number.to_owned())
            });
        }
    }

    /// A page keeps a name, and no other page of its place has the same one: `1` may stand in
    /// `+CAB1` and in `+CAB2`.
    fn judge_page_names(&mut self) {
        let project = self.project;
        let going: BTreeMap<AnyId, &str> = self
            .hits
            .iter()
            .filter(|h| h.kind == Kind::PageName)
            .filter_map(|h| Some((h.page?.into(), h.new.trim())))
            .collect();
        let named = |p: &Page| {
            let name = going.get(&p.id.into()).copied().unwrap_or(&p.name);
            (p.structure.to_string(), name.to_owned())
        };
        let mut taken: BTreeMap<(String, String), usize> = BTreeMap::new();
        for page in project.pages_in_order() {
            *taken.entry(named(page)).or_default() += 1;
        }
        let problems: Vec<Option<String>> = self
            .hits
            .iter()
            .map(|h| {
                let page = project.page(h.page.filter(|_| h.kind == Kind::PageName)?)?;
                let name = named(page);
                if name.1.is_empty() {
                    Some("Nothing would be left of this name".into())
                } else {
                    (taken[&name] > 1).then(|| format!("There is a page {} already", name.1))
                }
            })
            .collect();
        for (h, problem) in self.hits.iter_mut().zip(problems) {
            if h.kind == Kind::PageName {
                h.problem = problem;
            }
        }
    }

    /// Marks what may not be written: a name that is no name, or that something else has.
    fn judge(&mut self) {
        let project = self.project;
        // What a kind of name will be after everything is replaced, with how often.
        let mut taken: BTreeMap<(Kind, String), usize> = BTreeMap::new();
        let going: BTreeSet<(Kind, &str)> =
            self.hits.iter().map(|h| (h.kind, h.old.as_str())).collect();
        let mut stays = |kind: Kind, name: String| {
            if !going.contains(&(kind, name.as_str())) {
                *taken.entry((kind, name)).or_default() += 1;
            }
        };
        for d in project.devices() {
            stays(Kind::DeviceTag, d.tag.to_string());
        }
        for c in project.cables() {
            stays(Kind::CableTag, c.tag.to_string());
        }
        for p in project.potentials() {
            stays(Kind::Potential, p.name.clone());
        }
        for s in project.symbols() {
            if let SymbolRole::Interruption { name } = &s.role {
                stays(Kind::Link, name.clone());
            }
        }
        for w in project.wires() {
            if let Some(n) = &w.number {
                stays(Kind::WireNumber, n.clone());
            }
        }
        let normal = |kind: Kind, text: &str| match kind {
            Kind::DeviceTag | Kind::CableTag => DeviceTag::parse(text)
                .map(|t| t.to_string())
                .map_err(|e| e.to_string()),
            _ => Ok(text.trim().to_owned()),
        };
        for h in &self.hits {
            if let Ok(name) = normal(h.kind, &h.new) {
                *taken.entry((h.kind, name)).or_default() += 1;
            }
        }
        self.judge_page_names();
        for h in &mut self.hits {
            if h.kind == Kind::PageName {
                continue;
            }
            let named = matches!(
                h.kind,
                Kind::DeviceTag | Kind::CableTag | Kind::Link | Kind::Potential | Kind::WireNumber
            );
            if !named {
                if h.kind == Kind::Text && h.new.trim().is_empty() {
                    h.problem = Some("Nothing would be left of this text".into());
                }
                continue;
            }
            h.problem = match normal(h.kind, &h.new) {
                Err(why) => Some(why),
                Ok(name) if name.is_empty() => Some("Nothing would be left of this name".into()),
                Ok(name) if taken.get(&(h.kind, name.clone())).copied().unwrap_or(0) > 1 => {
                    Some(format!("{name} is in use already"))
                }
                Ok(_) => None,
            };
        }
    }
}

/// Every hit, by kind and then in reading order. The project is not changed.
pub fn plan(project: &Project, query: &Query) -> Vec<Hit> {
    let mut finder = Finder {
        project,
        query,
        hits: Vec::new(),
    };
    finder.all();
    finder.judge();
    let mut hits = finder.hits;
    hits.sort_by_key(|h| h.kind);
    hits
}

/// Writes hits inside the caller's transaction. A hit with a problem is left out.
pub fn apply(tx: &mut Tx<'_>, hits: &[Hit]) -> Result<usize> {
    let mut written = 0;
    // `-K1` to `-K2` and `-K2` to `-K3`: the tag that gives way goes first.
    let mut tags: Vec<&Hit> = Vec::new();
    for h in hits.iter().filter(|h| h.problem.is_none()) {
        written += 1;
        match (&h.spot, h.kind) {
            (Spot::Object(_), Kind::DeviceTag) => tags.push(h),
            (Spot::Text(id), _) => {
                tx.set_text(
                    *id,
                    Some(TextContent::Literal {
                        text: h.new.clone(),
                    }),
                    None,
                )?;
            }
            (Spot::Property(AnyId::Page(page), _), _) => {
                tx.execute(Command::RenamePage {
                    page: *page,
                    name: h.new.clone(),
                })?;
            }
            (Spot::Object(AnyId::Page(p)), _) => {
                tx.update::<Page>(*p, |p| p.title.clone_from(&h.new))?;
            }
            (Spot::Object(AnyId::Cable(c)), _) => {
                if let Ok(tag) = DeviceTag::parse(&h.new) {
                    tx.update::<Cable>(*c, |c| c.tag = tag)?;
                }
            }
            (Spot::Object(AnyId::Potential(p)), _) => {
                novo_wiring::edit::rename_potential(tx, *p, h.new.trim())?;
            }
            (Spot::Property(AnyId::Device(d), key), _) => {
                tx.update::<Device>(*d, |d| {
                    if key.is_empty() {
                        d.description.clone_from(&h.new);
                    } else {
                        d.properties.insert(key.clone(), Value::Text(h.new.clone()));
                    }
                })?;
            }
            (Spot::Link(name), _) => {
                let ends: Vec<SymbolId> = tx
                    .project()
                    .symbols()
                    .filter(
                        |s| matches!(&s.role, SymbolRole::Interruption { name: n } if n == name),
                    )
                    .map(|s| s.id)
                    .collect();
                for s in ends {
                    let name = h.new.trim().to_owned();
                    tx.set_role(s, SymbolRole::Interruption { name })?;
                }
            }
            (Spot::WireNumber(number), _) => {
                let wires: Vec<WireId> = tx
                    .project()
                    .wires()
                    .filter(|w| w.number.as_deref() == Some(number))
                    .map(|w| w.id)
                    .collect();
                for w in wires {
                    let still = tx.project().wire(w).and_then(|w| w.number.as_deref());
                    if still == Some(number) {
                        novo_numbering::set_number(tx, w, &h.new)?;
                    }
                }
            }
            _ => written -= 1,
        }
    }
    while !tags.is_empty() {
        let blocked = |h: &&Hit, all: &[&Hit]| all.iter().any(|o| o.old == h.new);
        let at = tags
            .iter()
            .position(|h| !blocked(h, &tags))
            .unwrap_or_default();
        let h = tags.remove(at);
        if let (Spot::Object(AnyId::Device(d)), Ok(tag)) = (&h.spot, DeviceTag::parse(&h.new)) {
            tx.set_tag(*d, tag)?;
        }
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{Document, Placement, Point, TextPlacement};

    fn query(find: &str, replace: &str) -> Query {
        Query {
            find: find.into(),
            replace: replace.into(),
            ..Query::default()
        }
    }

    #[test]
    fn a_renamed_potential_takes_the_drive_supply_statement_along() {
        const KEY: &str = novo_wiring::edit::SUPPLY_STATEMENT_KEY;
        let mut doc = Document::new(Project::new("P"));
        let (device, _) = doc
            .transact("draw", |tx| {
                let device = tx.add_device(DeviceTag::parse("-U21").unwrap(), "")?;
                tx.update::<Device>(device, |d| {
                    let list = Value::Text("24V.U21, DRIVE_24V".into());
                    d.properties.insert(KEY.to_owned(), list);
                })?;
                tx.add_potential("24V.U21", novo_core::PotentialKind::Signal)?;
                Ok(device)
            })
            .unwrap();
        let hits: Vec<Hit> = plan(doc.project(), &query("24V.U21", "24V.T1"))
            .into_iter()
            .filter(|h| h.kind == Kind::Potential)
            .collect();
        assert_eq!(hits.len(), 1);
        doc.transact("replace", |tx| apply(tx, &hits)).unwrap();
        assert_eq!(
            doc.project().device(device).unwrap().properties.get(KEY),
            Some(&Value::Text("24V.T1, DRIVE_24V".into()))
        );
    }

    #[test]
    fn text_is_matched_by_letters_words_and_case() {
        let mut q = query("k1", "K2");
        assert_eq!(
            replaced("-K1 and -K10", &q).as_deref(),
            Some("-K2 and -K20")
        );
        q.whole_word = true;
        assert_eq!(
            replaced("-K1 and -K10", &q).as_deref(),
            Some("-K2 and -K10")
        );
        q.match_case = true;
        assert_eq!(replaced("-K1", &q), None);
        assert_eq!(replaced("abc", &query("", "x")), None);
        // Longer in lower case than in upper case.
        assert_eq!(replaced("İa", &query("a", "b")).as_deref(), Some("İb"));
        assert_eq!(replaced("aaa", &query("aa", "b")).as_deref(), Some("ba"));
    }

    struct Drawn {
        doc: Document,
        pages: [PageId; 2],
    }

    /// Page 1 "Pump 1" with a free text, a coil -K1 and a link; page 2 with -K2 and its end.
    fn drawn() -> Drawn {
        let mut doc = Document::new(Project::new("P"));
        let (pages, _) = doc
            .transact("draw", |tx| {
                let one = tx.add_page("1")?;
                let two = tx.add_page("2")?;
                tx.update::<Page>(one, |p| p.title = "Pump 1".into())?;
                let words = TextContent::Literal {
                    text: "Start pump 1".into(),
                };
                tx.add_text(one, words, TextPlacement::default(), None)?;
                for (page, tag, x) in [(one, "-K1", 40.0), (two, "-K2", 40.0)] {
                    let device = tx.add_device(DeviceTag::parse(tag).unwrap(), "Pump 1 relay")?;
                    let role = SymbolRole::Device { device, main: true };
                    let at = Placement::at(Point::new(x, 40.0));
                    tx.place_symbol(page, "iec/coils/relay", at, vec![], role)?;
                    let role = SymbolRole::Interruption {
                        name: "PUMP".into(),
                    };
                    let at = Placement::at(Point::new(x, 80.0));
                    let key = "iec/connectivity/interruption_point";
                    tx.place_symbol(page, key, at, vec![], role)?;
                }
                Ok([one, two])
            })
            .unwrap();
        Drawn { doc, pages }
    }

    #[test]
    fn every_kind_of_text_is_found_once_and_replaced_in_one_step() {
        let mut d = drawn();
        let hits = plan(d.doc.project(), &query("pump", "Fan"));
        let kinds: Vec<Kind> = hits.iter().map(|h| h.kind).collect();
        assert_eq!(
            kinds,
            [
                Kind::Text,
                Kind::PageTitle,
                Kind::Description,
                Kind::Description,
                Kind::Link
            ]
        );
        let (n, _) = d.doc.transact("replace", |tx| apply(tx, &hits)).unwrap();
        assert_eq!(n, 5);
        let p = d.doc.project();
        assert_eq!(p.page(d.pages[0]).unwrap().title, "Fan 1");
        assert!(p.devices().all(|d| d.description == "Fan 1 relay"));
        let ends = p
            .symbols()
            .filter(|s| matches!(&s.role, SymbolRole::Interruption { name } if name == "Fan"));
        assert_eq!(ends.count(), 2, "both ends of the link");
        assert!(plan(p, &query("pump", "Fan")).is_empty());
        d.doc.undo().unwrap();
        assert_eq!(d.doc.project().page(d.pages[0]).unwrap().title, "Pump 1");
    }

    #[test]
    fn a_page_keeps_a_name_of_its_own() {
        let d = drawn();
        let p = d.doc.project();
        let old = p.page(d.pages[0]).unwrap().name.clone();
        let other = p.page(d.pages[1]).unwrap().name.clone();
        let names = |find: &str, replace: &str| {
            let mut q = query(find, replace);
            q.kinds = [Kind::PageName].into();
            q.whole_word = true;
            plan(p, &q)
        };
        assert!(names(&old, "").iter().all(|h| h.problem.is_some()));
        assert!(names(&old, &other).iter().all(|h| h.problem.is_some()));
        let hits = names(&old, "10a");
        assert_eq!((hits.len(), hits[0].problem.as_ref()), (1, None));
        let mut doc = d.doc;
        doc.transact("replace", |tx| apply(tx, &hits)).unwrap();
        let page = doc.project().page(d.pages[0]).unwrap();
        assert_eq!((page.name.as_str(), page.title.as_str()), ("10a", "Pump 1"));
    }

    /// Letters whose lower case is written with more or other bytes.
    #[test]
    fn letters_outside_ascii_are_found_in_either_case() {
        let q = query("öl", "Wasser");
        assert_eq!(replaced("Ölpumpe", &q).as_deref(), Some("Wasserpumpe"));
    }

    #[test]
    fn one_page_only_and_chosen_kinds_only() {
        let d = drawn();
        let mut q = query("pump", "Fan");
        q.page = Some(d.pages[1]);
        let hits = plan(d.doc.project(), &q);
        assert!(hits.iter().all(|h| h.page == Some(d.pages[1])));
        assert_eq!(hits.len(), 2);
        q.kinds = [Kind::Text].into();
        assert!(plan(d.doc.project(), &q).is_empty());
    }

    #[test]
    fn a_tag_that_is_in_use_or_is_no_tag_is_refused_with_the_reason() {
        let d = drawn();
        let mut q = query("K1", "K2");
        q.kinds = [Kind::DeviceTag].into();
        let hits = plan(d.doc.project(), &q);
        assert!(
            hits[0].problem.as_ref().unwrap().contains("in use"),
            "{hits:?}"
        );
        q.replace = String::new();
        q.find = "-K1".into();
        assert!(plan(d.doc.project(), &q)[0].problem.is_some());
        q.replace = "-K7".into();
        assert_eq!(plan(d.doc.project(), &q)[0].problem, None);
    }

    #[test]
    fn tags_that_give_way_to_each_other_all_change() {
        let mut d = drawn();
        let hits = [("-K1", "-K2"), ("-K2", "-K3")].map(|(old, new)| Hit {
            kind: Kind::DeviceTag,
            spot: Spot::Object(
                d.doc
                    .project()
                    .devices()
                    .find(|x| x.tag.to_string() == old)
                    .unwrap()
                    .id
                    .into(),
            ),
            page: None,
            item: None,
            old: old.into(),
            new: new.into(),
            problem: None,
        });
        d.doc.transact("replace", |tx| apply(tx, &hits)).unwrap();
        let mut tags: Vec<String> = d
            .doc
            .project()
            .devices()
            .map(|d| d.tag.to_string())
            .collect();
        tags.sort();
        assert_eq!(tags, ["-K2", "-K3"]);
    }
}
