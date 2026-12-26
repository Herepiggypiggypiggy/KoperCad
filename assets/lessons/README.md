# Lessons

Each folder here is one lesson that KoperCAD runs inside the program. The format, the checks and the
rules for good lessons are in [`docs/design/learning-modules.md`](../../docs/design/learning-modules.md).
This page is the short version for someone adding a lesson.

```
assets/lessons/
  tracks.toml        the tracks, in Learn-window order (framework owns)
  glossary.toml      words for {tip:term}; add a [term.<id>] table, never edit another thread's
  paths/<id>.toml    a learning path: title and summary (its lessons name it, see below)
  programmes/<id>.toml, programmes/<id>/<code>.toml   a programme and its courses
  <lesson-id>/
    lesson.toml      the steps, and `paths = [{ id, order }]`, `programme = ".."` (capstone, self-check)
    claims.toml      tests that back the numbers and app strings the lesson quotes
    baseline.txt     the scorecard ratchet row (written by `lesson baseline --update`)
    quality-allow.txt  findings an older lesson may keep (never for a new lesson)
    project.json     the sample project the lesson opens (or project = "@example" / "@blank")
    finished.json    optional: the same drawing at the end ("Open finished version")
```

## Adding a lesson

1. Make the folder `assets/lessons/<lesson-id>/` (lowercase letters, digits, hyphens).
2. Write `lesson.toml` with `status = "draft"`, a `track` from `tracks.toml`, and `order` in steps of 10.
3. Make the sample project. Build it in the app (or with a test builder), save it, then write its
   diffable form:

   ```
   kopercad-cli json my-project.kopercad > assets/lessons/<lesson-id>/project.json
   ```

   Keep it under 200 KB. **If `cargo test` says a `project.json` does not load, the project JSON
   format moved; run the command above again on the lesson's source project.** Nothing else in the
   lesson changes.
4. `cargo test -p novo-learn` parses every lesson and resolves every file it names. The checks that
   need the running program's commands and anchors run in `novo-app`.
5. Walk it by real input: `kopercad-cli lesson qa <lesson-id> --number <n>` writes
   `qa/scenarios/<n>-lesson-<lesson-id>.qa` (numbers 4000 to 4099 are for these walks), which opens the
   lesson, does each step's `solve` as keys and clicks, takes a shot per step and runs `check_layout`.
   Run it with `scripts/qa.sh run qa/scenarios/<n>-lesson-<lesson-id>.qa --out <folder>` and read the
   pictures. The command lists the steps real input cannot do yet (a held key, a click on an anchored
   control, a Cabinet edit); the scenario runs those with "Do it for me" (which is Skip) and says so in
   a `note`. Regenerate the file when the lesson changes: a test fails on a stale one.
6. Flip `status` to `ready` in the PR that lands the control the lesson teaches.

## The authoring loop

```
kopercad-cli lesson new my-lesson --track start --example motor-starter   # skeleton, status draft
kopercad-cli lesson steps my-lesson      # one line per step: kind, what ticks it, solve or manual
kopercad-cli lesson lint --warnings      # parse, reading order, every command, anchor and signal
kopercad-cli lesson preview my-lesson    # starts KoperCAD on the lesson, reading this folder
kopercad-cli lesson scorecard            # how the lesson grades against every quality column
```

`lint` needs no window: it reads the commands, anchors and signals this build offers from
`assets/lessons/registry.json`. That file is written by the app's own list and checked by a test, so
after adding a command or anchor refresh it with

```
UPDATE_LESSON_REGISTRY=1 cargo test -p novo-app the_lesson_registry_file_is_current
```

(`kopercad --dump-lesson-registry <file>` writes the same list from a built program, without opening a
window.) `preview` starts `kopercad` beside the CLI (or `--app <path>`) with `KOPERCAD_LESSONS` pointing at
this folder, so a lesson you are editing replaces the built-in one of the same id; build the program with
`cargo build -p novo-app` first. Then `cargo test -p novo-app every_shipped_lesson_replays` replays every step.

## Claims: numbers and app strings

