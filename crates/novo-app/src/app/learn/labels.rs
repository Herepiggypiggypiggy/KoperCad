//! The names `{ui:id}` shows in lesson text for every anchor, so a step
//! reads the same whether or not the control has been drawn yet. Add a line
//! here with each new entry of `ANCHORS` (a test checks both lists agree).

/// `(anchor id, the name on screen)`. The name is what the control says (a
/// button's text) or what the person calls it (a panel, a badge).
pub(crate) const ANCHOR_LABELS: &[(&str, &str)] = &[
    ("start.learn", "Learn"),
    ("menu.project", "KoperCAD menu"),
    ("palette.button", "Search or run"),
    ("palette.field", "Command field"),
    ("dock.select", "Select"),
    ("dock.place", "Place"),
    ("dock.connect", "Connect"),
    ("dock.cable", "Cable tool"),
    ("dock.live", "Live view button"),
    ("dock.undo", "Undo"),
    ("dock.redo", "Redo"),
    ("dock.corners", "Corners"),
    ("dock.lines", "Lines"),
    ("dock.hint", "Hint line"),
    ("dock.proposals", "Proposals"),
    ("issue.pill", "Issues"),
    ("inspector.description", "Description field"),
    ("inspector.rated_current", "Rated current field"),
    ("wire.length", "Wire length field"),
    ("wire.section", "Wire cross-section field"),
    ("wire.load", "Wire load current field"),
    ("job.pill", "Failed jobs"),
    ("whats_new.pill", "What's new"),
    ("help.button", "Help button"),
    ("drawer.terminals", "Terminals drawer"),
    ("drawer.terminals.tab", "Terminals tab"),
    ("drawer.terminals.accept", "Accept … proposed button"),
    ("drawer.cables", "Cables drawer"),
    ("drawer.cables.tab", "Cables tab"),
    ("drawer.cables.accept", "Accept … proposed button"),
    ("drawer.devices", "Devices drawer"),
    ("drawer.devices.tab", "Devices tab"),
    ("live.reset", "Reset"),
    ("live.card", "Live potentials"),
    ("live.protection", "Protective devices card"),
    ("live.protection.speed", "Protection time speed"),
    ("live.protection.reset", "Reset button"),
    ("live.protection.test", "Test (hold) button"),
    ("live.protection.cool", "Let everything cool down button"),
    ("live.controller", "Controller card"),
    ("live.controller.gamepad", "Gamepad section"),
    ("live.pole", "Pole badge"),
    ("live.coil", "Coil badge"),
    ("live.output", "Output badge"),
    ("live.current_paths", "Current paths"),
    ("live.measure", "Measure"),
    ("live.measure.card", "Measure card"),
    ("live.measure.voltage", "Voltage"),
    ("live.measure.resistance", "Resistance"),
    ("live.measure.current", "Current"),
    ("log.pane", "Log pane"),
    ("defects.kind", "Defect kind"),
    ("defects.device", "Defect device"),
    ("defects.pin_device", "Defect pin device"),
    ("defects.pin", "Defect pin"),
    ("defects.wire", "Defect wire"),
    ("defects.supply", "Defect supply"),
    ("defects.touches", "Defect touches"),
    ("defects.inject", "Inject defect"),
    ("defects.guess", "Faulty device"),
    ("defects.repair_device", "Repair this device"),
    ("defects.repair", "Repair"),
    ("variants.name", "Name of this choice"),
    ("variants.save", "Save current choice as a variant"),
    ("plc.example", "Example"),
    ("plc.mixing", "Mixing line"),
    ("plc.sequence", "Sequence"),
    ("plc.run", "▶ Run"),
    ("plc.text", "Program text box"),
    ("cabinet.place_all", "Place all"),
    ("cabinet.accept", "Accept"),
    ("cabinet.rules", "Rules"),
    ("cabinet.plate", "Plate setup"),
    ("cable.list", "Cable list"),
    ("electrical.earthing", "Earthing system"),
    ("electrical.zone", "Hazardous zone on site"),
    (
        "electrical.building_function",
        "Building use (turns on RCD rules)",
    ),
    ("cable.shields", "Shield list"),
    ("cable.add_shield", "Add shield button"),
    ("issues.waive_author", "Waiver author"),
    ("issues.waive_date", "Waiver date"),
    ("issues.waive_measure", "Compensating measure"),
    ("cabinet.plate_width", "Plate width"),
    ("cabinet.plate_height", "Plate height"),
    ("cabinet.plate_apply", "Apply plate"),
    ("cabinet.plate_check", "Plate size check"),
    ("sizing.free_space", "Free space input"),
    ("sizing.ducts", "Ducts input"),
    ("sizing.ambient_max", "Ambient max input"),
    ("sizing.inside_max", "Inside max input"),
    ("sizing.enclosures", "Enclosures button"),
    ("parts.tab_parts", "Parts tab"),
    ("parts.tab_quality", "Quality tab"),
    ("parts.tab_duplicates", "Duplicates tab"),
    ("parts.tab_review", "Review tab"),
    ("parts.quality_chips", "Gaps chips"),
    ("safety.wear", "Wear %"),
    ("options.tie_first", "the first value"),
    ("safety.validation_plan", "Validation plan"),
    ("safety.run_pretests", "Run pre-tests"),
    ("safety.result", "Result on the machine"),
    ("safety.result.pass", "Passed segment"),
    ("safety.result.fail", "Failed segment"),
    ("safety.result.na", "Not applicable segment"),
    ("safety.record_by", "Tester name box"),
    ("safety.record_measured", "Measured value box"),
    ("safety.record_note", "Result note box"),
    ("safety.test.trigger", "Trigger test"),
    ("safety.test.reset", "Reset test"),
    ("safety.test.response", "Response time test"),
    ("safety.test.fault", "Fault test"),
    ("safety.test.fault_weld", "Welded contactor test"),
    ("safety.test.drive", "Drive and brake test"),
    ("safety.export_validation", "Export validation record"),
    ("safety.doc_pack", "Export documentation pack"),
    ("numbering.window", "Wire numbering window"),
    ("numbering.apply", "Number button"),
    ("numbering.scheme", "Scheme and mode"),
    ("renumber.devices_window", "Renumber devices window"),
    ("renumber.devices_apply", "Renumber button"),
    ("terminal.renumber_window", "Renumber terminals window"),
    ("terminal.renumber_apply", "Renumber button"),
    ("macro.place_button", "Place button"),
    ("cabinet.routes", "Route all"),
    ("cabinet.emc", "EMC"),
    ("build_order.previous", "Previous"),
    ("build_order.next", "Next"),
    ("build_order.show_all", "Show all"),
    ("build_order.work_cards", "Work cards (PDF)"),
    ("build_order.print_step", "Print this step"),
    ("wire_it.previous", "Previous"),
    ("wire_it.next", "Next"),
    ("wire_it.run", "Run, next wire"),
    ("wire_it.next_open", "Next not run"),
    ("wire_it.print", "Print list (PDF)"),
    ("wire_it.show_all", "Show all"),
    ("emc.check.preview", "Preview"),
    ("emc.check.apply", "Apply"),
    ("emc.check.show_plate", "On the plate"),
    ("emc.whatif.before", "Before"),
    ("emc.whatif.after", "After"),
    ("emc.whatif.apply", "Apply"),
    ("emc.plate.classes", "Classes"),
    ("emc.plate.keepclear", "Keep-clear"),
    ("emc.plate.hotspots", "Hot spots chip"),
    ("emc.plate.exposure", "Exposure map"),
    ("emc.hotspot.worst", "Worst hot spot"),
    ("emc.plate.bonding", "Bonding"),
    ("emc.plate.shields", "Shields"),
    ("emc.nets.motor", "Motor and drive output"),
    ("emc.nets.preview", "Preview"),
    ("emc.nets.apply", "Apply"),
    ("emc.nets.set_control", "control"),
    ("emc.nets.close", "Close"),
    ("cabinet.cutlist", "Cut list"),
    ("cabinet.table", "Table"),
    ("cabinet.heat", "Heat"),
    ("heat.chips", "Heat chips"),
    ("heat.legend", "Heat legend"),
    ("heat.simulate", "Simulate heat"),
    ("heat.cooling_advice", "Cooling advice button"),
    ("heat.cooling_whatif", "Cooling what-if button"),
    ("heat.layout.apply", "Apply the moves button"),
    ("heat.cooler_layout", "Suggest a cooler layout"),
    ("assembly.design.temperature", "Temperature rise item"),
    ("assembly.heat.keep", "Calculate heat rise and keep"),
    ("heat.advice.add", "Add button of the best option"),
    ("heat.selection.add", "Add … to the cabinet button"),
    ("heat.whatif.go", "Try the fixes button"),
    ("heat.whatif.apply", "Add the openings to Vents and fans"),
    ("cabinet.canvas", "Cabinet canvas"),
    ("workspace.view3d", "3D canvas"),
    ("view3d.heat", "Heat button"),
    ("switcher.schematic", "Schematic chip"),
    ("switcher.cabinet", "Cabinet chip"),
    ("switcher.view3d", "3D chip"),
    ("switcher.reports", "Reports chip"),
    ("switcher.commissioning", "Commissioning chip"),
    ("switcher.learn", "Learn chip"),
    ("outline.pages", "Pages list"),
    ("outline.toggle", "Pages button"),
    ("outline.rows", "Pages list rows"),
    ("outline.new", "New menu of the Pages list"),
    ("pages.form", "New pages window"),
    ("outline.filter", "Filter pages field"),
    ("page.switcher", "Page switcher"),
    ("commissioning.who", "By menu"),
    ("commissioning.who_name", "Name box in the By menu"),
    ("settings.standard.nfpa", "NFPA 79 / ANSI Y32.2"),
    ("settings.standard.switch", "Switch placed symbols"),
    ("commissioning.punch", "Punch tab"),
    ("commissioning.redlines", "Redlines tab"),
    ("commissioning.test", "Test tab"),
    ("commissioning.test_ohm", "Continuity reading"),
    ("commissioning.test_open", "Open circuit"),
    ("commissioning.test_mohm", "Insulation reading"),
    ("commissioning.test_record", "Record button"),
    ("commissioning.reset", "Reset"),
    ("commissioning.test_pdf", "Write test sheet PDF"),
    ("commissioning.redline_apply", "Apply to drawing button"),
    ("commissioning.report", "Write PDF report item"),
    ("commissioning.photo", "Add photo button"),
    ("commissioning.photo_view", "Photo thumbnail"),
    ("commissioning.sign", "Sign and verify button"),
    ("commissioning.field_export", "Export field results item"),
    ("commissioning.field_import", "Import field results item"),
    ("commissioning.next_open", "Next open button"),
    ("commissioning.pass", "Pass button"),
    ("commissioning.fail", "Fail button"),
    ("commissioning.resolve", "Fixed or Verified button"),
    ("commissioning.punch_title", "New punch item box"),
    ("commissioning.punch_add", "Add button"),
    ("commissioning.sign_name", "Name of the person verifying"),
    ("commissioning.redline_change", "New value chip"),
    ("commissioning.redline_text", "Redline box"),
    ("commissioning.redline_add", "Add redline button"),
    ("cabinet.unplaced", "Unplaced list"),
    ("cabinet.problems", "Problems"),
    ("cabinet.inspector", "Cabinet inspector"),
    ("cabinet.door", "Door and depth"),
    ("cabinet.surface", "Surface"),
    ("cabinet.door.depth", "Inside depth"),
    ("cabinet.door.apply", "Apply"),
    ("cabinet.routes_panel", "Routes panel"),
    ("cabinet.entries_panel", "Entries panel"),
    ("cabinet.wire_rules", "Wire rules"),
    ("cabinet.sizing", "Size enclosure"),
    ("cabinet.rails", "Rails"),
    ("cabinet.plate_drawing", "Plate drawing"),
    ("cabinet.more", "More"),
    ("issues.list", "Issues list"),
    ("safety.new_function", "New safety function"),
    ("safety.from_drawing", "From drawing"),
    ("safety.severity.s1", "S1"),
    ("safety.severity.s2", "S2"),
    ("safety.exposure.f1", "F1"),
    ("safety.exposure.f2", "F2"),
    ("safety.avoidance.p1", "P1"),
    ("safety.avoidance.p2", "P2"),
    ("safety.route.pl", "ISO 13849-1"),
    ("safety.route.sil", "IEC 62061"),
    ("safety.stop.function", "Drive stop"),
    ("safety.stop.result", "Result of the safe stop"),
    ("safety.stop.estop", "Emergency stop"),
    ("safety.stop.protective", "Protective stop"),
    ("safety.stop.other", "Other"),
    ("safety.stop.category", "Stop category"),
    ("safety.stop.category.none", "Stop category not stated"),
    ("safety.stop.category.c0", "Stop category 0"),
    ("safety.stop.category.c1", "Stop category 1"),
    ("safety.stop.category.c2", "Stop category 2"),
    ("safety.reset.manual", "manual"),
    ("safety.reset.auto", "auto"),
    ("safety.latching", "Latching"),
    ("safety.restart_on_reset", "Restarts on reset"),
    ("safety.tab.functions", "Functions and calculator"),
    ("safety.tab.distance", "Safe distance and stop"),
    ("safety.sensor.category.b", "Sensor category B"),
    ("safety.sensor.category.1", "Sensor category 1"),
    ("safety.sensor.category.2", "Sensor category 2"),
    ("safety.sensor.category.3", "Sensor category 3"),
    ("safety.sensor.category.4", "Sensor category 4"),
    ("safety.sensor.dc", "DCavg %"),
    ("safety.sensor.ccf", "CCF score"),
    ("safety.sensor.value", "Reliability value"),
    ("safety.logic.category.b", "Logic category B"),
    ("safety.logic.category.1", "Logic category 1"),
    ("safety.logic.category.2", "Logic category 2"),
    ("safety.logic.category.3", "Logic category 3"),
    ("safety.logic.category.4", "Logic category 4"),
    ("safety.logic.dc", "DCavg %"),
    ("safety.logic.ccf", "CCF score"),
    ("safety.logic.value", "Reliability value"),
    ("safety.actuator.category.b", "Actuator category B"),
    ("safety.actuator.category.1", "Actuator category 1"),
    ("safety.actuator.category.2", "Actuator category 2"),
    ("safety.actuator.category.3", "Actuator category 3"),
    ("safety.actuator.category.4", "Actuator category 4"),
    ("safety.actuator.dc", "DCavg %"),
    ("safety.actuator.ccf", "CCF score"),
    ("safety.actuator.value", "Reliability value"),
    ("safety.duty.cycle", "Cycle s"),
    ("safety.achieved", "Achieved against required"),
    ("safety.limited_by", "Limited by"),
    ("safety.copy", "Copy function as text"),
    ("issues.waive_reason", "Reason"),
    ("issues.waive", "Waive"),
    ("review.open", "Open flawed project"),
    ("review.subject", "Device or cable field"),
    ("review.use_selection", "Use selection"),
    ("review.add", "Add finding"),
    ("review.grade", "Grade"),
    ("review.copy", "Copy findings"),
    ("issues.restore", "Restore"),
    ("macro.place", "Place macro"),
    ("macro.save_confirm", "Save button"),
    ("macros.window", "Macros"),
    ("macros.export", "Export..."),
    ("macros.place_search", "Search macros"),
    ("cogs.import", "Import…"),
    ("cogs.add_examples", "Add examples"),
    ("standards.iec60204", "IEC 60204-1 tick"),
    ("standards.nfpa79", "NFPA 79 tick"),
    ("standards.ul508a", "UL 508A tick"),
    ("standards.inputs", "Electrical inputs button"),
    ("standards.calculations", "Calculations button"),
    ("standards.save_pdf", "Save report as PDF"),
    ("bench.window", "Bench output"),
    ("bench.tab.cut", "Cut list tab"),
    ("bench.tab.ferrules", "Ferrules tab"),
    ("bench.tab.labels", "Labels tab"),
    ("bench.tab.kitting", "Kitting tab"),
    ("kitting.export", "Export kitting list (PDF) button"),
    ("build.screen", "Build mode"),
    ("build.done", "Done button"),
    ("build.problem", "Problem button"),
    ("build.raise", "Raise problem button"),
    ("handover.fix", "Fix these first"),
    ("handover.anyway", "Hand over anyway"),
    ("protection.tab.curves", "Curves tab"),
    ("protection.tab.selectivity", "Selectivity tab"),
    ("protection.tab.map", "Map tab"),
    ("protection.tab.rating", "Panel rating tab"),
    ("protection.supply", "Fault current box"),
    ("calc.tab.circuits", "Circuits tab"),
    ("calc.tab.starters", "Motor starters tab"),
    ("calc.tab.sccr", "Panel SCCR tab"),
    ("calc.tab.busbar_impedance", "Busbar impedance tab"),
    ("calc.tab.mechanical", "Mechanical tab"),
    ("calc.tab.busbar_heat", "Busbar heat tab"),
    ("calc.tab.assembly_heat", "Assembly heat tab"),
    ("calc.tab.energy", "Energy tab"),
    ("autopilot.window", "Autopilot"),
    ("autopilot.accept_all", "Accept all button"),
];

