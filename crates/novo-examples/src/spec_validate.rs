//! Checks of a parsed spec that need no model: duplicate ids, references to things the spec does not
//! define, parts without data. The builder runs these first, so a mistake is named with its file
//! and id and not as a panic while drawing.

use std::collections::BTreeSet;

use crate::spec::{Element, RungItem, Spec};

/// One problem: the file it is in and what is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub file: &'static str,
    pub message: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.file, self.message)
    }
}

/// The element id and optional pin of a wire end (`K1:3` is `("K1", Some("3"))`).
pub fn split_end(end: &str) -> (&str, Option<&str>) {
    match end.split_once(':') {
        Some((id, pin)) => (id, Some(pin)),
        None => (end, None),
    }
}

/// Every problem in `spec`; empty when it is fit to build.
pub fn validate(spec: &Spec) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut add = |file: &'static str, message: String| out.push(Problem { file, message });

    for e in &spec.cabinet.entries {
        if let Err(why) = novo_layout::entries::Entry::parse(&e.name, &e.text(400.0, 500.0)) {
            add("cabinet.toml", why);
        }
    }

    for el in &spec.drawing.elements {
        if let crate::spec::Element::Symbol {
            id, channel, tag, ..
        } = el
            && !channel.is_empty()
        {
            if novo_plc::index::parse_channel(channel).is_none() {
                add(
                    "drawing.toml",
                    format!("symbol {id}: channel \"{channel}\" is not a channel such as \"AI 0\""),
                );
            }
            let card = spec
                .devices
                .devices
                .iter()
                .any(|d| d.tag == *tag && d.plc.is_some());
            if !card {
                add(
                    "drawing.toml",
                    format!(
                        "symbol {id}: channel on {tag}, which is not a PLC card (give the device a plc table)"
                    ),
                );
            }
        }
    }

    let pages: BTreeSet<&str> = spec.example.pages.iter().map(|p| p.name.as_str()).collect();
    if pages.len() != spec.example.pages.len() {
        add("example.toml", "two pages have the same name".into());
    }
    let pots: BTreeSet<&str> = spec
        .example
        .potentials
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    if pots.len() != spec.example.potentials.len() {
        add("example.toml", "two potentials have the same name".into());
    }
    for (name, earlier) in &spec.example.continues {
        // A converter's output ("-T1:L+") gets its potential only when the drawing is built.
        for wanted in [name, earlier] {
            if !pots.contains(wanted.as_str()) && !wanted.contains(':') {
                add(
                    "example.toml",
                    format!("[continues] names no potential: {wanted}"),
                );
            }
        }
    }
    let strips: BTreeSet<&str> = spec.example.strips.iter().map(|s| s.tag.as_str()).collect();
    if strips.len() != spec.example.strips.len() {
        add("example.toml", "two strips have the same tag".into());
    }
    if !spec.example.plant.starts_with('=') {
        add("example.toml", "plant must start with =".into());
    }
    if !spec.example.cabinet.starts_with('+') {
        add("example.toml", "cabinet must start with +".into());
    }

    let articles: BTreeSet<&str> = spec
        .devices
        .articles
        .iter()
        .map(|a| a.id.as_str())
        .collect();
    if articles.len() != spec.devices.articles.len() {
        add("devices.toml", "two articles have the same id".into());
    }
    for a in &spec.devices.articles {
        if !a.generic {
            add(
                "devices.toml",
                format!("article {} must say generic = true (no maker data)", a.id),
            );
        } else if a.reason.trim().is_empty() {
            add(
                "devices.toml",
                format!("article {} needs a reason for being generic", a.id),
            );
        }
    }
    let mut tags = BTreeSet::new();
    for d in &spec.devices.devices {
        if !tags.insert(d.tag.as_str()) {
            add("devices.toml", format!("device {} is listed twice", d.tag));
        }
        match (&d.article, &d.catalog) {
            (Some(a), _) if !articles.contains(a.as_str()) => add(
                "devices.toml",
                format!("device {} names unknown article {a}", d.tag),
            ),
            (None, None) => add("devices.toml", format!("device {} has no part", d.tag)),
            (Some(_), Some(_)) => add(
                "devices.toml",
                format!(
                    "device {} names both an article and a catalogue part",
                    d.tag
                ),
            ),
            _ => {}
        }
    }

    for cp in &spec.devices.cable_parts {
        match (&cp.article, &cp.catalog) {
            (Some(a), None) if !articles.contains(a.as_str()) => add(
                "devices.toml",
                format!("cable {} names unknown article {a}", cp.tag),
            ),
            (None, None) | (Some(_), Some(_)) => add(
                "devices.toml",
                format!("cable {} needs exactly one of article and catalog", cp.tag),
            ),
            _ => {}
        }
    }

    let mut ids = BTreeSet::new();
    let mut junctions = BTreeSet::new();
    let mut seen_channels = BTreeSet::new();
    for e in &spec.drawing.elements {
        if !pages.contains(e.page()) {
            add(
                "drawing.toml",
                format!("element {:?} is on unknown page {}", e.id(), e.page()),
            );
        }
        if !e.id().is_empty() && !ids.insert(e.id()) {
            add(
                "drawing.toml",
                format!("element id {} is used twice", e.id()),
            );
        }
        match e {
            Element::Feed { potential, .. } if !pots.contains(potential.as_str()) => add(
                "drawing.toml",
                format!("feed {:?} names unknown potential {potential}", e.id()),
            ),
            Element::Terminal { strip, .. } if !strips.contains(strip.as_str()) => add(
                "drawing.toml",
                format!("terminal {:?} names unknown strip {strip}", e.id()),
            ),
            Element::Junction { id, .. } => {
                junctions.insert(id.as_str());
            }
            Element::Channel {
                card,
                channel,
                rotation,
                ..
            } => {
                if !spec.devices.cards.iter().any(|c| c.tag == *card) {
                    add(
                        "drawing.toml",
                        format!("channel {channel} names unknown card {card}"),
                    );
                }
                if !seen_channels.insert((card.as_str(), channel.as_str())) {
                    add(
                        "drawing.toml",
                        format!("channel {channel} of card {card} is drawn twice"),
                    );
                }
                if ![0, 90, 180, 270].contains(rotation) {
                    add(
                        "drawing.toml",
                        format!("channel {channel}: rotation {rotation} is not 0, 90, 180 or 270"),
                    );
                }
            }
            _ => {}
        }
    }
    for r in &spec.drawing.rungs {
        if !pages.contains(r.page.as_str()) {
            add(
                "drawing.toml",
                format!("a rung is on unknown page {}", r.page),
            );
        }
        let from = (!r.from_interruption).then_some(&r.from);
        for pot in from.into_iter().chain(std::iter::once(&r.to)) {
            if !pots.contains(pot.as_str()) {
                add(
                    "drawing.toml",
                    format!("a rung names unknown potential {pot}"),
                );
            }
        }
        for item in &r.items {
            let tags: Vec<&str> = match item {
                RungItem::Series { tag, .. } => vec![tag],
                RungItem::Hold { tag, contactor, .. } => vec![tag, contactor],
                RungItem::Either { a_tag, b_tag, .. } => vec![a_tag, b_tag],
            };
            for t in tags {
                if !spec.devices.devices.iter().any(|d| d.tag == *t) {
                    add(
                        "drawing.toml",
                        format!("a rung uses {t}, which devices.toml lacks"),
                    );
                }
            }
        }
    }
    for b in &spec.drawing.blocks {
        let (page, strip) = (b.page(), b.strip());
        if !pages.contains(page) {
            add("drawing.toml", format!("a block is on unknown page {page}"));
        }
        if !strips.contains(strip) {
            add(
                "drawing.toml",
                format!("a block names unknown strip {strip}"),
            );
        }
    }

    let cables: BTreeSet<&str> = spec.wiring.cables.iter().map(|c| c.tag.as_str()).collect();
    if cables.len() != spec.wiring.cables.len() {
        add("wiring.toml", "two cables have the same tag".into());
    }
    let mut per_cable = std::collections::BTreeMap::<&str, usize>::new();
    for w in &spec.wiring.wires {
        if !pages.contains(w.page.as_str()) {
            add(
                "wiring.toml",
                format!("a wire is on unknown page {}", w.page),
            );
        }
        if let Some(name) = &w.potential
            && !pots.contains(name.as_str())
        {
            add(
                "wiring.toml",
                format!("a wire names unknown potential {name}"),
            );
        }
        for end in [&w.from, &w.to] {
            let (id, pin) = split_end(end);
            if !ids.contains(id) && !junctions.contains(id) {
                add(
                    "wiring.toml",
                    format!("wire end {end} names unknown element {id}"),
                );
            } else if junctions.contains(id) != pin.is_none() {
                add(
                    "wiring.toml",
                    format!("wire end {end}: a pin needs id:pin and a junction takes no pin"),
                );
            }
        }
        if let Some(c) = &w.cable {
            if cables.contains(c.as_str()) {
                *per_cable.entry(c.as_str()).or_default() += 1;
            } else {
                add("wiring.toml", format!("a wire names unknown cable {c}"));
            }
        }
    }
    for c in &spec.wiring.cables {
        let n = per_cable.get(c.tag.as_str()).copied().unwrap_or(0);
        if n != c.cores.len() {
            add(
                "wiring.toml",
                format!("cable {} has {} cores but {n} wires", c.tag, c.cores.len()),
            );
        }
    }
    out
}
