//! Wire classes, how loud and how sensitive each is, and the planning
//! distances between them.
//!
//! The numbers are planning values from common installation practice (the
//! kind of table a cabling guide prints), written down in our own words and
//! **not verified against a standard**. Every one can be overridden per
//! project (`emc.distance.<aggressor>.<victim>_mm`).

/// The class list lives in `novo-routing`, which needs it to send wires through hinge loops.
pub use novo_routing::wire_class::EmcClass;

/// Planning distance in mm that two unshielded runs of these classes keep
/// when they run parallel. 0 when the pair is not judged. Symmetric.
pub fn default_distance_mm(a: EmcClass, b: EmcClass) -> f64 {
    use EmcClass::*;
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    match (lo, hi) {
        (Motor, Control) => 200.0,
        (Motor, Analog) => 300.0,
        (Motor, Fieldbus) => 300.0,
        (Motor, Safety) => 200.0,
        (Power, Control) => 100.0,
        (Power, Analog) => 200.0,
        (Power, Fieldbus) => 200.0,
        (Power, Safety) => 100.0,
        (Control, Analog) => 50.0,
        (Control, Fieldbus) => 50.0,
        (Control, Safety) => 30.0,
        _ => 0.0,
    }
}

/// How far a shield cuts the distance a run needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Termination {
    /// Shield bonded all round at the gland or a shield bar.
    Full360,
    /// Shield led away on a wire of this length in mm.
    Pigtail(f64),
    /// Shield not connected at this end.
    Open,
    /// The project does not say.
    Unknown,
}

/// A cable shield and how both ends are made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shield {
    pub a: Termination,
    pub b: Termination,
}

impl Shield {
    /// Factor on the planning distance: 1 means no help from the shield.
    /// Both ends all round 0.25; a pigtail at an end helps less; one end
    /// bonded about 0.6; unknown ends are not counted. A pigtail counts as
    /// short when it is at most `pigtail_max_mm` (the `emc.pigtail_max_mm` parameter).
    pub fn factor(&self, pigtail_max_mm: f64) -> f64 {
        let end = |t: Termination| match t {
            Termination::Full360 => 2,
            Termination::Pigtail(mm) if mm <= pigtail_max_mm => 1,
            _ => 0,
        };
        match end(self.a) + end(self.b) {
            4 => 0.25,
            3 => 0.4,
            2 => 0.6,
            1 => 0.8,
            _ => 1.0,
        }
    }

    /// Both ends bonded all round.
    pub fn is_full(&self) -> bool {
        self.a == Termination::Full360 && self.b == Termination::Full360
    }
}
