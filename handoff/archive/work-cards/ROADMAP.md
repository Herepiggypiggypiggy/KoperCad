# Work cards (workshop pack from Build order): roadmap

Scope: Build order becomes the workshop pack for hand work: 1:1 drilling templates, tool list, per-step
wire cut list, printable tick-off sheet (creative audit round 34, idea 1). Design: `docs/design/work-cards.md`.

Done (PR 1, branch claude/project-thread-uevsfv):
- Engine `novo_layout::workpack` (cards, templates, tool list), 10 integration tests.
- PDF `novo_pdf::workpack`: cover with tools, tick-off sheet, two cards per A4 page, 100 mm ruler per card.
- App: Reports > Export > Export work cards, Bench output button, Build order strip button, file in the
  workshop folder and on the bench packet cover.
- QA scenarios 183-187.

Next, one PR each:
1. Per-step print from the 3D strip (the current step's card only) and a "Print this step" on the card list.
2. (Vents and fans done as CUT-OUT cards, PR 3; still open: wiring openings and device-less door cut-outs as cards.) Door and plate layout from the build order (idea 5): door cut-outs, vents and fans as cards with
   dimensioned templates, as steps in the order.
3. Strip length and ferrule per end on the wire cards (needs a wire-rule field per wire).
4. Template of a whole rail run with the devices on it (clip positions drawn on the strip).

Open questions for the owner: which printer and paper (A4 assumed), whether wire cards should split by size
and colour instead of by circuit.

PR 2 (this branch after #1471 merged): per-step print from the strip ("Print this step", scenario 188), R5's two nits (contains match, per-cabinet N of M). Still next: door cut-outs and vents as cards (idea 5), strip length per end, clip positions drawn on the rail strip.

PR 3: Heat panel grilles and fans as CUT-OUT cards (scenario 189), the one-card file name carries the cabinet tag when there are several cabinets. Still next: wiring openings and device-less door cut-outs as cards, strip length per end, clip positions on the rail strip.

PR 4 (wiring openings): `opening.*` openings as CUT-OUT cards (add_wiring_opening_cards, scenario 196, fixture cabinet-wiring-openings), scale-hint label overlap fixed, cross hair arms per axis (a wide slot no longer throws a vertical line out of its frame). Next: strip length per end (PR B), clip positions on the rail strip (PR C).
PR 5 (wire ends): wire cards carry a 'Per end' column (allowance per end from the cut list, ferrule or lug by size). Still open: strip length separate from the ferrule collar, different allowances per end (the wire rules have one value), clip positions on the rail strip.
PR 6 (rail clips): the rail card draws the clipped devices on the strip (TemplateClip, boxes with the designation, note with the distances). Built and tested locally, pushed after #1485 merged. All roadmap items of the coordinator's list are then done; still open: separate strip length and ferrule collar, different allowances per end.

PR 7 (strip length): wire cards print "strip N mm" under the per-end allowance (typical length for the wire size, a planning value), and the clip drawing says why it clamps overhanging devices. Still open: nothing from the coordinator list; next is a bench-user walk of the whole pack.

PR 10 (outside the plate): the cut-list wires with no end on the plate (supply feeds, field wires) get "Wires outside the plate" wire cards (header NOT A STEP) after the step cards (CardKind::Outside, steps 0, tick boxes Cut and Run, lengths marked estimated), named on the cover and the tick-off sheet. Next: wire numbers used twice and missing sizes.

PR 8 (duct corner): the duct step text names the outline's top left corner, the same numbers as the card. The full bench walk is in `audit/workpack/bench-walk.md`; next PRs: device card names the rail's start end, wires outside the plate as a tick-off card, wire numbers used twice and missing sizes.

PR 11 (wire parts): a wire number used on several rows shows "1 of 2" under the number on the wire cards (WireCut.part), and a wire with no size and no colour reads "size not set" instead of a blank cell. Bench walk findings 3 and 4. Findings 6 to 8 (duct fixing rule, label stock, 12 m motor wires in the example) wait for a decision.

PR 9 (rail start end): a clip card says which end of its rail the distance is measured from ("R1 starts at its left end", "top end" when upright). Next: wires outside the plate as a tick-off card, wire numbers used twice and missing sizes.

PR 12 (outside fallback note): outside wires whose ends name no cabinet are listed on the first cabinet's pack when there are several; that cover says "listed on this pack only" and every other cabinet's cover points to it. The cover's outside wire lengths read "cut ~220 mm" like the card. Tested through `unplaced_notes` (three cabinets, one, none); no fixture has two plated cabinets with an unplaced wire, so the glue around it is not covered end to end.

PR 13 (duct fixing): decision for bench-walk finding 6, taken by the thread while the owner is away, for review on return. A duct card now gives fixing positions by a planning rule: a fixing 25 mm from each end and none further apart than 200 mm (`duct_fixings`), labelled on the card as a rule, not a datasheet value; the duct maker's instructions win. The fixing holes are not in the drilling list (rivets or screws through the duct base, or its own clips). To change the rule edit `DUCT_FIXING_END_MM` / `DUCT_FIXING_PITCH_MM`.

PR 14 (cable cores, label stock, dedupe): decisions for bench-walk findings 7 and 8, taken by the thread while the owner is away, for review on return. (8) The "12 m" wires of the example are the cores of motor cable =A1-W1 (stated length 12 m): the estimate and the example are right, the card was wrong to present them as hookup wire to cut. A core row now reads "<size> core =A1-W1" and the cover says the cable is bought and run once, strip the sheath, fit the ends. (7) The label card names the stock from the project's label settings (default: the common A4 sheet preset, change on the Bench output Labels tab) and says the label text is the device tag, print at 100 %. Also: a wire number repeated among the unplaced wires is named once.
PR 15 (duct note nits): the duct note says the fixing goes on the centre line of the duct base, the test names match what they test, and a 2 m duct (11 fixings) is shown to stay inside its card.

PR 7 (stamps, round 36): `Pack::revision` (six hex digits over plate and cards), `Card::fingerprint`, `PrintRecord` (`changes`), PDF `Stamp` and `export_*_stamped`; app keeps the last print in `wb.workpack_print`. Still open: the print record is kept for the session only, not in the project file (a changed pack after reopening says nothing); the cards' "step N of M" changes every card when the build order grows, so those all read CHANGED.

PR 16 (card marks): a mark names one card of a pack, so cards of one wire group are "Control (1 of 2)", "Control (2 of 2)", outside wire cards likewise, and an opening whose mark is taken is numbered. The print record and CHANGED marks key cards by mark; with shared marks a change to an earlier card of a split group was missed. A new project also forgets the last print of this session (workpack_print, workpack_stale).
