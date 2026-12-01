# Placement fixes: roadmap

Scope: bugs from the feature tests SCH-A, CAB-A and 3D-A about placing, dragging and Place all.

Done (this PR):
- Place all keeps the zones over the whole plate when ducts split it into bands.
- Place all puts a single removed device back (new devices go to any free part of the plate).
- Cabinet drop (also from 3D Place) refused on another device, on a duct, or off the plate.
- Add DIN rail / duct / vertical duct look for a free place; "No room" now shows.
- Typed rail and duct values, Move and Turn that leave the plate are refused.
- Shift+arrow nudges a device 1 mm; Shift-click on a selected item deselects (canvas).
- Turned device shows its turned size in the table; In the field says where the device went.
- Door note does not say "door door".
- Schematic: Place and Move onto another device are refused with the reason.

Next:
- Door width 0/-20 is clamped silently by the drag value (needs a typed-field message).
- Door surface devices that overlap: only the drop is refused, no stored problem yet.
- 5 mm snap that creates its own too-close warning (snap should respect clearance).
- Hand-added empty rail ignored by Place all (CAB-210).
- Far-off 3D Place click: covered by the drop refusal, re-test with evidence.

Backlog from role B reports (CAB D-F-B, G-I-B), for the follow-up PR(s):
- CAB-115: a second Place all with unplaceable devices shows no preview and no message; stale "Not placed" lines pile up.
- CAB-077: editing the plate while a Place all preview is up drops the preview silently (should say so or accept first).
- Opening Plate setup on cabinet-3d-no-room.novo resized a rail, marked the project unsaved and enabled Undo: opening must not mutate.
- S4: "Plate used -0 %" with nothing placed; unlabelled door check boxes; "1 placed devices" grammar.
- Escape does not cancel a drag (device is dropped).
- DONE in branch place-rules-text-fixes: Edit as text keeps unnamed values (RuleSet::parse_over), fixed text box id (focus), Undo hover names the change, per-control "?" replaced by hover. Not reproduced from code: Enter on the preview (Enter guard uses egui_wants_keyboard_input); Edit menu Undo names (CAB-189) is separate.
- #2012 follow-up (done locally on branch followup-2012, commit 6bd2229, waiting for the owner's OK to push a second branch).
