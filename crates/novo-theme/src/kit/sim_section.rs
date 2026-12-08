//! The simulation panel contract (readiness plan section 5.2): every
//! simulation panel has the same four sections in the same order, Setup, Run,
//! Result and Display. [`sim_section`] draws one of them with the shared
//! header, so heat, airflow and the simulations after them look alike.

use egui::{CollapsingHeader, RichText, Ui};

use crate::{Palette, fonts};

/// The four sections, in the order a panel shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SimSection {
    /// What is simulated and its inputs (ordinary project data).
    Setup,
    /// Quality, the Run button, auto re-run, progress.
    Run,
    /// The key numbers, with honest labels.
    Result,
    /// What the canvas shows.
    Display,
}

impl SimSection {
    /// The four, in panel order.
    pub const ALL: [SimSection; 4] = [
        SimSection::Setup,
        SimSection::Run,
        SimSection::Result,
        SimSection::Display,
    ];

    /// The header text.
    pub fn title(self) -> &'static str {
        match self {
            SimSection::Setup => "Setup",
            SimSection::Run => "Run",
            SimSection::Result => "Result",
            SimSection::Display => "Display",
        }
    }
}

/// One section of a simulation panel under the shared header. `id` keeps its
/// open state apart from the same section of another panel.
pub fn sim_section<R>(
    ui: &mut Ui,
    id: &str,
    section: SimSection,
    default_open: bool,
    add_body: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let p = Palette::of(ui);
    let title = RichText::new(section.title())
        .family(fonts::strong_family())
        .color(p.text_primary);
    CollapsingHeader::new(title)
        .id_salt((id, section.title()))
        .default_open(default_open)
        .show(ui, add_body)
        .body_returned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sections_come_in_the_contract_order() {
        let names: Vec<_> = SimSection::ALL.iter().map(|s| s.title()).collect();
        assert_eq!(names, ["Setup", "Run", "Result", "Display"]);
        assert!(SimSection::Setup < SimSection::Display);
    }
}
