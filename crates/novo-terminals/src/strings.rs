//! Every user-facing sentence and label of this crate, in one place so they
//! can be translated later. Nothing else in the crate builds text for people
//! to read; identifiers and property keys are not here.

use novo_core::{
    Endpoint, JoinLink, Project, SameName, SymbolKey, TerminalKind, TerminalRules, WireId,
};

use crate::occurrence::State;

/// Plain name of a terminal kind for screens.
pub fn kind_label(kind: TerminalKind) -> &'static str {
    match kind {
        TerminalKind::Feedthrough => "feed-through",
        TerminalKind::ProtectiveEarth => "PE",
        TerminalKind::Neutral => "N",
        TerminalKind::Fuse => "fuse",
        TerminalKind::Disconnect => "disconnect",
    }
}

/// Short text for a wiring state, for the schematic and the strip editor.
pub fn state_label(state: State) -> &'static str {
    match state {
        State::Through => "through",
        State::InternalEnd => "end (internal side)",
        State::ExternalEnd => "end (external side)",
        State::Open => "not wired",
    }
}

/// Plain name of the piece that links the clamps of a joined terminal.
pub fn link_label(link: JoinLink) -> &'static str {
    match link {
        JoinLink::Connector => "connector",
        JoinLink::Jumper => "jumper",
    }
}

fn plural(word: &str, n: usize) -> String {
    if n == 1 {
        word.to_owned()
    } else {
        format!("{word}s")
    }
}

/// The terminal rule as one plain sentence, for the Terminals drawer and
/// the Rules document.
pub fn rule_sentence(rules: TerminalRules) -> String {
    match rules.same_name {
        SameName::Join => format!(
            "Terminals with the same name are one terminal, joined with {}.",
            plural(link_label(rules.join_link), 2)
        ),
        SameName::Refuse => "Each terminal name may be used once per strip.".to_owned(),
        SameName::Off => {
            "Terminals with the same name are separate terminals; the checker lists them."
                .to_owned()
        }
    }
}

// ----- checks ----------------------------------------------------------------

pub fn kind_differs_from_name(
    designation: &str,
    expected: TerminalKind,
    actual: TerminalKind,
) -> String {
    format!(
        "{designation} is named like {} terminal but is {} terminal.",
        with_article(expected),
        with_article(actual)
    )
}

/// The kind label with its indefinite article, read as spoken: "an N",
/// "a PE".
fn with_article(kind: TerminalKind) -> String {
    let article = match kind {
        TerminalKind::Neutral => "an",
        _ => "a",
    };
    format!("{article} {}", kind_label(kind))
}

pub fn unwired(designation: &str) -> String {
    format!("{designation} is drawn but not wired.")
}

pub fn single_sided(designation: &str, kind: TerminalKind) -> String {
    format!(
        "{designation} is a {} terminal but is wired on one side only.",
        kind_label(kind)
    )
}

pub fn drawn_again_refused(designation: &str) -> String {
    format!("{designation} is drawn again; the project refuses duplicate terminal names.")
}

pub fn duplicate_record(designation: &str, rule: SameName) -> String {
    match rule {
        SameName::Refuse => format!(
            "{designation} exists more than once; the project refuses duplicate terminal names."
        ),
        _ => format!(
            "{designation} exists more than once as separate terminals; no project rule joins them."
        ),
    }
}

pub fn potential_differs_from_kind(
    designation: &str,
    kind: TerminalKind,
    potential: &str,
) -> String {
    format!(
        "{designation} is a {} terminal on potential {potential}.",
        kind_label(kind)
    )
}

pub fn style_override(designation: &str) -> String {
    format!("{designation} has its own symbol or part instead of its strip's.")
}

// ----- explain -------------------------------------------------------------

pub fn explain_kind_and_state(designation: &str, kind: TerminalKind, state: State) -> String {
    format!(
        "{designation} is a {} terminal, {}.",
        kind_label(kind),
        state_label(state)
    )
}

pub fn explain_spare(designation: &str) -> String {
    format!("{designation} is a spare: it is not drawn on any page.")
}

pub fn explain_drawn_once(designation: &str, page: &str) -> String {
    format!("{designation} is drawn once, on page {page}.")
}

pub fn explain_drawn_joined(
    designation: &str,
    pages: &[String],
    clamps: usize,
    links: usize,
    link: JoinLink,
) -> String {
    format!(
        "{designation} is drawn {} times (pages {}). The project joins terminals with the same name, so these are one terminal: {clamps} clamps linked by {links} {}.",
        pages.len(),
        pages.join(", "),
        plural(link_label(link), links),
    )
}

pub fn explain_drawn_refused(designation: &str, pages: &[String]) -> String {
    format!(
        "{designation} is drawn {} times (pages {}). All drawings are this one terminal and are connected, but the project refuses duplicate terminal names, so the extra drawings are flagged.",
        pages.len(),
        pages.join(", ")
    )
}

pub fn explain_drawn_one_record(designation: &str, pages: &[String]) -> String {
    format!(
        "{designation} is drawn {} times (pages {}). All drawings are this one terminal and are connected.",
        pages.len(),
        pages.join(", ")
    )
}

pub fn explain_records_joined(records: usize) -> String {
    format!(
        "{records} separate records carry this name; the project joins them, so they are connected."
    )
}

pub fn explain_records_separate(records: usize) -> String {
    format!(
        "{records} separate records carry this name and are not connected; no project rule joins them."
    )
}

pub fn explain_jumpered(others: &[String], group: u32) -> String {
    format!("Jumpered to {} (jumper {group}).", others.join(", "))
}

