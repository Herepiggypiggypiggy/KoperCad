//! How a wire looks on the plate: its potential, the colour that goes with it and the lane it
//! travels in. One rule for the Cabinet's 2D plate, the 3D view and the pictures Claude reads,
//! so the three agree.
//!
//! Colours: L1 brown, L2 orange, L3 grey, N light blue, PE green, DC plus red, 0 V black, any
//! other wire a plain signal blue. The phase comes from the wire's potential; where the
//! schematic names none, from the pin names at its ends (L1/T1/U, L2/T2/V, L3/T3/W, and the
//! pairs 1-2, 3-4, 5-6 on a device that has all six). A name or pin is a model of the phase,
//! not a measurement: `Look::from_potential` says which one was used.

use novo_core::{Endpoint, Project, SymbolInstance, Wire};

/// The kind of conductor a wire is drawn as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conductor {
    L1,
    L2,
    L3,
    /// A line potential without a phase (a 24 V AC control supply).
    Ac,
    Neutral,
    Earth,
    DcPlus,
    DcMinus,
    /// The minus rail of a dual supply: below the 0 V reference, so not drawn or named 0 V.
    DcBelowZero,
    /// A wire on no supply potential.
    Signal,
}

impl Conductor {
    /// The short name shown on hover.
    pub fn label(self) -> &'static str {
        match self {
            Conductor::L1 => "L1",
            Conductor::L2 => "L2",
            Conductor::L3 => "L3",
            Conductor::Ac => "AC",
            Conductor::Neutral => "N",
            Conductor::Earth => "PE",
            Conductor::DcPlus => "DC +",
            Conductor::DcMinus => "0 V",
            Conductor::DcBelowZero => "DC -",
            Conductor::Signal => "Signal",
        }
    }

    /// The colour of the line, sRGB.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Conductor::L1 => [140, 80, 30],
            Conductor::L2 => [240, 140, 0],
            Conductor::L3 => [140, 140, 150],
            Conductor::Ac => [160, 100, 190],
            Conductor::Neutral => [90, 190, 235],
            Conductor::Earth => [0, 150, 60],
            Conductor::DcPlus => [210, 40, 40],
            Conductor::DcMinus => [0, 0, 0],
            Conductor::DcBelowZero => [40, 50, 120],
            Conductor::Signal => [60, 110, 200],
        }
    }
}

/// Where the conductor was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// The potential the netlist gives the wire's net.
    Potential,
    /// The names of the pins at the wire's ends.
    Pins,
    /// Nothing says; drawn as a signal wire.
    None,
}

/// A wire's conductor and how it was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub conductor: Conductor,
    pub basis: Basis,
}

fn phase_of(text: &str) -> Option<Conductor> {
    text.to_uppercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find_map(|t| match t {
            "L1" => Some(Conductor::L1),
            "L2" => Some(Conductor::L2),
            "L3" => Some(Conductor::L3),
            _ => None,
        })
}

fn six_pole(sym: &SymbolInstance) -> bool {
    (1..=6).all(|n| sym.pins.iter().any(|p| p.name == n.to_string()))
}

fn pin_phase(project: &Project, end: Endpoint) -> Option<Conductor> {
    let pr = end.as_pin()?;
    let sym = project.symbol(pr.symbol)?;
    let name = sym.pins.get(usize::from(pr.pin))?.name.to_uppercase();
    match name.as_str() {
        "L1" | "T1" | "U" | "U1" => Some(Conductor::L1),
        "L2" | "T2" | "V" | "V1" => Some(Conductor::L2),
        "L3" | "T3" | "W" | "W1" => Some(Conductor::L3),
        "1" | "2" if six_pole(sym) => Some(Conductor::L1),
        "3" | "4" if six_pole(sym) => Some(Conductor::L2),
        "5" | "6" if six_pole(sym) => Some(Conductor::L3),
        _ => None,
    }
}

impl Look {
    /// The look a wire gets when the model knows no potential for its net: the phase its
    /// number names, else the one its pin names stand for (L1/T1/U, L2/T2/V, L3/T3/W, and the
    /// pairs 1-2, 3-4, 5-6 on a device with all six), else a signal wire. Both are guesses and
    /// say so (`Basis::Pins`). A wire whose net has a potential takes the colour of that
    /// potential through `novo_checks::potential_look::wire_look`, which falls back here.
    pub fn from_pins(project: &Project, wire: &Wire) -> Look {
        wire.number
            .as_deref()
            .and_then(phase_of)
            .or_else(|| pin_phase(project, wire.from))
            .or_else(|| pin_phase(project, wire.to))
            .map_or(
                Look {
                    conductor: Conductor::Signal,
                    basis: Basis::None,
                },
                |c| Look {
                    conductor: c,
                    basis: Basis::Pins,
                },
            )
    }

