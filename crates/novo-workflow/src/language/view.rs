//! Dutch aliases: view commands.
//!
//! A contiguous slice of the table; `super::DUTCH` joins the slices in order.

use super::{Aliases, nl};

pub(super) const ENTRIES: &[Aliases] = &[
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
    nl("feeds.number", &[], &["voedingen nummeren"]),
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
        "terminal.set_block",
        &[],
        &[
            "klemblok",
            "meerpolige klem",
            "verdeelblok",
            "klemmenstrook",
        ],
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
        "terminal.order_potential",
        &[],
        &["klemmen op potentiaal", "volgorde", "klemmenstrook"],
    ),
    nl(
        "terminal.order_wire",
        &[],
        &["klemmen op draadnummer", "volgorde", "klemmenstrook"],
    ),
    nl(
        "terminal.rename_strip",
        &[],
        &[
            "klemmenstrook hernoemen",
            "klemmenstrook tag",
            "locatie wijzigen",
        ],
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
        "view.theme_toggle",
        &[],
        &["licht thema", "donker thema", "kleuren"],
    ),
    nl(
        "view.reduce_motion",
        &[],
        &["minder beweging", "animaties uit"],
    ),
    nl(
        "view.density_next",
        &[],
        &["dichtheid", "compacte knoppen", "aanraakscherm"],
    ),
    nl(
        "view.frame_time",
        &[],
        &["snelheid", "traag", "beelden per seconde"],
    ),
    nl(
        "view.drawing_text_next",
        &[],
        &["kleinste tekst", "grotere labels", "leesbaarheid"],
    ),
    nl(
        "view.high_contrast",
        &[],
        &["hoog contrast", "toegankelijkheid", "leesbaarheid"],
    ),
    nl(
        "view.interface_larger",
        &[],
        &["grotere tekst", "interface groter", "tekstgrootte"],
    ),
    nl(
        "view.interface_smaller",
        &[],
        &["kleinere tekst", "interface kleiner"],
    ),
    nl(
        "view.interface_reset",
        &[],
        &["interfacegrootte herstellen", "normale grootte"],
    ),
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
        "sim.factory",
        &["fabrieksbouwer"],
        &["fabriek", "terrein", "machines plaatsen", "terreinplan"],
    ),
    nl(
        "sim.cogs",
        &["cogs: apparaatgedrag"],
        &[
            "cog",
            "apparaatmodel",
            "gedragsmodel",
            "veiligheidsrelais",
            "tijdrelais",
            "faseguard",
            "storingsuitgang",
        ],
    ),
    nl(
        "sim.recorder",
        &["signaalrecorder"],
        &[
            "oscilloscoop",
            "tijddiagram",
            "signalen opnemen",
            "schakelvolgorde",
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
        "sim.protection",
        &["beveiligingen in de live weergave"],
        &[
            "overbelasting",
            "thermisch relais",
            "motorbeveiliging",
            "aardlek",
            "aardlekschakelaar",
            "lekstroom",
            "automaat",
            "uitgeschakeld",
            "testknop",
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
];
