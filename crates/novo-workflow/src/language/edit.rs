//! Dutch aliases: edit commands.
//!
//! A contiguous slice of the table; `super::DUTCH` joins the slices in order.

use super::{Aliases, nl};

pub(super) const ENTRIES: &[Aliases] = &[
    // Edit
    nl("edit.undo", &[], &["ongedaan maken", "terugdraaien"]),
    nl("edit.redo", &[], &["opnieuw uitvoeren"]),
    nl("edit.copy", &[], &["kopiëren", "kopieren"]),
    nl("edit.cut", &[], &["knippen"]),
    nl("edit.paste", &[], &["plakken"]),
    nl("edit.paste_keep_tags", &[], &["plakken met originele tags"]),
    nl("edit.paste_in_place", &[], &["plakken op dezelfde plek"]),
    nl("edit.duplicate", &[], &["dupliceren", "kopie"]),
    nl(
        "edit.snap_to_grid",
        &[],
        &["op raster zetten", "uitlijnen op raster"],
    ),
    nl("edit.align_left", &[], &["links uitlijnen"]),
    nl("edit.align_centre", &[], &["horizontaal centreren"]),
    nl("edit.align_right", &[], &["rechts uitlijnen"]),
    nl("edit.align_top", &[], &["boven uitlijnen"]),
    nl("edit.align_middle", &[], &["verticaal centreren"]),
    nl("edit.align_bottom", &[], &["onder uitlijnen"]),
    nl(
        "edit.distribute_across",
        &[],
        &["gelijk verdelen horizontaal"],
    ),
    nl("edit.distribute_down", &[], &["gelijk verdelen verticaal"]),
    nl(
        "edit.find_replace",
        &[],
        &["zoeken en vervangen", "vervangen"],
    ),
    nl("edit.duplicate_series", &[], &["reeks", "meerdere kopieën"]),
    nl(
        "edit.select_similar",
        &[],
        &["alles van dit soort", "gelijke selecteren"],
    ),
    nl("macro.save", &["macro opslaan"], &["opslaan als macro"]),
    nl(
        "macro.edit",
        &["macro bewerken"],
        &["bewerk macro", "macroparameters", "parameters bewerken"],
    ),
    nl(
        "macro.place",
        &["macro plaatsen"],
        &["plaats macro", "macro"],
    ),
    nl("edit.select_all", &[], &["alles selecteren"]),
    nl("edit.delete", &[], &["verwijderen", "wissen"]),
    nl("edit.rename", &[], &["hernoemen", "tag wijzigen"]),
    nl(
        "edit.renumber",
        &["hernummeren", "hernummer"],
        &["nummering", "apparaten hernummeren"],
    ),
    nl(
        "plc.add_card",
        &["kaart toevoegen"],
        &["plc kaart", "plc module"],
    ),
    nl(
        "plc.overview",
        &["plc overzicht"],
        &["plc kaarten", "adressen", "kanalen", "adresoverzicht"],
    ),
    nl(
        "plc.to_plc",
        &["naar plc"],
        &["signaal naar plc", "ingang uitgang"],
    ),
    nl(
        "plc.renumber_io",
        &["hernummer io"],
        &["adressen hernummeren"],
    ),
    nl(
        "xref.link",
        &["koppel", "koppelen"],
        &["contact aan spoel koppelen", "kruisverwijzing koppelen"],
    ),
    nl(
        "draw.floor_plan",
        &["plattegrond", "installatietekening"],
        &["stopcontact", "lichtpunt", "schakelaar", "groep", "woning"],
    ),
    nl(
        "draw.text",
        &["tekst"],
        &["tekst toevoegen", "notitie", "opmerking"],
    ),
    nl(
        "net.select",
        &[],
        &["net selecteren", "heel net selecteren", "verbonden draden"],
    ),
    nl(
        "net.trace",
        &[],
        &[
            "waar gaat dit heen",
            "apparaten aan dit net",
            "paginas van dit net",
        ],
    ),
    nl("edit.escape", &[], &["annuleren"]),
];
