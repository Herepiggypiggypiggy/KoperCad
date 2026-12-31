//! Putting a language onto report data, templates and laid-out pages.

use crate::designer::{Element, Fields, Rendered, Template, render};
use crate::page::PageLayout;
use crate::table::{Cell, ReportOutput, Section};

use super::translator::Translator;

/// Section titles that are fixed text of the program, not names from the
/// project (a strip's tag, a cable's number). Only these are translated
/// and counted as missing.
pub const FIXED_SECTION_TITLES: &[&str] = &[
    "My reports",
    "CPU and interface modules",
    "Channel symbols without a PLC card (no address yet)",
    "Title page",
    "Revisions",
    "Structure overview",
    "General information",
    "Project information",
    "Check before cutting",
    "Checks",
    "Progress per cabinet",
    "Progress per page",
    "Devices without parts",
    "Duct fill",
    "Wires (distinct numbers)",
    "Cables",
    "Ferrule standard used",
    "Ferrules",
    "Ferrules to crimp",
    "Overview",
    "Panels",
    "Punch list",
    "Sign-off",
    "Summary",
    "What to pull",
    "Wire ends without a ferrule",
    "Wire stock",
    "Wires to cut",
    "Rating plate and technical data",
    "Documentation (clause 6.2)",
    "Short-circuit rating (10.11), calculated",
    "Built-in protective devices (10.6), calculated",
    "Design verification (clause 10)",
    "Notes",
    "Document control",
    "Calculation summary",
    "Risk assessment",
    "Safety requirements",
    "Safety requirements, levels and times",
    "Validation plan and records",
    "Glands and holes in all cabinets",
    "Build progress",
    "Recommended spare parts",
];

/// Section titles that are fixed text with project numbers filled in, as
/// `{name}` patterns. Translated through the same pattern entries.
pub const FIXED_SECTION_TITLE_PATTERNS: &[&str] = &[
    "What to pull · {estimated} of {total} lengths are estimates (~): measure on the plate",
    "{n} connections between device pins (supply and PE leads: see Wire production)",
    "{n} connections between device pins (supply and PE leads: see Wire production). \"door, no gap\": add the plate-to-door distance and the hinge loop",
    "Summary · {n} wires (device pin to device pin, plus supply and PE leads)",
    "Wires to cut · {n} (device pin to device pin, plus supply and PE leads)",
    "Wire labels · {n} (one per wire end: two for each wire to cut; in wire list order, not by number)",
    "Routine verification (clause 11), unit {unit}",
    "{tag}  Weight and lifting",
    "{tag}  Cable entry schedule",
    "{tag}  Spare capacity",
    "{tag}  Enclosure order sheet",
    "PLC station {station}",
];

fn matches_pattern(pattern: &str, text: &str) -> bool {
    super::translator::fills(pattern, text)
}

/// Whether a section title is fixed program text: one of
/// [`FIXED_SECTION_TITLES`] or a filled-in [`FIXED_SECTION_TITLE_PATTERNS`].
pub fn is_fixed_title(title: &str) -> bool {
    FIXED_SECTION_TITLES.contains(&title)
        || FIXED_SECTION_TITLE_PATTERNS
            .iter()
            .any(|pattern| matches_pattern(pattern, title))
}

