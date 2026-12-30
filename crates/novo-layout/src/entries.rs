//! Cable entries (`docs/design/cable-entries.md`): glands and holes where cables pass through
//! the enclosure, the gland table, and the assignment of cables to entries. Pure: plain
//! values in, plain values out; nothing here reads or changes a project.
//!
//! An entry is a structure property `entry.<name>` = `"<wall> X Y <size> [plate NAME]
//! [part ORDER] [shield] [cables TAG,TAG]"`, so it undoes like any edit and the file format does
//! not change. `size` is a gland name from [`GLANDS`] (`M25`, `PG21`) or `hole D` for a plain
//! hole of D mm.

use std::collections::BTreeMap;

/// Property prefix of entry definitions.
pub const ENTRY_PREFIX: &str = "entry.";

/// Property keys of the single-entry model (`docs/design/cabinet-entry.md`); they are not named
/// entries and [`parse_all`] leaves them alone.
const LEGACY_KEYS: [&str; 4] = ["x_mm", "y_mm", "wall", "outside_mm"];

/// A face of the enclosure an entry is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Bottom,
    Top,
    Left,
    Right,
    /// The top face of the enclosure.
    Roof,
    /// The bottom face of the enclosure.
    Floor,
}

impl Side {
    pub const ALL: [Side; 6] = [
        Side::Bottom,
        Side::Top,
        Side::Left,
        Side::Right,
        Side::Roof,
        Side::Floor,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Side::Bottom => "bottom",
            Side::Top => "top",
            Side::Left => "left",
            Side::Right => "right",
            Side::Roof => "roof",
            Side::Floor => "floor",
        }
    }

    pub fn from_key(key: &str) -> Option<Side> {
        Side::ALL.into_iter().find(|s| s.key() == key)
    }
}

/// A gland size: the hole it needs and the cable outside diameters it clamps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlandSize {
    pub name: &'static str,
    /// Hole diameter in the wall, mm.
    pub hole_mm: f64,
    /// Smallest and largest cable outside diameter it clamps, mm.
    pub min_od_mm: f64,
    pub max_od_mm: f64,
}

/// The common metric (ISO 965 thread, EN 62444) and PG (EN 60423) glands: typical figures, the
/// range of the actual gland comes from its part. Smallest first by hole.
pub const GLANDS: [GlandSize; 19] = [
    g("M12", 12.5, 3.0, 6.5),
    g("M16", 16.5, 4.0, 8.0),
    g("M20", 20.5, 6.0, 12.0),
    g("M25", 25.5, 9.0, 17.0),
    g("M32", 32.5, 13.0, 21.0),
    g("M40", 40.5, 16.0, 28.0),
    g("M50", 50.5, 21.0, 35.0),
    g("M63", 63.5, 34.0, 48.0),
    // Typical clamping range, contiguous with M63; makers differ (Lapp lists 58 to 68 mm for its M75x1.5).
    g("M75", 75.5, 44.0, 60.0),
    g("PG7", 12.5, 3.0, 6.5),
    g("PG9", 15.2, 4.0, 8.0),
    g("PG11", 18.6, 5.0, 10.0),
    g("PG13.5", 20.4, 6.0, 12.0),
    g("PG16", 22.5, 10.0, 14.0),
    g("PG21", 28.3, 13.0, 18.0),
    g("PG29", 37.0, 18.0, 25.0),
    g("PG36", 47.0, 22.0, 32.0),
    g("PG42", 54.0, 30.0, 38.0),
    g("PG48", 59.3, 34.0, 44.0),
];

const fn g(name: &'static str, hole_mm: f64, min_od_mm: f64, max_od_mm: f64) -> GlandSize {
    GlandSize {
        name,
        hole_mm,
        min_od_mm,
        max_od_mm,
    }
}

/// The gland called `name` (any case), if the table has it.
pub fn gland(name: &str) -> Option<GlandSize> {
    GLANDS
        .iter()
        .find(|g| g.name.eq_ignore_ascii_case(name))
        .copied()
}

