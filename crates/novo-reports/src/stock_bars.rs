//! Stock bars: which pieces of DIN rail and wiring duct to saw from which bar, for every cabinet
//! together, and what is left over.

use std::collections::BTreeMap;

use novo_core::{AnyId, Project, Rail, RailId, RailKind, StructureId, Value};
use novo_layout::model::load;
use novo_layout::stock::{Stock, rail_pieces};

use crate::kitting::KitSettings;
use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// Project property: length of a bought rail or duct bar, mm.
pub const STOCK_LENGTH_KEY: &str = "cabinet.stock_length_mm";
/// The usual bar length, used when the project states none.
pub const STOCK_LENGTH_MM: f64 = 2000.0;
/// The bars to saw from: the project's bar length and the kitting saw cut and offcut. The
/// Cabinet's Cut list and this report both plan with it.
pub fn stock_of(project: &Project) -> Stock {
    let length = match project.info().properties.get(STOCK_LENGTH_KEY) {
        Some(Value::Float(f)) if f.is_finite() && *f > 0.0 => *f,
        Some(Value::Int(i)) if *i > 0 => *i as f64,
        _ => STOCK_LENGTH_MM,
    };
    let settings = KitSettings::of(project);
    Stock {
        length,
        kerf: settings.kerf_mm,
        min_offcut: settings.min_offcut_mm,
    }
}

/// One table for DIN rail and one for wiring duct; a bar holds pieces of one profile only. The plan and the saw cut are the
/// Cabinet's Cut list's (`novo_layout::stock`, the kitting saw cut).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StockBars;

impl StockBars {
    pub const ID: &'static str = "stock_bars";
}

struct Piece {
    label: String,
    min: f64,
    length: f64,
    id: u64,
}

fn profile(rail: &Rail) -> Option<(u8, String)> {
    match rail.kind {
        RailKind::DinRail => Some((0, "DIN rail".to_owned())),
        RailKind::Duct => Some((1, format!("{:.0} x {:.0}", rail.width, rail.height))),
        RailKind::Busbar => None,
    }
}

impl Report for StockBars {
    fn id(&self) -> &str {
        Self::ID
    }

    fn title(&self) -> String {
        "Stock bars".to_owned()
    }

    fn dependencies(&self) -> Dependencies {
        Dependencies::wire_list_inputs()
    }

    fn proposed_by_default(&self) -> bool {
        false
    }

    fn generate(&self, project: &Project) -> ReportOutput {
        let bars = stock_of(project);
        let stock = bars.length;
        let mut cabinets: Vec<(String, StructureId)> = project
            .structures()
            .map(|s| (s.tag.to_string(), s.id))
            .collect();
        cabinets.sort_by(|a, b| novo_core::natural_cmp(&a.0, &b.0).then(a.1.cmp(&b.1)));
        let mut profiles: BTreeMap<(u8, String), Vec<Piece>> = BTreeMap::new();
        for (tag, id) in &cabinets {
            let mut rails: Vec<&Rail> = project
                .all::<Rail>()
                .filter(|r| r.structure == *id)
                .collect();
            rails.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
            // A rail may be sawn shorter, to what its devices need, when that saves a bar: the
            // same pieces as the Cabinet's Cut list.
            let needed = load(project, *id)
                .map(|l| rail_pieces(&l.rails, &l.placements))
                .unwrap_or_default();
            let names = novo_layout::marks::structure_names(project, *id);
            for r in rails {
                let Some(key) = profile(r) else { continue };
                let min = needed
                    .iter()
                    .find(|p| key.0 == 0 && p.id == r.id.raw())
                    .map_or(r.length, |p| p.min.min(r.length));
                profiles.entry(key).or_default().push(Piece {
                    label: match names.get(&r.id.raw()) {
                        Some(name) => format!("{tag} {name}"),
                        None => tag.clone(),
                    },
                    min,
                    length: r.length,
                    id: r.id.raw(),
                });
            }
        }
        let mut sections = Vec::new();
        for (kind, title) in [
            (0, format!("DIN rail, bars of {stock:.0} mm")),
            (1, format!("Wiring duct, bars of {stock:.0} mm")),
        ] {
            let mut section = Section::new(
                &format!("bars-{kind}"),
                &title,
                vec![
                    Column::new("bar", "Bar", 8.0),
                    Column::new("profile", "Profile", 10.0),
                    Column::new("pieces", "Cut (cabinet, piece and length mm)", 46.0),
                    Column::new("used", "Used mm", 10.0).right(),
                    Column::new("left", "Left over mm", 12.0).right(),
                ],
            );
            let mut bar = 0;
            for ((_, name), pieces) in profiles.iter().filter(|((k, _), _)| *k == kind) {
                let cuts: Vec<novo_layout::stock::Piece> = pieces
                    .iter()
                    .map(|p| novo_layout::stock::Piece {
                        id: p.id,
                        min: p.min,
                        max: p.length,
                    })
                    .collect();
                let plan = novo_layout::stock::optimise(&cuts, bars);
                let label = |id: u64| {
                    pieces
                        .iter()
                        .find(|p| p.id == id)
                        .map_or("", |p| p.label.as_str())
                };
                let profile = if kind == 0 { "TH35" } else { name.as_str() };
                for b in &plan.bars {
                    bar += 1;
                    let used: f64 = b.cuts.iter().map(|c| c.length).sum();
                    let text = b
                        .cuts
                        .iter()
                        .map(|c| match c.part {
                            Some((n, of)) => {
                                format!("{} {:.0} ({n}/{of})", label(c.id), c.length)
                            }
                            None => format!("{} {:.0}", label(c.id), c.length),
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    section.push(
                        vec![
                            Cell::text(format!("{bar}")),
                            Cell::text(profile),
                            Cell::text(text),
                            Cell::number_or_text(format!("{used:.0}")),
                            Cell::number_or_text(format!("{:.0}", b.left)),
                        ],
                        b.cuts
                            .iter()
                            .map(|c| AnyId::Rail(RailId::from(c.id)))
                            .collect(),
                    );
                }
            }
            if !section.rows.is_empty() {
                sections.push(section);
            }
        }
        ReportOutput {
            report: Self::ID.to_owned(),
            title: self.title(),
            revision: project.revision(),
            sections,
        }
    }
}
