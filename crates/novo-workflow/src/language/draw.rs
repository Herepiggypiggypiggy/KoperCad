//! Dutch aliases: draw commands.
//!
//! A contiguous slice of the table; `super::DUTCH` joins the slices in order.

use super::{Aliases, nl};

pub(super) const ENTRIES: &[Aliases] = &[
    // Draw
    nl(
        "tool.repeat",
        &[],
        &["herhaal laatste", "herhalen", "opnieuw"],
    ),
    nl("tool.place", &[], &["plaatsen", "invoegen", "component"]),
    nl(
        "device.create",
        &["eigen component"],
        &[
            "eigen symbool",
            "nieuw component",
            "zelf maken",
            "rail",
            "lader",
        ],
    ),
    nl(
        "terminal.custom",
        &["eigen klem"],
        &["klemmenblok", "verdeelklem", "kam", "meerniveau", "brug"],
    ),
    nl("tool.connect", &[], &["verbinden", "draad"]),
    nl(
        "wire.mode",
        &["bedradingsmodus"],
        &["modus", "hoeken", "lijnen", "tekenen"],
    ),
    nl("tool.cable", &["kabel"], &["kabel tekenen", "aders"]),
    nl(
        "cable.rename",
        &["hernoem kabel"],
        &["kabel hernoemen", "kabelnaam"],
    ),
    nl("cable.delete", &[], &["kabel verwijderen", "kabel wissen"]),
    nl(
        "cable.retype",
        &["kabeltype"],
        &["kabeltype wijzigen", "aders", "afgeschermd"],
    ),
    nl(
        "cable.restore_proposals",
        &[],
        &["afgewezen kabels terugzetten", "opnieuw voorstellen"],
    ),
    nl(
        "wire.end_on_part",
        &[],
        &[
            "draad op component laten eindigen",
            "afsluiten op component",
        ],
    ),
    nl(
        "wire.next_pin",
        &[],
        &["volgend aansluitpunt", "volgende pin"],
    ),
    nl("edit.rotate", &[], &["draaien", "roteren"]),
    nl(
        "edit.reset_note",
        &[],
        &["notitie", "verwijzing", "terugzetten"],
    ),
    nl("edit.mirror", &[], &["spiegelen"]),
    nl(
        "proposal.accept",
        &["accepteren", "accepteer"],
        &["voorstel accepteren"],
    ),
    nl(
        "proposal.accept_all",
        &["alles accepteren", "accepteer alles"],
        &["alle voorstellen accepteren"],
    ),
    nl("proposal.next", &[], &["volgend voorstel"]),
    nl("draw.tidy", &["opruimen", "netjes"], &["routes opruimen"]),
    nl(
        "draw.tidy_page",
        &["pagina opruimen"],
        &["pagina uitlijnen", "netjes maken", "rechtzetten"],
    ),
    nl(
        "edit.move_to_page",
        &["naar pagina verplaatsen"],
        &["verplaats naar pagina", "schakeling verplaatsen"],
    ),
    nl(
        "wire.terminals",
        &["klemmen in draden"],
        &["rij klemmen", "klemmen tussenvoegen"],
    ),
    nl(
        "wire.supply",
        &["voeding per apparaat"],
        &["0 V per spoel", "aarde per apparaat"],
    ),
    nl(
        "wire.row",
        &["verbind op rij"],
        &["doorlussen", "alles verbinden", "gemeenschappelijke draad"],
    ),
    nl(
        "draw.text_circuit",
        &["schakeling uit tekst"],
        &["schakeling typen", "stroomkring uit tekst"],
    ),
    nl(
        "wire.list",
        &["verbindingen uit lijst"],
        &["verbindingslijst", "draden uit excel"],
    ),
    nl(
        "place.list",
        &["plaats lijst"],
        &["onderdelenlijst plakken", "uit excel plaatsen"],
    ),
];