    /// The look of a wire on a potential the model declared or carried to it.
    pub fn from_potential(conductor: Conductor) -> Look {
        Look {
            conductor,
            basis: Basis::Potential,
        }
    }
}

/// Gap between two lines that share a path, in plate millimetres, never less than this.
pub const LANE_MIN_MM: f64 = 2.2;
/// Clear space between the edges of two neighbouring lanes.
const LANE_AIR_MM: f64 = 0.6;

#[derive(Clone, Copy)]
struct Piece {
    wire: u64,
    index: usize,
    horizontal: bool,
    at: f64,
    lo: f64,
    hi: f64,
}

/// A duct as drawn on the plate: the rectangle the wires of its lanes must stay inside.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Band {
    fn horizontal(&self) -> bool {
        self.x1 - self.x0 >= self.y1 - self.y0
    }

    /// Room across the duct for the lane centres of wires `wire_mm` wide.
    fn room(&self, p: &Piece, wire_mm: f64) -> Option<f64> {
        let tol = 1.0;
        let (across_lo, across_hi, lo, hi) = if p.horizontal {
            (self.y0, self.y1, self.x0, self.x1)
        } else {
            (self.x0, self.x1, self.y0, self.y1)
        };
        if self.horizontal() != p.horizontal
            || p.at < across_lo - tol
            || p.at > across_hi + tol
            || p.hi < lo - tol
            || p.lo > hi + tol
        {
            return None;
        }
        Some(((across_hi - across_lo) - wire_mm).max(0.0))
    }

    /// The moves aside that keep an end of `p` inside this duct, where `p` leaves it
    /// crosswise; `None` when neither end lies in it.
    fn corner(&self, p: &Piece) -> Option<(f64, f64)> {
        let tol = 1.0;
        let (along_lo, along_hi, lo, hi) = if p.horizontal {
            (self.y0, self.y1, self.x0, self.x1)
        } else {
            (self.x0, self.x1, self.y0, self.y1)
        };
        let ends_here = |end: f64| end >= lo - tol && end <= hi + tol;
        (self.horizontal() != p.horizontal
            && p.at >= along_lo - tol
            && p.at <= along_hi + tol
            && (ends_here(p.lo) || ends_here(p.hi)))
        .then(|| ((along_lo - p.at).min(0.0), (along_hi - p.at).max(0.0)))
    }
}

/// Widest the lanes of a stretch outside every duct (the stubs to the terminals, the channels
/// along a rail) may spread, mm.
const FREE_SPREAD_MM: f64 = 10.0;

/// [`lane_shifts_in`] without ducts: lanes are as wide as the wires need.
pub fn lane_shifts(
    routes: &[(u64, Vec<(f64, f64)>)],
    width: &dyn Fn(u64) -> f64,
) -> std::collections::HashMap<(u64, usize), f64> {
    lane_shifts_bounded(routes, width, None)
}

/// The sideways shift, in plate mm, of every wire segment that shares a stretch of path with
/// another, keyed by (wire, segment index). A segment alone on its path has no entry. Wires
/// are ordered by id so a wire keeps its lane while others come and go elsewhere. `width`
/// gives a wire's drawn width in mm, so thick wires get wider lanes and never touch.
///
/// The lanes of a stretch that runs along a duct stay inside it: when more wires share it than
/// fit side by side, the pitch shrinks and the wires lie over one another (the duct's fill
/// says how full it is). A stretch outside every duct spreads at most [`FREE_SPREAD_MM`].
pub fn lane_shifts_in(
    routes: &[(u64, Vec<(f64, f64)>)],
    width: &dyn Fn(u64) -> f64,
    ducts: &[Band],
) -> std::collections::HashMap<(u64, usize), f64> {
    lane_shifts_bounded(routes, width, Some(ducts))
}

