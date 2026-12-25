//! Stock bars: which pieces of DIN rail and wiring duct to saw from which bar, for every cabinet
//! together, and what is left over.

use std::collections::BTreeMap;

use novo_core::{AnyId, Project, Rail, RailId, RailKind, StructureId, Value};

use crate::report::{Dependencies, Report};
use crate::table::{Cell, Column, ReportOutput, Section};

/// Project property: length of a bought rail or duct bar, mm.
pub const STOCK_LENGTH_KEY: &str = "cabinet.stock_length_mm";
/// The usual bar length, used when the project states none.
pub const STOCK_LENGTH_MM: f64 = 2000.0;
/// Material the saw takes per cut, mm.
pub const KERF_MM: f64 = 3.0;

/// One table for DIN rail and one for wiring duct; a bar holds pieces of one profile only. The longest piece is placed first,
/// in the first bar it still fits; that is a good plan, not a proven best one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StockBars;

impl StockBars {
    pub const ID: &'static str = "stock_bars";
}

/// First fit, longest first. Returns the bars as lists of piece indexes; pieces longer than
/// `stock` are returned separately.
pub fn cut_plan(pieces: &[f64], stock: f64, kerf: f64) -> (Vec<Vec<usize>>, Vec<usize>) {
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_by(|a, b| pieces[*b].total_cmp(&pieces[*a]).then(a.cmp(b)));
    let (mut bars, mut too_long): (Vec<(f64, Vec<usize>)>, Vec<usize>) = Default::default();
    for i in order {
        let len = pieces[i];
        if len > stock + 1e-6 {
            too_long.push(i);
            continue;
        }
        // A bar's room counts a cut after every piece; the last one may end at the bar's end.
        match bars.iter_mut().find(|(left, _)| *left + 1e-6 >= len) {
            Some((left, list)) => {
                *left -= len + kerf;
                list.push(i);
            }
            None => bars.push((stock - len - kerf, vec![i])),
        }
    }
    (bars.into_iter().map(|b| b.1).collect(), too_long)
}

struct Piece {
    label: String,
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
        let stock = match project.info().properties.get(STOCK_LENGTH_KEY) {
            Some(Value::Float(f)) if f.is_finite() && *f > 0.0 => *f,
            Some(Value::Int(i)) if *i > 0 => *i as f64,
            _ => STOCK_LENGTH_MM,
        };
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
            for r in rails {
                let Some(key) = profile(r) else { continue };
                profiles.entry(key).or_default().push(Piece {
                    label: format!("{tag} {:.0}", r.length),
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
                    Column::new("pieces", "Cut (cabinet and length mm)", 46.0),
                    Column::new("used", "Used mm", 10.0).right(),
                    Column::new("left", "Left over mm", 12.0).right(),
                ],
            );
            let mut bar = 0;
            for ((_, name), pieces) in profiles.iter().filter(|((k, _), _)| *k == kind) {
                let lengths: Vec<f64> = pieces.iter().map(|p| p.length).collect();
                let (bars, too_long) = cut_plan(&lengths, stock, KERF_MM);
                let ids = |list: &[usize]| {
                    list.iter()
                        .map(|i| AnyId::Rail(RailId::from(pieces[*i].id)))
                        .collect()
                };
                let text = |list: &[usize]| {
                    list.iter()
                        .map(|i| pieces[*i].label.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let profile = if kind == 0 { "TH35" } else { name.as_str() };
                for list in &bars {
                    bar += 1;
                    let used: f64 = list.iter().map(|i| lengths[*i]).sum();
                    let left = (stock - used - KERF_MM * list.len() as f64).max(0.0);
                    section.push(
                        vec![
                            Cell::text(format!("{bar}")),
                            Cell::text(profile),
                            Cell::text(text(list)),
                            Cell::number_or_text(format!("{used:.0}")),
                            Cell::number_or_text(format!("{left:.0}")),
                        ],
                        ids(list),
                    );
                }
                for i in too_long {
                    section.push(
                        vec![
                            Cell::text("longer than a bar"),
                            Cell::text(profile),
                            Cell::text(pieces[i].label.clone()),
                            Cell::number_or_text(format!("{:.0}", lengths[i])),
                            Cell::Empty,
                        ],
                        ids(&[i]),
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
