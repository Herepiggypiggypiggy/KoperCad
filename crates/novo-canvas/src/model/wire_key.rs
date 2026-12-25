//! Wires coloured by what they are, for a look at the screen: by potential, cross-section, colour
//! code or cable, or by what is still missing. It changes nothing in the project and nothing on
//! paper. Every value of the project has its own colour, the same on every page.

use std::collections::BTreeMap;

use novo_core::{Netlist, PotentialKind, Project, Wire, natural_cmp};

use super::wire_text::color_of;
use crate::Color;

/// What the colours of the wires say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireKey {
    Potential,
    Section,
    Code,
    Cable,
    Missing,
}

/// The colours that are given out in turn; they read on a white sheet and on a dark one.
const COLORS: [Color; 10] = [
    Color::rgb(45, 115, 225),
    Color::rgb(230, 125, 25),
    Color::rgb(35, 150, 65),
    Color::rgb(215, 45, 45),
    Color::rgb(145, 80, 195),
    Color::rgb(20, 160, 165),
    Color::rgb(200, 165, 0),
    Color::rgb(230, 110, 165),
    Color::rgb(150, 90, 45),
    Color::rgb(105, 130, 165),
];
const EARTH: Color = Color::rgb(120, 165, 20);
const RED: Color = Color::rgb(225, 40, 40);
const AMBER: Color = Color::rgb(235, 150, 20);

impl WireKey {
    pub const ALL: [WireKey; 5] = [
        Self::Potential,
        Self::Section,
        Self::Code,
        Self::Cable,
        Self::Missing,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Potential => "Potential",
            Self::Section => "Cross-section",
            Self::Code => "Colour code",
            Self::Cable => "Cable",
            Self::Missing => "What is missing",
        }
    }

    /// The word of the command field for it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Potential => "potential",
            Self::Section => "section",
            Self::Code => "colour",
            Self::Cable => "cable",
            Self::Missing => "missing",
        }
    }

    /// What a wire without a value is called in the legend.
    pub fn nothing(self) -> &'static str {
        match self {
            Self::Potential => "No potential",
            Self::Section => "No cross-section",
            Self::Code => "No colour",
            Self::Cable => "In no cable",
            Self::Missing => "Complete",
        }
    }
}

/// The value `wire` has under `key`.
pub fn value_of(project: &Project, nets: &Netlist, wire: &Wire, key: WireKey) -> Option<String> {
    let core = project
        .core_of_wire(wire.id)
        .and_then(|(cable, core)| Some((project.cable(cable)?, core)));
    let section = wire.cross_section_mm2.or_else(|| {
        let (cable, core) = core?;
        cable.cores.get(core)?.cross_section_mm2
    });
    let code = wire.color.as_deref().filter(|c| !c.is_empty());
    match key {
        WireKey::Potential => {
            let net = nets.net_of_wire(wire)?;
            let potential = nets.net(net).potential()?;
            Some(project.potential(potential)?.name.clone())
        }
        WireKey::Section => section.map(|mm2| format!("{mm2} mm\u{b2}")),
        WireKey::Code => code.map(str::to_uppercase),
        WireKey::Cable => core.map(|(cable, _)| cable.tag.to_string()),
        WireKey::Missing => {
            let numbered = wire.number.as_deref().is_some_and(|n| !n.is_empty());
            let what: Vec<&str> = [
                (numbered, "number"),
                (section.is_some(), "cross-section"),
                (code.is_some(), "colour"),
            ]
            .into_iter()
            .filter(|(has, _)| !has)
            .map(|(_, what)| what)
            .collect();
            (!what.is_empty()).then(|| format!("No {}", what.join(", no ")))
        }
    }
}

/// One line of the legend.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyRow {
    pub value: String,
    pub color: Color,
    /// How many wires of the project have it.
    pub wires: usize,
}

/// The colours of a project under one key.
#[derive(Debug, Clone, PartialEq)]
pub struct WireColoring {
    pub key: WireKey,
    /// In the order of the legend.
    pub rows: Vec<KeyRow>,
    /// Wires without a value.
    pub without: usize,
}

impl WireColoring {
    pub fn of_project(project: &Project, key: WireKey) -> Self {
        let nets = project.netlist();
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut without = 0;
        for wire in project.wires() {
            match value_of(project, &nets, wire, key) {
                Some(value) => *counts.entry(value).or_default() += 1,
                None => without += 1,
            }
        }
        let mut values: Vec<(String, usize)> = counts.into_iter().collect();
        values.sort_by(|a, b| natural_cmp(&a.0, &b.0));
        let mut turn = COLORS.iter().cycle();
        let rows = values
            .into_iter()
            .map(|(value, wires)| {
                let color = fixed(project, key, &value)
                    .unwrap_or_else(|| *turn.next().unwrap_or(&COLORS[0]));
                KeyRow {
                    value,
                    color,
                    wires,
                }
            })
            .collect();
        WireColoring { key, rows, without }
    }

