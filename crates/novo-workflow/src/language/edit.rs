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
        "edit.copies",
        &["reeks kopie", "kopie op een rij"],
        &["herhalen", "meerdere kopieën", "reeks"],
    ),
    nl(
        "edit.make_room",
        &["ruimte maken"],
        &["ruimte invoegen", "opschuiven", "gat dichten"],
    ),
    nl(
        "edit.snap_to_grid",
        &[],
        &["op raster zetten", "uitlijnen op raster"],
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
        "edit.copy_picture",
        &["kopieer als afbeelding"],
        &["pagina als plaatje", "schermafdruk"],
    ),
    nl(
        "edit.swap_symbol",
        &["symbool wisselen"],
        &["ander symbool", "symbool vervangen"],
    ),
    nl(
        "edit.location_frame",
        &["locatiekader"],
        &["inbouwplaats", "locatie wijzigen", "kader"],
    ),
    nl(
        "edit.circuit_left",
        &["stroomkring naar links"],
        &["stroomkringen wisselen links"],
    ),
    nl(
        "edit.circuit_right",
        &["stroomkring naar rechts"],
        &["stroomkringen wisselen rechts"],
    ),
    nl(
        "edit.series",
        &["contact in serie"],
        &["vergrendelcontact", "vergrendeling"],
    ),
    nl(
        "edit.across_coil",
        &["over de spoel"],
        &["varistor per spoel", "vrijloopdiode", "ontstoring"],
    ),
    nl(
        "edit.step_back",
        &["plaats omhoog"],
        &["wissel met boven", "contact omhoog"],
    ),
    nl(
        "edit.step_on",
        &["plaats omlaag"],
        &["wissel met onder", "contact omlaag"],
    ),
    nl(
        "edit.interlock",
        &["vergrendel spoelen"],
        &["omkeerschakeling", "elkaar vergrendelen"],
    ),
    nl(
        "edit.parallel",
        &["contact parallel"],
        &["overneemcontact", "houdcontact", "zelfhoudcontact"],
    ),
    nl(
        "edit.flip_contact",
        &["maak of verbreek"],
        &["maakcontact", "verbreekcontact", "contact omkeren"],
    ),
    nl(
        "edit.contacts_order",
        &["contacten op volgorde"],
        &["contacten hernummeren", "contacten sorteren"],
    ),
    nl(
        "edit.contact",
        &["ander contact"],
        &["vrij contact", "contacten wisselen", "contactnummers"],
    ),
    nl(
        "edit.take_out",
        &["haal ertussenuit"],
        &["verwijderen en draden verbinden"],
    ),
    nl(
        "edit.pick_only",
        &["kies alleen"],
        &["selectiefilter", "alleen draden", "alleen teksten"],
    ),
    nl(
        "edit.select_like",
        &["selecteer hetzelfde"],
        &["zelfde symbool", "hele schakeling", "gelijke selecteren"],
    ),
    nl(
        "edit.arrange",
        &["uitlijnen"],
        &["verdelen", "op een lijn", "gelijke afstand"],
    ),
    nl(
        "edit.find_replace",
        &["zoeken en vervangen"],
        &["vervangen", "tekst zoeken"],
    ),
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
        "plc.workbench",
        &["plc werkbank"],
        &["nieuwe plc kast", "signalenlijst"],
    ),
    nl(
        "sim.training_plant",
        &["oefeninstallaties"],
        &["transportband", "virtuele inbedrijfstelling"],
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
        "draw.picture",
        &["afbeelding invoegen"],
        &["foto", "logo", "plaatje"],
    ),
    nl(
        "draw.text_settings",
        &["tekstinstellingen"],
        &[
            "tekstgrootte",
            "tekst draaien",
            "tekstkleur",
            "veld invoegen",
        ],
    ),
    nl(
        "draw.repeat",
        &["herhalen op pagina's"],
        &["elke pagina", "alle pagina's", "algemene opmerking"],
    ),
    nl(
        "wire.swap_ends",
        &["aansluitingen wisselen"],
        &["draden wisselen", "fasen wisselen", "draairichting"],
    ),
    nl(
        "wire.cut",
        &["draad knippen", "draad opknippen"],
        &["lange draad", "verwijzing"],
    ),
    nl(
        "wire.join",
        &["verwijzingen samenvoegen", "draad samenvoegen"],
        &["verbinden"],
    ),
    nl(
        "draw.insert_object",
        &["invoegen op de pagina"],
        &["kader", "afbeelding", "tabel"],
    ),
    nl(
        "draw.table",
        &["tabel", "tabel op de pagina"],
        &["cellen", "uit excel", "motorlijst"],
    ),
    nl(
        "draw.shape",
        &["kader", "kader tekenen"],
        &["lijn tekenen", "pijl", "rechthoek", "ellips"],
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