/// Cell texts that are fixed words of the program, not project data: the
/// status words, check names and notes the reports write themselves. A cell
/// is translated only when all of it is one of these (or fills a
/// [`FIXED_CELL_PATTERNS`] entry), so a tag or a part name is never touched.
pub const FIXED_CELL_TEXTS: &[&str] = &[
    "size: see maker's drawing",
    "positions not given, see the maker's drawing",
    "Gland plate not readable",
    "Opening with a problem",
    "see the Cabinet",
    "reaches past the cut-out",
    "Outside size, width x height x depth",
    "Inside size, width x height x depth",
    "Hole positions",
    "Devices on the door",
    "Cut-out in the door",
    "Door devices, hole not stated",
    "see the cable entry schedule",
    "Use a lifting device; weigh it first.",
    "estimate, can be more",
    "of what is listed",
    "Not weighed",
    "enclosure shell and door: no enclosure size",
    "mounting plate: none set",
    "busbars",
    "rails and ducts fitted at the factory",
    "frame, side panels, plinth, outside cables",
    "PLC module",
    "not wired yet",
    "cable diameter estimated",
    "Bench output > Kitting",
    "Rails fitted at delivery",
    "Ducts fitted at delivery",
    "Holes, bottom",
    "Holes, top",
    "Holes, left",
    "Holes, right",
    "Holes, roof",
    "Holes, floor",
    "NFPA-style (not verified)",
    "PL below a",
    "below SIL 1",
    "SIL below SIL 1",
    "Met",
    "NOT met",
    "Not rated",
    "Standards followed",
    "Status of the pack",
    "Complete",
    "Not met",
    "Finding",
    "ISO 13849-1 (simplified method), IEC 62061, IEC 60204-1, ISO 13850; risk graph of ISO 13849-1 annex A; editions to be confirmed in the licensed copy",
    "Not a certification and not a declaration of conformity. Levels and PFHd are KoperCAD estimates (ISO 13849-1 simplified method, IEC 62061 closed-form); anything recorded by a person is that person's statement. Confirm the figures that matter in SISTEMA or a licensed copy of the standards and have the machine assessed by a competent person.",
    "Note",
    "N/A",
    "Run",
    "Labelled",
    "Tested",
    "Continuity",
    "Torque",
    "Commissioning engineer",
    "Minor",
    "Major",
    "Blocking",
    "safety",
    "slot shared",
    "Open",
    "Fixed",
    "Verified",
    "Won't fix",
    "Checks",
    "Passed",
    "Failed",
    "Pending",
    "Project",
    "Description",
    "Customer",
    "Order number",
    "Site",
    "Revision",
    "Issue date",
    "Drawn by",
    "Approved by",
    "Drawing standard",
    "Supply voltage",
    "Supply short-circuit current",
    "Control voltage",
    "Drawn pages",
    "Devices",
    "Wires",
    "Terminals",
    "Cables",
    "Safe working load",
    "Span",
    "Lifting height",
    "Duty classification",
    "Enclosure",
    "Plant",
    "Location",
    "No revision issued yet",
    "(no part)",
    "door, no gap",
    "door + depth (spec)",
    "~ routed (catalogue)",
    "~ door + depth (catalogue)",
    "~ door, spec has no depth",
    "estimate",
    "~ estimate",
    "~ free air",
    "free air",
    "routed",
    "routed, no depth",
    "cable length",
    "to entry + stated outside",
    "stated distance",
    "Built by (name)",
    "Cut DIN rail",
    "Cut Wiring duct",
    "Door",
    "Floor",
    "Left",
    "Plate2",
    "Plate3",
    "Plate4",
    "Right",
    "Roof",
    "No enclosure has a mounting plate yet. Create a cabinet and set its plate on the Cabinet canvas.",
    "Blocking punch items",
    "Cross-section not set: give the wire a size",
    "Devices are inside the plate margin",
    "Devices keep their clearances",
    "Done %",
    "Ducts are clear of rails and devices",
    "Every device of the cabinet is on the plate",
    "Every drill pattern could be read",
    "Every terminal is tightened",
    "Ferrule switched off on the wire (none)",
    "Labels are fixed and readable",
    "Mounting plate",
    "No device overlaps another",
    "No holes or cut-outs to make",
    "Not applicable",
    "Open punch items",
    "Part sizes are known",
    "Rails are long enough",
    "Ready for sign-off",
    "Reviewed by",
    "Total",
    "Wire lengths are measured, not estimated",
    "Wiring compared with the schematic",
    "Yes",
    "free",
    "horizontal",
    "no",
    "no wires in this cabinet",
    "ok",
    "overfull",
    "plate",
    "unsized",
    "vertical",
    "yes",
    "Standard",
    "Assembly manufacturer",
    "Type designation or number",
    "Serial number",
    "Date of manufacture",
    "Rated operational voltage Un",
    "Rated insulation voltage Ui",
    "Rated impulse withstand Uimp",
    "Rated current of the assembly InA",
    "Rated diversity factor",
    "Rated frequency",
    "Rated short-time withstand Icw",
    "Duration of Icw",
    "Conditional short-circuit current Icc",
    "Short-circuit protective device for Icc",
    "Degree of protection (IP)",
    "Earthing system",
    "Pollution degree",
    "Highest ambient temperature",
    "Indoor or outdoor",
    "Protection class (I or II)",
    "Form of internal separation",
    "indoor",
    "outdoor",
    "MISSING",
    "default",
    "entered",
    "not entered",
    "Problem",
    "Circuit diagrams",
    "Device and part list",
    "Wire and terminal lists",
    "Rating plate data",
    "Design verification record",
    "Routine verification record",
    "Instructions for transport, installation and operation",
    "Maintenance instructions",
    "Drawing set (Handover)",
    "Parts list (Handover)",
    "Wire list, Terminal plan (Handover)",
    "This record",
    "no: supply it",
    "Prospective current at the incoming terminals",
    "Peak factor n and peak current",
    "Covered by",
    "No verification needed because",
    "Fails",
    "Check",
    "OK",
    "no rating covers it",
    "Strength of materials and parts, mechanical operation",
    "Clearances and creepage distances",
    "Protection against electric shock and protective circuit",
    "Incorporation of switching devices and components",
    "Internal electrical circuits and connections",
    "Terminals for external conductors",
    "Dielectric properties",
    "Temperature rise",
    "Short-circuit withstand",
    "Electromagnetic compatibility",
    "Degree of protection of the enclosure",
    "Incorporation of built-in components",
    "Mechanical operation",
    "Wiring, operational performance and function",
    "Incomplete",
    "Calculated",
    "Recorded",
    "Value below minimum",
    "Summary",
    "10.11 also needs no verification",
    "Disclaimer",
    "Not a declaration of conformity. 'Calculated' lines are KoperCAD estimates from the drawing and entered values; 'Recorded' lines are statements of the named person. Table values (peak factors, dielectric test voltages) are KoperCAD's own copy: check them against the licensed edition of IEC 61439-1 before signing.",
    "auxiliary circuits fed from a transformer of at most 10 kVA (1.6 kVA below 110 V secondary) with at least 4 % impedance, and converter outputs whose electronic short-circuit protection limits the cut-off to 17 kA",
    "the prospective short-circuit current at the supply is not entered (Protection window), so the rating is not compared",
    "Ui is below Un",
    "device rating questions open (see the device table)",
    "no prospective short-circuit current entered, device ratings not compared",
    "heat calculation incomplete: data or statements missing (state them in Check > Calculations > Assembly heat)",
    "Ics not entered, the service capacity is not checked",
    "the release has a delay but Icw is not entered",
    "category A has no short-time withstand rating, yet the release is delayed",
    "utilisation category not entered (A: no delay, B: with short-time withstand)",
    "Intended use and misuse",
    "Space limits",
    "Time limits",
    "Manual",
    "Automatic",
    "Negligible",
    "Low",
    "Medium",
    "High",
    "Very high",
    "Trigger",
    "Reset",
    "Response time",
    "Fault",
    "Outdated, test again",
    "Specification",
    "Safe design",
    "Safeguard",
    "Information",
    "power is removed at once (stop category 0)",
    "Power is removed at once (stop category 0)",
    "the machine is brought to a controlled stop, then power is removed (stop category 1)",
    "The machine is brought to a controlled stop, then power is removed (stop category 1)",
    "the machine stops with power kept on the drives (stop category 2)",
    "The machine stops with power kept on the drives (stop category 2)",
    "the machine reaches its safe state",
    "The machine reaches its safe state",
    "the trigger of the function",
    "Release the trigger, reset, then start",
    "Measure the response time",
    "Releasing the trigger does not start anything. Reset alone does not start anything. The machine runs only after a deliberate start.",
    "The machine may restart on reset, as the function states.",
    "The machine does not restart by itself; a start command is needed.",
    "The longest time is within the response time the safety requirements allow (and the stopping distance calculation used).",
    "With this category one fault may lose the function. Record what happens and that the fault is found by the proof test or inspection before the next demand.",
    "Logic",
    "Actuator",
    "automatic",
    "setup",
    "manual",
    "maintenance",
    "Power is removed at once (stop category 0).",
    "The machine is brought to a controlled stop, then power is removed (stop category 1).",
    "The machine stops with power kept on the drives (stop category 2).",
    "The machine reaches its safe state.",
    "automatic, setup",
    "automatic, manual",
    "automatic, maintenance",
    "setup, manual",
    "setup, maintenance",
    "manual, maintenance",
    "automatic, setup, manual",
    "automatic, setup, maintenance",
    "automatic, manual, maintenance",
    "setup, manual, maintenance",
    "automatic, setup, manual, maintenance",
    "Enclosure shell and door (steel sheet)",
    "Mounting plate (steel sheet)",
    "DIN rails",
    "Wiring ducts with covers",
    "Wires routed on the plate",
    "Lifting",
    "Devices' centre of weight",
    "Estimated part",
    "Before lifting",
    "keep people out from under the load",
    "on the door",
    "on the left wall",
    "on the right wall",
    "on the roof",
    "on the floor",
    "on the mounting plate",
    "Wiring: Protective earth",
    "Wiring: Power",
    "Wiring: 24 V supply",
    "Wiring: Signals",
    "a check failed",
    "Cabinet > Size enclosure",
    "Weigh it first, then decide how to carry it.",
    "own rule",
    "stated",
    "spare",
    "shielded",
    "shielded, EMC gland",
    "proposed",
    "no entry",
    "from back: middle of the cabinet, depth not stated",
    "does not fit",
    "All rails",
    "free = spare terminals",
    "free = not drawn",
    "Fuse link",
    "Protective device",
    "Contactor or relay",
    "Lamp",
    "Switch or button",
    "Power supply",
    "Kitting: pick list",
    "Series",
    "Article",
    "with door",
    "none",
    "Enclosure size",
    "not set",
    "measured on the mounting plate",
    "Entry not readable",
    "Plate setback from the back",
];