/// The name of an anchor, if the table has it.
pub(crate) fn anchor_label(id: &str) -> Option<&'static str> {
    ANCHOR_LABELS
        .iter()
        .find(|(anchor, _)| *anchor == id)
        .map(|(_, label)| *label)
}

/// A menu entry as an anchor: `menu.File` for the menu in the bar and
/// `cmd.export.sheets` for the command row inside it, so a lesson writes
/// `{ui:cmd.export.sheets}` and the card shows the row's own label.
#[derive(Debug, Clone)]
pub(crate) struct MenuAnchor {
    pub id: String,
    pub label: String,
    /// The anchor to point at while this one is not on screen (the menu a
    /// command row lives in is closed).
    pub parent: Option<String>,
}

/// Every menu and every command row of the bar's menus.
pub(crate) fn menu_anchors() -> &'static [MenuAnchor] {
    static ALL: std::sync::OnceLock<Vec<MenuAnchor>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        use novo_workflow::menus::{self, MENUS, MenuItem};
        let mut all = Vec::new();
        for menu in MENUS {
            let items = menus::layout(menu);
            if items.is_empty() {
                continue;
            }
            let parent = format!("menu.{menu}");
            all.push(MenuAnchor {
                id: parent.clone(),
                label: menu.to_owned(),
                parent: None,
            });
            let row = |info: &novo_workflow::commands::CommandInfo| MenuAnchor {
                id: format!("cmd.{}", info.id),
                label: info.label.to_owned(),
                parent: Some(parent.clone()),
            };
            for item in &items {
                match item {
                    MenuItem::Command(info) => all.push(row(info)),
                    MenuItem::Submenu { items, .. } => all.extend(items.iter().map(|i| row(i))),
                    MenuItem::Separator => {}
                }
            }
        }
        // A row that moved to a rail keeps its anchor: the rail draws it.
        for id in menus::MOVED {
            if let Some(info) = novo_workflow::commands::get(id) {
                all.push(MenuAnchor {
                    id: format!("cmd.{id}"),
                    label: info.label.to_owned(),
                    parent: None,
                });
            }
        }
        // A drawer toolbar draws a button for a command that left Draw; while
        // the drawer is shut a lesson points at the rail button that opens it.
        for (drawer, ids) in novo_workflow::homes::DRAWER_TOOLBARS {
            for id in *ids {
                if let Some(info) = novo_workflow::commands::get(id) {
                    all.push(MenuAnchor {
                        id: format!("cmd.{id}"),
                        label: info.label.to_owned(),
                        parent: Some(format!("cmd.{drawer}")),
                    });
                }
            }
        }
        // The Pages list offers the page commands in its right-click menu; while
        // the list is hidden a lesson points at the list, and from there at the
        // button that opens it.
        // The Macros window has Import, Export pack and Edit parameters buttons;
        // while it is shut a lesson points at the window, and from there at the
        // Macros row that opens it.
        for (panel, ids) in novo_workflow::homes::PANEL_BUTTONS {
            let parent = match *panel {
                "Pages list" => "outline.pages",
                "Macros window" => "macros.window",
                _ => continue,
            };
            for id in *ids {
                if let Some(info) = novo_workflow::commands::get(id) {
                    all.push(MenuAnchor {
                        id: format!("cmd.{id}"),
                        label: info.label.to_owned(),
                        parent: Some(parent.to_owned()),
                    });
                }
            }
        }
        // A centre draws a tile for each command; while it is shut a lesson
        // points at the File row that opens it.
        for centre in novo_workflow::centres::CENTRES {
            for id in centre.ids() {
                if novo_workflow::centres::replaces_menu_row(id)
                    && let Some(info) = novo_workflow::commands::get(id)
                {
                    all.push(MenuAnchor {
                        id: format!("cmd.{id}"),
                        label: info.label.to_owned(),
                        parent: Some(format!("cmd.{}", centre.opener())),
                    });
                }
            }
        }
        all
    })
}

