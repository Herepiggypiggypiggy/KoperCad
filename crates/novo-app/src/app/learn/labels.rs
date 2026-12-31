//! The names `{ui:id}` shows in lesson text for every anchor, so a step
//! reads the same whether or not the control has been drawn yet. Add a line
//! here with each new entry of `ANCHORS` (a test checks both lists agree).

/// `(anchor id, the name on screen)`. The name is what the control says (a
/// button's text) or what the person calls it (a panel, a badge).
pub(crate) const ANCHOR_LABELS: &[(&str, &str)] = &[
    ("alarms.seen", "Seen"),
    ("assembly.design.temperature", "Temperature rise item"),
    ("assembly.heat.keep", "Calculate heat rise and keep"),
    ("assistant.window", "Ask Claude"),
    ("autopilot.accept_all", "Accept all button"),
    ("autopilot.window", "Autopilot"),
    ("bench.tab.cut", "Cut list tab"),
    ("bench.tab.ferrules", "Ferrules tab"),
    ("bench.tab.kitting", "Kitting tab"),
    ("bench.tab.labels", "Labels tab"),
    ("bench.window", "Bench output"),
    ("booster.air", "Air in the vessel"),
    ("booster.inlet", "Water at the inlet"),
    ("booster.time", "10×"),
    ("build.done", "Done button"),
    ("build.problem", "Problem button"),
    ("build.raise", "Raise problem button"),
    ("build.screen", "Build mode"),
    ("build_order.next", "Next"),
    ("build_order.previous", "Previous"),
    ("build_order.print_step", "Print this step"),
    ("build_order.show_all", "Show all"),
    ("build_order.work_cards", "Work cards (PDF)"),
    ("cabinet.accept", "Accept"),
    ("cabinet.canvas", "Cabinet canvas"),
    ("cabinet.cutlist", "Cut list"),
    ("cabinet.door", "Door and depth"),
    ("cabinet.door.apply", "Apply"),
    ("cabinet.door.depth", "Inside depth"),
    ("cabinet.emc", "EMC"),
    ("cabinet.entries_panel", "Entries panel"),
    ("cabinet.heat", "Heat"),
    ("cabinet.inspector", "Cabinet inspector"),
    ("cabinet.more", "More"),
    ("cabinet.place_all", "Place all"),
    ("cabinet.plate", "Plate setup"),
    ("cabinet.plate_apply", "Apply plate"),
    ("cabinet.plate_check", "Plate size check"),
    ("cabinet.plate_drawing", "Plate drawing"),
    ("cabinet.plate_height", "Plate height"),
    ("cabinet.plate_width", "Plate width"),
    ("cabinet.problems", "Problems"),
    ("cabinet.rails", "Rails"),
    ("cabinet.rails.row", "Rail or duct row"),
    ("cabinet.routes", "Route all"),
    ("cabinet.routes_panel", "Routes panel"),
    ("cabinet.rules", "Rules"),
    ("cabinet.sizing", "Size enclosure"),
    ("cabinet.surface", "Surface"),
    ("cabinet.table", "Table"),
    ("cabinet.unplaced", "Unplaced list"),
    ("cabinet.wire_rules", "Wire rules"),
    ("cable.add_shield", "Add shield button"),
    ("cable.list", "Cable list"),
    ("cable.shields", "Shield list"),
    ("calc.tab.assembly_heat", "Assembly heat tab"),
    ("calc.tab.busbar_heat", "Busbar heat tab"),
    ("calc.tab.busbar_impedance", "Busbar impedance tab"),
    ("calc.tab.circuits", "Circuits tab"),
    ("calc.tab.energy", "Energy tab"),
    ("calc.tab.mechanical", "Mechanical tab"),
    ("calc.tab.power_quality", "Power quality tab"),
    ("calc.tab.sccr", "Panel SCCR tab"),
    ("calc.tab.starters", "Motor starters tab"),
    ("cogs.add_examples", "Add examples"),
    ("cogs.allow", "Allow"),
    ("cogs.import", "Import…"),
    ("cogs.list", "Cog list"),
    ("commissioning.fail", "Fail button"),
    ("commissioning.field_export", "Export field results item"),
    ("commissioning.field_import", "Import field results item"),
    ("commissioning.next_open", "Next open button"),
    ("commissioning.pass", "Pass button"),
    ("commissioning.photo", "Add photo button"),
    ("commissioning.photo_view", "Photo thumbnail"),
    ("commissioning.punch", "Punch tab"),
    ("commissioning.punch_add", "Add button"),
    ("commissioning.punch_title", "New punch item box"),
    ("commissioning.redline_add", "Add redline button"),
    ("commissioning.redline_apply", "Apply to drawing button"),
    ("commissioning.redline_change", "New value chip"),
    ("commissioning.redline_text", "Redline box"),
    ("commissioning.redlines", "Redlines tab"),
    ("commissioning.report", "Write PDF report item"),
    ("commissioning.reset", "Reset"),
    ("commissioning.resolve", "Fixed or Verified button"),
    ("commissioning.sign", "Sign and verify button"),
    ("commissioning.sign_name", "Name of the person verifying"),
    ("commissioning.test", "Test tab"),
    ("commissioning.test_mohm", "Insulation reading"),
    ("commissioning.test_ohm", "Continuity reading"),
    ("commissioning.test_open", "Open circuit"),
    ("commissioning.test_pdf", "Write test sheet PDF"),
    ("commissioning.test_record", "Record button"),
    ("commissioning.who", "By menu"),
    ("commissioning.who_name", "Name box in the By menu"),
    ("cooling.fan", "Tower fan"),
    ("cooling.time", "10×"),
    ("defects.device", "Defect device"),
    ("defects.guess", "Faulty device"),
    ("defects.inject", "Inject defect"),
    ("defects.kind", "Defect kind"),
    ("defects.pin", "Defect pin"),
    ("defects.pin_device", "Defect pin device"),
    ("defects.repair", "Repair"),
    ("defects.repair_device", "Repair this device"),
    ("defects.supply", "Defect supply"),
    ("defects.touches", "Defect touches"),
    ("defects.wire", "Defect wire"),
    ("dock.cable", "Draw cable tool"),
    ("dock.connect", "Connect"),
    ("dock.corners", "Corners"),
    ("dock.hint", "Hint line"),
    ("dock.lines", "Lines"),
    ("dock.live", "Live view button"),
    ("dock.place", "Place"),
    ("dock.proposals", "Proposals"),
    ("dock.redo", "Redo"),
    ("dock.select", "Select"),
    ("dock.undo", "Undo"),
    ("dosing.fill", "Fill the tank"),
    ("dosing.flow", "Water flow"),
    ("dosing.flush", "Flush the contact tank"),
    ("dosing.leak", "The tank leaks"),
    ("dosing.time", "60×"),
    ("drawer.cables", "Cables drawer"),
    ("drawer.cables.accept", "Accept … proposed button"),
    ("drawer.cables.tab", "Cables tab"),
    ("drawer.devices", "Devices drawer"),
    ("drawer.devices.tab", "Devices tab"),
    ("drawer.terminals", "Terminals drawer"),
    ("drawer.terminals.accept", "Accept … proposed button"),
    ("drawer.terminals.tab", "Terminals tab"),
    (
        "electrical.building_function",
        "Building use (turns on RCD rules)",
    ),
    (
        "electrical.control_method",
        "Control circuit insulation fault method",
    ),
    (
        "electrical.earth_electrode_ohm",
        "Earth electrode RA, TT (\u{3a9})",
    ),
    ("electrical.earthing", "Earthing system"),
    (
        "electrical.it_first_fault_ma",
        "First-fault current, IT (mA)",
    ),
    ("electrical.zone", "Hazardous zone on site"),
    ("emc.check.apply", "Apply"),
    ("emc.check.preview", "Preview"),
    ("emc.check.show_plate", "On the plate"),
    ("emc.check.switch", "EMC rules switch"),
    ("emc.hotspot.worst", "Worst hot spot"),
    ("emc.nets.apply", "Apply"),
    ("emc.nets.close", "Close"),
    ("emc.nets.motor", "Motor and drive output"),
    ("emc.nets.preview", "Preview"),
    ("emc.nets.set_control", "control"),
    ("emc.plate.bonding", "Bonding"),
    ("emc.plate.classes", "Classes"),
    ("emc.plate.exposure", "Exposure map"),
    ("emc.plate.hotspots", "Hot spots chip"),
    ("emc.plate.keepclear", "Keep-clear"),
    ("emc.plate.shields", "Shields"),
    ("emc.whatif.after", "After"),
    ("emc.whatif.apply", "Apply"),
    ("emc.whatif.before", "Before"),
    ("filter_plant.dirty", "Nearly dirty filter"),
    ("filter_plant.lamp", "UV lamp works"),
    ("filter_plant.time", "10×"),
    ("handover.anyway", "Hand over anyway"),
    ("handover.fix", "Fix these first"),
    ("heat.advice.add", "Add the best pair"),
    ("heat.chips", "Heat chips"),
    ("heat.cooler_layout", "Suggest a cooler layout"),
    ("heat.cooling_advice", "Cooling advice button"),
    ("heat.cooling_whatif", "Cooling what-if button"),
    ("heat.layout.apply", "Apply the moves button"),
    ("heat.legend", "Heat legend"),
    ("heat.selection.add", "Add … to the cabinet button"),
    ("heat.simulate", "Simulate heat"),
    ("heat.whatif.apply", "Add the openings to Vents and fans"),
    ("heat.whatif.go", "Try the fixes button"),
    ("help.button", "Help button"),
    ("inspector.add_property", "Add button"),
    ("inspector.description", "Description field"),
    ("inspector.efficiency_pct", "Efficiency field"),
    ("inspector.ex_marking", "Ex marking field"),
    ("inspector.load_profile", "Load profile field"),
    ("inspector.part", "Choose..."),
    ("inspector.part_change", "Change..."),
    ("inspector.power_factor", "Power factor field"),
    ("inspector.rated_current", "Rated current field"),
    ("inspector.standby_w", "Standby power field"),
    ("inspector.start_method", "Starting method field"),
    ("inspector.zone", "Hazardous zone field"),
    ("issue.pill", "Issues"),
    ("issues.list", "Issues list"),
    ("issues.restore", "Restore"),
    ("issues.waive", "Waive"),
    ("issues.waive_author", "By box"),
    ("issues.waive_date", "Waiver date"),
    ("issues.waive_measure", "Compensating measure, if any"),
    ("issues.waive_reason", "Why this is acceptable"),
    ("job.pill", "Failed jobs"),
    ("kitting.export", "Export kitting list (PDF) button"),
    ("kitting.shopping", "Shopping list"),
    ("kitting.stock", "Stock the shop buys and holds"),
    ("live.card", "Live potentials"),
    ("live.coil", "Coil badge"),
    ("live.controller", "Controller card"),
    ("live.controller.gamepad", "Gamepad section"),
    ("live.current_paths", "Current paths"),
    ("live.measure", "Measure"),
    ("live.measure.card", "Measure card"),
    ("live.measure.current", "Current"),
    ("live.measure.resistance", "Resistance"),
    ("live.measure.voltage", "Voltage"),
    ("live.output", "Output badge"),
    ("live.pole", "Pole badge"),
    ("live.protection", "Protective devices card"),
    ("live.protection.cool", "Let everything cool down button"),
    ("live.protection.reset", "Reset button"),
    ("live.protection.speed", "Protection time speed"),
    ("live.protection.test", "Test (hold) button"),
    ("live.reset", "Reset"),
    ("log.pane", "Log pane"),
    ("macro.place", "Place macro"),
    ("macro.place_button", "Place button"),
    ("macro.save_confirm", "Save button"),
    ("macros.editor_list", "Macro list"),
    ("macros.export", "Export..."),
    ("macros.place_search", "Search macros"),
    ("macros.window", "Macros"),
    ("menu.project", "KoperCAD menu"),
    ("numbering.apply", "Number button"),
    ("numbering.scheme", "Scheme and mode"),
    ("numbering.window", "Wire numbering window"),
    ("options.tie_first", "the first value"),
    ("outline.filter", "Filter pages field"),
    ("outline.new", "New menu of the Pages list"),
    ("outline.pages", "Pages list"),
    ("outline.rows", "Pages list rows"),
    ("outline.toggle", "Pages button"),
    ("page.switcher", "Page switcher"),
    ("pages.form", "New pages window"),
    ("palette.button", "Search or run"),
    ("palette.field", "Command field"),
    ("parts.duplicate_first", "First duplicate group"),
    ("parts.quality_chips", "Gaps chips"),
    ("parts.quality_price", "Price chip"),
    ("parts.tab_duplicates", "Duplicates tab"),
    ("parts.tab_parts", "Parts tab"),
    ("parts.tab_quality", "Quality tab"),
    ("parts.tab_review", "Review tab"),
    ("plc.example", "Example"),
    ("plc.mixing", "Mixing line"),
    ("plc.run", "▶ Run"),
    ("plc.sequence", "Sequence"),
    ("plc.text", "Program text box"),
    ("protection.supply", "Fault current box"),
    ("protection.tab.curves", "Curves tab"),
    ("protection.tab.map", "Map tab"),
    ("protection.tab.rating", "Panel rating tab"),
    ("protection.tab.selectivity", "Selectivity tab"),
    ("pump_curves.add", "Add point"),
    (
        "pump_curves.typical",
        "Typical pumps for this duty (estimate)",
    ),
    ("pump_curves.typical_use", "Use"),
    ("pump_curves.use", "Use these points"),
    ("pump_pit.time", "10×"),
    ("renumber.devices_apply", "Renumber button"),
    ("renumber.devices_window", "Renumber devices window"),
    ("review.add", "Add finding"),
    ("review.copy", "Copy findings"),
    ("review.grade", "Grade"),
    ("review.open", "Open flawed project"),
    ("review.subject", "Device or cable field"),
    ("review.use_selection", "Use selection"),
    ("safety.achieved", "Achieved against required"),
    ("safety.actuator.category.1", "Actuator category 1"),
    ("safety.actuator.category.2", "Actuator category 2"),
    ("safety.actuator.category.3", "Actuator category 3"),
    ("safety.actuator.category.4", "Actuator category 4"),
    ("safety.actuator.category.b", "Actuator category B"),
    ("safety.actuator.ccf", "CCF score"),
    ("safety.actuator.dc", "DCavg %"),
    ("safety.actuator.value", "Reliability value"),
    ("safety.avoidance.p1", "P1"),
    ("safety.avoidance.p2", "P2"),
    ("safety.copy", "Copy function as text"),
    ("safety.doc_pack", "Export documentation pack"),
    ("safety.duty.cycle", "Cycle s"),
    ("safety.export_validation", "Export validation record"),
    ("safety.exposure.f1", "F1"),
    ("safety.exposure.f2", "F2"),
    ("safety.from_drawing", "From drawing"),
    ("safety.latching", "Latching"),
    ("safety.limited_by", "Limited by"),
    ("safety.logic.category.1", "Logic category 1"),
    ("safety.logic.category.2", "Logic category 2"),
    ("safety.logic.category.3", "Logic category 3"),
    ("safety.logic.category.4", "Logic category 4"),
    ("safety.logic.category.b", "Logic category B"),
    ("safety.logic.ccf", "CCF score"),
    ("safety.logic.dc", "DCavg %"),
    ("safety.logic.value", "Reliability value"),
    ("safety.new_function", "New safety function"),
    ("safety.record_by", "By box"),
    ("safety.record_measured", "Measured box"),
    ("safety.record_note", "Note box"),
    ("safety.reset.auto", "auto"),
    ("safety.reset.manual", "manual"),
    ("safety.restart_on_reset", "Restarts on reset"),
    ("safety.result", "Result on the machine"),
    ("safety.result.fail", "Failed segment"),
    ("safety.result.na", "Not applicable segment"),
    ("safety.result.pass", "Passed segment"),
    ("safety.route.pl", "ISO 13849-1"),
    ("safety.route.sil", "IEC 62061"),
    ("safety.run_pretests", "Run pre-tests"),
    ("safety.sensor.category.1", "Sensor category 1"),
    ("safety.sensor.category.2", "Sensor category 2"),
    ("safety.sensor.category.3", "Sensor category 3"),
    ("safety.sensor.category.4", "Sensor category 4"),
    ("safety.sensor.category.b", "Sensor category B"),
    ("safety.sensor.ccf", "CCF score"),
    ("safety.sensor.dc", "DCavg %"),
    ("safety.sensor.value", "Reliability value"),
    ("safety.severity.s1", "S1"),
    ("safety.severity.s2", "S2"),
    ("safety.stop.category", "Stop category"),
    ("safety.stop.category.c0", "Stop category 0"),
    ("safety.stop.category.c1", "Stop category 1"),
    ("safety.stop.category.c2", "Stop category 2"),
    ("safety.stop.category.none", "Stop category not stated"),
    ("safety.stop.estop", "Emergency stop"),
    ("safety.stop.function", "Drive stop"),
    ("safety.stop.other", "Other"),
    ("safety.stop.protective", "Protective stop"),
    ("safety.stop.result", "Result of the safe stop"),
    ("safety.tab.distance", "Safe distance and stop"),
    ("safety.tab.functions", "Functions and calculator"),
    ("safety.test.drive", "Drive and brake test"),
    ("safety.test.fault", "Fault test"),
    ("safety.test.fault_weld", "Welded contactor test"),
    ("safety.test.reset", "Reset test"),
    ("safety.test.response", "Response time test"),
    ("safety.test.trigger", "Trigger test"),
    ("safety.validation_plan", "Validation plan"),
    ("safety.wear", "Wear %"),
    ("settings.standard.nfpa", "NFPA-style (not verified)"),
    ("settings.standard.switch", "Switch placed symbols"),
    ("sizing.ambient_max", "Ambient max input"),
    ("sizing.ducts", "Ducts input"),
    ("sizing.enclosures", "Enclosures button"),
    ("sizing.free_space", "Free space input"),
    ("sizing.inside_max", "Inside max input"),
    ("standards.assumptions", "Assumptions block"),
    ("standards.calculations", "Calculations button"),
    ("standards.iec60204", "IEC 60204-1"),
    ("standards.inputs", "Electrical inputs button"),
    ("standards.limit_reason", "Reason for the limit box"),
    ("standards.limit_value", "New limit value box"),
    ("standards.limits", "Limits of the standard"),
    ("standards.nfpa79", "NFPA 79"),
    ("standards.save_pdf", "Save report as PDF"),
    ("standards.ul508a", "UL 508A"),
    ("start.learn", "Learn"),
    ("station_tests.run", "Try them on the drawing"),
    ("status.page_locked", "Page locked"),
    ("switcher.cabinet", "Cabinet"),
    ("switcher.commissioning", "Commissioning"),
    ("switcher.learn", "Learn"),
    ("switcher.reports", "Reports"),
    ("switcher.schematic", "Schematic"),
    ("switcher.view3d", "3D"),
    ("terminal.renumber_apply", "Renumber button"),
    ("terminal.renumber_window", "Renumber terminals window"),
    ("variants.name", "Name of this choice"),
    ("variants.save", "Save current choice as a variant"),
    ("view3d.heat", "Heat button"),
    ("whats_new.pill", "What's new"),
    ("wire.length", "Wire length field"),
    ("wire.load", "Wire load current field"),
    ("wire.section", "Wire cross-section field"),
    ("wire_it.next", "Next"),
    ("wire_it.next_open", "Next not run"),
    ("wire_it.previous", "Previous"),
    ("wire_it.print", "Print list (PDF)"),
    ("wire_it.run", "Run, next wire"),
    ("wire_it.show_all", "Show all"),
    ("workspace.view3d", "3D canvas"),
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
    if let Some(parent) = menu_anchors()
        .iter()
        .find(|m| m.id == id)
        .and_then(|m| m.parent.clone())
    {
        return Some(parent);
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
        // In the Rails and ducts window: not there until the window is open.
        "cabinet.rails.row" => Some("cabinet.rails".to_owned()),
        // F8 to a problem in another workspace leaves the list; the pill
        // brings it back.
        "issues.list" => Some("issue.pill".to_owned()),
        // Closed, the window is opened by Ctrl+K: ring its button.
        "macros.editor_list" => Some("palette.button".to_owned()),
        "macros.window" => Some("cmd.macro.browser".to_owned()),
        "palette.field" => Some("palette.button".to_owned()),
        // Inside a window: not there until its tab is open and it is scrolled or unfolded to.
        "safety.stop.function" | "safety.stop.result" => Some("safety.tab.distance".to_owned()),
        "issues.restore" => Some("issues.list".to_owned()),
        "commissioning.photo" => Some("commissioning.punch".to_owned()),
        // In the Inspector: not there until the device is picked, which starts with going to its
        // page from the search.
        "inspector.start_method"
        | "inspector.efficiency_pct"
        | "inspector.load_profile"
        | "inspector.power_factor"
        | "inspector.standby_w" => Some("palette.button".to_owned()),
        // The menu words are hidden unless a person turns them on: the menu behind the mark is
        // then where every menu is.
        _ if id.starts_with("menu.") && id != "menu.project" => Some("menu.project".to_owned()),
        // A command with no menu row, or one a rail draws while that rail is not showing, is run
        // from the search.
        _ if id.starts_with("cmd.") => Some("palette.button".to_owned()),
        "heat.chips"
        | "heat.legend"
        | "heat.simulate"
        | "heat.cooling_advice"
        | "heat.cooling_whatif"
        | "heat.cooler_layout" => Some("cabinet.heat".to_owned()),
        _ => None,
    }
}
