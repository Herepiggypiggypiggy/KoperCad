//! Guided walkthroughs of the shipped site examples: a few steps that say what each part of the
//! site is for, with the machine in question selected on the plan. The text is about the site as
//! the example builds it; which example a site is follows from its machines, so the walkthrough
//! is offered again after the window was closed.

use novo_site::model::{InstanceId, Site};

/// One step: what to read, and the machine to select while reading it.
pub(in crate::app) struct Step {
    pub title: &'static str,
    pub text: &'static str,
    pub focus: Option<&'static str>,
}

const fn step(title: &'static str, text: &'static str, focus: Option<&'static str>) -> Step {
    Step { title, text, focus }
}

const WAREHOUSE: &[Step] = &[
    step(
        "The site",
        "A panel room, a warehouse hall and a crane bay. Goods come in on one belt, leave on the next, are stacked by the palletiser and lifted by the crane.",
        None,
    ),
    step(
        "The PLC",
        "The PLC starts the belts and the palletiser on its digital outputs and reads the running feedback of both belts.",
        Some("PLC"),
    ),
    step(
        "The belts",
        "The green process link says that what leaves the infeed belt arrives on the outfeed belt. The checks refuse a link whose item does not fit.",
        Some("Infeed belt"),
    ),
    step(
        "The crane",
        "With the crane kit installed this is a bridge crane, and Generate draws its schematics. Without the kit a generic motor load stands in.",
        Some("Bay crane"),
    ),
    step(
        "Stopping",
        "The E-stop reports to the PLC, and the site safety function removes power from every drive. No reset point is named yet, which the findings say.",
        Some("E-stop"),
    ),
    step(
        "Generate",
        "Press Generate to see what will be written, then Generate the project: a site page, a page for each machine and the crane's drawings.",
        None,
    ),
];

const PUMPING: &[Step] = &[
    step(
        "The site",
        "Seed oil goes from a tank farm through duplex transfer pumps into three filling lines: bottles by volume, 200 l drums and 1000 l totes by weight.",
        None,
    ),
    step(
        "Tank and pumps",
        "The tank's low level signal protects the pumps from running dry. The duplex station runs one pump and keeps the other on standby.",
        Some("Transfer pumps"),
    ),
    step(
        "Bottle line",
        "The volumetric filler feeds the conveyor, labeller, case packer and palletiser. Each process link carries the item from one machine to the next.",
        Some("Filler"),
    ),
    step(
        "Drums and totes",
        "The drum and IBC fillers dose by weight. Their weight signals go to analog inputs of the bulk PLC, and full containers leave on heavy roller conveyors.",
        Some("Drum filler"),
    ),
    step(
        "Stopping",
        "One emergency stop function covers every drive on the line. The findings list what still needs a decision, such as the target performance level.",
        Some("E-stop"),
    ),
    step(
        "Generate",
        "Generate writes the site page and a page for each machine. A machine without a generator gets a page that says so, and the warnings in Findings name it.",
        None,
    ),
];

const WATER: &[Step] = &[
    step(
        "The site",
        "Raw water is pumped in, treated and filled into one litre bottles. The main board feeds the pumps and the packaging machines; two motor control centres supply the treatment skid, the filler and the conveyor.",
        None,
    ),
    step(
        "Intake and treatment",
        "The intake pumps deliver raw water to the treatment skid, which reports its flow to the water PLC on an analog input. A second booster set lifts the treated water to the pressure the filler needs.",
        Some("Water treatment"),
    ),
    step(
        "Motor control centres",
        "The red power links show what supplies each machine: an MCC feeder, or the main board for loads larger than a feeder. The checks compare voltage, current and feeder type.",
        Some("Water MCC"),
    ),
    step(
        "Filling line",
        "The water filler puts bottles on the conveyor; they are labelled, packed in cases and palletised.",
        Some("Filler"),
    ),
    step(
        "Stopping",
        "The plant emergency stop function removes power from every driven machine. The motor control centres stay live.",
        Some("E-stop"),
    ),
    step(
        "Generate",
        "Generate writes the site page and a page for each machine, with its connections. The warnings in Findings name the machines it cannot draw yet.",
        None,
    ),
];

/// The walkthrough of the example this site is, if it is one.
pub(in crate::app) fn steps_for(site: &Site) -> Option<&'static [Step]> {
    let has = |name: &str| site.instances.values().any(|i| i.name == name);
    if has("Water treatment") && has("Water MCC") {
        Some(WATER)
    } else if has("Oil tank") && has("Transfer pumps") {
        Some(PUMPING)
    } else if has("Infeed belt") && (has("Bay crane") || has("Crane (stand-in)")) {
        Some(WAREHOUSE)
    } else {
        None
    }
}

/// The machine a step selects. The warehouse's crane has two names, with the kit and without.
pub(in crate::app) fn focused(site: &Site, step: &Step) -> Option<InstanceId> {
    let name = step.focus?;
    let find = |name: &str| site.instances.values().find(|i| i.name == name);
    find(name)
        .or_else(|| (name == "Bay crane").then(|| find("Crane (stand-in)"))?)
        .map(|i| i.id)
}