A lesson that quotes a number with a unit ("600 mm", "34.5 W") or a "quoted app string" (a toast,
a legend, a message) says something about the engines, and the engines can change. The scorecard
column `claims` is `missing` until the lesson's own `claims.toml` lists a test that checks the quote:

```toml
# assets/lessons/my-lesson/claims.toml
tests = ["crates/novo-app/src/app/lesson/claims_my_lesson_tests.rs::my_lesson_quotes_the_losses"]
```

Write the test in a new file `crates/novo-app/src/app/lesson/claims_<name>_tests.rs` (build.rs makes every
`*_tests.rs` there a module; or use any test that really asserts the quoted value), name it in the lesson's
`claims.toml` as `<path from the repo root>::<test>`, then
run `kopercad-cli lesson baseline --update`. `cargo test -p novo-learn` fails when an entry names a
lesson or test that does not exist. Bold names of buttons are not claims; the lint checks those anchors.

## Rules that save a review

- Teach the key first: write `{key:command.id}`, never the key itself.
- One action per step, three lines of text at most.
- Every string a person reads belongs in the file, so it can get a `_nl` twin (`title_nl`, `text_nl`).
- A step you want checked needs an `expect`; a step with none is a reading step with a Next button.
- Give every action step a `solve`, so the replay test and "Show me how" can run it.

## When an example changes under a lesson

`kopercad-cli lesson drift [<lesson-id>]` builds the project each lesson opens (`@example`,
`@example:<id>` from its spec, or its `project.json`) and checks every device, pin and page that a
`solve` step names. It prints the step and the missing name with the tags the project has instead, and
exits with 1 when something is gone. The same sentence is appended to a failing step in the replay test.
Names after the first step that may create devices or pages (a `place`, `feed_row`, `tee`, `cable`, or a
command outside `view.`/`tool.`/`nav.`/`select.`) are not checked, because the lesson may be drawing them.
A test in `novo-cli` fails when a shipped lesson drifts. Fix the lesson, never the check.

## Entering calculation inputs

A circuit is only judged by Check > Calculations when its inputs are stated: rated current on the
device, run length and cross-section on the wire behind it, and a design current. A lesson sets them
like this, so "Do it for me", the replay and the walk all do what the Inspector and the Wire panel do:

```toml
solve = [
  { set_property = { device = "-F1", name = "rated_current_a", value = 16 } },
  { set_wire = { at = "-F1:2", length = 30, section = 2.5, load = 13.5 } },
]
expect = { all = [
  { field = { device = "-F1", name = "rated_current_a", equals = 16 } },
  { wire_field = { at = "-F1:2", name = "length", equals = 30 } },
] }
```

- `set_property` takes the calculation inputs the Inspector accepts (a number, or `B`, `C`, `D` for
  `trip_curve`); a value the Inspector refuses fails the step with its reason.
- `set_wire` changes every wire that ends at the pin: `length` (m), `section` (mm²), `load` (A),
  `method`, `insulation`, `grouped`; give at least one.
- `wire_field` holds when at least one wire ends at the pin and all of them have the value
  (`equals`, compared as numbers when both are numbers) or, with `is_set`, are set or not.
  Fields: `length`, `section`, `load`, `method`, `insulation`, `grouped`. `field` reads a device property.
- Real input has no anchor for these fields, so a walk lists the step as done by "Do it for me"
  and says so; the step text still tells the learner which field to use.

## Fault-finding lessons

A fault is put into the live circuit, not drawn into `project.json`, so the same healthy example serves
every fault lesson. The faults are the simulator's defects (`sim.defects`, `novo_sim::inject::Defect`):

- `plant = [ { defect = "conductor_open", at = "-K1:A1" } ]` on a step: the fault goes in when the step
  opens, without the lesson text naming it. Once per opening: a fault the learner repaired stays repaired.
- Solve ops `{ fault = { defect = ..., ... } }` and `{ repair = "-K1" }` (or `"*"`) do the same for
  "Do it for me" and the replay.
- Check `{ fault = "-K1" }` holds while a fault sits on that device, pin (`-K1:13`), wire number or supply;
  `"*"` is any fault. `{ not = { fault = "*" } }` ticks when the learner has repaired it. `{ faults_left = 1 }`
  holds while exactly that many faults sit in the circuit: a double-fault lesson plants two faults on one step (or the
  second on a later step, once the first is repaired) and counts them down, `{ faults_left = 0 }` being all repaired.
  The Defects card names each fault as it is repaired.