/// Fixed cell texts with project numbers or names filled in, as `{name}`
/// patterns.
pub const FIXED_CELL_PATTERNS: &[&str] = &[
    "{n} wires, {m} m",
    "1 wire, {m} m",
    "{d} (middle)",
    "{tag} has no outside diameter, so {name} cannot be checked",
    "{tag} (outside diameter {od} mm) does not fit {name} ({size})",
    "{tag} (outside diameter {od} mm, estimated) does not fit {name} ({size})",
    "{tag} is shielded but {name} is not an EMC gland",
    "Terminal strip {tag}",
    "{x} mm from left, {y} mm from top",
    "{x} mm from left, {y} mm from top to the centre",
    "{x} mm from left, {y} mm from back to the centre",
    "{x} mm from back, {y} mm from top to the centre",
    "{x} mm from left, {y} mm from back (middle, not stated) to the centre",
    "{x} mm from back (middle, not stated), {y} mm from top to the centre",
    "on gland plate {name}",
    "Routine verification: unit {unit}",
    "Opening {name}",
    "hole {d} mm",
    "{n} x hole {d} mm",
    "gland {name} (hole {d} mm)",
    "{n} x gland {name} (hole {d} mm)",
    "round {d} mm",
    "gland plate {name} is not defined",
    "Gland plate {name}",
    "Cut-out, gland plate {name}",
    "holes and cut-outs: {n}, see the drilling plan",
    "{n} x round {d} mm",
    "{n} x {d} mm, shape not stated",
    "Holes, gland plate {name}",
    "Fixing holes, gland plate {name}",
    "outside gland plate {name}",
    "same place as entry {name}",
    "{tag} is listed in more than one entry",
    "{tag} has no outside diameter (no part and no cores): no entry can be proposed",
    "{tag} (outside diameter {od} mm) fits no free entry",
    "{tag} (outside diameter {od} mm, estimated) fits no free entry",
    "{e} of {t} kg is estimated",
    "{name}: not rated yet",
    "{id}: An answer is off its scale",
    "{id}: No measure listed",
    "{id}: Risk after measures is still not low",
    "{id}: Risk after is rated above risk before",
    "{id}: Only information for use; try design or a safeguard first",
    "{id}: Needs a safety function; link one",
    "{id}: Linked safety function does not exist",
    "{name}: validation is not complete",
    "{mark} at {offset}",
    "Cut Wiring duct {w} x {h}",
    "Cut-out dia {d}",
    "Cut-out {w} x {h}",
    "Fit drill dia {d}: {count} holes",
    "{potential} (feed)",
    "Hole dia {d}",
    "Mounting plate {w} x {h} mm, margin {m} mm",
    "guessed size: {list}",
    "not placed: {list}",
    "unreadable: {list}",
    "{length} mm horizontal",
    "{length} mm vertical",
    "{mark}: DIN rail",
    "{mark}: Wiring duct",
    "{mark}: Wiring duct {w} x {h}",
    "{n} outside",
    "{n} overlapping pairs",
    "{n} overlaps",
    "{n} pairs too close",
    "{n} rails overflow",
    "{n} wires use an estimated length",
    "{k} kA rms",
    "Icw {ka} kA for {t} s",
    "Design verification: {r} recorded, {na} not applicable, {c} calculated only, {o} open or incomplete, {f} failed.",
    "the prospective short-circuit current at the incoming terminals is {a} kA, the assembly is rated {b} kA",
    "the prospective short-circuit current is {a} kA but no Icw or Icc is entered for the assembly",
    "the incoming device cuts the peak to {a} kA (limit {b} kA)",
    "the rated Icw or Icc is {a} kA, not above {b} kA",
    "Icw is stated for {a} s: the incoming device must clear within that time",
    "Ui {a} V is not below Un {b} V",
    "{n} device rating below the prospective current at its place",
    "{n} protective devices checked against the prospective current",
    "prospective {ik} kA (peak {pk} kA, n {n}) is covered by {by}.{ex}",
    " No test or assessment is needed: {w}.",
    "device losses {w} W are known; no temperature rise result yet",
    "{v} measured is below {m} MΩ. {note}",
    "{v} measured is below {m} MΩ.",
    "Ics {a} kA is above Icu {b} kA",
    "Ics is {p} % of Icu, category B starts at 50 %",
    "Ics is {p} % of Icu, ratings come in 25, 50, 75 or 100 %: check the entry",
    "the peak of {a} kA ({b} kA times {n}) is above the making capacity Icm {c} kA",
    "Icw {a} kA is below the {b} kA a category B device needs (the greater of 12 times In and 5 kA, 30 kA above 2500 A)",
    "within limits by calculation ({w} W, air rise at the top {t} K, shell rise {s} K, estimate)",
    "a heat check fails ({w} W, air rise at the top {t} K, shell rise {s} K, estimate)",
    "heat result is out of date, an input changed, recalculate ({w} W, air rise at the top {t} K, shell rise {s} K, estimate)",
    "the prospective current at the supply is {a} kA, above the service breaking capacity Ics {b} kA: it breaks the fault but may need replacing afterwards",
    "the prospective current at the supply is {a} kA, above the short-time withstand Icw {b} kA: the delay cannot be relied on",
    "the prospective current at the supply is {a} kA, above Icu {b} kA and back-up protection is not proven",
    "the prospective current at the device is {a} kA, above the service breaking capacity Ics {b} kA: it breaks the fault but may need replacing afterwards",
    "the prospective current at the device is {a} kA, above the short-time withstand Icw {b} kA: the delay cannot be relied on",
    "the prospective current at the device is {a} kA, above Icu {b} kA and back-up protection is not proven",
    "Operate {t_trigger} while the machine runs",
    "Contact {pin} of {s} stuck closed",
    "Conductor open at {s}",
    "{s} line shorted to {p}",
    "{t_what} {dev}: output contacts welded closed",
    "{t_what} {dev}: coil stays on",
    "Control supply {p} lost",
    "{k_safe}. Power is removed after the stop delay of {delay} s at the latest, and not before the drive has stopped.",
    "The fault does not stop the function: {k_safe}. A monitored fault is also reported or blocks the next start.",
    "The function trips: {k_safe} (de-energise to trip).",
    "{name}: the hazard is not written",
    "{name}: the trigger is not written",
    "{name}: no input is listed",
    "{name}: no output is listed",
    "{name}: the reaction is not written",
    "{name}: the reaction to a fault in the function itself is not written",
    "{name}: no operating mode is chosen",
    "{name}: the required SIL is not stated",
    "{name}: the required PL is not stated",
    "{name}: the stop category is not stated",
    "{name}: the reset is not stated",
    "{name}: mode \"{mode}\" is not one of automatic, setup, manual, maintenance",
    "{name}: stop category {n} does not exist, use 0, 1 or 2",
    "{name}: required PL \"{pl}\" is not a to e",
    "{name}: required SIL is not 1 to 3",
    "{name}: response time must be a positive number",
    "{name}: time to standstill must be a positive number",
    "{name}: proof test interval must be a positive number",
    "{name}: mission time must be a positive number",
    "{name}: the spec says stop category {a}, the function is set to {b}",
    "{name}: the spec has an emergency stop working as category 2",
    "{name}: the stop delay {delay} s is longer than the {limit} s allowed to standstill",
    "{name}: the design restarts the machine on reset, the spec does not allow it",
    "{name}: a stop function must not restart the machine by itself on reset",
    "{name}: the design achieves {t_a} but the spec requires {t_b}",
    "{name}: the spec requires {t_b}, lower than the {t_a} the risk graph of the function gives",
    "{name}: input {tag} is not a device in the project",
    "{name}: output {tag} is not a device in the project",
    "{name}: input {tag} is in the spec but not in a sensor block of the function",
    "{name}: output {tag} is in the spec but not in a actuator block of the function",
    "{name}: {tag} is bound in a sensor block but not listed as input in the spec",
    "{name}: {tag} is bound in a actuator block but not listed as output in the spec",
    "{name}: the spec says manual reset, the function is set to manual",
    "{name}: the spec says manual reset, the function is set to auto",
    "{name}: the spec says manual reset, the function is set to ",
    "{name}: the spec says auto reset, the function is set to manual",
    "{name}: the spec says auto reset, the function is set to auto",
    "{name}: the spec says auto reset, the function is set to ",
    "{n} channels",
    "{n} terminals",
];

