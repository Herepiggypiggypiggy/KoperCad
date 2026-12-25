//! Real pumps out of the parts library: rows that carry the points of the maker's curve in
//! [`CURVE_DATA`], and which of them suit a station.

use novo_core::Value;
use novo_parts::{Catalog, CatalogPart};

/// The technical value of a part with the points of its curve: `0 12; 6 11; 12 9.9`, flow in m3/h and
/// head in m.
pub const CURVE_DATA: &str = "pump_curve";
/// A pump whose head at the design flow is more than this many times the wanted head is not offered:
/// it would run far out on its curve or be throttled (planning).
const MOST_HEAD: f64 = 1.4;

/// One pump with its curve.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryPump {
    /// Maker and type.
    pub name: String,
    pub description: String,
    /// Rated power of its motor, kW; 0 when the part does not say it.
    pub rated_kw: f64,
    /// Flow in m3/h and head in m, by flow.
    pub points: Vec<(f64, f64)>,
    /// Where the values were read.
    pub source: String,
}

/// Reads `0 12; 6 11`; `None` when it is not a curve.
pub fn parse_points(text: &str) -> Option<Vec<(f64, f64)>> {
    let points: Vec<(f64, f64)> = text
        .split(';')
        .map(|pair| {
            let mut numbers = pair.split_whitespace().map(str::parse::<f64>);
            match (numbers.next(), numbers.next(), numbers.next()) {
                (Some(Ok(q)), Some(Ok(h)), None) => Some((q, h)),
                _ => None,
            }
        })
        .collect::<Option<_>>()?;
    let rises = points.windows(2).all(|w| w[0].0 < w[1].0);
    (rises && super::pump_set::fit(&points).is_ok()).then_some(points)
}

impl LibraryPump {
    fn of(part: &CatalogPart) -> Option<LibraryPump> {
        let Some(Value::Text(curve)) = part.data.get(CURVE_DATA) else {
            return None;
        };
        let rated_kw = match part.data.get("rated_power_kw") {
            Some(Value::Float(kw)) => *kw,
            Some(Value::Int(kw)) => *kw as f64,
            _ => 0.0,
        };
        Some(LibraryPump {
            name: format!("{} {}", part.manufacturer, part.order_number),
            description: part.description.clone(),
            rated_kw,
            points: parse_points(curve)?,
            source: part
                .provenance
                .as_ref()
                .map(|p| p.licence_note.clone())
                .unwrap_or_default(),
        })
    }

    /// Head at a flow, between the points of the table; `None` outside them.
    pub fn head_at(&self, flow_m3h: f64) -> Option<f64> {
        self.points.windows(2).find_map(|w| {
            let ((q0, h0), (q1, h1)) = (w[0], w[1]);
            (q0..=q1)
                .contains(&flow_m3h)
                .then(|| h0 + (h1 - h0) * (flow_m3h - q0) / (q1 - q0))
        })
    }
}

/// The pumps of a parts library that have a curve.
pub fn pumps_of(catalog: &Catalog) -> Vec<LibraryPump> {
    catalog.parts().iter().filter_map(LibraryPump::of).collect()
}

/// The pumps that reach `head_m` at `flow_m3h` within the table of their maker, with the head they
/// give there: the smallest motor first, then the least head to spare.
pub fn suitable(pumps: &[LibraryPump], flow_m3h: f64, head_m: f64) -> Vec<(&LibraryPump, f64)> {
    let mut out: Vec<(&LibraryPump, f64)> = pumps
        .iter()
        .filter_map(|p| Some((p, p.head_at(flow_m3h)?)))
        .filter(|(_, h)| (head_m..=MOST_HEAD * head_m).contains(h))
        .collect();
    out.sort_by(|a, b| {
        a.0.rated_kw
            .total_cmp(&b.0.rated_kw)
            .then(a.1.total_cmp(&b.1))
            .then(a.0.name.cmp(&b.0.name))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit() -> Vec<LibraryPump> {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../addons/process-pumping/pack/data/parts/pumps.parts.toml");
        let rows = novo_parts::parse_parts_file(&std::fs::read_to_string(file).unwrap()).unwrap();
        let count = rows.len();
        let pumps: Vec<LibraryPump> = rows.iter().filter_map(LibraryPump::of).collect();
        assert_eq!(pumps.len(), count, "every row has a curve that reads");
        pumps
    }

    #[test]
    fn only_a_falling_curve_reads() {
        assert_eq!(
            parse_points("0 12; 6 11; 12 9.9"),
            Some(vec![(0.0, 12.0), (6.0, 11.0), (12.0, 9.9)])
        );
        for bad in ["", "0 12", "0 12; 6", "6 11; 0 12", "0 5; 6 11", "0 a; 6 1"] {
            assert_eq!(parse_points(bad), None, "{bad}");
        }
    }

    /// Spot checks against the makers' tables, read again by eye.
    #[test]
    fn the_kit_carries_the_tables_of_the_makers() {
        let pumps = kit();
        assert!(pumps.len() > 150);
        let head = |name: &str, q: f64| {
            pumps
                .iter()
                .find(|p| p.name == name)
                .unwrap_or_else(|| panic!("{name}"))
                .head_at(q)
        };
        assert_eq!(head("Pedrollo VXC 40/50", 30.0), Some(14.7));
        assert_eq!(head("Calpeda NM 50/12A/B", 42.0), Some(22.5));
        assert_eq!(head("Calpeda NMS 100/250A", 300.0), Some(67.0));
        assert_eq!(head("Lowara 10SV04", 8.0), Some(39.9));
        assert_eq!(head("Lowara 33SV2", 30.0), Some(39.0));
        // Nothing is made up past the ends of a table.
        assert_eq!(head("Pedrollo VXC 40/50", 70.0), None);
        for p in &pumps {
            assert!(
                p.rated_kw > 0.0 && p.source.contains("https://"),
                "{}",
                p.name
            );
            // The smooth curve the live view runs on stays near the table. The straight curves of the
            // vortex impellers fit it worst, 14 % of the head without flow; the curves window says how
            // far off the smooth curve is.
            let (_, off) = super::super::pump_set::fit(&p.points).unwrap();
            assert!(off < 0.14 * p.points[0].1, "{} is {off:.1} m off", p.name);
        }
    }

    #[test]
    fn the_smallest_pump_that_reaches_the_point_comes_first() {
        let pumps = kit();
        let found = suitable(&pumps, 36.0, 15.0);
        assert!(!found.is_empty());
        assert!(found.iter().all(|(_, h)| (15.0..=21.0).contains(h)));
        assert!(found.windows(2).all(|w| w[0].0.rated_kw <= w[1].0.rated_kw));
        assert!(suitable(&pumps, 5000.0, 15.0).is_empty());
    }
}
