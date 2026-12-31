# Test and screenshot suite

One command drives the real KoperCAD window, walks named scenarios, saves
labelled screenshots at fixed window sizes, runs cheap layout checks and writes
a machine-readable result plus an audit report.

```
scripts/qa.sh                                  # quick scenarios, 1366x768 and 1920x1080
scripts/qa.sh --only workspaces --size 1366x768
scripts/qa.sh --slow --out /mnt/project-files/qa/2026-10-21-sweep
scripts/qa.sh --shard 2/8 --out /tmp/qa-shard-2   # every 8th scenario from the 2nd: eight machines together run the whole list once
scripts/qa.sh list
```

Same thing without the wrapper: `kopercad-cli qa run [FILES|FOLDERS] [--size WxH]...
[--out DIR] [--only TEXT] [--slow] [--shard N/M] [--app PATH]`. Exit code 0 when every run passed,
1 when a step failed or a finding of severity S1 to S3 was raised, 2 for a usage error
(an unknown `--size`, no scenario file found) or when a scenario file was skipped because
it does not parse (the run reports which file and why, and runs the others).
The whole list (2,900 scenarios, more than 45 hours on one 4-core machine by estimate) runs every day on main as
sixteen shards, at most eight at a time, sweeps too (`.github/workflows/full-qa.yml`, `--slow --shard N/16`; by hand:
Actions > Full QA). A red shard names scenarios that fail on main. A shard that comes out empty (M larger than the scenario count) exits with code 2.
`--size` and `@sizes` take `WIDTHxHEIGHT` (`1366x768`); anything else is refused.
`wait` takes 1 to 600 frames and `wait_s` 0 to 300 seconds; a value outside that is clamped
and the run prints a warning. The run deletes its profile and project-copy folders in the
temp folder when it ends.

`scripts/qa.sh` adds its own exit codes before the program starts: 3 a missing prerequisite
(Linux packages), 4 the program is older than the source, 5 the Controllers add-on package
`target/addons/controllers-*.kcaddon` is missing and `--only` names 5620, 5630 or 1580
(build it with `scripts/build-controllers-addon.sh`). Note that 3 and 4 mean something else
for `kopercad-cli` itself (read and write errors); read the wrapper's message.

It builds on the visual test user (`docs/testing/visual-test-user.md`): the same
`kopercad --control` app, the same empty first-run profile for every scenario, the
same virtual screen on Linux (Xvfb, openbox, software Vulkan). Needs on Linux:
`apt-get update && apt-get install -y xvfb openbox mesa-vulkan-drivers libvulkan1 libxkbcommon-x11-0`
(run `apt-get update` first on a fresh cloud box). `scripts/qa.sh` checks for them and
prints the exact line when something is missing (exit 3); without `libxkbcommon-x11-0`
the app cannot open a window.

Which scenarios a pull request must run is decided by `scripts/qa-select.sh` (`docs/testing/selective-gate.md`).

## What a run writes

```
<out>/report.md        audit report: scenario table, findings with steps, expected, saw, picture
<out>/results.json     the same as data: runs, steps with status and time, findings, sweeps
<out>/shots/           <scenario>-<size>-<nn>-<label>.png
<out>/logs/            app log per run, widget-tree dumps from `tree` steps
```

Default `--out` is `target/qa/<time>`. For a report other threads read, use
`/mnt/project-files/qa/<name>`.

## Scenario files