/// Whether a cell text is fixed program text: one of [`FIXED_CELL_TEXTS`]
/// or a filled-in [`FIXED_CELL_PATTERNS`] entry.
pub fn is_fixed_cell(text: &str) -> bool {
    FIXED_CELL_TEXTS.contains(&text)
        || FIXED_CELL_PATTERNS
            .iter()
            .any(|pattern| matches_pattern(pattern, text))
}

/// A text that is worth translating: it has a letter outside `{fields}`.
pub fn is_translatable(text: &str) -> bool {
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '{' => depth += 1,
            '}' if depth > 0 => depth -= 1,
            c if depth == 0 && c.is_alphabetic() => return true,
            _ => {}
        }
    }
    false
}

/// The walls a `wall` column names. Only that column is translated: "left" elsewhere is project
/// data.
const WALL_WORDS: &[&str] = &["bottom", "top", "left", "right", "roof", "floor"];

fn is_wall_word(column: Option<&String>, text: &str) -> bool {
    column.is_some_and(|c| c == "wall") && WALL_WORDS.contains(&text)
}

/// A note or value made of several phrases joined by "; ".
fn is_joined(column: Option<&String>, text: &str) -> bool {
    column.is_some_and(|c| c == "note" || c == "value")
        && text.contains("; ")
        && !FIXED_CELL_TEXTS.contains(&text)
}