- Kinds: `contact_welded`, `contact_stuck_open`, `tripped`, `coil_open`, `coil_stuck_on` (key `device`, optional
  `pin`), `conductor_open`, `earth_fault` (`at`), `wire_broken` (`number`), `phase_lost` (`potential`), `short_to`
  (`at`, `potential`). PLC channels, by the pin `tag:pin` of the channel on the card: `plc_output_dead` (never
  drives), `plc_output_stuck_on` (drives always), `plc_input_dead` (reads off), `plc_input_stuck_on` (reads on);
  they act on a running PLC program too. A sensor is a device with a contact: `contact_stuck_open` (dead) or
  `contact_welded` (stuck on); a drive's fault is `tripped` on the drive, or `conductor_open` on its pin.
  `safety_test` (`function`, `test`) plants the fault of one test of a safety function's validation plan
  (Check > Safety functions), for example `{ defect = "safety_test", function = "Stop", test = "fault:weld:-K1" }`,
  so a safety lesson injects what the validation pre-test injects. The lint refuses an unknown kind or a missing key.
- A planted fault is hidden: the Defects card, the status strip and the list of differences do not name
  it until it is repaired (then the card says what it was).
- Leaving the live view or ending the lesson repairs every fault. A fault lesson's shape: live view on, the
  report (plants), try it, name the kind of fault (`predict`), find the device (`selected`), repair it
  (`fault` check), prove the repair, write the report.

## Measurements and logs

A fault-finding lesson can hand the learner real readings and a log instead of plain text.

- **Measure tool.** In the Live view the Measure button (beside Why?) opens the Measure card: Voltage,
  Resistance (continuity beeps below 30 ohms, `OL` when open) or Current (a clamp at one pin). Two pin
  clicks give a value from the simulation (`novo_sim::measure`): voltage from the analog network,
  resistance with the supply isolated, current as the sum of the running loads behind the pin plus the current of every injected earth or insulation fault on its path (the fault taken as 1 ohm; protective devices do not trip, so a hard fault reads its limit). Windings of
  coils, lamps and motors are estimated unless the part gives `coil_resistance_ohm`; the card says so.
  The lesson's own faults (`plant`, `fault`) change the readings like a real fault would.
- **Ops and checks.** `{ measure = { kind = "voltage", between = ["-K1:A1", "-K1:A2"] } }` takes a
  reading as the learner does (`resistance`, `continuity`; `kind = "current"` uses `at = "-F1:1"`). The check
  `{ measured = { kind = "voltage", between = [..], at_least = 200 } }` holds once such a reading is on
  the card (pins in either order; `at_most`, and for resistance `open = true/false`). Readings are cleared
  when a step opens, so a step asks for its own.
- **Logs.** A lesson holds `[[log]]` tables (`id`, `title`, `kind` of faults, plc, drive or events, and
  `[[log.row]]` with `time`, `source`, `code`, `text`, optional `level` and `_nl` texts). A step's
  `show_log = "id"` opens the log in its own pane (a click on a row marks it); `{ log_open = "id" }` and
  `{ log_marked = { log = "id", row = "r1" } }` check, `{ mark_log_row = { log, row } }` solves.
- **Processes.** `{ live_process = 90 }` solves a step that waits: the water or air of the open window
  (Pump pit, Air unit, Filter plant under Simulate > Site) and the drawing it works run 90 s of their own time.
- **Anchors for the Measure card and the Defects card:** `live.measure`, `live.measure.card`,
  `live.measure.voltage|resistance|current`, `log.pane`, `defects.kind|device|pin_device|pin|wire|supply|touches|inject|guess|repair_device|repair`.
- **Generated walks** (`kopercad-cli lesson qa`) now press live badges (`click_badge`; a held pushbutton keeps `hold_device`), switch
  pages, use Measure and log rows, and repair through the Defects card. Injecting a fault through the card
  by hand (`fault` op) is still listed as a gap.