`qa/scenarios/NN-name.qa`, plain text, one step per line, `#` starts a comment,
double quotes group words. Header lines: `@title`, `@area` (Schematic, Cabinet,
3D, Heat, Commissioning, Reports, Learn, Parts, Fixtures...), `@sizes 1366x768`
(override the run's sizes), `@slow` (only with `--slow`).

Every scenario number (the part before the first `-`, with an optional letter such as `1135b`
for the 1920 twin) is used once; a test fails on a repeat, so take an unused number. The old
shared numbers were renamed in December 2026: `qa/scenarios/numbers-alias.txt` maps every old
file name to its new one, and `scripts/qa-alias.sh <old name or number>` looks one up. Old
numbers in earlier PR notes and handoffs mean the renamed file. `scripts/qa-index.sh` builds
`qa/scenarios/INDEX.md` (every scenario: title, area, sizes, steps). The file is generated, git-ignored
and not committed (a committed copy made every merge conflict with every other open PR);
`scripts/qa-index.sh --check` runs in the CI lint job and fails on a scenario without @title or @area,
a size that is not WxH, or a number used twice.

```
@title Every workspace of the example
@area Workspaces
click_text "Open example"
wait 20
click_text Cabinet #1
wait 20
shot cabinet
check_blank cabinet
check_layout
```

Every scenario starts a fresh app with an empty profile at the run's window size.

| Step | What it does |
| --- | --- |
| `open FILE` | restart the app with this project (fresh profile); paths are relative to the repository root |
| `user_catalog FILE` | restart with this parts catalog file (`parts.json` format) as the user catalog in the profile, so parts with terminals or other data the starter set lacks are there; every later launch of the scenario has it too |
| `fresh` | restart with no project |
| `learn_progress FILE` | restart with this `learn.json` (lessons done, questions waiting for review) in the profile; every later launch of the scenario has it too |
| `supplier_list FILE` | restart with this `suppliers.json` in the profile's browser folder, so the supplier list (or its problem) is there from the start; every later launch of the scenario has it too |
| `macro_library FOLDER` | restart with the `.kcmacro` files of this folder in the user's macro library, so broken or newer macros are there from the start; every later launch of the scenario has them too |
| `library DIR` | restart with this parts library (a folder holding `records.json` and the files it names) copied into the profile, so maker models and other library files are there from the start; every later launch of the scenario has it too |
| `click_text "Label" [Role] [#n]` | click the enabled widget with this label (exact match first); `#2` = second match (a label can be a menu and a workspace button) |
| `click X Y [right\|middle\|double] [ctrl] [shift]`, `move X Y`, `drag X1 Y1 X2 Y2`, `scroll X Y DY` | pointer, window points (`double` presses twice quickly, like `double_click X Y`) |
| `drag X1 Y1 X2 Y2 [STEPS] [right\|middle] [ctrl\|shift\|alt]` | drag with that button and held keys (default: left, no keys); `STEPS` is the number of pointer moves |
| `scroll X Y DY [line\|page] [ctrl\|shift\|alt]` | wheel at a point; `line` is a real wheel, the default is a trackpad (points) |
| `mouse_down X Y [right\|middle] [ctrl\|shift\|alt]`, `mouse_up ...` | same words as `drag` |
| `key_down KEY`, `key_up KEY` | hold or release a key across `wait`/`wait_s` steps (Q hold, Space hold); `key` stays a tap. A modifier chord (`key_down shift+up`) holds the modifiers too until the `key_up`; when holding several keys at once, restate the modifier on each `key_down` (and each `key_up` lets the modifiers go). |
| `click_sheet X Y [right\|middle\|double] [ctrl] [shift]`, `move_sheet X Y`, `scroll_sheet X Y DY [line]` (a wheel zoom at that point), `drag_sheet X1 Y1 X2 Y2 [STEPS] ...`, `mouse_down_sheet X Y ...`, `mouse_up_sheet X Y ...` | the same steps with sheet millimetres (0,0 is the top left corner of the sheet) for the points, turned into window points from where the open sheet is at that moment (the step waits until the view stops gliding). Scenarios that aim at the drawing use these so a moved pane, toolbar or window does not break them; millimetres past the sheet edge reach the status bar. Fails when no sheet is on screen. Give `drag_sheet` a `STEPS` of 8 or more when it starts on a pin |
| `where TAG` | an author's aid: prints where the symbols whose tag contains `TAG` are, in sheet millimetres (origin and pins) and in window points, with the sheet view in use (`scene` has `sheet_view` and `pins_mm` for the same) |
| `click_pin -F1:2 [right\|double] [ctrl] [shift]`, `drag_pin -F1:2 -S1:13 [STEPS]`, `click_device -S1` | the sheet steps aimed at a pin (by designation, `-K1:A1`) or a device (by tag, the middle of its pins) of the open page, found in the scene dump at that moment, so a scenario does not hard-code where an example puts things. `drag_pin` uses 10 moves unless given a number. Fails when nothing of that name is on the open page |
| `click_device3d -U1 [ctrl] [shift]`, `drag_device3d -U1 DX DY [STEPS]` | a click or a drag on a device in the 3D view, found by tag where the view draws it now (`view3d_devices` of the scene dump); DX and DY are window points |
| `click_pin -F1:2 [right\|double] [ctrl] [shift]`, `drag_pin -F1:2 -S1:13 [STEPS]`, `click_device -S1`, `hold_device -S1` | the sheet steps aimed at a pin (by designation, `-K1:A1`) or a device (by tag, the middle of its pins) of the open page, found in the scene dump at that moment, so a scenario does not hard-code where an example puts things. `drag_pin` uses 10 moves unless given a number. Fails when nothing of that name is on the open page. `hold_device -S1` presses at the middle of the device (a push button's live badge), keeps the button down for a few frames and lets go; `hold_device -S0 11 12` presses at the middle of two named pins (the badge of one pole of a device that has several) |
| `click_anchor build_order.next` | a click on the middle of the control a lesson names by its anchor id (`ui_click` in a lesson), read from `learn_anchors` in the scene dump (controls drawn in this or the last frame; a folded-away control is listed under the control that opens it). Fails when the control is not on screen |
| `click_anchor_type safety.record_measured "480 ms"` | the click on the control a lesson names by its anchor id and the text in ONE input batch, as a fast typist or a robot sends them (the box the click focuses must keep the first character; guard for the typing hold in `frame.rs`) |
| `pick_entry defects.pin_device "-B6"` | opens the dropdown a lesson names by its anchor and chooses the entry whose text holds the words. A list of eight or more entries opens with a Search field and scrolls, so the text is typed there first (as a person would) and the one entry left is clicked |
| `click_row cable.list "=PLC-W4"` | a click on the middle of the row of a list a lesson names by its anchor id (`list_row` in a lesson, left click), whose text holds the words given, read from `learn_rows` in the scene dump. Fails when no such row is on screen |
| `move_text "Label" [Role] [#n]` | put the pointer on the widget with that label (the same lookup as `click_text`) and leave it there, so a `shot` or `expect_scene` sees the hover (a tag, a tooltip) |
| `hold_text "Label" [Role] [#n] [@0.8]`, `release` | press at the enabled widget with that label (the same lookup as `click_text`) and keep the button down; `release` lets go at the same point. For the Live card's "Hold to press" buttons, which move when the card docks, floats or steps aside: aim by label, not by window point. `@0.8` presses at that fraction of the widget's height instead of its centre (a Controller rocker stack, labelled "Hoist Up": 0.42 is its first zone, 0.81 its second). The button must be on screen and not under another window |
| `click_wire -F1:2 -K1:1 [shift]` | click the wire drawn between two pins on the open page, in the middle of its longest run (from the scene dump's `page_wires`) |
| `click_badge -K1 [coil\|output\|shift\|N]`, `hold_badge -S1 [N]` | click or hold a live-view badge by device tag: the pole badge (group `N`, default 0; `shift` for one pole), the `coil` badge or a PLC `output` badge. Found in the scene dump's `live_badges` (page millimetres to window points), so it needs the live view on. `hold_badge` keeps the button down like `hold_text`, `release` lets go. The generated lesson walks use `click_badge` for `live_pole` (non-button) and `live_coil`; a held button keeps `hold_device` |
| `ensure_visible "Label" "Header"` | when no enabled widget has the first label, click the second (the header of a folded section, for the Live card's "Hold to press" buttons); does nothing when the label is already on screen |
| `double_click X Y` | two quick clicks at a window point |
| `mouse_down X Y`, `mouse_up X Y` | press or release and leave it, so `move` and `shot` can capture the middle of a drag or hold a Live view pushbutton (the Operate rows' "Hold to press") for as long as the scenario needs |
| `key ctrl+k Escape`, `text some words` | keyboard |
| `pad axis NAME VALUE`, `pad button NAME down\|up`, `pad disconnect`, `pad connect`, `pad centre` | moves the fake gamepad that the Controller card's Gamepad section reads under `--control` (no hardware; `left_y` 0.8, `south`, `east`...). Axes run -1..1 (triggers 0..1); `connect` plugs it in with the sticks where they were (`centre` first for a pad at rest) |
| `answer_dialog FILE` | the next native file dialog gets this path (queue it first); an existing file of the repository is answered as a copy, so a run never changes a fixture |
| `import_table FILE` | File > Import parts > Import parts from a table, with the file dialog answered with FILE; leaves the mapping (or the refusal) on screen |
| `wait N`, `resize W H` | run N frames (at most 600); resize the window |
| `wait_text TEXT [SECONDS]` | poll the widget tree until a control or text containing TEXT shows (default 60 s, at most 300); not found in time is the `expect` finding. For a state that lasts only a moment, such as the heat label between two levels |
| `wait_s N` | sleep N real seconds (at most 300), then run a few frames: for work on the wall clock such as the heat solver; `wait` counts frames, which pass faster in a small window |
| `frame_stats [pan\|zoom\|none] [frames]` | run frames (default 120) while the page pans, zooms or stands still, and report UI pass and whole-frame times (mean, median, p95, worst, in ms); they appear under "Measurements" in `report.md`. On a box without a GPU the whole-frame time includes software rasterising: read the UI pass as the program's own cost |
| `expect_popups_stable [frames]` | with a menu or popup open, run frames (default 60) and fail if it was not open, or if any popup layer closed, reopened, moved, resized or changed place in the stack: the flashing and twitching of a menu that is rebuilt every frame. Use it with a simulation running (Live, heat, drive run) |
| `shot label` | labelled screenshot |
| `expect_one "text"` | exactly one label contains the text (catches a section drawn twice); any other count is a finding (S3) |
| `expect "text"`, `expect_not "text"` | a label or value containing the text is (not) in the widget tree; a miss is a finding (S3) |
| `expect_enabled "Label"`, `expect_disabled "Label"` | the control with this label (icon glyphs ignored) is enabled / disabled; a miss is a finding |
| `expect_scene "text"`, `expect_scene_not "text"` | the project data dump (`scene`) contains / does not contain the text: checks the canvas without reading pixels. The dump has `"tool"` (the schematic tool in hand: `select`, `wire`, `wire_in_progress`, `place`, `move`, `cable`, `paste`, `text`), e.g. `expect_scene wire_in_progress`. With Live on the dump has `live_coils`: `live coil on <tag>` for each energised coil (e.g. `expect_scene_not "live coil on =FIL+CAB-K2"`; a tag that is the start of another matches both). With Heat on in the Cabinet view the dump also has a `heat` entry whose `summary` reads `heat preview: hottest <tag> first card <tag> total <N> W peak <N> C` (`solver` instead of `preview` after a run); `peak` is the hottest device's drawn temperature in whole degrees, e.g. `expect_scene "peak 12"` (120 to 129 C). The preview's air rise comes from a background solve, so wait a few seconds after switching Heat on. |
| `expect_dialog "text"` | a native file dialog request since the last `expect_dialog` contains the text (title, `filter .ext`, suggested name); the lines are printed so the run log keeps them |
| `expect_file "path" [bytes]` | a file exists with at least that many bytes; `~/` is the app home, one `*` allowed |
| `keep_file "path"` | copy the file an export wrote (same path rules as `expect_file`, every `*` match) into `files/` beside the report and list it under "Files kept" in `report.md` and `files` in `results.json`, so auditors can open the real PDF, DXF or CSV |
| `@env NAME=VALUE` (header) | start the app with this environment variable; Ask Claude scenarios use `KOPERCAD_AI_REPLAY=qa/replay/<file>.json` (a JSON list of Messages API replies used in order, nothing is sent) with a dummy `ANTHROPIC_API_KEY` |
| `@auto_next` (header) | for hand walks written when the lesson card moved on by itself: once a tick has been on screen for half a second, the runner clicks the card's own Next with the mouse. The app never moves on by itself. New walks press Next themselves |
| `check_layout` | cheap layout checks, see below |
| `check_text [max_words] [cells]` | finding S3 for every label of more than `max_words` words (default 8) in the widget tree: explanation text belongs behind the window's `?` icon, a label, value or result is shorter; with the option `cells` (`check_text 20 cells`, opt-in per scenario) a long label with short labels on both sides of its line is a data table cell (catalog row) and is not counted; sentences are always counted |
| `check_blank [label]` | takes a screenshot; finding S2 when the window is one flat colour |
| `expect_shots_differ A B [percent]` | two earlier `shot`s (by label) of the same window differ in at least this share of pixels (default 1): a switch only a picture can show has an effect; a miss is a finding (S3) |
| `tree [filter]` | write the labelled widgets to `logs/` (for authors: find the right label) |
| `sweep_commands [Group]` | every command of the command field, by its own name (slow) |
| `sweep_lessons` | every shipped lesson, opened from the command field (slow) |
| `try STEP` | run a step; its failure does not end the scenario |
| `note ...` | a comment that shows in the step list |

A step that cannot run (widget not found, app gone) ends the scenario: that is a
finding with the steps so far and a picture; a dead app is S1.

## Exports to read

These scenarios run an export and copy the real file into `files/` beside the report, so a person can
open the PDF, workbook or XML and read it. **No program checks the content of any of these files.** What
a scenario checks is that the file was written and is not tiny (`expect_file`, a minimum of 100 to 5,000
bytes depending on the file; the PLC address plan is the smallest); `keep_file` then copies it, and a
`keep_file` that matches nothing is itself a finding (S2), so a missing file fails the scenario even
where there is no `expect_file`. Reading the kept files is a person's job. Run one with
`scripts/qa.sh --only <name> --out <folder>`.

Scenarios 47 and 50 open a fixture, which the harness copies to `/tmp/kopercad-qa-open-N`, so their
exports are written there; the others use the profile's `~/Documents/KoperCAD`. Scenario 49 exports the
handover package of the example project with its one open warning handed over anyway (the "Hand over
anyway" button), so the folder is of a project that still has an open problem.

| Scenario | Files kept |
|---|---|
| `38-bench-packet`, `21075-print-scale-check`, `21078-workshop-pack-files`, `21080-workshop-cutout-cards`, `21081-plate-drawing-files` | bench packet, print scale check, workshop pack, door cut-out cards, plate drawing PDF and DXF |
| `21085-standards-report-files` | standards report PDF and Excel |
| `21087-plc-files` | PLC I/O list, address plan, PLCopen XML, TIA Excel, Studio 5000 CSV (the demo I/O list is imported first, so the files carry tags) |
| `21088-punch-list-step-files` | punch list PDF, STEP cabinet model |
| `21089-export-files-example` | page PDF, report PDF, page DXF, wire production workbook, AutomationML |
| `21090-export-files-wiring-dxf-change-report` | wiring plan DXF, change report PDF |
| `21091-spec-sheet-file` | spec sheet workbook |
| `21092-handover-safety-files` | handover folder (contents, drawing set, revisions, parts, wires, terminals, cables, safety, Excel lists) and the safety function sheets |
| `21093-variant-bulk-edit-files` | variant PDF, bulk edit workbook |
| `21094-pdf-options-eplan-files` | PDF with options (in colour), EPLAN project file |
| `21096-wire-production-page-file` | all-pages PDF with the wire production page added |
| `183-workpack-from-build-order`, `184-workpack-command-and-menu`, `185-workpack-bench-output-light`, `187-workpack-hot-cabinet`, `189-workpack-vent-cards`, `196-workpack-wiring-opening-cards`, `500-workpack-cut-strips` | work cards PDF (the example project, the hot cabinet fixture, four grilles as cut-out cards); 185 runs in the light look |

Not covered yet, and no export has a content check by a program: the plate DXF of a cabinet other than
the lesson fixture, the wire production Excel for a project with sized wires.

## The merge gate

`scripts/qa.sh run` also writes `summary.md` beside `report.md`: one row per scenario, one column per
window size (`pass` or `FAIL F-001`), then only the blocking findings (S1 to S3). It is short enough
to paste into a PR comment or `coordination/audit-digest.md`. The exit code is 1 when a run failed.

To gate a pull request, check out its head in a worktree, build `novo-app` and `novo-cli` with the
shared `CARGO_TARGET_DIR`, and run `scripts/qa.sh run --app <that kopercad> --out /mnt/project-files/qa/pr<N>`.
Journey scenarios (`10-` to `13-`) cover the end-user path: export, workshop output, new project
with save and reopen, and the cabinet. Add one scenario per feature as it lands.

`expect_file "<path>" [min bytes]` checks a file an export wrote. `~/` is the app's own home folder,
so `~/Documents/KoperCAD/*ferrules.pdf` finds exports that need no file dialog (one `*` is allowed in
the file name and in the folder name). `answer_dialog ~/...` and `open ~/...` work the same way; an
`open` of a `~/` project keeps the profile, so a project saved by the run can be reopened.

## Where evidence lives

Evidence (reports, pictures, run folders such as `qa/pr<N>-<sha8>/`) is never committed. Build the folder with
`scripts/qa-evidence-build.sh <PR>` (the pull request's own scenarios at both sizes; no clean-main run, see
`docs/testing/selective-gate.md`) and name that folder in the PR. `qa/` holds only
`scenarios/`, `fixtures/`, `replay/`, `gates/` and `README.md` (`qa/.gitignore` enforces it, and the
`QA evidence guard` workflow fails a PR created on or after 2026-12-03 that adds anything else;
older PRs only get a warning). The 232 evidence folders that used to be committed were copied
unchanged to `/mnt/project-files/qa-archive/` (screenshots re-encoded by the mount, same pixels) and removed from the tree;
git history still has them, so an old `qa/pr<N>-<sha8>/` path in a handoff or note is found there.

## The restructure QA gate (lane 7)

Every restructure PR ("Restructure, no behaviour change.") shows these from its exact head (label
`restructure-gate`; the gate also runs every night on main). Evidence goes to the project mount, never into `qa/`.

| Gate | Command | What it proves |
| --- | --- | --- |
| G4 QA | `scripts/qa-gate.sh --out /mnt/project-files/qa/pr<N>-<sha8>` | the 64 scenarios of `qa/gates/restructure.list` (acceptance 01 to 08, 20, 30, journeys 10 to 13, one to four per app area) pass at 1366x768 and 1920x1080, about 44 minutes on a 4-core cloud box. A scenario that is red on main waits in `restructure-pending.list` (empty now; `--with-pending` runs it). `--list` prints them; `gate.md` in the output has the sha and wall time; `timings.tsv` the seconds per scenario |
| G4 self-test | `scripts/qa-gate.sh smoke --prove --out DIR` | runs the 3 scenarios of `smoke.list` plus `qa/gates/guard-must-fail.qa` and requires the run to fail (about 3 minutes; leave out `smoke` to prove the full list), so a green gate is not a gate that cannot fail |

All are bash scripts that run on Linux CI and in Git Bash on Windows without admin rights; the gate
needs the same virtual screen packages as `scripts/qa.sh` on Linux. Add a scenario to the list only
when its number is unique and it is cheap (no long `wait_s`); list lines must name existing files, so
a rename is caught by the script (see `qa/scenarios/numbers-alias.txt`).

## The restructure safety net, outputs and public surface (lane 7)

Besides the QA gate (`scripts/qa-gate.sh`, lane 7 PR 2), a restructure PR shows:

| Gate | Command | What it proves |
| --- | --- | --- |
| G5 outputs | `scripts/golden-outputs.sh --check` | wire list, BOM, device list (CSV and XLSX cell content), terminals, cables, contents, cutlist, check results, project info, command table and default keymap of the example project hash the same as on the base commit (computed, no committed hash file). A PR meant to change one of these carries the label `golden-outputs-change` and says so |
| G3 public surface | `scripts/public-items.sh --out /tmp/before` on main, again into `/tmp/after`, then `scripts/public-items.sh --diff /tmp/before /tmp/after` | the `pub` items of every crate (file-independent, so moves behind `pub use` do not show) are identical |

Both are bash (Linux CI, Git Bash on Windows, no admin rights). `golden-outputs.sh` builds the example project with `crates/novo-tests/examples/golden_dump.rs`, which also dumps the command table and the default keymap.

## Checks

Always on: the app's own log is scanned for `panicked at`, `fatal runtime error`,
GPU validation errors (S1 for a panic, S3 otherwise); a window that is not the
requested size is a finding (shots at that size would not be what was asked).

`check_layout` reads the widget tree (egui AccessKit) and flags: controls cut off
by the window edge; a toolbar that needs horizontal scrolling; two small controls
overlapping; controls under 8 points; icon-only buttons with no label (S4).
Honest limits: it is a heuristic from rectangles. Content inside a scroll area is
not reported as clipped, popup menus over the page are ignored, wide list rows are
not compared. The painted canvas and 3D view are not in the tree. A clean check
does not mean a clean screen: look at the pictures.

`check_blank` catches an empty or black workspace by pixel statistics only.

## Audit report format

Every finding has: id (`F-001`), severity, area, window size, title, the steps that
led there, expected, saw, and a screenshot. Severity: S1 data loss, crash or cannot
start; S2 a core workflow cannot be finished, a wrong number is shown as fact, or
the window is blank; S3 everything else wrong or confusing; S4 polish and
accessibility. `kopercad-cli qa report results.json` rewrites `report.md`.

## Interactive audits (Claude threads)

The MCP server (`.mcp.json`, `kopercad-cli test-user`) has three more tools for a
thread that drives the window by hand: `check_layout` (same checks on the current
screen), `finding` (severity, title, area, steps, expected, saw; the newest
screenshot is attached) and `report` (writes `report.md` and `results.json` with
the pictures copied beside them, same format as `qa run`).

How other threads use it:

1. Before changing UI: `scripts/qa.sh --only <area> --out /mnt/project-files/qa/<thread>-before`,
   after: the same with `-after`. Attach the two `report.md` links to the PR.
2. To audit something new: drive it with the MCP tools, file each problem with
   `finding`, finish with `report out=/mnt/project-files/qa/<name>`.
3. To keep a check: copy a scenario in `qa/scenarios/`, change it, commit it with
   your PR. Use `tree` to find labels, `expect` for what must stay true.
4. Sweeps (`--slow`) take minutes: run them before a release, not per push.

## Regression scenarios

`qa/scenarios/20-regressions-critic.qa` checks the fixed behaviour of defects from
`audit/critic/defects.md` (ids in the comments). A finding means the defect is back.
Add a block to it (or a new `2x-` file) when an audit defect is fixed and merged:
state the fixed behaviour with `expect*` steps, and add a `shot` for the ones only a
picture can show. Run it with `scripts/qa.sh --only critic`.

`qa/scenarios/30-heat-cabinet.qa` runs Cabinet > Simulate heat of the cabinet (Ctrl+K),
takes a picture right after the start, waits 60 s of wall time (`wait_s`, the solver runs on
the wall clock) and expects the `· it N · S s` strip at both sizes. The running state is a
spinner bar with no text, the solver's stage ("planning the grid", "meshing", "building the flow model") before the first iteration and the
iteration strip after it; the second picture shows the unconverged first-look result.
Use it before and after a change to the hot-spot cards or the Temperature panel.

## Fixtures

Scenarios use files in the repository only: the golden motor starter
(`crates/novo-tests/tests/golden/`), the synthetic AutomationML hoist feeder
(`crates/novo-interop/tests/fixtures/aml/`) and the bundled example (Open example).
No customer data goes into a scenario in this public repository; customer-derived
projects stay in the private repository and are opened by absolute path from a
local scenario that is not committed.

## Where it writes

Everything goes under `--out` (screenshots, logs, reports) and the temporary profile
folder of the run (`kopercad-test-user-<pid>` in the temp folder); `--slow` sweeps
included. Nothing is written beside the fixtures in the repository. The MCP `report`
tool accepts `out` only below the shots folder, the temp folder, `/mnt/project-files`
or the current folder, and `finding` attaches only pictures from the shots folder.

## Capturing an animation

Under the harness the app shows still pictures. For a capture of moving air set
`KOPERCAD_MOTION=1` (motion on) and `KOPERCAD_FIXED_CLOCK=30` (the app's clock then
advances exactly 1/30 s per frame, however long the frame took, so the steps between
pictures are even on a slow software renderer). A scenario then takes one `shot` after
each `wait 1` and the frames are cut and joined with ffmpeg. Scenario 24351 is the
README hero picture (airflow through a packed cabinet, low angle, 84 frames at 2560x1440,
the 3D view cropped to 1920x1080); it is not a gate scenario.

## Windows

`scripts/qa.sh` is a bash script: run it from Git Bash (no admin rights needed).
`KOPERCAD_BIN_DIR` can point at the folder holding `kopercad.exe` and
`kopercad-cli.exe` (for example the unzipped portable build) instead of `target/debug`.

Not verified on Windows yet.

`qa.sh` finds the folder cargo really builds into (`CARGO_TARGET_DIR` included), prints the program path, build time and git HEAD, and refuses to run (exit 4) when the program is older than the newest source file. `report.md` repeats the path, build time and git HEAD in its header and shows a warning when `kopercad-cli qa run` finds the program older than the source or the HEAD commit.

Times lie when a program is built before the commit and cargo then has nothing to do. So `scripts/build-inputs.sh build` (which `qa.sh` uses for its own build) records beside `kopercad` a hash of every file that can go into it, uncommitted changes included. A run then compares content instead of times: the same content gives no warning, other content gives one. A program with no record (built with plain `cargo build`, or replaced since) is judged by the times as above. With `KOPERCAD_BIN_DIR`, build with `scripts/build-inputs.sh build` to get the record.

## Gaps, said plainly

* Linux headless (Xvfb, lavapipe software Vulkan, debug build) is what is verified.
  Windows and real GPUs are untested for this suite; the harness has the Windows
  path in `docs/testing/visual-test-user.md`. Screenshots from software rendering
  differ from a GPU (anti-aliasing, SSAO); do not compare them pixel for pixel
  across machines.
* No pixel-diff baseline yet: pictures are for a person or Claude to look at.
* Scale other than 1.0, IME and non-US layouts are not exercised.
* Native file dialogs are answered, not seen.

## Add-on scenarios need the Controllers package

Scenarios 5620 and 1580 install `target/addons/controllers-0.2.0.kcaddon`. `scripts/qa.sh` builds it when it
is missing or older than `addons/controllers` and `crates/novo-controller` (needs
`rustup target add wasm32-unknown-unknown`). Without the file the install dialog never opens, and the run
stops at the "I trust this file" step although the trust flow is fine.

## Scale scenarios need generated projects

`1905-big-lists` opens `target/dense5000.novo` and `target/p1000.novo`; `21077-scale-frames` opens
`target/scale600.novo`. They are not committed. `scripts/qa.sh --slow` (or `--only` naming those scenarios) runs
`scripts/qa-generate.sh` first, which writes the missing ones with release builds (a few minutes the first time;
`--force` rewrites them). The commands it runs are in the headers of the two scenarios.

## Lesson walks (`kopercad-cli lesson qa`)

`kopercad-cli lesson qa <lesson-id> --number <n>` writes the scenario that walks one lesson by real
input (`qa/scenarios/<n>-lesson-<id>.qa`, numbers 4000 to 4099 reserved for them): the lesson is opened from
the command field, each step's `solve` becomes the keys and clicks a person makes (the command's key,
the place tool with the symbol's short name and a click at the step's sheet millimetres, `click_pin`,
`drag_pin` and `click_device` for wires and selections), a `shot` is taken before and after every step,
`check_layout` follows each step, and `Next` is clicked after every step (no step moves on by itself). "Do it for me" is Skip and is only used for
a step real input cannot do yet; the scenario marks it `NOT BY REAL INPUT` and the command prints it.
The five Start-here walks (4001 to 4005) run at both sizes in the PR that added the generator.
