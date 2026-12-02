//! Dutch aliases for command words (DESIGN.md section 3, "Language").
//!
//! Every command has its English label, keywords and verbs in
//! [`crate::commands`]; this table adds the Dutch words. Both languages
//! always match, whatever the UI language, so a colleague's habit still
//! works: `hernummer pagina` is `renumber page`, `alles accepteren` is
//! `accept all`. Device tags, IEC letter codes, units and potential names
//! are never translated, so nothing here touches them.

/// The Dutch words for one command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aliases {
    /// A command id from [`crate::commands::COMMANDS`].
    pub command: &'static str,
    /// Verb phrases, like the command's English `verbs`.
    pub verbs: &'static [&'static str],
    /// Search words, like the command's English label and keywords.
    pub words: &'static [&'static str],
}

const fn nl(
    command: &'static str,
    verbs: &'static [&'static str],
    words: &'static [&'static str],
) -> Aliases {
    Aliases {
        command,
        verbs,
        words,
    }
}

/// Dutch words per command.
pub const DUTCH: &[Aliases] = &[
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
        "file.example_crane",
        &[],
        &["kraan voorbeeld", "kraankast voorbeeld"],
    ),
    nl(
        "file.example_crane_sim",
        &[],
        &["kraan simulatie voorbeeld", "kraan simulatie"],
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
        "file.new_crane",
        &[],
        &["nieuw kraan", "kraan sjabloon", "kraanproject"],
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
        "help.learn",
        &["leren", "les"],
        &["leren", "training", "cursus", "uitleg"],
    ),
    nl("learn.next", &[], &["les volgende stap", "les verder"]),
    nl("learn.back", &[], &["les vorige stap", "les terug"]),
    nl("learn.restart", &[], &["les opnieuw", "les herstarten"]),
    nl("learn.close", &[], &["les sluiten"]),
    nl("file.save", &[], &["opslaan", "bewaren"]),
    nl(
        "project.languages",
        &[],
        &["rapporttaal", "taal", "vertalingen", "pdf taal"],
    ),
    nl("file.save_as", &[], &["opslaan als"]),
    nl("file.close", &[], &["project sluiten", "sluiten"]),
    // Not a bare "pagina": `pagina 2` goes to page 2.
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
        "place.list",
        &["plaats lijst"],
        &["onderdelenlijst plakken", "uit excel plaatsen"],
    ),
    // Edit
    nl("edit.undo", &[], &["ongedaan maken", "terugdraaien"]),
    nl("edit.redo", &[], &["opnieuw uitvoeren"]),
    nl("edit.copy", &[], &["kopiëren", "kopieren"]),
    nl("edit.cut", &[], &["knippen"]),
    nl("edit.paste", &[], &["plakken"]),
    nl("edit.paste_keep_tags", &[], &["plakken met originele tags"]),
    nl("edit.paste_in_place", &[], &["plakken op dezelfde plek"]),
    nl("edit.duplicate", &[], &["dupliceren", "kopie"]),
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
    // Navigate
    nl("nav.partner", &[], &["naar partner", "kruisverwijzing"]),
    nl(
        "nav.all_references",
        &[],
        &["alle verwijzingen", "waar gebruikt"],
    ),
    nl("nav.show_schematic", &[], &["toon in schema", "in schema"]),
    nl("nav.show_cabinet", &[], &["toon in kast", "in kast"]),
    nl("nav.show_3d", &[], &["toon in 3d", "in 3d"]),
    nl("nav.back", &[], &["terug"]),
    nl("nav.forward", &[], &["vooruit"]),
    nl("nav.previous_page", &[], &["vorige pagina"]),
    nl("nav.next_page", &[], &["volgende pagina"]),
    // View
    nl("view.command_palette", &[], &["opdrachtveld", "zoeken"]),
    nl(
        "view.command_field_here",
        &[],
        &["opdrachtveld bij de muis"],
    ),
    nl("view.fit", &[], &["passend zoomen", "inhoud tonen"]),
    nl("view.fit_sheet", &[], &["hele blad tonen", "heel blad"]),
    nl("view.schematic", &[], &["schema"]),
    nl("view.cabinet", &[], &["kast", "kastindeling"]),
    nl(
        "interruption.renumber",
        &[],
        &["onderbrekingspunten nummeren"],
    ),
    nl("wires.number", &[], &["draden nummeren", "draadnummers"]),
    nl(
        "wires.numbering",
        &["draadnummering"],
        &["draadnummers instellen", "nummerschema"],
    ),
    nl(
        "wires.renumber",
        &["hernummer draden"],
        &["draden opnieuw nummeren"],
    ),
    nl(
        "wires.check_numbers",
        &[],
        &["draadnummers controleren", "dubbele draadnummers"],
    ),
    nl(
        "wires.set_number",
        &["nummer draad"],
        &["draadnummer typen", "draadnummer vastzetten"],
    ),
    nl("wires.unlock_number", &[], &["draadnummer ontgrendelen"]),
    nl("terminal.reset_pe", &["herstel"], &["aarde", "klemmen"]),
    nl("terminal.connect", &["verbind"], &["klemmen", "brug"]),
    nl("terminal.disconnect", &["ontkoppel"], &["klemmen", "brug"]),
    nl(
        "terminal.strip_up",
        &["hoger"],
        &["klemmenstrook", "nummer"],
    ),
    nl(
        "terminal.strip_down",
        &["lager"],
        &["klemmenstrook", "nummer"],
    ),
    nl(
        "terminal.strip_lowest",
        &["laagste"],
        &["klemmenstrook", "nummer"],
    ),
    nl(
        "terminal.add_spares",
        &["reserveklemmen"],
        &["reserve", "klemmenstrook", "extra klemmen"],
    ),
    nl(
        "terminal.rename",
        &[],
        &["klemmen hernoemen", "zoeken en vervangen", "klemmenstrook"],
    ),
    nl(
        "terminal.renumber",
        &[],
        &["klemmen hernummeren", "klemmenstrook", "nummering"],
    ),
    nl(
        "terminal.join_duplicates",
        &[],
        &["dubbele klemmen samenvoegen", "klemmenstrook"],
    ),
    nl(
        "terminal.set_kind",
        &[],
        &["klemtype", "soort klem", "klemmenstrook"],
    ),
    nl(
        "terminal.set_level",
        &[],
        &["klemniveau", "niveau", "etage", "klemmenstrook"],
    ),
    nl(
        "terminal.set_jumper",
        &[],
        &["brugnummer", "brug", "klemmen overbruggen", "klemmenstrook"],
    ),
    nl(
        "terminal.order_up",
        &[],
        &["klem omhoog", "volgorde", "klemmenstrook"],
    ),
    nl(
        "terminal.order_down",
        &[],
        &["klem omlaag", "volgorde", "klemmenstrook"],
    ),
    nl(
        "terminal.style",
        &[],
        &["klemmenstrook stijl", "symbool", "uiterlijk"],
    ),
    nl(
        "terminal.restore_declined",
        &[],
        &["geweigerde voorstellen", "afgewezen klemmen", "herstellen"],
    ),
    nl("view.terminals_drawer", &[], &["klemmen", "klemmenstroken"]),
    nl("view.cables_drawer", &[], &["kabels", "aders"]),
    nl("view.devices_drawer", &[], &["apparaten", "onderdelen"]),
    nl("view.focus", &[], &["focusmodus"]),
    nl(
        "view.pin_outline",
        &[],
        &["overzicht vastzetten", "paginaoverzicht"],
    ),
    nl("view.full_screen", &[], &["volledig scherm"]),
    nl("view.cabinet_table", &[], &["kast als tabel", "tabel"]),
    nl(
        "heat.toggle",
        &[],
        &["warmte tonen", "temperatuur", "warmtebeeld"],
    ),
    nl("heat.show", &[], &["warmte aanzetten"]),
    nl(
        "heat.simulate",
        &[],
        &["warmte simuleren", "kast doorrekenen"],
    ),
    nl(
        "heat.cooling_advice",
        &[],
        &["koeladvies", "ventilator plaatsen", "ventilatieroosters"],
    ),
    nl(
        "heat.export_vtk",
        &[],
        &["warmteresultaat exporteren", "paraview export"],
    ),
    nl(
        "heat.open_paraview",
        &[],
        &["warmteresultaat in paraview", "paraview openen"],
    ),
    nl(
        "heat.cooling_whatif",
        &[],
        &["koeling wat als", "koelingswizard", "warmste dag"],
    ),
    nl(
        "heat.cooler_layout",
        &[],
        &[
            "koelere indeling",
            "indeling optimaliseren",
            "warmte verplaatsen",
        ],
    ),
    nl("heat.airflow", &[], &["luchtstroom", "luchtstroming"]),
    nl(
        "heat.vents",
        &[],
        &["ventilatieopening", "ventilatieopeningen", "ventilator"],
    ),
    nl(
        "heat.add_filter_fan",
        &[],
        &["filterventilator", "ventilator met filter"],
    ),
    nl("heat.add_grille", &[], &["rooster", "ventilatierooster"]),
    nl(
        "heat.add_exhaust_fan",
        &[],
        &["afzuigventilator", "uitblaasventilator"],
    ),
    nl("heat.contours", &[], &["isothermen", "warmtelijnen"]),
    nl(
        "cabinet.size-enclosure",
        &[],
        &["kast dimensioneren", "kastmaat", "koeling", "warmte"],
    ),
    nl(
        "cabinet.enclosures",
        &[],
        &["kasten", "kastenlijst", "behuizingen"],
    ),
    nl(
        "check.standards",
        &[],
        &["normen", "normencontrole", "conformiteit", "nen"],
    ),
    nl(
        "check.emc",
        &[],
        &[
            "emc",
            "storing",
            "afscherming",
            "scheiding",
            "kabelscheiding",
        ],
    ),
    nl(
        "view.protection",
        &["beveiliging"],
        &[
            "selectiviteit",
            "uitschakelkarakteristiek",
            "kortsluitvastheid",
        ],
    ),
    nl("ai.assistant", &["vraag claude"], &["assistent", "chat"]),
    nl(
        "simulate.motor-start",
        &[],
        &[
            "motor starten",
            "ster-driehoek",
            "aanloopstroom",
            "zachtstarter",
        ],
    ),
    nl("view.changes", &["wijzigingen"], &["vergelijk", "verschil"]),
    nl(
        "view.commissioning",
        &["inbedrijfstelling"],
        &["uitvoeren", "afvinken", "restpunten"],
    ),
    nl(
        "sim.live",
        &[],
        &[
            "simuleer live potentialen",
            "live potentialen tonen",
            "contacten sluiten",
            "spanning",
        ],
    ),
    nl(
        "sim.defects",
        &["storingen en scenario's"],
        &[
            "storing",
            "fout",
            "defect",
            "verklevend contact",
            "draadbreuk",
            "fasebreuk",
            "aardsluiting",
            "scenario",
        ],
    ),
    nl(
        "sim.controller",
        &["bediening paneel"],
        &[
            "afstandsbediening",
            "hangkast",
            "zender",
            "ontvanger",
            "kraanbediening",
        ],
    ),
    nl(
        "sim.why",
        &["waarom"],
        &["waarom brandt dit", "waarom dood", "uitleg", "pad volgen"],
    ),
    nl(
        "sim.plc_program",
        &["plc programma"],
        &["ladder", "programma draaien", "plc simuleren"],
    ),
    nl(
        "sim.add_fault",
        &["storing toevoegen"],
        &[
            "fout toevoegen",
            "kortsluiting toevoegen",
            "onderbreking",
            "contact blijft hangen",
        ],
    ),
    nl(
        "sim.faults",
        &["storingen"],
        &[
            "kortsluiting",
            "beveiliging",
            "selectiviteit",
            "uitschakeltijd",
        ],
    ),
    nl(
        "sim.hoist",
        &["hijsen"],
        &["kraan", "haak", "rem", "eindschakelaar", "tweesnelheden"],
    ),
    nl(
        "sim.hoist3d",
        &["hijskraan in 3d"],
        &["kraan", "haak", "loopkat", "brugkraan", "last"],
    ),
    nl(
        "sim.drive_run",
        &["frequentieregelaar"],
        &[
            "rijden",
            "loopkat",
            "brug",
            "kraanbaan",
            "afstandsbediening",
        ],
    ),
    nl(
        "sim.winches",
        &["lieren"],
        &[
            "lier",
            "synchroon",
            "encoder",
            "rem",
            "gesloten lus",
            "veiligheidsuitschakeling",
        ],
    ),
    nl(
        "sim.motor_curves",
        &["frequentie"],
        &[
            "frequentieregelaar",
            "toerental",
            "koppel",
            "veldverzwakking",
            "motor op frequentie",
        ],
    ),
    nl(
        "view.grid",
        &["raster"],
        &["raster", "rasterafstand", "magneet", "uitlijnen"],
    ),
    nl(
        "view.toggle_marks",
        &[],
        &["markeringen tonen of verbergen"],
    ),
    nl(
        "view.toggle_references",
        &[],
        &["verwijzingen tonen, vervagen of verbergen"],
    ),
    nl(
        "view.hide_references_page",
        &[],
        &["verwijzingen van deze pagina verbergen of tonen"],
    ),
    nl(
        "view.hide_references_device",
        &[],
        &["verwijzingen van het gekozen apparaat verbergen of tonen"],
    ),
    nl(
        "view.override_marks",
        &[],
        &["handmatige wijzigingen tonen"],
    ),
    nl("view.left_out", &[], &["opties tonen", "weggelaten tonen"]),
    nl("view.shortcuts", &[], &["sneltoetsen", "toetsen"]),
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
        "check.safety",
        &[],
        &[
            "veiligheidsfuncties",
            "performance level",
            "machineveiligheid",
        ],
    ),
    nl("check.next_problem", &[], &["volgend probleem"]),
    nl("check.previous_problem", &[], &["vorig probleem"]),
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
    nl("export.dxf_all", &[], &["alle paginas", "cad", "autocad"]),
    nl(
        "export.step",
        &["exporteer step"],
        &["kast", "mechanisch", "3d", "stp"],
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
    nl("report.cables", &["kabellijst"], &["kabels"]),
    nl("report.cutlist", &["zaaglijst"], &["afkortlijst"]),
    nl("report.labels", &["labels", "etiketten"], &["markeringen"]),
    nl("report.wirecut", &["afkortlijst draden"], &["kabelmachine"]),
    nl(
        "report.io",
        &["io lijst", "i/o lijst"],
        &["ingangen", "uitgangen"],
    ),
    nl("report.cable_schedule", &["kabelstaat"], &["kabelschema"]),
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

/// Dutch command arguments and the English chip each one stands for.
pub const DUTCH_ARGUMENTS: &[(&str, &str)] = &[
    ("pagina", "page"),
    ("hoeken", "corners"),
    ("lijnen", "lines"),
    ("selectie", "selection"),
    ("project", "project"),
];

/// The Dutch words for a command, if it has any.
pub fn dutch(command: &str) -> Option<&'static Aliases> {
    DUTCH.iter().find(|a| a.command == command)
}