/// The phrases of a joined cell. Some fixed phrases have "; " inside them: the run of pieces
/// that makes one of those stays together, with no "; " swallowed by a placeholder.
fn joined_parts(text: &str) -> Vec<&str> {
    let joins = |s: &str| s.matches("; ").count();
    let one_phrase = |run: &str| {
        FIXED_CELL_TEXTS.contains(&run)
            || FIXED_CELL_PATTERNS
                .iter()
                .any(|p| joins(p) == joins(run) && matches_pattern(p, run))
    };
    let ends: Vec<usize> = text
        .match_indices("; ")
        .map(|(at, _)| at)
        .chain([text.len()])
        .collect();
    let mut parts = Vec::new();
    let (mut start, mut first) = (0, 0);
    while first < ends.len() {
        let last = (first + 1..ends.len())
            .rev()
            .find(|&i| one_phrase(&text[start..ends[i]]))
            .unwrap_or(first);
        parts.push(&text[start..ends[last]]);
        start = ends[last] + 2;
        first = last + 1;
    }
    parts
}

fn section(tr: &Translator, s: &Section) -> Section {
    let mut out = s.clone();
    if is_fixed_title(&s.title) {
        out.title = tr.tr(&s.title).into_owned();
    }
    for c in &mut out.columns {
        c.header = tr.tr(&c.header).into_owned();
    }
    // Notes and values can put several fixed phrases in one cell, joined by "; ".
    let keys: Vec<String> = out.columns.iter().map(|c| c.key.clone()).collect();
    for row in &mut out.rows {
        for (i, cell) in row.cells.iter_mut().enumerate() {
            if let Cell::Text(text) = cell {
                if text == "No" {
                    // The answer, not the column header `No` (a number).
                    *text = tr.translate("No (answer)").unwrap_or_else(|| text.clone());
                } else if is_joined(keys.get(i), text) {
                    // Each part on its own: a pattern must not swallow the part before it.
                    let parts: Vec<String> = joined_parts(text)
                        .into_iter()
                        .map(|p| {
                            if is_fixed_cell(p) {
                                tr.tr(p).into_owned()
                            } else {
                                p.to_owned()
                            }
                        })
                        .collect();
                    *text = parts.join("; ");
                } else if is_fixed_cell(text) || is_wall_word(keys.get(i), text) {
                    *text = tr.tr(text).into_owned();
                }
            }
        }
    }
    out.decimal = tr.decimal();
    out
}

