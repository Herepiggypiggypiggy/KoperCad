//! Dutch aliases: project commands.
//!
//! A contiguous slice of the table; `super::DUTCH` joins the slices in order.

use super::{Aliases, nl};

pub(super) const ENTRIES: &[Aliases] = &[
    // Project
    nl("file.new", &[], &["nieuw project", "nieuw"]),
    nl(
        "file.open",
        &[],
        &[
            "project openen",
            "openen",
            "bestand openen",
            "recent",
            "onlangs geopend",
        ],
    ),
    nl(
        "file.open_read_only",
        &[],
        &["alleen lezen openen", "alleen lezen", "inzien", "bekijken"],
    ),
    nl(
        "file.backups",
        &["reservekopie"],
        &["back-ups", "eerdere versie", "veiligheidskopie"],
    ),
    nl(
        "file.recover",
        &[],
        &[
            "beschadigd project herstellen",
            "herstellen",
            "repareren",
            "kapot",
            "beschadigd",
        ],
    ),
    nl("file.example", &[], &["voorbeeld openen", "voorbeeld"]),
    nl("file.example_starter", &[], &["motorstarter voorbeeld"]),
    nl(
        "file.example_emc",
        &[],
        &["emc voorbeeld", "storing voorbeeld"],
    ),
    nl(
        "file.example_mcc",
        &[],
        &["motorgroepenkast voorbeeld", "kast voorbeeld"],
    ),
    nl(
        "file.example_plc",
        &[],
        &["plc kast voorbeeld", "plc voorbeeld"],
    ),
    nl(
        "file.example_pump",
        &[],
        &["pomp voorbeeld", "pompen voorbeeld"],
    ),
    nl(
        "file.example_door",
        &[],
        &["deur voorbeeld", "rolpoort voorbeeld"],
    ),
    nl("file.example_live_demo", &[], &["demo voorbeeld"]),
    nl(
        "file.example_estop_machine",
        &[],
        &["veiligheid voorbeeld", "noodstop voorbeeld"],
    ),
    nl(
        "file.example_hoist_basic",
        &[],
        &["hijs voorbeeld", "lier voorbeeld"],
    ),
    nl(
        "file.example_conveyor",
        &[],
        &["transportband voorbeeld", "band voorbeeld"],
    ),
    nl(
        "file.example_filling",
        &[],
        &["vullijn voorbeeld", "bottelarij voorbeeld"],
    ),
    nl(
        "file.example_site",
        &[],
        &["installatie voorbeeld", "kastenrij voorbeeld"],
    ),
    nl(
        "file.example_process_site",
        &[],
        &["procesinstallatie voorbeeld", "procesinstallatie"],
    ),
    nl(
        "file.example_ventilation",
        &[],
        &["ventilatie voorbeeld", "luchtbehandeling voorbeeld"],
    ),
    nl(
        "file.example_water",
        &[],
        &["waterzuivering voorbeeld", "water voorbeeld"],
    ),
    nl(
        "file.example_hall",
        &[],
        &["fabriekshal voorbeeld", "motorgroepenkast voorbeeld"],
    ),
    nl(
        "file.new_pump",
        &[],
        &["nieuw pomp", "pomp sjabloon", "pompproject"],
    ),
    nl(
        "file.new_mcc",
        &[],
        &[
            "nieuw mcc",
            "motorverdeler sjabloon",
            "motorverdelerproject",
        ],
    ),
    nl("file.practice", &[], &["snelle toetsen", "oefenen"]),
    nl(
        "help.walkthrough",
        &[],
        &["rondleiding", "snelle toetsen uitleg"],
    ),
    nl(
        "view.reset_panels",
        &[],
        &[
            "vensters herstellen",
            "indeling herstellen",
            "panelen resetten",
        ],
    ),
    nl("layout.draw", &[], &["indeling tekenen", "tekenen"]),
    nl("layout.cabinet", &[], &["indeling kast"]),
    nl("layout.3d", &[], &["indeling 3d", "warmte"]),
    nl("layout.review", &[], &["indeling controle", "controleren"]),
    nl("layout.reports", &[], &["indeling rapporten"]),
    nl(
        "layout.reset",
        &[],
        &["indeling terugzetten", "werkruimte herstellen"],
    ),
    nl("layout.reset_all", &[], &["alle indelingen terugzetten"]),
    nl(
        "help.open_log_folder",
        &[],
        &["logboek openen", "logmap openen", "foutrapport"],
    ),
    nl(
        "help.copy_problem_report",
        &[],
        &["probleemrapport kopieren", "fout melden", "storing melden"],
    ),
    nl(
        "help.keymap_file",
        &[],
        &[
            "toetsenbestand openen",
            "sneltoetsen aanpassen",
            "toetsen wijzigen",
        ],
    ),
    nl(
        "help.show_hints",
        &[],
        &["hints opnieuw tonen", "tips opnieuw", "hints"],
    ),
    nl(
        "help.whats_new",
        &[],
        &["nieuw", "wat is nieuw", "nieuwigheden"],
    ),
    nl(
        "help.next_lesson",
        &[],
        &["volgende les", "les doorgaan", "doorgaan met leren"],
    ),
    nl(
        "help.numbers",
        &[],
        &["over de getallen", "schatting", "model", "rekenwaarde"],
    ),
    nl(
        "view.icon_gallery",
        &[],
        &["pictogrammen", "iconen", "icoonbibliotheek"],
    ),
    nl(
        "view.ui_kit_gallery",
        &[],
        &[
            "bedieningselementen",
            "componenten",
            "invoervelden",
            "ontwerp",
        ],
    ),
    nl(
        "help.learn",
        &["leren", "les"],
        &["leren", "training", "cursus", "uitleg"],
    ),
    nl(
        "help.design_review",
        &["ontwerpreview"],
        &["ontwerpreview", "review", "fouten zoeken", "bevindingen"],
    ),
    nl("learn.next", &[], &["les volgende stap", "les verder"]),
    nl("learn.back", &[], &["les vorige stap", "les terug"]),
    nl("learn.restart", &[], &["les opnieuw", "les herstarten"]),
    nl("learn.close", &[], &["les sluiten"]),
    nl("file.save", &[], &["opslaan", "bewaren"]),
    nl(
        "project.languages",
        &[],
        &[
            "rapporttaal",
            "taal",
            "vertalingen",
            "pdf taal",
            "tekening vertalen",
        ],
    ),
    nl(
        "project.drawing_style",
        &["tekenstijl"],
        &["tekstgrootte", "lijndikte", "letterhoogte"],
    ),
    nl(
        "project.wire_texts",
        &["teksten op draden"],
        &["draadkleur", "doorsnede tonen", "gekleurde draden"],
    ),
    nl(
        "project.title_block",
        &[],
        &["titelblok", "stempel", "tekeningkader", "bedrijfsnaam"],
    ),
    nl("file.save_as", &[], &["opslaan als"]),
    nl("file.close", &[], &["project sluiten", "sluiten"]),
    // Not a bare "pagina": `pagina 2` goes to page 2.
    nl(
        "part.descriptions",
        &["omschrijvingen tonen"],
        &["omschrijving", "functietekst"],
    ),
    nl(
        "part.numbers_show",
        &["typenummers tonen"],
        &["typenummer", "onderdeelnummer", "paneelbouwer"],
    ),
    nl(
        "part.numbers_hide",
        &["typenummers verbergen"],
        &["typenummer", "onderdeelnummer", "paneelbouwer"],
    ),
    nl(
        "part.numbers_show_page",
        &["typenummers hier tonen"],
        &["typenummer", "onderdeelnummer", "paneelbouwer"],
    ),
    nl(
        "part.numbers_hide_page",
        &["typenummers hier verbergen"],
        &["typenummer", "onderdeelnummer", "paneelbouwer"],
    ),
    nl(
        "page.new",
        &["nieuwe pagina", "pagina toevoegen"],
        &["pagina", "blad"],
    ),
    nl("page.rename", &[], &["pagina hernoemen", "paginatitel"]),
    nl(
        "page.duplicate",
        &[],
        &["pagina kopieren", "pagina dupliceren"],
    ),
    nl("page.delete", &[], &["pagina verwijderen"]),
    nl("page.move_up", &[], &["pagina omhoog"]),
    nl("page.move_down", &[], &["pagina omlaag"]),
    nl("project.rules", &["regels"], &["nummering", "instellingen"]),
    nl(
        "app.preferences",
        &["voorkeuren"],
        &["instellingen", "opties"],
    ),
    nl("macro.browser", &["bibliotheek"], &["macro's", "macros"]),
    nl("macro.import", &["macro importeren"], &["importeer macro"]),
    nl(
        "macro.export_pack",
        &["macropakket exporteren"],
        &["exporteer macro's", "macropakket", "macro pakket"],
    ),
    nl(
        "parts.browser",
        &["onderdelen"],
        &["artikelen", "onderdeel"],
    ),
    nl(
        "parts.import_step",
        &["importeer 3d-model"],
        &["3d-model", "step", "stp"],
    ),
    nl(
        "parts.import_folder",
        &["importeer onderdelen", "importeer catalogus"],
        &["catalogus", "bmecat", "inbox", "map", "fabrikant"],
    ),
    nl(
        "parts.auto_assign",
        &["wijs onderdelen toe"],
        &["automatisch", "artikelen toewijzen", "voorstellen"],
    ),
    nl(
        "edit.shared_properties",
        &["eigenschappen bewerken"],
        &[
            "eigenschappen",
            "eigenschappen selectie",
            "meerdere bewerken",
            "bulk bewerken",
        ],
    ),
    nl(
        "parts.clear",
        &["onderdeel verwijderen"],
        &["artikel wissen", "ontkoppelen"],
    ),
    nl(
        "parts.describe",
        &["omschrijving uit onderdelen"],
        &["omschrijving", "beschrijving", "recept"],
    ),
    nl(
        "parts.remove_unused",
        &["ongebruikte onderdelen"],
        &["opruimen", "ongebruikt", "artikelen opruimen"],
    ),
    nl(
        "parts.table",
        &["apparatentabel"],
        &["tabel", "excel", "spreadsheet", "apparaten"],
    ),
    nl("project.standard", &["tekennorm"], &["norm", "standaard"]),
    nl(
        "project.options",
        &["projectopties", "varianten"],
        &["opties van het project", "uitvoeringen", "machineopties"],
    ),
    nl(
        "project.variant",
        &["variant"],
        &["uitvoering", "configuratie"],
    ),
    nl(
        "project.option",
        &["optie"],
        &["optie schakelen", "met zonder", "machineoptie"],
    ),
    nl(
        "project.tie",
        &["koppel"],
        &["koppel aan optie", "alleen met"],
    ),
    nl(
        "project.untie",
        &["ontkoppel"],
        &["altijd tonen", "voorwaarde weg"],
    ),
    nl(
        "project.generate",
        &["genereer"],
        &["genereren", "specificatielijst", "uit excel"],
    ),
    nl("terminal.toggle_pe", &["pe-klem"], &["aardklem", "aarde"]),
    nl(
        "revision.issue",
        &["revisie"],
        &["uitgeven", "versie", "vrijgeven"],
    ),
    nl(
        "revision.compare",
        &["vergelijk"],
        &["verschil", "revisies vergelijken"],
    ),
    nl(
        "revision.matrix",
        &["bladen per revisie"],
        &["revisietabel", "welke bladen gewijzigd", "revisieoverzicht"],
    ),
    nl(
        "revision.history",
        &["historie"],
        &["revisiegeschiedenis", "wie wat wanneer"],
    ),
    nl(
        "revision.lock_page",
        &["vergrendel"],
        &["blad vergrendelen", "beveiligen"],
    ),
    nl(
        "revision.unlock_page",
        &["ontgrendel"],
        &["blad ontgrendelen"],
    ),
    nl(
        "revision.restore_page",
        &["herstel"],
        &["terugzetten", "oude versie"],
    ),
    nl("file.quit", &[], &["afsluiten", "stoppen"]),
    nl("help.about", &[], &["over", "versie"]),
    nl(
        "help.manual",
        &["handleiding"],
        &[
            "handleiding",
            "gebruikershandleiding",
            "documentatie",
            "hulp",
        ],
    ),
    nl(
        "help.context",
        &[],
        &["hulp bij dit venster", "uitleg bij dit venster"],
    ),
];
