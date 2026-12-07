//! IEC 61439 assembly documents and checks (lane C of the norms audit).
//!
//! What a panel builder owes besides the drawing: the ratings of the
//! assembly, the rating plate and documentation list, the design
//! verification record (one entry per verification item), the routine
//! verification record (one entry per item, signed per unit), and whether
//! the protective devices built in can take the prospective short-circuit
//! current at their place (breaking, service and making capacity, short-time
//! withstand, back-up protection).
//!
//! Pure functions and plain data. The project is read in [`store`]; the
//! engine takes plain values, so it is tested without a model.
//!
//! **Honesty.** KoperCAD calculates and records. It never says an assembly
//! complies: a design verification is the statement of the person who did the
//! test, comparison or assessment, and the record keeps their name, date and
//! reference. What the program computed is labelled `calculated`
//! (an estimate from planning values), what a person signed is `recorded`.
//! Clause numbers point into the norm; no norm text is kept here, and
//! numeric tables (peak factors, test voltages) are marked as to be checked
//! against the company's own licensed copy.
//!
//! | Module | Answers |
//! | --- | --- |
//! | [`ratings`] | The assembly's rated values and what the rating plate needs |
//! | [`short_circuit`] | Peak factor, rated peak, Icw / Icc against the prospective current, exemption from verification |
//! | [`breakers`] | Icu, Ics, Icm, Icw of each built-in device against the current at its place |
//! | [`verification`] | Design verification record and status per item |
//! | [`routine`] | Routine verification record and the dielectric test values |
//! | [`plate`] | Rating plate lines and the documentation list |
//! | [`store`] | Reading and writing it all in the project's properties |

pub mod analysis;
pub mod breakers;
pub mod heat;
pub mod plate;
pub mod ratings;
pub mod routine;
pub mod short_circuit;
pub mod store;
pub mod verification;

/// What a statement rests on. Shown next to every verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// Computed by KoperCAD from the drawing and the entered values: an
    /// estimate, not a verification.
    Calculated,
    /// Entered by a person, with name, date and reference.
    Recorded,
}

impl Basis {
    pub fn label(self) -> &'static str {
        match self {
            Basis::Calculated => "calculated (estimate)",
            Basis::Recorded => "recorded",
        }
    }
}

/// The shown form of a number: no trailing zeros.
pub(crate) fn num(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}
