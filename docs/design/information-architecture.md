# Information architecture map

Generated from the command registry (`cargo test -p novo-workflow ia_map` with `UPDATE_IA_MAP=1` rewrites it). Each command has one home; Undo, Redo and the schematic drawing tools keep a menu row beside their rail or top bar entry because the row names the key. Every command is also found with Ctrl K by its palette name.

| Home | Count |
| --- | --- |
| menu | 190 |
| rail | 90 |
| centre | 119 |
| drawer toolbar | 19 |
| panel | 51 |
| palette only | 45 |

| Command | Palette name | Home | Shortcut |
| --- | --- | --- | --- |
| `check.assembly` | Assembly (IEC 61439) | File › Project settings |  |
| `check.calculations` | Calculations | Check |  |
| `check.drawing` | Drawing check | Check |  |
| `check.electrical_inputs` | Electrical inputs | Check |  |
| `check.emc` | EMC check | Check |  |
| `check.next_problem` | Next problem | Check | F8 |
| `check.previous_problem` | Previous problem | Check | Shift+F8 |
| `check.problems` | Problems | Check |  |
| `check.risk` | Risk assessment | Check |  |
| `check.safety` | Safety functions | Check |  |
| `check.standards` | Standards check | Check |  |
| `notes.add` | Add review note | Check |  |
| `notes.next` | Next open review note | Check |  |
| `notes.panel` | Review notes | Check |  |
| `cable.delete` | Delete cable | Cables drawer |  |
| `cable.rename` | Rename cable | Cables drawer |  |
| `cable.restore_proposals` | Restore declined cable proposals | Cables drawer |  |
| `cable.retype` | Change cable type | Cables drawer |  |
| `device.create` | Create custom device | Draw |  |
| `draw.floor_plan` | Floor plan | Draw |  |
| `draw.insert_object` | Insert on the page... | Draw › Arrange |  |
| `draw.picture` | Insert picture... | Keys |  |
| `draw.repeat` | Repeat on other pages... | Text right-click menu |  |
| `draw.shape` | Draw frame or line | Keys |  |
| `draw.table` | Table on the page... | Keys |  |
| `draw.text` | Add text | Draw | Shift+T |
| `draw.text_circuit` | Circuit from text... | Keys |  |
| `draw.text_settings` | Text settings... | Text right-click menu |  |
| `draw.tidy` | Tidy routes | Draw |  |
| `draw.tidy_page` | Tidy page... | Draw › Arrange |  |
| `edit.mirror` | Mirror | Edit | X |
| `edit.move_to_page` | Move to page... | Draw › Arrange |  |
| `edit.reset_note` | Reset note position | Draw |  |
| `edit.rotate` | Rotate | Edit | R |
| `place.list` | Place devices from a pasted list... | Keys |  |
| `plc.add_card` | Add PLC card | Draw |  |
| `plc.overview` | PLC overview (cards, channels, addresses) | Draw |  |
| `plc.to_plc` | Send signal to PLC | Symbol right-click menu |  |
| `plc.workbench` | PLC workbench | Keys |  |
| `proposal.accept` | Accept proposal | Draw | Enter |
| `proposal.accept_all` | Accept all proposals | Draw |  |
| `proposal.next` | Next proposal | Keys | Tab |
| `terminal.custom` | Custom terminal | Keys |  |
| `tool.cable` | Draw cable | Draw | C |
| `tool.connect` | Connect | Draw | W |
| `tool.place` | Place symbol | Draw | Q |
| `tool.repeat` | Repeat last tool | Keys |  |
| `wire.cut` | Cut wire into two links | Symbol right-click menu |  |
| `wire.end_on_part` | End wire on part | Keys |  |
| `wire.join` | Join links into one wire | Symbol right-click menu |  |
| `wire.list` | Connections from a pasted list... | Keys |  |
| `wire.mode` | Wiring mode | Draw | Shift+W |
| `wire.next_pin` | Next connection point | Keys |  |
| `wire.row` | Connect in a row... | Symbol right-click menu |  |
| `wire.supply` | Supply at each device... | Symbol right-click menu |  |
| `wire.swap_ends` | Swap connections | Symbol right-click menu |  |
| `wire.terminals` | Terminals in wires... | Symbol right-click menu |  |
| `edit.across_coil` | Part across the coil... | Symbol right-click menu |  |
| `edit.arrange` | Line up selection | Draw › Arrange |  |
| `edit.circuit_left` | Circuit to the left | Symbol right-click menu |  |
| `edit.circuit_right` | Circuit to the right | Symbol right-click menu |  |
| `edit.contact` | Another contact... | Symbol right-click menu |  |
| `edit.contacts_order` | Contacts in reading order | Another contact window |  |
| `edit.copies` | Copies in a row... | Keys |  |
| `edit.copy` | Copy | Edit | Ctrl+C |
| `edit.copy_picture` | Copy page as picture | File › Export |  |
| `edit.cut` | Cut | Edit | Ctrl+X |
| `edit.delete` | Delete | Edit | Delete |
| `edit.duplicate` | Duplicate | Edit | Ctrl+D |
| `edit.escape` | Cancel | Keys | Esc |
| `edit.find_replace` | Find and replace... | Edit | Ctrl+F |
| `edit.flip_contact` | Make or break contact | Symbol right-click menu |  |
| `edit.interlock` | Interlock two coils | Symbol right-click menu |  |
| `edit.location_frame` | Location frames... | Symbol right-click menu |  |
| `edit.make_room` | Make room... | Keys |  |
| `edit.numbering_centre` | Numbering... | Edit |  |
| `edit.parallel` | Contact in parallel... | Symbol right-click menu |  |
| `edit.parts_centre` | Part tools... | Edit |  |
| `edit.paste` | Paste | Edit | Ctrl+V |
| `edit.paste_in_place` | Paste in place | Edit › Paste special | Ctrl+Shift+I |
| `edit.paste_keep_tags` | Paste, keep the original tags | Edit › Paste special | Ctrl+Shift+V |
| `edit.pick_only` | Pick only... | Select the same window |  |
| `edit.redo` | Redo | Edit | Ctrl+Y |
| `edit.rename` | Rename | Edit | F2 |
| `edit.renumber` | Renumber devices | File › Numbering |  |
| `edit.select_all` | Select all on page | Edit | Ctrl+A |
| `edit.select_like` | Select the same... | Symbol right-click menu |  |
| `edit.series` | Contact in series... | Symbol right-click menu |  |
| `edit.shared_properties` | Properties of the selection | Edit |  |
| `edit.snap_to_grid` | Snap to grid | Draw |  |
| `edit.step_back` | One place up in its line | Symbol right-click menu |  |
| `edit.step_on` | One place down in its line | Symbol right-click menu |  |
| `edit.swap_symbol` | Swap symbol... | Draw › Arrange |  |
| `edit.take_out` | Take out, join wires | Symbol right-click menu |  |
| `edit.undo` | Undo | Edit | Ctrl+Z |
| `feeds.number` | Number feeds automatically | File › Numbering | Shift+N |
| `interruption.renumber` | Number interruption points automatically | File › Numbering |  |
| `macro.edit` | Edit macro parameters | Macros window |  |
| `macro.place` | Place macro | Tool rail |  |
| `macro.save` | Save selection as macro | Symbol right-click menu |  |
| `net.select` | Select net | Edit › Net |  |
| `net.trace` | Pages and devices on this net | Edit › Net |  |
| `parts.auto_assign` | Assign parts to all devices | File › Part tools |  |
| `parts.clear` | Remove parts from selected devices | File › Part tools |  |
| `parts.describe` | Describe devices from parts | File › Part tools |  |
| `parts.remove_unused` | Remove unused parts | File › Part tools |  |
| `parts.table` | Device table | File › Part tools |  |
| `plc.renumber_io` | Renumber I/O | File › Numbering |  |
| `terminal.add_spares` | Add spare terminals | Terminals drawer |  |
| `terminal.connect` | Connect terminals | Terminal right-click menu |  |
| `terminal.disconnect` | Disconnect terminals | Terminal right-click menu |  |
| `terminal.join_duplicates` | Join duplicate terminals | Terminals drawer |  |
| `terminal.order_down` | Move terminal down in strip | Terminals drawer |  |
| `terminal.order_potential` | Order terminals by potential | Terminals drawer |  |
| `terminal.order_up` | Move terminal up in strip | Terminals drawer |  |
| `terminal.order_wire` | Order terminals by wire number | Terminals drawer |  |
| `terminal.rename` | Rename terminals (find and replace) | Terminals drawer |  |
| `terminal.rename_strip` | Rename terminal strip | Terminals drawer |  |
| `terminal.renumber` | Renumber terminals | Terminals drawer |  |
| `terminal.reset_pe` | Reset PE override | Terminal right-click menu |  |
| `terminal.restore_declined` | Restore declined terminal proposals | Terminals drawer |  |
| `terminal.set_block` | Set terminal block | Terminals drawer |  |
| `terminal.set_jumper` | Set terminal jumper number | Terminals drawer |  |
| `terminal.set_kind` | Set terminal kind | Terminals drawer |  |
| `terminal.set_level` | Set terminal level | Terminals drawer |  |
| `terminal.strip_down` | Terminal strip number down | Terminal right-click menu | Down |
| `terminal.strip_lowest` | Terminal strip lowest free number | Terminal right-click menu | Ctrl+Up |
| `terminal.strip_up` | Terminal strip number up | Terminal right-click menu | Up |
| `terminal.style` | Terminal strip style | Terminals drawer |  |
| `terminal.toggle_pe` | Toggle PE terminal | Terminal right-click menu |  |
| `wires.autopilot` | Autopilot: complete the wires | Draw › Arrange |  |
| `wires.check_numbers` | Check wire numbers | File › Numbering |  |
| `wires.number` | Number wires | File › Numbering |  |
| `wires.numbering` | Wire numbering | File › Numbering |  |
| `wires.renumber` | Renumber wires | File › Numbering |  |
| `wires.set_number` | Set wire number | File › Numbering |  |
| `wires.unlock_number` | Unlock wire number | File › Numbering |  |
| `xref.link` | Link cross reference | Draw |  |
| `export.aml` | Export the plant as AutomationML | File › Export |  |
| `export.assembly` | Export assembly checklist (PDF) | File › Export |  |
| `export.bench_cut` | Export bench cut list (PDF) | File › Export |  |
| `export.bench_packet` | Export bench packet (PDF) | File › Export |  |
| `export.bom` | Export bill of materials | File › Export |  |
| `export.change_report` | Export change report | File › Export |  |
| `export.commissioning` | Export commissioning report | File › Export |  |
| `export.drill_plan` | Export hand drilling plan | File › Export |  |
| `export.dxf_all` | Export all pages as DXF | File › Export |  |
| `export.dxf_page` | Export this page as DXF | File › Export |  |
| `export.eplan` | Export EPLAN project (PXF) | File › Export |  |
| `export.ferrules` | Export ferrule table (PDF) | File › Export |  |
| `export.glb` | Export the cabinet as a 3D web model (GLB) | File › Export |  |
| `export.handover` | Export handover package (folder) | File › Export |  |
| `export.kitting` | Export kitting list (PDF) | File › Export |  |
| `export.labels` | Export label sheets (PDF) | File › Export |  |
| `export.lineup_dxf` | Export cabinet lineup front view as DXF | File › Export |  |
| `export.lineup_pdf` | Export cabinet lineup front view as PDF | File › Export |  |
| `export.pdf` | Export PDF | File › Export |  |
| `export.pdf_options` | Export PDF with options... | File › Export |  |
| `export.pdf_page` | Export this page as PDF | File › Export |  |
| `export.plate` | Export plate drawing | File › Export |  |
| `export.plate_dxf` | Export plate drawing as DXF | File › Export |  |
| `export.plc_address_plan` | Export PLC address plan | File › Export |  |
| `export.plc_csv` | Export PLC I/O list (CSV) | File › Export |  |
| `export.plc_plcopen` | Export PLC tags (PLCopen XML) | File › Export |  |
| `export.plc_studio5000` | Export PLC tags for Studio 5000 | File › Export |  |
| `export.plc_tia` | Export PLC tags for TIA Portal | File › Export |  |
| `export.png_all` | Export all pages as PNG | File › Export |  |
| `export.png_page` | Export this page as PNG | File › Export |  |
| `export.print_preview` | Print preview and plot sets... | File |  |
| `export.punch_list` | Export punch list (open items) | File › Export |  |
| `export.report_pdf` | Export report (PDF) | File › Export |  |
| `export.reports` | Export all reports to Excel | File › Export |  |
| `export.safety_sheets` | Export safety function sheets (PDF) | File › Export |  |
| `export.scale_check` | Export print scale check (PDF) | File › Export |  |
| `export.sheets` | Export for bulk edit (.xlsx) | File › Export |  |
| `export.sheets_csv` | Export for bulk edit (CSV files) | File › Export |  |
| `export.spec` | Export the spec sheet (.xlsx) | File › Export |  |
| `export.standards_report` | Export standards compliance report | File › Export |  |
| `export.standards_xlsx` | Export standards compliance report (Excel) | File › Export |  |
| `export.step` | Export the cabinet as STEP | File › Export |  |
| `export.svg_all` | Export all pages as SVG | File › Export |  |
| `export.svg_page` | Export this page as SVG | File › Export |  |
| `export.variant_pdf` | Export PDF of a variant | File › Export |  |
| `export.wirecut` | Export wire cut list (CSV) | File › Export |  |
| `export.wirecut_page` | Add wire production page | File › Export |  |
| `export.wirecut_xlsx` | Export wire production (.xlsx) | File › Export |  |
| `export.wireit` | Export the Wire-it list (PDF) | File › Export |  |
| `export.wiring_dxf` | Export wiring plan as DXF | File › Export |  |
| `export.workpack` | Export work cards (PDF) | File › Export |  |
| `export.workshop` | Export workshop pack (folder) | File › Export |  |
| `file.export_centre` | Export... | File |  |
| `heat.export_vtk` | Export heat result for ParaView | File › Export |  |
| `heat.open_paraview` | Open heat result in ParaView | File › Export |  |
| `plc.import_list` | Import I/O list (pages from a signal list) | File › Import |  |
| `plc.import_tags` | Import PLC tags | File › Import |  |
| `report.designer` | Report designer... | Reports |  |
| `view.bench` | Bench output... | Reports |  |
| `view.build` | Build mode... | Reports |  |
| `nav.all_references` | Every occurrence | View › Go to | Shift+G |
| `nav.back` | Back | View › Go to | Alt+Left |
| `nav.forward` | Forward | View › Go to | Alt+Right |
| `nav.next_page` | Next page | Keys | Page Down |
| `nav.partner` | Go to partner | View › Go to | G |
| `nav.previous_page` | Previous page | View › Go to | Page Up |
| `nav.show_3d` | Show in 3D | View › Go to |  |
| `nav.show_cabinet` | Show in Cabinet | View › Go to |  |
| `nav.show_schematic` | Show in schematic | View › Go to |  |
| `addons.manage` | Add-ons | File |  |
| `app.preferences` | Preferences | File |  |
| `file.backups` | Backups | Keys |  |
| `file.choose_dwg_converter` | Choose the DWG converter | File › Import |  |
| `file.close` | Close project | File | Ctrl+W |
| `file.eplan_export_script` | Get the EPLAN export script | File › Import |  |
| `file.example` | Open example | File › Open |  |
| `file.example_conveyor` | Open example: conveyor line (medium, complete with cabinet) | File › Templates and examples |  |
| `file.example_door` | Open example: roller door (small, complete with cabinet) | File › Templates and examples |  |
| `file.example_emc` | Open EMC example (drive, motor cable and signal wires) | File › Templates and examples |  |
| `file.example_estop_machine` | Open example: safety machine (emergency stop) | File › Templates and examples |  |
| `file.example_filling` | Open example: bottle filling line (large, PLC, drive, safety) | File › Templates and examples |  |
| `file.example_hall` | Open example: production hall MCC (large, 21 motors, drives) | File › Templates and examples |  |
| `file.example_hoist_basic` | Open example: hoist (small, one hoist with brake and limits) | File › Templates and examples |  |
| `file.example_live_demo` | Open example: demo starter (motor starter, one clean sheet) | File › Templates and examples |  |
| `file.example_mcc` | Open example: motor control centre (4 feeders, 24 V control, full cabinet) | File › Templates and examples |  |
| `file.example_plc` | Open example: PLC cabinet (CPU, I/O cards, 24 V supply, full cabinet) | File › Templates and examples |  |
| `file.example_process_site` | Open example: process site (very large, eleven sections, 51 motors, PLC, safety relays, drives) | File › Templates and examples |  |
| `file.example_pump` | Open example: pump station | File › Templates and examples |  |
| `file.example_site` | Open example: site cabinet (largest, seven sections, 36 motors) | File › Templates and examples |  |
| `file.example_starter` | Open example: motor starter | File › Templates and examples |  |
| `file.example_ventilation` | Open example: ventilation unit (small, supply fan on a drive) | File › Templates and examples |  |
| `file.example_water` | Open example: water treatment plant (medium, six motors, two drives) | File › Templates and examples |  |
| `file.import_aml` | Import AutomationML | File › Import |  |
| `file.import_centre` | Import... | File |  |
| `file.import_controller` | Controller profile from I/O table | File › Import |  |
| `file.import_crane` | Import crane configurator project | File › Import |  |
| `file.import_dwg` | Import DWG as background | File › Import |  |
| `file.import_dxf_background` | Import DXF as background | File › Import |  |
| `file.import_eplan` | Import EPLAN project (PXF) | File › Import |  |
| `file.import_pages` | Insert pages from another project | File › Import |  |
| `file.new` | New project | File | Ctrl+N |
| `file.new_mcc` | New motor control centre template | File › Templates and examples |  |
| `file.new_pump` | New pump station template | File › Templates and examples |  |
| `file.open` | Open project | File › Open | Ctrl+O |
| `file.open_read_only` | Open read-only | File › Open |  |
| `file.practice` | Try the fast keys | Help |  |
| `file.project_centre` | Project settings... | File |  |
| `file.quit` | Quit | File | Ctrl+Q |
| `file.recover` | Recover a damaged project | File › Open |  |
| `file.remove_background` | Remove the DXF background | File › Import |  |
| `file.save` | Save | File | Ctrl+S |
| `file.save_as` | Save as | File | Ctrl+Shift+S |
| `file.start_centre` | Templates and examples... | File |  |
| `help.about` | About | Help |  |
| `import.spreadsheet` | Import spreadsheet | File › Import |  |
| `macro.browser` | Macros | File |  |
| `macro.export_pack` | Export macro pack | Macros window |  |
| `macro.import` | Import macros | Macros window |  |
| `page.copy_group` | Copy a group of pages... | Page table window |  |
| `page.delete` | Delete page | Pages list |  |
| `page.duplicate` | Duplicate page | Pages list |  |
| `page.function_row` | Function row on the page | Pages list |  |
| `page.move_down` | Move page down | Pages list |  |
| `page.move_up` | Move page up | Pages list |  |
| `page.new` | New page | Pages list |  |
| `page.rename` | Rename page | Pages list |  |
| `page.table` | Page table | File › Project settings |  |
| `page.templates` | Page templates | File › Import |  |
| `part.descriptions` | Write device descriptions on this page | Keys |  |
| `part.numbers_hide` | Hide part numbers on all devices | Keys |  |
| `part.numbers_hide_page` | Hide part numbers on this page | Keys |  |
| `part.numbers_show` | Write part numbers on all devices | Keys |  |
| `part.numbers_show_page` | Write part numbers on this page | Keys |  |
| `parts.browser` | Parts | File › Part tools |  |
| `parts.import_eplan` | Import parts from a CAD parts export | File › Import |  |
| `parts.import_folder` | Import parts from a folder | File › Import |  |
| `parts.import_step` | Import 3D model (STEP) | File › Part tools |  |
| `parts.import_table` | Import parts from a table (CSV or Excel) | File › Import |  |
| `project.clean_up` | Clean up project | File › Project settings |  |
| `project.drawing_style` | Drawing style... | File › Project settings |  |
| `project.generate` | Generate pages from a spec sheet | File › Project settings |  |
| `project.languages` | Report languages | File › Project settings |  |
| `project.option` | Switch a machine option | Keys |  |
| `project.options` | Project options and variants | File › Project settings |  |
| `project.rules` | Rules | File › Project settings |  |
| `project.standard` | Drawing standard | File › Project settings |  |
| `project.tie` | Tie the selection to an option | Keys |  |
| `project.title_block` | Title block... | File › Project settings |  |
| `project.untie` | Selection always appears (untie from options) | File › Project settings |  |
| `project.variant` | Switch variant | Keys |  |
| `project.wire_texts` | Texts on wires... | File › Project settings |  |
| `revision.compare` | Compare revisions | File › Revisions |  |
| `revision.history` | Revision history | Keys |  |
| `revision.issue` | Issue revision | File › Revisions |  |
| `revision.lock_page` | Lock page | File › Revisions |  |
| `revision.matrix` | Pages by revision... | Compare revisions window |  |
| `revision.restore_page` | Restore page to revision | File › Revisions |  |
| `revision.unlock_page` | Unlock page | File › Revisions |  |
| `ai.assistant` | Ask Claude | Help |  |
| `app.preferences_3d` | 3D view settings | Tool rail |  |
| `cabinet.arrange_all` | Auto-reconfigure (Cabinet) | Cabinet tools |  |
| `cabinet.arrange_ducts` | Auto ducts (Cabinet) | Cabinet tools |  |
| `cabinet.arrange_even` | Even gaps on rails (Cabinet) | Cabinet tools |  |
| `cabinet.arrange_group` | Autogroup devices on rails (Cabinet) | Cabinet tools |  |
| `cabinet.arrange_group_both` | Autogroup by wiring and heat (Cabinet) | Cabinet tools |  |
| `cabinet.arrange_group_heat` | Autogroup by heat (Cabinet) | Cabinet tools |  |
| `cabinet.arrange_group_wiring` | Autogroup by wiring (Cabinet) | Cabinet tools |  |
| `cabinet.arrange_onto_rail` | Autoplace on rail (Cabinet) | Cabinet tools |  |
| `cabinet.arrange_rails` | Auto rails (Cabinet) | Cabinet tools |  |
| `cabinet.arrange_tight` | Close up the gaps on rails (Cabinet) | Cabinet tools |  |
| `cabinet.cutlist` | Rail and duct cut list (Cabinet) | Cabinet tools |  |
| `cabinet.door` | Inside size and door (Cabinet) | View › Cabinet |  |
| `cabinet.emc` | EMC view on the plate (Cabinet) | Cabinet tools |  |
| `cabinet.enclosures` | Enclosures | View › Cabinet |  |
| `cabinet.entries` | Cable entries and glands (Cabinet) | Cabinet tools |  |
| `cabinet.place-all` | Place all devices (Cabinet) | Cabinet tools | Ctrl+Shift+P |
| `cabinet.plate` | Plate setup (Cabinet) | Cabinet tools |  |
| `cabinet.rails` | Rails and ducts (Cabinet) | Cabinet tools | Ctrl+Shift+R |
| `cabinet.routes` | Route all wires (Cabinet) | Cabinet tools |  |
| `cabinet.rules` | Placement rules (Cabinet) | Cabinet tools |  |
| `cabinet.size-enclosure` | Size the enclosure | Cabinet tools |  |
| `cabinet.surface` | Cabinet surfaces | Cabinet tools |  |
| `heat.add_exhaust_fan` | Add exhaust fan | Simulate › Heat |  |
| `heat.add_filter_fan` | Add filter fan | Simulate › Heat |  |
| `heat.add_grille` | Add grille | Simulate › Heat |  |
| `heat.airflow` | Show or hide airflow | Simulate › Heat |  |
| `heat.contours` | Show or hide heat contours | Simulate › Heat |  |
| `heat.cooler_layout` | Suggest a cooler layout | Simulate › Heat |  |
| `heat.cooling_advice` | Cooling advice and vent sweep | Simulate › Heat |  |
| `heat.cooling_whatif` | Cooling what-if wizard | Simulate › Heat |  |
| `heat.show` | Switch heat on | Keys |  |
| `heat.simulate` | Simulate heat of the cabinet | Simulate › Heat |  |
| `heat.toggle` | Show or hide heat | Tool rail | Shift+H |
| `heat.vents` | Vents and fans | Tool rail |  |
| `help.context` | Help for this panel | Help | F1 |
| `help.copy_problem_report` | Copy problem report | Help |  |
| `help.design_review` | Design review | Learn window |  |
| `help.keymap_file` | Open keymap file | Help |  |
| `help.learn` | Learn… | Help |  |
| `help.manual` | User manual | Help |  |
| `help.next_lesson` | Next lesson | Help |  |
| `help.numbers` | About the numbers | Help |  |
| `help.open_log_folder` | Open log folder | Help |  |
| `help.show_hints` | Show hints again | Help |  |
| `help.walkthrough` | Fast keys card on this project | Help |  |
| `help.whats_new` | What's new | Help |  |
| `layout.3d` | Layout: 3D and heat | View › Layouts |  |
| `layout.cabinet` | Layout: Cabinet | View › Layouts |  |
| `layout.draw` | Layout: Draw | View › Layouts |  |
| `layout.reports` | Layout: Reports | View › Layouts |  |
| `layout.reset` | Reset this workspace layout | View › Layouts |  |
| `layout.reset_all` | Reset all workspace layouts | View › Layouts |  |
| `layout.review` | Layout: Review | View › Layouts |  |
| `learn.back` | Lesson: previous step | Lesson card |  |
| `learn.close` | Lesson: close | Lesson card |  |
| `learn.next` | Lesson: next step | Lesson card |  |
| `learn.restart` | Lesson: start over | Lesson card |  |
| `report.add_page` | Add report as drawing page | Reports |  |
| `report.bom` | Bill of materials | Reports |  |
| `report.cable_schedule` | Cable schedule | Reports |  |
| `report.cables` | Cable diagram | Reports |  |
| `report.cutlist` | Cut list | Reports |  |
| `report.devices` | Device list | Reports |  |
| `report.distribution` | Terminal distribution | Keys |  |
| `report.io` | I/O list | Reports |  |
| `report.labels` | Labels | Reports |  |
| `report.plc_hardware` | PLC hardware | Keys |  |
| `report.plugs` | Plug connection list | Reports › More reports |  |
| `report.queries` | My reports | Reports › More reports |  |
| `report.singleline` | Single-line diagram | Reports › More reports |  |
| `report.symbols` | Symbols used | Reports list |  |
| `report.terminals` | Terminal diagram | Reports |  |
| `report.toc` | Table of contents | Reports |  |
| `report.wirecut` | Wire production | Reports |  |
| `report.wires` | Wire list | Reports |  |
| `sim.add_fault` | Add fault to selection | Simulate |  |
| `sim.air_unit` | Air unit: temperature | Simulate › Site |  |
| `sim.cogs` | Cogs: device behaviour | Simulate |  |
| `sim.controller` | Controller panel | Simulate |  |
| `sim.defects` | Defects and walk-throughs | Simulate |  |
| `sim.drive_run` | Simulate drive run | Simulate |  |
| `sim.factory` | Factory builder | Simulate › Site |  |
| `sim.faults` | Simulate fault scenarios | Simulate |  |
| `sim.filter_plant` | Filter plant: backwash | Simulate › Site |  |
| `sim.hoist` | Simulate hoist run | Simulate |  |
| `sim.hoist3d` | Hoist in 3D | Simulate |  |
| `sim.live` | Simulate live potentials | Simulate | Shift+L |
| `sim.motor_curves` | Motor at variable frequency | Simulate |  |
| `sim.pit` | Pump pit: water level | Simulate › Site |  |
| `sim.plc_program` | Simulate PLC program | Simulate |  |
| `sim.protection` | Protective devices in the live view | Keys |  |
| `sim.recorder` | Signal recorder | Keys |  |
| `sim.training_plant` | Training plants | Keys |  |
| `sim.why` | Why is this lit or dead? | Simulate |  |
| `sim.winches` | Simulate winch scenarios | Simulate |  |
| `simulate.motor-start` | Simulate motor start | Simulate |  |
| `view.3d` | 3D view | View › Workspace | Ctrl+6 |
| `view.3d_align_bottom` | Align bottom in 3D | 3D tools |  |
| `view.3d_align_hcentre` | Centre devices across in 3D | 3D tools |  |
| `view.3d_align_left` | Align left in 3D | 3D tools |  |
| `view.3d_align_right` | Align right in 3D | 3D tools |  |
| `view.3d_align_top` | Align top in 3D | 3D tools |  |
| `view.3d_align_vcentre` | Centre devices up and down in 3D | 3D tools |  |
| `view.3d_assembly` | Build order in 3D: step through rails, ducts, devices, wires | 3D tools |  |
| `view.3d_assembly_next` | Build order in 3D: next step | View › 3D build and wire-it |  |
| `view.3d_assembly_previous` | Build order in 3D: previous step | View › 3D build and wire-it |  |
| `view.3d_device_shapes` | Show or hide device shapes in 3D | 3D tools |  |
| `view.3d_dimensions` | Show or hide dimensions in 3D | 3D tools |  |
| `view.3d_door` | Open or close the door in 3D | View › 3D | Shift+D |
| `view.3d_door_layer` | Show or hide the door in 3D | 3D tools |  |
| `view.3d_duct_fill` | Tint ducts by how full they are in 3D | 3D tools |  |
| `view.3d_duplicate` | Duplicate the selected devices in 3D | View › 3D selection |  |
| `view.3d_finish` | Show or hide the metal surface finish in 3D | 3D tools |  |
| `view.3d_flag_markers` | Show or hide the warning triangles in 3D | 3D tools |  |
| `view.3d_ground_grid` | Show or hide the ground grid in 3D | 3D tools |  |
| `view.3d_hide` | Hide the selection in 3D | 3D tools | Ctrl+H |
| `view.3d_hints` | Show or hide the mouse and key hints in 3D | View › 3D display |  |
| `view.3d_isolate` | Isolate the selection in 3D | 3D tools | Ctrl+I |
| `view.3d_lineup` | Show all cabinet sections side by side in 3D | 3D tools |  |
| `view.3d_measure` | Measure distances in 3D | 3D tools |  |
| `view.3d_missing_data` | Mark devices without part data in 3D | 3D tools |  |
| `view.3d_move` | Move mode in 3D: drag devices, rails and ducts | 3D tools |  |
| `view.3d_pins` | Show or hide connection points in 3D | 3D tools |  |
| `view.3d_place` | Place a device in 3D | 3D tools |  |
| `view.3d_position` | Show or hide the Position box in 3D | 3D tools |  |
| `view.3d_quality` | Restore 3D quality | View › 3D display |  |
| `view.3d_save_view` | Save the current 3D camera as a view | 3D tools |  |
| `view.3d_section` | Cut the 3D view with a section plane | 3D tools |  |
| `view.3d_select_devices` | Select all devices in 3D | 3D tools |  |
| `view.3d_select_ducts` | Select all ducts in 3D | 3D tools |  |
| `view.3d_select_rails` | Select all rails in 3D | 3D tools |  |
| `view.3d_shadows` | Show or hide shadows in 3D | 3D tools |  |
| `view.3d_shell` | Show or hide the enclosure in 3D | 3D tools |  |
| `view.3d_show_all` | Show everything hidden in 3D | 3D tools | Ctrl+Shift+H |
| `view.3d_slotted_ducts` | Show or hide slotted (fingered) ducts in 3D | 3D tools |  |
| `view.3d_spread_h` | Spread devices across in 3D | 3D tools |  |
| `view.3d_spread_v` | Spread devices down in 3D | 3D tools |  |
| `view.3d_ssao` | Show or hide ambient occlusion in 3D | 3D tools |  |
| `view.3d_stats` | Show or hide the 3D frame statistics | 3D tools |  |
| `view.3d_surfaces` | Show or hide the cabinet surfaces as panes in 3D | 3D tools |  |
| `view.3d_trackpad_pans` | Trackpad swipes pan instead of zoom in 3D | 3D tools |  |
| `view.3d_wire_it` | Wire-it in 3D: run the wires one at a time, in bench order | 3D tools |  |
| `view.3d_wire_it_done` | Wire-it in 3D: this wire is run, go to the next | View › 3D build and wire-it |  |
| `view.3d_wire_it_next` | Wire-it in 3D: next wire | View › 3D build and wire-it |  |
| `view.3d_wire_it_previous` | Wire-it in 3D: previous wire | View › 3D build and wire-it |  |
| `view.3d_wire_runs` | Show cable and wire runs in 3D: routed path, length, duct fill | View › 3D display |  |
| `view.3d_wires` | Show or hide the wires in 3D | 3D tools |  |
| `view.background` | Show or hide the DXF background | View › Layers |  |
| `view.background_place` | Move and scale the DXF background | View › Layers |  |
| `view.cabinet` | Cabinet | View › Workspace | Ctrl+2 |
| `view.cabinet_table` | Cabinet as table | Tool rail | Ctrl+T |
| `view.cables_drawer` | Cable list | Tool rail | Ctrl+4 |
| `view.changes` | Show changes since a revision | View › Layers |  |
| `view.command_field_here` | Command field at the pointer | Keys | Space |
| `view.command_palette` | Command field | View | Ctrl+K |
| `view.commissioning` | Commissioning | View › Workspace | Ctrl+7 |
| `view.density_next` | Compact, standard or touch controls | Keys |  |
| `view.devices_drawer` | Devices | Tool rail | Ctrl+5 |
| `view.drawing_text_next` | Smallest text on the drawing: next size | Keys |  |
| `view.emc` | EMC view: cable classes, keep-clear zones and hot spots (indicative model) | Tool rail |  |
| `view.emc_nets` | EMC net classes on the schematic (indicative) | View |  |
| `view.fit` | Zoom to fit | View | Home |
| `view.fit_sheet` | Fit whole sheet | View |  |
| `view.focus` | Focus mode | View | Ctrl+Shift+F |
| `view.frame_time` | Show frame time | Keys |  |
| `view.front` | Front view (of the selection, if any) | View › 3D views |  |
| `view.full_screen` | Full screen | View | F11 |
| `view.grid` | Grid and snap | View |  |
| `view.hide_references_device` | Hide or show cross references of the selected device | View › Cross references |  |
| `view.hide_references_page` | Hide or show cross references on this page | View › Cross references |  |
| `view.high_contrast` | High contrast on or off | Keys |  |
| `view.icon_gallery` | Icon gallery | Keys |  |
| `view.interface_larger` | Larger interface | Keys |  |
| `view.interface_reset` | Interface size 100 percent | Keys |  |
| `view.interface_smaller` | Smaller interface | Keys |  |
| `view.iso` | Isometric view (of the selection, if any) | View › 3D views |  |
| `view.left_out` | Ghost what the options leave out | View › Layers |  |
| `view.override_marks` | Show override marks | View › Layers | Shift+O |
| `view.pin_outline` | Pin outline | View › Panels |  |
| `view.protection` | Protection: curves, selectivity, rating | Simulate |  |
| `view.reduce_motion` | Reduce motion on or off | Keys |  |
| `view.reports` | Reports | View › Workspace |  |
| `view.reset_panels` | Reset panel layout | View |  |
| `view.schematic` | Schematic | View › Workspace | Ctrl+1 |
| `view.shortcuts` | Keyboard shortcuts | Help | ? |
| `view.terminals_drawer` | Terminals | Tool rail | Ctrl+3 |
| `view.theme_toggle` | Light or dark theme | Keys |  |
| `view.toggle_marks` | Show or hide marks | View › Layers | Shift+P |
| `view.toggle_references` | Show, fade or hide cross references | View › Cross references | Shift+X |
| `view.top` | Top view (of the selection, if any) | View › 3D views |  |
| `view.touch_layout` | Touch layout | View |  |
| `view.ui_kit_gallery` | UI kit gallery | Keys |  |
| `view.wire_colours` | Colour wires by... | Keys |  |
| `view.zoom_selection` | Zoom to selection | Symbol right-click menu |  |
