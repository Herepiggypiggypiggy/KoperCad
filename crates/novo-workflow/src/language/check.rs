//! Dutch aliases: check commands.
//!
//! A contiguous slice of the table; `super::DUTCH` joins the slices in order.

use super::{Aliases, nl};

pub(super) const ENTRIES: &[Aliases] = &[
    // Check
    nl("check.problems", &["problemen", "fouten"], &["controles"]),
    nl(
        "notes.panel",
        &["opmerkingen", "beoordelingsnotities"],
        &["commentaar", "feedback", "reviewnotities"],
    ),
    nl(
        "notes.add",
        &["opmerking toevoegen", "opmerking"],
        &["commentaar toevoegen", "notitie"],
    ),
    nl(
        "notes.next",
        &[],
        &["volgende opmerking", "volgende open opmerking"],
    ),
    nl(
        "check.drawing",
        &["tekening nakijken"],
        &["leesbaarheid", "overlapping", "scheve draden"],
    ),
    nl(
        "check.calculations",
        &[],
        &[
            "berekeningen",
            "kabelberekening",
            "spanningsval",
            "kortsluiting",
        ],
    ),
    nl(
        "check.electrical_inputs",
        &[],
        &[
            "elektrische gegevens",
            "voeding",
            "transformator",
            "kortsluitstroom",
        ],
    ),
    nl(
        "check.risk",
        &[],
        &["risicobeoordeling", "risicoanalyse", "gevaren"],
    ),
    nl(
        "check.safety",
        &[],
        &[
            "veiligheidsfuncties",
            "performance level",
            "machineveiligheid",
        ],
    ),
    nl(
        "check.assembly",
        &[],
        &[
            "kastbouwer",
            "typeplaatje",
            "ontwerpverificatie",
            "stuksverificatie",
            "schakel- en verdeelinrichting",
        ],
    ),
    nl("check.next_problem", &[], &["volgend probleem"]),
    nl("check.previous_problem", &[], &["vorig probleem"]),
    nl(
        "file.import_pages",
        &["pagina's invoegen"],
        &["pagina's uit ander project", "projecten samenvoegen"],
    ),
    nl(
        "page.copy_group",
        &["kopieer groep"],
        &["machine kopieren", "bladen dupliceren"],
    ),
    nl(
        "page.table",
        &["paginatabel"],
        &["pagina's nummeren", "paginatitels", "papierformaat"],
    ),
    nl(
        "project.clean_up",
        &["project opruimen"],
        &["ongebruikt", "lege pagina's", "opschonen"],
    ),
    nl(
        "page.function_row",
        &["functieregel"],
        &["functietekst", "omschrijving onder stroomkring"],
    ),
    nl(
        "page.templates",
        &["paginasjablonen"],
        &["standaardpagina", "pagina hergebruiken", "sjabloon"],
    ),
    nl(
        "file.import_dxf_background",
        &["importeer dxf"],
        &["achtergrond", "onderlegger", "tekening"],
    ),
    nl(
        "view.background",
        &[],
        &["achtergrond tonen", "achtergrond verbergen", "dxf"],
    ),
    nl(
        "view.background_place",
        &[],
        &["achtergrond verplaatsen", "achtergrond schalen", "dxf"],
    ),
    nl(
        "file.remove_background",
        &[],
        &["achtergrond verwijderen", "dxf"],
    ),
    nl(
        "export.dxf_page",
        &["exporteer dxf"],
        &["cad", "autocad", "pagina"],
    ),
    nl(
        "export.svg_page",
        &["exporteer svg"],
        &["plaatje", "afbeelding", "tekening"],
    ),
    nl(
        "export.png_page",
        &["exporteer png"],
        &["plaatje", "afbeelding", "foto"],
    ),
    nl(
        "export.svg_all",
        &["exporteer alle paginas als svg"],
        &["plaatjes", "afbeeldingen", "tekeningen"],
    ),
    nl(
        "export.png_all",
        &["exporteer alle paginas als png"],
        &["plaatjes", "afbeeldingen", "fotos"],
    ),
    nl("export.dxf_all", &[], &["alle paginas", "cad", "autocad"]),
    nl(
        "export.step",
        &["exporteer step"],
        &["kast", "mechanisch", "3d", "stp"],
    ),
    nl(
        "export.glb",
        &["exporteer glb"],
        &["kast", "3d", "gltf", "web"],
    ),
    nl(
        "export.aml",
        &["exporteer aml"],
        &["installatie", "automationml", "uitwisselen"],
    ),
    nl(
        "export.eplan",
        &["exporteer eplan"],
        &["eplan", "pxf", "terugsturen", "uitwisselen"],
    ),
    nl(
        "file.import_controller",
        &["importeer bediening"],
        &["afstandsbediening", "zender", "hangkast", "klemmenlijst"],
    ),
    nl(
        "addons.manage",
        &["add-ons beheren"],
        &["invoegtoepassing", "uitbreiding", "plugin", "installeren"],
    ),
    nl(
        "file.import_aml",
        &["importeer aml"],
        &["automationml", "installatie", "overnemen", "migreren"],
    ),
    nl(
        "parts.import_table",
        &[
            "importeer onderdelen uit tabel",
            "importeer excel onderdelen",
        ],
        &["tabel", "excel", "xlsx", "kolommen", "prijslijst", "csv"],
    ),
    nl(
        "parts.import_eplan",
        &["importeer eplan onderdelen"],
        &["eplan artikelen", "eplan onderdelen", "artikelexport"],
    ),
    nl(
        "file.import_centre",
        &["importeren", "importcentrum"],
        &["inlezen", "binnenhalen"],
    ),
    nl(
        "file.start_centre",
        &["sjablonen", "voorbeelden"],
        &["nieuw uit sjabloon", "beginnen met"],
    ),
    nl(
        "edit.parts_centre",
        &["onderdelen"],
        &["artikelen", "toewijzen", "catalogus"],
    ),
    nl(
        "edit.numbering_centre",
        &["nummering"],
        &["hernummeren", "draadnummers", "tags"],
    ),
    nl(
        "file.project_centre",
        &["projectinstellingen"],
        &["instellingen", "tekennorm", "varianten"],
    ),
    nl(
        "file.export_centre",
        &["exporteren", "exportcentrum"],
        &["formaten", "pdf", "dxf", "excel", "bank", "overdracht"],
    ),
    nl(
        "file.import_crane",
        &["importeer kraanconfigurator"],
        &["kraan", "configurator", "migreren", "overnemen"],
    ),
    nl(
        "file.import_eplan",
        &["importeer eplan"],
        &["eplan", "pxf", "migreren", "overnemen", "paginamacro"],
    ),
    nl(
        "file.import_dwg",
        &["importeer dwg"],
        &["autocad", "converter", "achtergrond"],
    ),
    nl(
        "file.eplan_export_script",
        &["eplan script ophalen"],
        &["eplan", "exporteren", "migreren", "overstappen", "pxf"],
    ),
    nl(
        "file.choose_dwg_converter",
        &[],
        &["dwg converter", "dwg2dxf", "omzetter"],
    ),
];