/// The smallest metric gland that clamps a cable of outside diameter `od_mm`, `None` when no
/// size does (too thin or thicker than M63).
pub fn gland_for(od_mm: f64) -> Option<GlandSize> {
    GLANDS
        .iter()
        .filter(|g| g.name.starts_with('M'))
        .find(|g| (g.min_od_mm..=g.max_od_mm).contains(&od_mm))
        .copied()
}

/// What an entry is: a gland of the table or a plain hole.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Size {
    Gland(GlandSize),
    Hole { dia_mm: f64 },
}

impl Size {
    /// Hole diameter in the wall, mm.
    pub fn hole_mm(self) -> f64 {
        match self {
            Size::Gland(g) => g.hole_mm,
            Size::Hole { dia_mm } => dia_mm,
        }
    }

    /// Whether a cable of outside diameter `od_mm` is held by this entry. A plain hole holds
    /// any cable that passes through it (outside diameter below the hole).
    pub fn takes(self, od_mm: f64) -> bool {
        match self {
            Size::Gland(g) => (g.min_od_mm..=g.max_od_mm).contains(&od_mm),
            Size::Hole { dia_mm } => od_mm < dia_mm,
        }
    }

    fn text(self) -> String {
        match self {
            Size::Gland(g) => g.name.to_owned(),
            Size::Hole { dia_mm } => format!("hole {dia_mm}"),
        }
    }
}

/// One entry: where cables pass through the enclosure.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub side: Side,
    /// Where the wires leave the plate area, plate millimetres.
    pub x: f64,
    pub y: f64,
    pub size: Size,
    /// The gland plate this entry is a position on.
    pub plate: Option<String>,
    /// Order number of the gland (the part), for the parts list.
    pub part: Option<String>,
    /// An EMC gland: 360 degree contact with the cable shield.
    pub shield: bool,
    /// Cable tags assigned to this entry by the designer.
    pub cables: Vec<String>,
    /// Distance of the hole from the back wall, mm, where the wall has a depth direction (floor,
    /// roof, left and right wall); `None` is mid-depth, a planning rule.
    pub depth_mm: Option<f64>,
}

/// Structure property key of the entry called `name`.
pub fn key(name: &str) -> String {
    format!("{ENTRY_PREFIX}{}", name.trim().to_ascii_lowercase())
}

impl Entry {
    /// Reads `text` of the property for `name`; the problem is a sentence.
    pub fn parse(name: &str, text: &str) -> Result<Entry, String> {
        let bad = |why: &str| format!("{ENTRY_PREFIX}{name}: {why}");
        let words: Vec<&str> = text.split_whitespace().collect();
        let (Some(side), Some(x), Some(y), Some(size)) =
            (words.first(), words.get(1), words.get(2), words.get(3))
        else {
            return Err(bad("expected \"<wall> X Y <size>\""));
        };
        let side = Side::from_key(&side.to_ascii_lowercase())
            .ok_or_else(|| bad("the wall is bottom, top, left, right, roof or floor"))?;
        let num = |s: &str| {
            s.replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
        };
        let (Some(x), Some(y)) = (num(x), num(y)) else {
            return Err(bad("X and Y are numbers in mm"));
        };
        let mut rest = &words[4..];
        let size = if size.eq_ignore_ascii_case("hole") {
            let Some(d) = rest.first().and_then(|d| num(d)).filter(|d| *d > 0.0) else {
                return Err(bad("\"hole\" is followed by the diameter in mm"));
            };
            rest = &rest[1..];
            Size::Hole { dia_mm: d }
        } else {
            Size::Gland(gland(size).ok_or_else(|| {
                bad(&format!(
                    "{size} is not a gland size (M12 to M75, PG7 to PG48) or \"hole D\""
                ))
            })?)
        };
        let mut entry = Entry {
            name: name.trim().to_ascii_lowercase(),
            side,
            x,
            y,
            size,
            plate: None,
            part: None,
            shield: false,
            cables: Vec::new(),
            depth_mm: None,
        };
        let mut i = 0;
        while i < rest.len() {
            match rest[i].to_ascii_lowercase().as_str() {
                "shield" => entry.shield = true,
                "plate" | "part" | "cables" | "depth" => {
                    let word = rest[i].to_ascii_lowercase();
                    let Some(value) = rest.get(i + 1) else {
                        return Err(bad(&format!("\"{word}\" needs a value")));
                    };
                    i += 1;
                    match word.as_str() {
                        "plate" => entry.plate = Some(value.to_ascii_lowercase()),
                        "part" => entry.part = Some((*value).to_owned()),
                        "depth" => {
                            entry.depth_mm =
                                Some(num(value).filter(|d| *d >= 0.0).ok_or_else(|| {
                                    bad("\"depth\" is followed by a distance in mm, 0 or more")
                                })?);
                        }
                        _ => {
                            entry.cables = value
                                .split(',')
                                .filter(|t| !t.is_empty())
                                .map(str::to_owned)
                                .collect();
                        }
                    }
                }
                other => return Err(bad(&format!("\"{other}\" is not understood"))),
            }
            i += 1;
        }
        Ok(entry)
    }