fn lane_shifts_bounded(
    routes: &[(u64, Vec<(f64, f64)>)],
    width: &dyn Fn(u64) -> f64,
    ducts: Option<&[Band]>,
) -> std::collections::HashMap<(u64, usize), f64> {
    let mut pieces: Vec<Piece> = Vec::new();
    for (wire, pts) in routes {
        for (index, w) in pts.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            if (a.1 - b.1).abs() < 1e-6 && (a.0 - b.0).abs() > 1e-6 {
                pieces.push(Piece {
                    wire: *wire,
                    index,
                    horizontal: true,
                    at: a.1,
                    lo: a.0.min(b.0),
                    hi: a.0.max(b.0),
                });
            } else if (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() > 1e-6 {
                pieces.push(Piece {
                    wire: *wire,
                    index,
                    horizontal: false,
                    at: a.0,
                    lo: a.1.min(b.1),
                    hi: a.1.max(b.1),
                });
            }
        }
    }
    let mut out = std::collections::HashMap::new();
    for p in &pieces {
        let mut mates: Vec<&Piece> = pieces
            .iter()
            .filter(|q| {
                q.horizontal == p.horizontal
                    && (q.at - p.at).abs() < LANE_MIN_MM * 0.5
                    && q.lo < p.hi - 0.5
                    && p.lo < q.hi - 0.5
            })
            .collect();
        if mates.len() < 2 {
            continue;
        }
        mates.sort_by_key(|q| (q.wire, q.index));
        // One pitch for the whole group, so the lanes are evenly spaced.
        let widest = mates.iter().map(|q| width(q.wire)).fold(0.0_f64, f64::max);
        let mut pitch = (widest + LANE_AIR_MM).max(LANE_MIN_MM);
        // How far the lanes may move aside to either side of where they run.
        let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
        if let Some(ducts) = ducts {
            let room = ducts
                .iter()
                .filter_map(|d| d.room(p, widest))
                .fold(None, |m: Option<f64>, r| Some(m.map_or(r, |m| m.max(r))));
            if room.is_none() {
                // A stretch from one duct to another: its corners stay in them.
                for d in ducts {
                    for q in &mates {
                        if let Some((a, b)) = d.corner(q) {
                            (low, high) = (low.max(a), high.min(b));
                        }
                    }
                }
            }
            pitch = pitch.min(room.unwrap_or(FREE_SPREAD_MM) / (mates.len() as f64 - 1.0));
        }
        let gaps = mates.len() as f64 - 1.0;
        pitch = pitch.min((high - low).max(0.0) / gaps);
        let half = gaps * pitch / 2.0;
        let middle = 0.0_f64.max(low + half).min(high - half);
        let rank = mates
            .iter()
            .position(|q| q.wire == p.wire && q.index == p.index)
            .unwrap_or(0);
        out.insert(
            (p.wire, p.index),
            middle + (rank as f64 - gaps / 2.0) * pitch,
        );
    }
    out
}

/// One segment: horizontal, the line it lies on after the shift, its two ends.
type Line = (bool, f64, (f64, f64), (f64, f64));