/// The `cmd.<id>` anchor of a command whose menu row moved to a rail.
pub(crate) fn moved_anchor(id: &str) -> Option<&'static str> {
    menu_anchors()
        .iter()
        .find(|m| m.parent.is_none() && m.id.strip_prefix("cmd.") == Some(id))
        .map(|m| m.id.as_str())
}

/// The name `{ui:id}` shows: the table's, or a menu entry's own label.
pub(crate) fn any_anchor_label(id: &str) -> Option<String> {
    anchor_label(id).map(str::to_owned).or_else(|| {
        menu_anchors()
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.label.clone())
    })
}

/// Where to point when `id` is not on screen this frame: the menu a
/// command row is in, or the More button a folded cabinet bar button hides
/// behind.
pub(crate) fn anchor_fallback(id: &str) -> Option<String> {
    if let Some(m) = menu_anchors().iter().find(|m| m.id == id) {
        return m.parent.clone();
    }
    match id {
        "cabinet.rules"
        | "cabinet.plate"
        | "cabinet.sizing"
        | "cabinet.cutlist"
        | "cabinet.heat"
        | "cabinet.rails"
        | "cabinet.plate_drawing" => Some("cabinet.more".to_owned()),
        // The list and the field are not there until their button is pressed.
        "outline.pages" | "outline.rows" | "outline.new" | "outline.filter" => {
            Some("outline.toggle".to_owned())
        }
        "pages.form" => Some("outline.new".to_owned()),
        "macros.window" => Some("cmd.macro.browser".to_owned()),
        "palette.field" => Some("palette.button".to_owned()),
        "heat.chips"
        | "heat.legend"
        | "heat.simulate"
        | "heat.cooling_advice"
        | "heat.cooling_whatif"
        | "heat.cooler_layout" => Some("cabinet.heat".to_owned()),
        _ => None,
    }
}