    /// The property text: reading it back gives this entry.
    pub fn to_text(&self) -> String {
        let mut t = format!(
            "{} {} {} {}",
            self.side.key(),
            self.x,
            self.y,
            self.size.text()
        );
        if let Some(p) = &self.plate {
            t += &format!(" plate {p}");
        }
        if let Some(p) = &self.part {
            t += &format!(" part {p}");
        }
        if let Some(d) = self.depth_mm {
            t += &format!(" depth {d}");
        }
        if self.shield {
            t += " shield";
        }
        if !self.cables.is_empty() {
            t += &format!(" cables {}", self.cables.join(","));
        }
        t
    }
}

/// Reads every `entry.<name>` property, `(name, text)` with the prefix already removed; a
/// property that cannot be read becomes a problem, never silently dropped. The single-entry keys
/// (`x_mm`, `y_mm`, `wall`, `outside_mm`) are not entries and are skipped.
pub fn parse_all(props: &[(String, String)]) -> (Vec<Entry>, Vec<String>) {
    let (mut list, mut problems) = (Vec::new(), Vec::new());
    for (name, text) in props {
        if LEGACY_KEYS.contains(&name.as_str()) {
            continue;
        }
        match Entry::parse(name, text) {
            Ok(e) => list.push(e),
            Err(p) => problems.push(p),
        }
    }
    (list, problems)
}

/// The EMC class of a cable for keeping power and signal apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Power,
    Signal,
    Other,
}

/// What assignment needs to know about a cable that leaves the enclosure.
#[derive(Debug, Clone, PartialEq)]
pub struct CableNeed {
    pub tag: String,
    /// Outside diameter, mm; `None` when neither the part nor the cores say.
    pub od_mm: Option<f64>,
    /// The diameter is estimated from the cores, not from a part.
    pub od_estimated: bool,
    pub shielded: bool,
    pub class: Class,
    /// The wall the cable goes toward (where its far end is), when known.
    pub toward: Option<Side>,
    /// The terminal it starts at, plate millimetres, to pick the nearest entry.
    pub near: (f64, f64),
}

/// How a cable got its entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The designer wrote the cable in the entry's `cables`.
    Explicit,
    /// Proposed by the rules; nothing is stored until the designer accepts it.
    Proposed,
}

/// The entry of a cable.
#[derive(Debug, Clone, PartialEq)]
pub struct Assigned {
    pub cable: String,
    pub entry: String,
    pub source: Source,
}

/// Something wrong with an assignment, a sentence with the cable and the entry named.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub cable: String,
    pub entry: Option<String>,
    pub text: String,
}

