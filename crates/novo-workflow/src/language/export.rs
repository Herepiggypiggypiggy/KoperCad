//! Dutch aliases: export commands.
//!
//! A contiguous slice of the table; `super::DUTCH` joins the slices in order.

use super::{Aliases, nl};

pub(super) const ENTRIES: &[Aliases] = &[
    // Export
    nl(
        "export.pdf",
        &["exporteer pdf", "pdf exporteren"],
        &["afdrukken"],
    ),
    nl("export.bom", &["exporteer stuklijst"], &["onderdelenlijst"]),
    nl(
        "import.spreadsheet",
        &["importeer spreadsheet", "importeer excel"],
        &["spreadsheet", "excel", "csv"],
    ),
    nl(
        "export.change_report",
        &["wijzigingenrapport exporteren", "wijzigingsrapport"],
        &["wijzigingen pdf", "revisierapport"],
    ),
    nl(
        "export.commissioning",
        &["exporteer inbedrijfstelling", "inbedrijfstellingsrapport"],
        &["restpuntenlijst", "oplevering"],
    ),
    nl(
        "export.punch_list",
        &["exporteer restpuntenlijst", "restpuntenlijst exporteren"],
        &["restpunten pdf", "open punten"],
    ),
    nl(
        "export.standards_report",
        &["exporteer normenrapport", "normenrapport exporteren"],
        &["conformiteitsrapport", "normen pdf"],
    ),
    nl(
        "export.standards_xlsx",
        &["exporteer normenrapport excel", "normenrapport excel"],
        &["conformiteitsrapport excel", "normen spreadsheet"],
    ),
    nl(
        "export.plate",
        &["exporteer montageplaat", "montageplaat exporteren"],
        &["boortabel", "boren"],
    ),
    nl(
        "export.reports",
        &[],
        &["alle rapporten", "excel exporteren"],
    ),
    nl("view.3d", &[], &["3d", "driedimensionaal"]),
    nl(
        "view.3d_door",
        &["deur openen in 3d"],
        &["deur", "deur open", "deur dicht"],
    ),
    nl(
        "view.3d_shell",
        &["kast tonen in 3d"],
        &["behuizing", "kast zien"],
    ),
    nl(
        "view.3d_wires",
        &["draden tonen in 3d"],
        &["draden", "bedrading"],
    ),
    nl(
        "view.3d_slotted_ducts",
        &["gleufkanalen tonen in 3d"],
        &[
            "gleufkanaal",
            "gleufkanalen",
            "kabelgoot",
            "bedradingskanaal",
        ],
    ),
    nl(
        "view.3d_shadows",
        &["schaduw tonen in 3d"],
        &["schaduw", "schaduwen"],
    ),
    nl(
        "view.3d_assembly",
        &["bouwvolgorde in 3d"],
        &["bouwvolgorde", "montagevolgorde", "stappen"],
    ),
    nl(
        "view.3d_wire_it",
        &["bedrading stap voor stap in 3d"],
        &["bedrading", "draden trekken", "draadvolgorde"],
    ),
    nl(
        "view.3d_wire_it_next",
        &["volgende draad"],
        &["draad verder"],
    ),
    nl(
        "view.3d_wire_it_previous",
        &["vorige draad"],
        &["draad terug"],
    ),
    nl(
        "view.3d_wire_it_done",
        &["draad klaar, volgende"],
        &["afvinken", "draad klaar"],
    ),
    nl(
        "view.3d_assembly_next",
        &["bouwvolgorde volgende stap"],
        &["volgende stap"],
    ),
    nl(
        "view.3d_assembly_previous",
        &["bouwvolgorde vorige stap"],
        &["vorige stap"],
    ),
    nl(
        "view.3d_finish",
        &["metaalafwerking tonen in 3d"],
        &["afwerking", "materiaal", "geborsteld"],
    ),
    nl(
        "view.3d_measure",
        &["afstand meten in 3d"],
        &["meten", "afstand", "liniaal"],
    ),
    nl(
        "view.3d_align_left",
        &["links uitlijnen in 3d"],
        &["uitlijnen", "links"],
    ),
    nl(
        "view.3d_align_hcentre",
        &["horizontaal centreren in 3d"],
        &["centreren", "midden"],
    ),
    nl(
        "view.3d_align_right",
        &["rechts uitlijnen in 3d"],
        &["rechts", "uitlijnen"],
    ),
    nl(
        "view.3d_align_top",
        &["boven uitlijnen in 3d"],
        &["boven", "uitlijnen"],
    ),
    nl(
        "view.3d_align_vcentre",
        &["verticaal centreren in 3d"],
        &["verticaal", "midden"],
    ),
    nl(
        "view.3d_align_bottom",
        &["onder uitlijnen in 3d"],
        &["onder", "uitlijnen"],
    ),
    nl(
        "view.3d_spread_h",
        &["gelijkmatig verdelen horizontaal in 3d"],
        &["verdelen", "gelijk"],
    ),
    nl(
        "view.3d_spread_v",
        &["gelijkmatig verdelen verticaal in 3d"],
        &["verdelen", "gelijk"],
    ),
    nl(
        "view.emc_nets",
        &["emc netklassen tonen op het schema"],
        &["emc", "netklasse", "kabelklasse", "storing"],
    ),
    nl(
        "view.emc",
        &["emc weergave tonen"],
        &["emc", "storing", "kabelklassen", "afscherming"],
    ),
    nl(
        "view.3d_wire_runs",
        &["draadlengtes tonen in 3d"],
        &["draadlengte", "draden", "lengtes", "afkorten"],
    ),
    nl(
        "view.3d_duplicate",
        &["apparaat dupliceren in 3d"],
        &["dupliceren", "kopie", "kopieren"],
    ),
    nl(
        "view.3d_position",
        &["positie tonen in 3d"],
        &["positie", "coordinaten", "afstand"],
    ),
    nl(
        "view.3d_place",
        &["apparaat plaatsen in 3d"],
        &["plaatsen", "apparaat", "component"],
    ),
    nl(
        "view.3d_dimensions",
        &["maatvoering tonen in 3d"],
        &["maten", "maatvoering", "afstand", "afstanden"],
    ),
    nl(
        "view.3d_quality",
        &["3d kwaliteit herstellen"],
        &["kwaliteit", "trage weergave", "herstellen"],
    ),
    nl(
        "view.3d_ssao",
        &["omgevingsocclusie tonen in 3d"],
        &["occlusie", "contactschaduw", "hoeken"],
    ),
    nl(
        "view.3d_stats",
        &["3d snelheid tonen"],
        &["framesnelheid", "prestaties", "snelheid"],
    ),
    nl(
        "view.3d_section",
        &["doorsnede maken in 3d"],
        &["doorsnede", "snijvlak"],
    ),
    nl(
        "view.3d_save_view",
        &["3d zicht opslaan"],
        &["zicht opslaan", "camera opslaan"],
    ),
    nl(
        "view.3d_door_layer",
        &["deur tonen in 3d"],
        &["deur", "kastdeur"],
    ),
    nl(
        "view.3d_device_shapes",
        &["apparaatvormen tonen in 3d"],
        &["apparaatvorm", "vorm van apparaten"],
    ),
    nl(
        "view.3d_surfaces",
        &["kastvlakken tonen in 3d"],
        &["vlakken", "wanden", "kastvlak"],
    ),
    nl(
        "view.3d_duct_fill",
        &["kanaalvulling tonen in 3d"],
        &["vulling", "kanaal vol", "vulgraad"],
    ),
    nl(
        "view.3d_lineup",
        &["kastenrij tonen in 3d"],
        &["rij", "secties", "naast elkaar"],
    ),
    nl(
        "view.3d_pins",
        &["aansluitpunten tonen in 3d"],
        &["aansluitpunt", "pennen", "klemmen"],
    ),
    nl(
        "view.3d_ground_grid",
        &["bodemraster tonen in 3d"],
        &["raster", "grid", "vloer", "grond"],
    ),
    nl(
        "view.3d_flag_markers",
        &["waarschuwingen tonen in 3d"],
        &["waarschuwing", "driehoek", "vlag", "probleem"],
    ),
    nl(
        "app.preferences_3d",
        &["3d-weergave instellen"],
        &[
            "3d",
            "weergave",
            "eenheid",
            "kwaliteit",
            "lens",
            "startbeeld",
        ],
    ),
    nl(
        "view.3d_missing_data",
        &["ontbrekende gegevens tonen in 3d"],
        &["ontbrekend", "vraagteken", "geen artikelgegevens"],
    ),
    nl(
        "view.3d_trackpad_pans",
        &["touchpad laten pannen in 3d"],
        &["touchpad", "trackpad", "pannen"],
    ),
    nl(
        "view.3d_move",
        &["verplaatsmodus in 3d"],
        &["verplaatsen", "slepen", "apparaten slepen"],
    ),
    nl(
        "view.3d_hints",
        &["3d hulp tonen"],
        &["muis en toetsen", "bediening"],
    ),
    nl(
        "view.3d_select_devices",
        &["alle apparaten kiezen in 3d"],
        &["apparaten kiezen"],
    ),
    nl(
        "view.3d_select_rails",
        &["alle rails kiezen in 3d"],
        &["rails kiezen"],
    ),
    nl(
        "view.3d_select_ducts",
        &["alle kanalen kiezen in 3d"],
        &["kanalen kiezen"],
    ),
    nl(
        "view.3d_hide",
        &["selectie verbergen in 3d"],
        &["verbergen"],
    ),
    nl(
        "view.3d_isolate",
        &["selectie isoleren in 3d"],
        &["isoleren"],
    ),
    nl("view.3d_show_all", &["alles tonen in 3d"], &["alles tonen"]),
    nl("view.iso", &[], &["isometrisch", "hoekzicht"]),
    nl("view.front", &[], &["vooraanzicht", "deurzijde"]),
    nl("view.top", &[], &["bovenaanzicht", "van boven"]),
    nl("view.reports", &[], &["rapporten", "lijsten"]),
    nl("report.toc", &["inhoud", "inhoudsopgave"], &["paginalijst"]),
    nl(
        "report.bom",
        &["stuklijst", "materiaallijst"],
        &["onderdelenlijst"],
    ),
    nl("report.devices", &["apparatenlijst"], &["apparaten"]),
    nl("report.wires", &["draadlijst"], &["draden", "aders"]),
    nl("report.terminals", &["klemmenlijst"], &["klemmenstrook"]),
    nl(
        "report.distribution",
        &["klemmenverdeling"],
        &["potentiaal", "vrije posities", "verdeelblok"],
    ),
    nl("report.cables", &["kabellijst"], &["kabels"]),
    nl("report.cutlist", &["zaaglijst"], &["afkortlijst"]),
    nl("report.spare", &["vrije ruimte"], &["reserve"]),
    nl(
        "report.mounting_hardware",
        &["montagemateriaal"],
        &["eindsteunen", "bevestigingsschroeven"],
    ),
    nl(
        "report.stock_bars",
        &["zaagplan"],
        &["rail zagen", "goot zagen"],
    ),
    nl(
        "report.door_wiring",
        &["deurbedrading"],
        &["scharnierlus", "bundel"],
    ),
    nl(
        "report.busbar_supports",
        &["railsteunen"],
        &["koperrail", "steunafstand", "kortsluiting"],
    ),
    nl("report.labels", &["labels", "etiketten"], &["markeringen"]),
    nl("report.wirecut", &["afkortlijst draden"], &["kabelmachine"]),
    nl(
        "report.io",
        &["io lijst", "i/o lijst"],
        &["ingangen", "uitgangen"],
    ),
    nl("report.cable_schedule", &["kabelstaat"], &["kabelschema"]),
    nl(
        "report.plc_hardware",
        &["plc-hardwarelijst"],
        &["rekindeling"],
    ),
    nl(
        "report.plugs",
        &["connectorenlijst"],
        &["stekkers", "stekkerlijst"],
    ),
    nl(
        "report.queries",
        &["mijn rapporten", "eigen rapport"],
        &["query", "eigen lijst"],
    ),
    nl(
        "report.singleline",
        &["eenlijnschema", "enkelpolig schema"],
        &["verdeling", "stroomverdeling", "spanningsval"],
    ),
    nl(
        "report.add_page",
        &["rapport als pagina toevoegen"],
        &["pagina toevoegen", "tekeningpagina"],
    ),
    nl(
        "export.report_pdf",
        &["exporteer rapport"],
        &["rapport pdf", "rapport afdrukken"],
    ),
    nl(
        "export.print_preview",
        &["afdrukvoorbeeld", "afdrukvoorbeeld en plotsets"],
        &[
            "plotset",
            "papierformaat",
            "schaal",
            "marges",
            "paginanummers",
        ],
    ),
    nl(
        "export.pdf_options",
        &["pdf opties", "exporteer pdf opties"],
        &[
            "paginabereik",
            "bladwijzers",
            "koppelingen",
            "pagina's kiezen",
        ],
    ),
    nl(
        "export.pdf_page",
        &["exporteer pagina", "deze pagina exporteren"],
        &["huidige pagina", "een pagina"],
    ),
    nl(
        "export.drill_plan",
        &["exporteer boorplan", "boorplan exporteren"],
        &["boorplan", "handmatig boren"],
    ),
    nl(
        "export.plate_dxf",
        &["exporteer montageplaat dxf"],
        &["montageplaat dxf", "cnc"],
    ),
    nl(
        "export.sheets",
        &[
            "exporteer spreadsheet",
            "exporteer excel",
            "excel exporteren",
        ],
        &["excel"],
    ),
    nl(
        "export.assembly",
        &["exporteer montagelijst", "montagelijst"],
        &["werkplaats", "boren"],
    ),
    nl(
        "export.handover",
        &["exporteer opleverpakket", "opleverpakket"],
        &["oplevering", "klant", "dossier"],
    ),
    nl(
        "export.workpack",
        &["exporteer werkkaarten", "werkkaarten"],
        &["werkplaats", "boormal", "bouwvolgorde", "afvinken"],
    ),
    nl(
        "export.wireit",
        &["exporteer bedradingslijst"],
        &["bedradingslijst", "afvinken", "draadvolgorde"],
    ),
    nl(
        "export.workshop",
        &["exporteer werkplaatspakket", "werkplaatspakket"],
        &["werkplaats", "boormal", "snijlijst"],
    ),
    nl(
        "export.scale_check",
        &["exporteer printschaalcontrole", "printschaalcontrole"],
        &["schaal", "printer", "boormal", "controle"],
    ),
    nl(
        "export.bench_packet",
        &["exporteer werkbankpakket", "werkbankpakket"],
        &["werkbank", "snijlijst", "aderhulzen"],
    ),
    nl(
        "export.kitting",
        &["exporteer inkooplijst", "inkooplijst", "pluklijst"],
        &["inkoop", "voorraad", "reststukken", "haspel", "zaagsnede"],
    ),
    nl(
        "export.safety_sheets",
        &["exporteer veiligheidsfuncties", "veiligheidsfunctiebladen"],
        &["veiligheidsfunctie", "technisch dossier"],
    ),
    nl("export.sheets_csv", &["exporteer csv"], &["csv"]),
    nl(
        "cabinet.place-all",
        &["plaats alles", "plaats alle componenten"],
        &["plaat", "indeling", "din-rail"],
    ),
    nl(
        "cabinet.rules",
        &["plaatsingsregels", "regels voor plaatsing"],
        &["regels", "afstand", "plaatsing"],
    ),
    nl(
        "cabinet.plate",
        &["plaat instellen", "montageplaat"],
        &["plaat", "montageplaat", "afmetingen"],
    ),
    nl(
        "cabinet.entries",
        &["kabelinvoeren tonen", "wartels"],
        &["kabelinvoer", "wartel", "wartels", "invoer"],
    ),
    nl(
        "cabinet.cutlist",
        &["zaaglijst", "knippenlijst"],
        &["zaaglijst", "lengtes", "knippen"],
    ),
    nl(
        "cabinet.arrange_all",
        &["automatisch herindelen", "ruim de kast op"],
        &["herindelen", "opruimen", "indeling"],
    ),
    nl(
        "cabinet.arrange_onto_rail",
        &["plaats op rail", "zet op de rail"],
        &["autoplaats", "rail"],
    ),
    nl(
        "cabinet.arrange_rails",
        &["maak rails", "rails aanmaken"],
        &["rails", "rij"],
    ),
    nl(
        "cabinet.arrange_ducts",
        &["maak kanalen", "kanalen tussen rijen"],
        &["kanaal", "kabelgoot"],
    ),
    nl(
        "cabinet.arrange_group",
        &["groepeer", "groepeer op soort"],
        &["groep", "sorteer"],
    ),
    nl(
        "cabinet.arrange_group_wiring",
        &["groepeer op bedrading", "groepeer op draden"],
        &["bedrading", "draden"],
    ),
    nl(
        "cabinet.arrange_group_heat",
        &["groepeer op warmte", "verdeel warmte"],
        &["warmte", "verdeel"],
    ),
    nl(
        "cabinet.arrange_group_both",
        &["groepeer op bedrading en warmte", "herindelen"],
        &["bedrading", "warmte"],
    ),
    nl(
        "cabinet.arrange_tight",
        &["gaten dichten", "sluit op"],
        &["afstand", "opschuiven"],
    ),
    nl(
        "cabinet.arrange_even",
        &["gelijke afstanden", "verdeel"],
        &["afstand", "verdelen"],
    ),
    nl(
        "cabinet.rails",
        &["rails en kanalen", "voeg kanaal toe"],
        &["din-rail", "kabelgoot", "kanaal", "rail"],
    ),
    nl(
        "cabinet.surface",
        &["kastvlakken", "kies vlak"],
        &["vlak", "wand", "dak", "bodem"],
    ),
    nl(
        "cabinet.door",
        &["binnenmaat en deur", "deurdraaiing", "scharnierkant"],
        &["deur", "scharnier", "binnenmaat", "diepte"],
    ),
    nl(
        "cabinet.emc",
        &["emc weergave op de plaat tonen"],
        &["emc", "storing", "kabelklassen"],
    ),
    nl(
        "cabinet.routes",
        &["bedraad alles", "routeer alle draden"],
        &["draadlengte", "bedrading", "kanaalvulling"],
    ),
    nl(
        "export.wirecut",
        &[
            "exporteer draadlijst voor machine",
            "exporteer draadsnijlijst",
        ],
        &["draadsnijmachine", "adereindhulzen", "labels"],
    ),
    nl(
        "export.wiring_dxf",
        &["exporteer bedradingsplan"],
        &["kanalen", "routes", "dxf"],
    ),
    nl(
        "export.lineup_dxf",
        &["exporteer kastenrij"],
        &["vooraanzicht", "secties", "dxf"],
    ),
    nl(
        "export.lineup_pdf",
        &["exporteer kastenrij pdf"],
        &["vooraanzicht", "secties", "pdf", "afdrukken"],
    ),
    nl(
        "export.wirecut_page",
        &["voeg draadproductiepagina toe"],
        &["pdf", "afdrukken", "draadsnijden"],
    ),
    nl(
        "wires.autopilot",
        &["autopilot", "vul de bedrading aan"],
        &["draaddikte", "kleur", "doorsnede", "klaar om te bouwen"],
    ),
    nl(
        "view.bench",
        &["werkbank uitvoer", "open werkbank"],
        &["werkbank", "adereindhulzen", "etiketten", "draadsnijlijst"],
    ),
    nl(
        "view.build",
        &["bouwmodus", "open bouwmodus"],
        &[
            "montage",
            "bedrading",
            "stap voor stap",
            "tablet",
            "afvinken",
        ],
    ),
    nl(
        "report.designer",
        &["rapportontwerper", "open rapportontwerper"],
        &["sjabloon", "titelblok", "ontwerper"],
    ),
    nl(
        "export.bench_cut",
        &["exporteer werkbank snijlijst"],
        &["snijlijst", "draden afkorten", "afstrippen"],
    ),
    nl(
        "export.ferrules",
        &["exporteer adereindhulzen"],
        &["adereindhulzen", "krimpen", "kleurcode"],
    ),
    nl(
        "export.labels",
        &["exporteer etiketten", "print etiketten"],
        &["etiketten", "stickers", "draadvlaggen"],
    ),
    nl(
        "export.wirecut_xlsx",
        &["exporteer draadproductie"],
        &["draadsnijden", "adereindhulzen", "kanaalvulling"],
    ),
    nl(
        "export.variant_pdf",
        &["exporteer variant"],
        &["pdf van een variant", "uitvoering exporteren"],
    ),
    nl(
        "export.spec",
        &["exporteer specificatie"],
        &["specificatielijst exporteren"],
    ),
    nl(
        "plc.import_list",
        &["importeer io lijst", "importeer signaallijst"],
        &["io lijst", "signaallijst", "plc kaarten", "pagina's"],
    ),
    nl(
        "plc.import_tags",
        &["importeer plc", "importeer tags"],
        &["plc", "tags", "inlezen"],
    ),
    nl(
        "export.plc_csv",
        &["exporteer plc", "exporteer io"],
        &["plc", "io lijst"],
    ),
    nl(
        "export.plc_plcopen",
        &["exporteer plcopen", "exporteer codesys"],
        &["plcopen", "codesys"],
    ),
    nl(
        "export.plc_tia",
        &["exporteer tia", "exporteer siemens"],
        &["tia", "siemens"],
    ),
    nl(
        "export.plc_studio5000",
        &["exporteer studio 5000", "exporteer rockwell"],
        &["rockwell", "studio 5000"],
    ),
    nl(
        "export.plc_address_plan",
        &["exporteer adresplan"],
        &["adresplan"],
    ),
];