/// The wire with its shared stretches moved aside. Neighbouring pieces meet at the corner of
/// their moved lines, so every part stays horizontal or vertical; the two ends stay on their
/// terminals.
pub fn shifted(
    pts: &[(f64, f64)],
    wire: u64,
    shifts: &std::collections::HashMap<(u64, usize), f64>,
) -> Vec<(f64, f64)> {
    if pts.len() < 2 || shifts.is_empty() {
        return pts.to_vec();
    }
    // (horizontal, across, from, to) per segment; a diagonal segment is left as it is.
    if pts
        .windows(2)
        .any(|w| (w[0].0 - w[1].0).abs() > 1e-6 && (w[0].1 - w[1].1).abs() > 1e-6)
    {
        return pts.to_vec();
    }
    let lines: Vec<Line> = pts
        .windows(2)
        .enumerate()
        .map(|(i, w)| {
            let d = shifts.get(&(wire, i)).copied().unwrap_or(0.0);
            let horizontal = (w[0].1 - w[1].1).abs() < 1e-6;
            let across = if horizontal { w[0].1 + d } else { w[0].0 + d };
            (horizontal, across, w[0], w[1])
        })
        .collect();
    let mut out = vec![pts[0]];
    let first = &lines[0];
    out.push(if first.0 {
        (first.2.0, first.1)
    } else {
        (first.1, first.2.1)
    });
    for pair in lines.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if a.0 != b.0 {
            let (h, v) = if a.0 { (a, b) } else { (b, a) };
            out.push((v.1, h.1));
        } else {
            let at = a.3;
            if a.0 {
                out.push((at.0, a.1));
                out.push((at.0, b.1));
            } else {
                out.push((a.1, at.1));
                out.push((b.1, at.1));
            }
        }
    }
    let last = &lines[lines.len() - 1];
    out.push(if last.0 {
        (last.3.0, last.1)
    } else {
        (last.1, last.3.1)
    });
    out.push(*pts.last().unwrap_or(&pts[0]));
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn narrow(_: u64) -> f64 {
        3.0
    }

    #[test]
    fn two_wires_on_one_path_get_two_lanes_and_a_lone_wire_none() {
        let routes = vec![
            (1, vec![(0.0, 10.0), (100.0, 10.0)]),
            (2, vec![(20.0, 10.0), (120.0, 10.0)]),
            (3, vec![(0.0, 50.0), (100.0, 50.0)]),
        ];
        let s = lane_shifts(&routes, &narrow);
        let (a, b) = (s[&(1, 0)], s[&(2, 0)]);
        assert!((b - a - 3.6).abs() < 1e-9, "lanes {a} {b}");
        assert!(!s.contains_key(&(3, 0)));
    }

    #[test]
    fn lanes_stay_inside_their_duct() {
        // 40 wires in a duct 20 mm across, centre line y = 50.
        let routes: Vec<(u64, Vec<(f64, f64)>)> = (0..40)
            .map(|w| (w, vec![(0.0, 50.0), (100.0, 50.0)]))
            .collect();
        let duct = Band {
            x0: 0.0,
            y0: 40.0,
            x1: 200.0,
            y1: 60.0,
        };
        let free = lane_shifts(&routes, &narrow);
        assert!(free.values().any(|d| d.abs() > 40.0));
        let s = lane_shifts_in(&routes, &narrow, &[duct]);
        assert_eq!(s.len(), 40);
        for d in s.values() {
            assert!(d.abs() <= 10.0 - 1.5 + 1e-9, "lane {d} leaves the duct");
        }
        // Outside any duct the spread is capped too.
        let s = lane_shifts_in(&routes, &narrow, &[]);
        assert!(s.values().all(|d| d.abs() <= 5.0 + 1e-9));
    }

    #[test]
    fn a_stretch_between_two_ducts_stays_within_their_ends() {
        // Both ducts end at x = 100, where two wires cross from one to the other.
        let ducts = [(0.0, 20.0), (90.0, 110.0)].map(|(y0, y1)| Band {
            x0: 0.0,
            y0,
            x1: 100.0,
            y1,
        });
        let path = vec![(0.0, 10.0), (100.0, 10.0), (100.0, 100.0), (0.0, 100.0)];
        let routes = vec![(1, path.clone()), (2, path)];
        let s = lane_shifts_in(&routes, &narrow, &ducts);
        let (a, b) = (s[&(1, 1)], s[&(2, 1)]);
        assert!(a <= 1e-9 && b <= 1e-9, "lanes {a} {b} pass the duct ends");
        assert!((b - a - 3.6).abs() < 1e-9, "lanes {a} {b}");
    }

    #[test]
    fn a_thick_wire_widens_the_lane_pitch() {
        let routes = vec![
            (1, vec![(0.0, 10.0), (100.0, 10.0)]),
            (2, vec![(0.0, 10.0), (100.0, 10.0)]),
        ];
        let thick = |w: u64| if w == 1 { 9.0 } else { 3.0 };
        let s = lane_shifts(&routes, &thick);
        assert!((s[&(2, 0)] - s[&(1, 0)] - 9.6).abs() < 1e-9);
    }

    #[test]
    fn shifted_wires_stay_square_and_keep_their_terminals() {
        let pts = vec![(0.0, 0.0), (0.0, 10.0), (50.0, 10.0), (50.0, 30.0)];
        let mut shifts = HashMap::new();
        shifts.insert((7, 1), 3.0);
        let out = shifted(&pts, 7, &shifts);
        assert_eq!(out.first(), pts.first());
        assert_eq!(out.last(), pts.last());
        for w in out.windows(2) {
            assert!(
                (w[0].0 - w[1].0).abs() < 1e-9 || (w[0].1 - w[1].1).abs() < 1e-9,
                "diagonal piece {w:?}"
            );
        }
        assert!(out.iter().any(|p| (p.1 - 13.0).abs() < 1e-9));
    }

    #[test]
    fn phase_names_are_read_as_whole_words() {
        assert_eq!(phase_of("L1"), Some(Conductor::L1));
        assert_eq!(phase_of("-X1:L3"), Some(Conductor::L3));
        assert_eq!(phase_of("PLC1"), None);
        assert_eq!(phase_of("24V"), None);
    }
}