/// A report with its title, fixed section titles and column headers in the
/// language, fixed words in cells ([`FIXED_CELL_TEXTS`]) translated and
/// measured values set to the language's decimal separator. Other cell
/// values are project data and stay as they are; keys, ids and row
/// sources are untouched.
pub fn translate_output(output: &ReportOutput, tr: &Translator) -> ReportOutput {
    if tr.is_english() {
        return output.clone();
    }
    ReportOutput {
        title: tr.tr(&output.title).into_owned(),
        sections: output.sections.iter().map(|s| section(tr, s)).collect(),
        ..output.clone()
    }
}

/// A template with its texts, title block captions and values, table
/// headings and column headers in the language. Name, geometry and field
/// placeholders are untouched, so the translated template renders with the
/// same fields.
pub fn translate_template(template: &Template, tr: &Translator) -> Template {
    if tr.is_english() {
        return template.clone();
    }
    let mut out = template.clone();
    if let Some(block) = &mut out.title_block {
        for row in &mut block.rows {
            row.caption = tr.tr_keyed(row.key.as_deref(), &row.caption);
            row.value = tr.tr(&row.value).into_owned();
        }
    }
    for e in &mut out.elements {
        match e {
            Element::Text { text, key, .. } => *text = tr.tr_keyed(key.as_deref(), text),
            Element::Table(t) => {
                t.spec.heading = tr.tr(&t.spec.heading).into_owned();
                for c in &mut t.spec.columns {
                    if let Some(h) = &mut c.header {
                        *h = tr.tr(h).into_owned();
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// A laid-out page with the fixed words the pager printed (`page 2 / 5`,
/// `(continued)`) and any other text with an entry in the language. Data
/// cells without an entry are left alone.
pub fn translate_layout(layout: &PageLayout, tr: &Translator) -> PageLayout {
    if tr.is_english() {
        return layout.clone();
    }
    let mut out = layout.clone();
    for t in &mut out.texts {
        if let Some(head) = t.text.strip_suffix(" (continued)") {
            let head = tr.tr(head);
            let tail = tr.tr("(continued)");
            t.text = format!("{head} {tail}");
        } else if let Some(n) = t.text.strip_prefix("page ").filter(|n| {
            n.split(" / ")
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        }) {
            let mut it = n.split(" / ");
            let (page, pages) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
            t.text = tr
                .tr("page {page} / {pages}")
                .replace("{page}", page)
                .replace("{pages}", pages);
        }
    }
    out
}

/// Renders a template in a language: the template, the report data and the
/// fixed pager words are all translated. English renders exactly as
/// [`render`].
pub fn render_in(
    template: &Template,
    data: &[ReportOutput],
    fields: &Fields,
    tr: &Translator,
) -> Rendered {
    if tr.is_english() {
        return render(template, data, fields);
    }
    let data: Vec<ReportOutput> = data.iter().map(|o| translate_output(o, tr)).collect();
    let mut rendered = render(&translate_template(template, tr), &data, fields);
    rendered.pages = rendered
        .pages
        .iter()
        .map(|p| translate_layout(p, tr))
        .collect();
    rendered
}

fn push(out: &mut Vec<String>, text: &str) {
    if is_translatable(text) && !out.iter().any(|o| o == text) {
        out.push(text.to_owned());
    }
}

/// The texts of a report that need a translation: title, fixed section
/// titles, column headers and fixed words in cells.
pub fn strings_of_output(output: &ReportOutput) -> Vec<String> {
    let mut out = Vec::new();
    push(&mut out, &output.title);
    for s in &output.sections {
        if is_fixed_title(&s.title) {
            push(&mut out, &s.title);
        }
        for c in &s.columns {
            push(&mut out, &c.header);
        }
        for row in &s.rows {
            for (i, cell) in row.cells.iter().enumerate() {
                let Cell::Text(text) = cell else {
                    continue;
                };
                let column = s.columns.get(i).map(|c| &c.key);
                if text == "No" {
                    push(&mut out, "No (answer)");
                } else if is_joined(column, text) {
                    for part in joined_parts(text).into_iter().filter(|p| is_fixed_cell(p)) {
                        push(&mut out, part);
                    }
                } else if is_fixed_cell(text) || is_wall_word(column, text) {
                    push(&mut out, text);
                }
            }
        }
    }
    out
}

/// The texts of a template that need a translation: free texts, title block
/// captions and values, table headings and column headers it sets itself.
pub fn strings_of_template(template: &Template) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(b) = &template.title_block {
        for r in &b.rows {
            push(&mut out, &r.caption);
            push(&mut out, &r.value);
        }
    }
    for e in &template.elements {
        match e {
            Element::Text { text, .. } => push(&mut out, text),
            Element::Table(t) => {
                push(&mut out, &t.spec.heading);
                for h in t.spec.columns.iter().filter_map(|c| c.header.as_deref()) {
                    push(&mut out, h);
                }
            }
            _ => {}
        }
    }
    out
}

/// The keys in `strings` that `tr` has no translation for, in order. English
/// is the source and misses nothing.
pub fn missing<'a>(tr: &Translator, strings: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    strings
        .into_iter()
        .filter(|s| !tr.knows(s))
        .cloned()
        .collect()
}