// ----- screen ----------------------------------------------------------------

pub fn screen_title(tag: &str) -> String {
    format!("Terminal strip {tag}")
}

pub const SCREEN_HEADER: [&str; 6] = [
    "Internal", "Terminal", "External", "Cable", "Jumper", "Pages",
];

/// The header of the block column, shown only on a strip with a block.
pub const SCREEN_BLOCK_HEADER: &str = "Block";

pub fn screen_spare(name: &str) -> String {
    format!("{name} (spare)")
}

/// How a terminal is built, e.g. `2 clamps + 1 connector`.
pub fn build(clamps: usize, links: usize, link: JoinLink) -> String {
    if clamps <= 1 {
        "1 clamp".to_owned()
    } else {
        format!(
            "{clamps} clamps + {links} {}",
            plural(link_label(link), links)
        )
    }
}

/// One plain line for a block: `Comb: 1 in, 7 out (a to g)`,
/// `Stack: L1 L2 L3 N PE`, `Chain: 4 clamps`, `Bar: 1 in, 3 out`.
pub fn block_label(def: &novo_core::TerminalBlockDef, positions: u8) -> String {
    use novo_core::BlockShape;
    let level = &def.levels[0];
    match def.shape {
        BlockShape::Bar => format!("Bar: {} in, {positions} out", level.inputs.max(1)),
        BlockShape::Chain => format!("Chain: {positions} clamps"),
        BlockShape::Comb => {
            let last = char::from(b'a' + level.outputs.clamp(1, 26) - 1);
            format!(
                "Comb: {} in, {} out (a to {last})",
                level.inputs, level.outputs
            )
        }
        BlockShape::Stack => {
            let labels: Vec<&str> = def.levels.iter().map(|l| l.label.as_str()).collect();
            format!("Stack: {}", labels.join(" "))
        }
    }
}

/// A clamp that is one of several in a multi-position article:
/// `3 positions: clamps 1-3`, and `(2 of 3 clamps, rounds up)` when the
/// block is not full.
pub fn physical_label(positions: u32, designation: &str, clamps: usize, partial: bool) -> String {
    let base = format!("{positions} positions: clamps {designation}");
    if partial {
        format!("{base} ({clamps} of {positions} clamps, rounds up)")
    } else {
        base
    }
}

// ----- suggestions -----------------------------------------------------------

pub fn terminals_on(count: usize, strip: &str) -> String {
    format!("{count} {} on {strip}", plural("terminal", count))
}

// ----- refusals ----------------------------------------------------------------

pub fn no_room(project: &Project, wire: WireId, length: f64) -> String {
    format!(
        "no room for a terminal on {}: it needs a straight stretch longer than {length} mm",
        wire_description(project, wire)
    )
}

/// How a person names a wire: its number, else the pins it joins
/// (`-K1:14 to -M1:U1`), else the page it is on.
pub fn wire_description(project: &Project, wire: WireId) -> String {
    let Some(w) = project.wire(wire) else {
        return "a wire that no longer exists".to_owned();
    };
    if let Some(number) = w.number.as_deref().filter(|n| !n.is_empty()) {
        return format!("wire {number}");
    }
    let end = |e: &Endpoint| match e {
        Endpoint::Pin { .. } => e
            .as_pin()
            .and_then(|p| project.pin_designation(p))
            .unwrap_or_else(|| "a pin".to_owned()),
        Endpoint::Junction { .. } => "a junction".to_owned(),
        Endpoint::Free { .. } => "an open end".to_owned(),
    };
    let page = project.page(w.page).map_or("?", |p| p.name.as_str());
    format!(
        "the wire from {} to {} on page {page}",
        end(&w.from),
        end(&w.to)
    )
}

pub fn not_a_terminal_symbol(symbol: &SymbolKey) -> String {
    format!(
        "{} is not a known single-level terminal symbol (two connection points, 1 at the origin and 2 straight below it)",
        symbol.0
    )
}

pub fn no_room_to_refit(symbol: &SymbolKey) -> String {
    format!(
        "the wires at the terminal leave no room to redraw it as {}; move them first",
        symbol.0
    )
}

pub fn connect_needs_two() -> String {
    "select two or more terminals to connect".to_owned()
}

pub fn bridge_skips(skipped: &[String]) -> String {
    format!(
        "terminal {} lies between them: select it too, or bridge neighbours only",
        skipped.join(", ")
    )
}

pub fn not_on_one_strip() -> String {
    "a jumper can only bridge terminals of one strip".to_owned()
}

/// Why a rename cannot be applied, for the find-and-replace preview.
/// `taken_by` is the designation of the terminal that has the name.
pub fn rename_problem(new: &str, problem: crate::RenameProblem, taken_by: &str) -> String {
    match problem {
        crate::RenameProblem::Empty => "The new name would be empty.".to_owned(),
        crate::RenameProblem::Taken(_) => format!("{new} is already used by {taken_by}."),
        crate::RenameProblem::Invalid => "A name cannot hold a space.".to_owned(),
        crate::RenameProblem::TooLong => {
            format!("A name has at most {} characters.", crate::MAX_NAME_CHARS)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_names_take_the_spoken_article() {
        assert_eq!(
            kind_differs_from_name("-X1:N", TerminalKind::Neutral, TerminalKind::Feedthrough),
            "-X1:N is named like an N terminal but is a feed-through terminal."
        );
        assert_eq!(
            kind_differs_from_name(
                "-X1:PE",
                TerminalKind::ProtectiveEarth,
                TerminalKind::Neutral
            ),
            "-X1:PE is named like a PE terminal but is an N terminal."
        );
    }
}
