# Building kit PR stack, in merge order (2026-12-25)

1. PR 3504, branch claude/building-kit-0-3: kit 0.3.0 (circuit wizard, Ze/RA, board check with drawing check, fmt fixed). Head 1139386712460aaf.
2. Draft, branch claude/building-kit-inplace (stacked on 1): circuit wizard adds in place. Engine `novo_examples::board::addition` (plan_addition, used_circuit_number, next_page_number), `board::spec_addition`, `build::append_spec/append_into`, app `run_board_add_circuit`, generator param `join`, scenarios 61803/61803b renamed "in-place", kit fixture rebuilt (still 0.3.0, unpublished). App tests addons:: and site_builder were still running when stopped: rerun them before READY.
3. Draft, branch claude/building-kit-documents (stacked on 2): board documents (Excel: circuit schedule, schedule per room, group devices, user card). `novo_reports::board_docs`, `generate.board_documents`, app `addons/board_documents.rs`, scenario 61805/b.
4. Draft, branch claude/building-kit-charging (stacked on 3): charging points with static load balancing. `board::charging::plan_charging`, `generate.board_charging_points`, shared in-place add in the app (`add_circuits_in_place`), scenario 61806/b (shows the refusal on the default 35 A board). Note: the kit gate does not catch a wizard field with an unknown key (integer on a field): the template silently vanished; check the palette entry in a scenario.
5. Draft, branch claude/building-kit-inspection (stacked on 4): inspection report with measured values. `board::inspection` (inspect, report, encode/decode), `generate.board_inspection`, app `run_board_inspection`, scenario 61807/b. Loop impedance is compared with the program's calculated Zs; insulation and trip values are judged only against limits the user enters (standards not held).
6. Draft, branch claude/building-kit-solar (stacked on 5): circuit kinds `pv` and `battery` (generation flag in rules::Class, not counted as demand, notes say feed-in and RCD type are not held). Wizards offer them.
7. Draft, branch claude/building-kit-heatpump (stacked on 6): separate `induction` kind (own RCBO, three phases above 7.4 kW); heat pump and induction notes say starting current and RCD type come from the maker's data sheet (not held). Heat pump itself already existed as a kind.

## Remaining list (night plan), one PR each, stacked
- Redraw that keeps the user's positions (level 3; `board.drawing_fingerprint` is kept for it).
- Solar with battery and feed-in; heat pump and induction circuits; dynamic charging balance with a supply meter.
- Sub-boards; board labels as printable label strip (user card text exists in the documents).
- Parts library with maker rows (source per value), more examples, lessons track.
- Findings: apartment and house presets plan a demand above their own main fuse (35 A): raise the preset main fuse or the note stays; group RCD device description on join is updated by the app only; TT case in the earth-fault test after PR 3519.