/// What [`assign`] decided.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Assignment {
    pub assigned: Vec<Assigned>,
    pub problems: Vec<Problem>,
}

impl Assignment {
    /// The entry of `cable`.
    pub fn entry_of(&self, cable: &str) -> Option<&Assigned> {
        self.assigned.iter().find(|a| a.cable == cable)
    }
}

/// Assigns every cable to an entry: the designer's own (`cables` of an entry) first, then a
/// proposal for the rest. A proposal takes, among the entries that fit the cable and still have
/// room, one on the wall the cable goes toward (any wall when it has none), an EMC entry for a
/// shielded cable, and an entry that does not already carry the other power or signal class;
/// ties go to the entry nearest to the cable's terminal, then to the name. One entry takes one
/// cable, a `plate` entry too.
pub fn assign(entries: &[Entry], cables: &[CableNeed]) -> Assignment {
    let mut out = Assignment::default();
    let mut load: BTreeMap<&str, Vec<&CableNeed>> = BTreeMap::new();
    let by_tag: BTreeMap<&str, &CableNeed> = cables.iter().map(|c| (c.tag.as_str(), c)).collect();
    // The designer's assignments first.
    for e in entries {
        for tag in &e.cables {
            let Some(cable) = by_tag.get(tag.as_str()) else {
                continue;
            };
            if out.assigned.iter().any(|a| a.cable == *tag) {
                out.problems.push(Problem {
                    cable: tag.clone(),
                    entry: Some(e.name.clone()),
                    text: format!("{tag} is listed in more than one entry"),
                });
                continue;
            }
            out.assigned.push(Assigned {
                cable: tag.clone(),
                entry: e.name.clone(),
                source: Source::Explicit,
            });
            load.entry(e.name.as_str()).or_default().push(cable);
            check_fit(e, cable, &mut out.problems);
        }
    }
    // Proposals, cables in tag order so the result does not depend on input order.
    let mut rest: Vec<&CableNeed> = cables
        .iter()
        .filter(|c| out.assigned.iter().all(|a| a.cable != c.tag))
        .collect();
    rest.sort_by(|a, b| a.tag.cmp(&b.tag));
    for cable in rest {
        let Some(od) = cable.od_mm else {
            out.problems.push(Problem {
                cable: cable.tag.clone(),
                entry: None,
                text: format!(
                    "{} has no outside diameter (no part and no cores): no entry can be proposed",
                    cable.tag
                ),
            });
            continue;
        };
        let mut candidates: Vec<&Entry> = entries
            .iter()
            // An entry the designer wrote a cable in is taken, also while that cable is not wired.
            .filter(|e| {
                e.size.takes(od) && e.cables.is_empty() && !load.contains_key(e.name.as_str())
            })
            .collect();
        // The wall the cable goes toward, when any entry is on it.
        if let Some(wall) = cable.toward
            && candidates.iter().any(|e| e.side == wall)
        {
            candidates.retain(|e| e.side == wall);
        }
        // An EMC entry for a shielded cable, when there is one.
        if cable.shielded && candidates.iter().any(|e| e.shield) {
            candidates.retain(|e| e.shield);
        }
        // Not next to the other class: an entry whose plate already carries the other class
        // is the last choice.
        let mixes = |e: &Entry| {
            e.plate.as_ref().is_some_and(|p| {
                load.iter().any(|(name, cs)| {
                    entries
                        .iter()
                        .find(|x| x.name == *name)
                        .is_some_and(|x| x.plate.as_ref() == Some(p))
                        && cs.iter().any(|c| {
                            c.class != cable.class
                                && c.class != Class::Other
                                && cable.class != Class::Other
                        })
                })
            })
        };
        candidates.sort_by(|a, b| {
            let d = |e: &Entry| (e.x - cable.near.0).hypot(e.y - cable.near.1);
            (mixes(a), d(a))
                .partial_cmp(&(mixes(b), d(b)))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.name.cmp(&b.name))
        });
        match candidates.first() {
            Some(e) => {
                out.assigned.push(Assigned {
                    cable: cable.tag.clone(),
                    entry: e.name.clone(),
                    source: Source::Proposed,
                });
                load.entry(e.name.as_str()).or_default().push(cable);
            }
            None => out.problems.push(Problem {
                cable: cable.tag.clone(),
                entry: None,
                text: format!(
                    "{} (outside diameter {od:.1} mm{}) fits no free entry",
                    cable.tag,
                    if cable.od_estimated {
                        ", estimated"
                    } else {
                        ""
                    }
                ),
            }),
        }
    }
    out
}