    /// The colour of `wire`; `None` for one without a value.
    pub fn color(&self, project: &Project, wire: &Wire) -> Option<Color> {
        let value = value_of(project, &project.netlist(), wire, self.key)?;
        self.rows.iter().find(|r| r.value == value).map(|r| r.color)
    }
}

/// A value with a colour of its own: protective earth, a colour code, and what is missing.
fn fixed(project: &Project, key: WireKey, value: &str) -> Option<Color> {
    match key {
        WireKey::Potential => project
            .potentials()
            .any(|p| p.name == value && p.kind == PotentialKind::ProtectiveEarth)
            .then_some(EARTH),
        WireKey::Code => color_of(value).or(Some(Color::rgb(95, 95, 95))),
        // Without a number a wire cannot be found in the lists; the rest is a detail.
        WireKey::Missing => Some(if value.starts_with("No number") {
            RED
        } else {
            AMBER
        }),
        WireKey::Section | WireKey::Cable => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ModelStyle, PageScene, PlaceholderArt, item_id};
    use novo_core::{Document, Endpoint, PageId, Point, WireId};

    /// Three wires: 1.5 mm², 10 mm² and one nothing is known of but its potential PE.
    fn three() -> (Document, PageId, [WireId; 3]) {
        let mut doc = Document::new(Project::new("T"));
        let ((page, wires), _) = doc
            .transact("wires", |tx| {
                let page = tx.add_page("1")?;
                let pe = tx.add_potential("PE", PotentialKind::ProtectiveEarth)?;
                let mut wires = Vec::new();
                for (i, mm2) in [Some(1.5), Some(10.0), None].into_iter().enumerate() {
                    let y = 40.0 + 20.0 * i as f64;
                    let a = tx.add_junction(page, Point::new(20.0, y))?;
                    let b = tx.add_junction(page, Point::new(120.0, y))?;
                    let id = tx.connect_on(page, Endpoint::junction(a), Endpoint::junction(b))?;
                    tx.update::<Wire>(id, |w| {
                        w.cross_section_mm2 = mm2;
                        w.number = mm2.map(|_| "7".to_owned());
                        w.potential = mm2.is_none().then_some(pe);
                    })?;
                    wires.push(id);
                }
                Ok((page, [wires[0], wires[1], wires[2]]))
            })
            .unwrap();
        (doc, page, wires)
    }

    #[test]
    fn every_value_has_a_colour_and_a_count() {
        let (doc, _, wires) = three();
        let p = doc.project();
        let by = |key| WireColoring::of_project(p, key);
        let section = by(WireKey::Section);
        let names: Vec<&str> = section.rows.iter().map(|r| r.value.as_str()).collect();
        assert_eq!(names, ["1.5 mm\u{b2}", "10 mm\u{b2}"], "smallest first");
        assert_eq!(section.without, 1);
        assert_ne!(section.rows[0].color, section.rows[1].color);
        assert_eq!(section.color(p, p.wire(wires[2]).unwrap()), None);
        let potential = by(WireKey::Potential);
        assert_eq!(
            (potential.rows[0].value.as_str(), potential.rows[0].color),
            ("PE", EARTH)
        );
        let missing = by(WireKey::Missing);
        let red = missing.color(p, p.wire(wires[2]).unwrap());
        assert_eq!(red, Some(RED));
        assert_eq!(
            missing.color(p, p.wire(wires[0]).unwrap()),
            Some(AMBER),
            "a number, but no colour"
        );
    }

    #[test]
    fn the_scene_shows_the_colours_and_follows_an_edit() {
        let (mut doc, page, wires) = three();
        let style = ModelStyle {
            wire_key: Some(WireKey::Section),
            ..ModelStyle::default()
        };
        let mut scene = PageScene::new(doc.project(), page, &PlaceholderArt);
        let color = |scene: &PageScene, w: WireId| {
            let item = scene.scene().get(item_id(w)).unwrap();
            item.primitives[0].stroke.unwrap().color
        };
        let ink = color(&scene, wires[0]);
        scene.set_style(style, doc.project(), &PlaceholderArt);
        let (thin, thick) = (color(&scene, wires[0]), color(&scene, wires[1]));
        assert!(thin != ink && thick != ink && thin != thick);
        let (_, changes) = doc
            .transact("thicker", |tx| {
                tx.update::<Wire>(wires[0], |w| w.cross_section_mm2 = Some(10.0))
            })
            .unwrap();
        scene.apply(doc.project(), &changes, &PlaceholderArt);
        assert_eq!(color(&scene, wires[0]), color(&scene, wires[1]));
    }
}
