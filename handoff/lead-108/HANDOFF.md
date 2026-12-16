# Lead 108: handoff

Branch claude/project-thread-h9aii0 in kopercad, cut from PR 2688 (claude/project-thread-k48qdd) and merged with main; the PR is stacked on 2688 (base = its branch) because the path `lea-108` lists first-fault, which only 2688 has.
Lessons: assets/lessons/first-wont-hold, first-wont-stop, first-welded, first-lost-phase (generated once by a script, then edit the TOML by hand). Chain: first-fault -> wont-hold -> wont-stop -> welded -> lost-phase. Path and programme entry in paths.toml / programmes.toml.
Claims tests: crates/novo-app/src/app/lesson/claims_lead_fault_tests.rs (replays each lesson, every step must tick), registered in assets/lessons/claims.toml.
QA walks: qa/scenarios/2820x. Evidence on the mount: qa/pr<N>-<sha8>/.
Norms: none cited (W37). The lessons teach method only, no limits, colours or clauses.
Rules used: PIPELINE W1-W37; the ones that bite fault lessons: W4 hold wording, W5 honest ticks (a verify step must be false on entry, so stop-then-start order), W10/W32 the fault stays hidden, W30 start step also needs the button let go.
Traps: stop-try steps are reading steps (a held press leaves nothing to check); first-wont-stop verify only ticks honestly because the "start" step leaves the coil on; cargo test -p novo-app compiles for ~15 min cold, use /tmp/tgt.
Talk to: Lead lesson writer thread (owns PIPELINE and 2688).

Walk state (2026-12-16): scenarios 28200-28203 (1366) and 28200b-28203b (1920) all pass on the final build; shots read.
How the walks repair (traps found): the Defects card repairs a hidden fault only by choosing the device in "Faulty device" (typed search + Enter works) and pressing "Repair this device"; at 1366 the card is below the fold, so the walk floats it with `click_text "Float this panel" #3` (index depends on which cards are open) and then clicks the dropdown at fixed window points (888,351 at 1366; 1441,351 at 1920). A device with three faults (welded -K1 poles) needs the repair three times. Page keys: PageUp/PageDown move between Main circuit, Control circuit and the report pages, so check the page before a click_sheet.
App fix in this PR: defects_card `sits_on` (a conductor_open/earth/short/PLC fault sits on the device of its `at` pin). Before it a hidden conductor_open (first-fault, first-lost-phase) could not be repaired by a person. wire_broken and phase_lost still sit on no device: never plant those in a hidden-fault lesson.
Open app finding for the writer (W10): the Live potentials card says "hums (a phase is missing)" while the lost-phase fault is hidden.

Note 2026-12-16: the Repair this device fix for hidden conductor faults is its own PR (2960). first-lost-phase and the repair step of first-fault need it on main before their walks pass.