/// The English argument chip for a typed argument in either language.
pub fn english_argument(word: &str) -> &str {
    DUTCH_ARGUMENTS
        .iter()
        .find(|(nl, _)| nl.eq_ignore_ascii_case(word))
        .map_or(word, |(_, en)| en)
}

/// The Dutch name of an English argument chip, if it has one.
pub fn dutch_argument(english: &str) -> Option<&'static str> {
    DUTCH_ARGUMENTS
        .iter()
        .find(|(_, en)| *en == english)
        .map(|(nl, _)| *nl)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{COMMANDS, is_known};
    use std::collections::BTreeSet;

    #[test]
    fn every_command_has_dutch_words_once() {
        let mut seen = BTreeSet::new();
        for aliases in DUTCH {
            assert!(is_known(aliases.command), "{}", aliases.command);
            assert!(seen.insert(aliases.command), "{} twice", aliases.command);
            assert!(!aliases.verbs.is_empty() || !aliases.words.is_empty());
        }
        for info in COMMANDS {
            assert!(dutch(info.id).is_some(), "{} has no Dutch words", info.id);
            // A command with English verbs has Dutch verbs too.
            if !info.verbs.is_empty() {
                assert!(!dutch(info.id).unwrap().verbs.is_empty(), "{}", info.id);
            }
        }
    }

    #[test]
    fn verbs_are_lower_case_ascii() {
        // The command field matches verbs case-insensitively by ASCII
        // folding, which keeps byte offsets in the typed text valid.
        for verb in DUTCH.iter().flat_map(|a| a.verbs) {
            assert!(
                verb.is_ascii() && *verb == verb.to_ascii_lowercase(),
                "{verb}"
            );
        }
        for info in COMMANDS {
            for verb in info.verbs {
                assert!(
                    verb.is_ascii() && *verb == verb.to_ascii_lowercase(),
                    "{verb}"
                );
            }
        }
    }

    #[test]
    fn arguments_translate_both_ways() {
        assert_eq!(english_argument("Pagina"), "page");
        assert_eq!(english_argument("page"), "page");
        assert_eq!(dutch_argument("selection"), Some("selectie"));
    }
}