/// The sentences for a cable that does not suit the entry it is in.
fn check_fit(e: &Entry, cable: &CableNeed, problems: &mut Vec<Problem>) {
    let mut add = |text: String| {
        problems.push(Problem {
            cable: cable.tag.clone(),
            entry: Some(e.name.clone()),
            text,
        });
    };
    match cable.od_mm {
        None => add(format!(
            "{} has no outside diameter, so {} cannot be checked",
            cable.tag, e.name
        )),
        Some(od) if !e.size.takes(od) => add(format!(
            "{} (outside diameter {od:.1} mm{}) does not fit {} ({})",
            cable.tag,
            if cable.od_estimated {
                ", estimated"
            } else {
                ""
            },
            e.name,
            e.size.text()
        )),
        Some(_) => {}
    }
    if cable.shielded && !e.shield {
        add(format!(
            "{} is shielded but {} is not an EMC gland",
            cable.tag, e.name
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, text: &str) -> Entry {
        Entry::parse(name, text).unwrap()
    }

    fn cable(tag: &str, od: f64) -> CableNeed {
        CableNeed {
            tag: tag.into(),
            od_mm: Some(od),
            od_estimated: false,
            shielded: false,
            class: Class::Power,
            toward: None,
            near: (0.0, 0.0),
        }
    }

    #[test]
    fn an_entry_reads_back_as_written() {
        let e = entry(
            "g1",
            "bottom 120 380 M25 plate gp1 part ABC123 shield cables -W1,-W2",
        );
        assert_eq!(
            (e.side, e.x, e.y, e.shield, e.plate.as_deref()),
            (Side::Bottom, 120.0, 380.0, true, Some("gp1"))
        );
        assert_eq!(e.size, Size::Gland(gland("M25").unwrap()));
        assert_eq!(e.cables, ["-W1", "-W2"]);
        assert_eq!(Entry::parse("g1", &e.to_text()).unwrap(), e);
        let hole = entry("h", "roof 10 10 hole 22.5");
        assert_eq!(hole.size, Size::Hole { dia_mm: 22.5 });
        assert_eq!(Entry::parse("h", &hole.to_text()).unwrap(), hole);
    }

    #[test]
    fn an_unreadable_entry_is_a_problem_naming_it() {
        for text in [
            "",
            "bottom 1 2",
            "sideways 1 2 M20",
            "bottom a 2 M20",
            "bottom 1 2 M99",
            "bottom 1 2 hole",
        ] {
            let p = Entry::parse("x", text).unwrap_err();
            assert!(p.starts_with("entry.x:"), "{text}: {p}");
        }
        let (list, problems) = parse_all(&[
            ("x_mm".into(), "100".into()),
            ("wall".into(), "bottom".into()),
            ("a".into(), "left 5 5 M20".into()),
            ("b".into(), "nope".into()),
        ]);
        assert_eq!(list.len(), 1);
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn the_gland_table_picks_the_smallest_that_clamps() {
        assert_eq!(gland_for(7.5).unwrap().name, "M16");
        assert_eq!(gland_for(11.0).unwrap().name, "M20");
        assert_eq!(gland_for(2.0), None);
        assert_eq!(gland_for(49.5).unwrap().name, "M75");
        assert_eq!(gland_for(70.0), None);
        assert_eq!(gland("pg21").unwrap().hole_mm, 28.3);
        // Every size clamps something, and sizes within a series grow.
        assert!(
            GLANDS
                .iter()
                .all(|g| g.min_od_mm < g.max_od_mm && g.hole_mm > g.max_od_mm * 0.9)
        );
    }

    #[test]
    fn an_explicit_assignment_is_kept_and_a_misfit_is_a_problem() {
        let entries = [entry("g1", "bottom 100 380 M20 cables -W1")];
        let r = assign(&entries, &[cable("-W1", 14.0)]);
        assert_eq!(r.assigned[0].source, Source::Explicit);
        assert_eq!(r.problems.len(), 1);
        assert!(r.problems[0].text.contains("does not fit"));
    }

    #[test]
    fn a_proposal_takes_the_wall_the_cable_goes_toward_then_the_nearest() {
        let entries = [
            entry("a", "bottom 100 380 M25"),
            entry("b", "bottom 300 380 M25"),
            entry("c", "left 0 100 M25"),
        ];
        let mut w = cable("-W1", 12.0);
        w.toward = Some(Side::Left);
        w.near = (290.0, 300.0);
        let mut v = cable("-W2", 12.0);
        v.near = (290.0, 300.0);
        let r = assign(&entries, &[w, v]);
        assert_eq!(r.entry_of("-W1").unwrap().entry, "c");
        // No wall known: the nearest free entry, and an entry takes one cable.
        assert_eq!(r.entry_of("-W2").unwrap().entry, "b");
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        assert!(r.assigned.iter().all(|a| a.source == Source::Proposed));
    }

    #[test]
    fn a_shielded_cable_prefers_an_emc_gland_and_nothing_fits_is_said() {
        let entries = [
            entry("plain", "bottom 100 380 M25"),
            entry("emc", "bottom 300 380 M25 shield"),
        ];
        let mut c = cable("-W1", 12.0);
        c.shielded = true;
        c.near = (100.0, 380.0);
        let r = assign(&entries, &[c]);
        assert_eq!(r.entry_of("-W1").unwrap().entry, "emc");
        let big = assign(&entries, &[cable("-W9", 40.0)]);
        assert!(big.problems[0].text.contains("fits no free entry"));
        let mut none = cable("-W8", 12.0);
        none.od_mm = None;
        assert!(
            assign(&entries, &[none]).problems[0]
                .text
                .contains("no outside diameter")
        );
    }

    #[test]
    fn power_and_signal_are_kept_on_different_plates_when_entries_allow() {
        let entries = [
            entry("p1", "bottom 100 380 M25 plate left"),
            entry("p2", "bottom 130 380 M25 plate left"),
            entry("s1", "bottom 400 380 M25 plate right"),
        ];
        let mut power = cable("-W1", 12.0);
        power.near = (100.0, 380.0);
        let mut signal = cable("-W2", 12.0);
        signal.class = Class::Signal;
        signal.near = (120.0, 380.0);
        // The power cable is on the left plate; the signal cable is nearer the left plate but
        // goes to the right one so the classes stay apart.
        let r = assign(&entries, &[power, signal]);
        assert_eq!(r.entry_of("-W1").unwrap().entry, "p1");
        assert_eq!(r.entry_of("-W2").unwrap().entry, "s1");
    }

    #[test]
    fn an_entry_with_a_written_cable_takes_no_proposal() {
        let written = Entry::parse("B1", "bottom 0 0 M20 cables W9").expect("parses");
        let free = Entry::parse("B2", "bottom 500 0 M20").expect("parses");
        let need = CableNeed {
            tag: "W1".into(),
            od_mm: Some(8.0),
            od_estimated: false,
            shielded: false,
            class: Class::Other,
            toward: None,
            near: (0.0, 0.0),
        };
        let out = assign(&[written, free], &[need]);
        assert_eq!(out.entry_of("W1").map(|a| a.entry.as_str()), Some("b2"));
    }
}
