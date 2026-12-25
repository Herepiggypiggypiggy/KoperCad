# Drawing check of shipped examples and generator results, 2026-12-24

Base: main e67f7157 (examples) and 9fc5045d (generators). Crane examples and crane pages left out.
Checked: 24 non-crane examples (motor-starter, roller-door, hoist-basic, motor-starter-live, estop-machine,
pump-station, conveyor-line, bottle-filling-line, ventilation-unit, water-treatment-plant, production-hall-mcc,
plc-cabinet, motor-control-centre, site-plant, process-site, emc, template-pump-station,
template-motor-control-centre, apartment-board, house-board-ev, booster-set, oil-transfer-vfd, sump-pit-duplex)
and the generator results (pump station, PLC station, MCC line-up, board from room list, plant project).
Large projects were checked on contact sheets plus zoomed pages, so single small clashes there can be missed.
Generator results were rendered WITHOUT symbol artwork (boxes), so only their layout is checked so far.
Not rendered: the conveyor kit generator (PR 3232 not merged).

| ID | Sev | Finding | Where | Picture | Status |
|----|-----|---------|-------|---------|--------|
| H1 | HIGH | Interruption-point cross-reference lists run off the sheet and print over each other | process-site control sheets (most of the 56) | H1-xref-off-sheet.png | fixed (PR 3459) |
| H2 | HIGH | Terminal names of 3+ characters print over each other and over wires (11U/11V/11W/11PE, 1W/PE) | motor feeder and board sheets of most examples | H2-terminal-names.png | fixed: a name in a tight row stands right of its lead, upright when it is wider than the gap |
| H3 | HIGH | A breaker's contact cross-reference is drawn outside the frame when the breaker is near the left edge | roller-door p2 (cut off by the page edge), conveyor-line p2, motor-control-centre p3 | H3-contact-mirror-off-sheet.png | fixed (PR 3459) |
| H4 | HIGH | Supply arrows sit on or above the top frame line; on emc p1 their names and wire numbers pile up | incoming-supply sheets (emc p1 worst) | H4-feeds-on-frame.png | fixed: supply pages start 12 to 24 mm lower |
| H5 | HIGH | Load part names sit under the neighbouring load; strip label -X0 sits over the N terminal | apartment-board, house-board-ev circuit sheets | H5-board-labels.png | fixed: a part name follows its tag, on two lines when one does not fit |
| M1 | MED | Wire numbers print on top of crossing wires | roller-door p2, star-delta sheets | M1-numbers-on-wires.png | fixed: a wire number slides along its wire off a crossing wire |
| M2 | MED | Wire 18 loops round and runs through a part name; contactor and lamp names crowd each other | estop-machine | M2-estop-page.png | fixed: wire 18 rerouted; names follow H5 |
| M3 | MED | One sheet per 3-core cable: 9 to 14 almost empty sheets in a row | apartment-board, house-board-ev, generated pump station | - | fixed: cables that fit share a sheet |
| M4 | MED | Page numbered 14 is filed as sheet 2 | site-plant | M4-page-order.png | fixed: the page is named 1a and follows page 1 |
| M5 | MED | An empty "Plug connection list" sheet is generated for a board with no plugs | generate.board_from_room_list | - | fixed: a board gets no plug overview |
| M6 | MED | The wires out of the main switch and the residual current devices end without a name, so nothing says which circuits they feed | apartment-board, house-board-ev | - | fixed: an open wire end that defines a potential shows its name |
| L1 | LOW | Part name side differs between identical neighbouring feeders | water-treatment, site-plant and others | - | fixed with H5 |
| L2 | LOW | Selector part name is printed above its tag (all others: tag first) | site-plant feeder sheets | - | fixed with H5 |
| L3 | LOW | Start button part name ends up under the parallel contact, away from its button | hoist-basic, roller-door, MCC control sheets | - | fixed with H5 |
| L4 | LOW | Sheets use only the upper left part; the rest stays empty | emc, templates, many others | - | not changed: a sheet keeps room for more circuits, and wider spacing would move every lesson and picture |
| L5 | LOW | The star bridge wire number is printed five times | star-delta sheets | - | fixed: a short link beside a wire with the same number goes without one when it would cover a wire |
| L6 | LOW | Bill of materials sheet with only a header when no device has a part | generate.plant_project | - | fixed: no sheet for a section without rows when another has some |

Count: 5 HIGH, 6 MED, 6 LOW.

Not counted: the templates on main draw no mains supply (open breaker and motor ends). PR 3420 fixes that.

Measure: `cargo run -p novo-tests --example example_texts -- -v [ID...]` lists every text over a text, wire,
symbol or the frame and every supply arrow on the frame line. The test `example_drawings_clean` keeps the
counts from growing.
