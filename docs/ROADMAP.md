# Roadmap summary

Full roadmap with dependencies and done-criteria:
https://claude.ai/code/artifact/8ff48512-c76a-4566-8937-166b4b128d2e
(superseded: that page dates from October. This file and `handoff/MAIN-HANDOFF.md` are the current state).

State as of 2026-12-22, main `2e216a1`. "In the app" means merged on main and reachable from the program.
Everything that is a model and not a measurement is labelled an estimate in the program; see `docs/thermal-validation.md`,
`docs/PROTECTION.md` and `docs/functional-safety.md` for how far each model can be trusted.

## Where the project stands

- **Code base:** 45 crates (the fixed list is in `CLAUDE.md`), about 2,100 QA scenarios, 7 optional add-on kits plus the
  Controllers add-on. Everything installs and runs per user, without administrator rights.
- **Release:** the 0.1.0 beta has gone out as release candidates (rc9 to rc16 are published as draft pre-releases on GitHub;
  rc17 notes are drafted in `docs/release-notes` once published). No final 0.1.0 tag exists and the release date is not decided:
  the owner wants more hands-on testing on real Windows hardware first. Add-ons are never bundled in the installer or zip.
  Builds are made by hand (no scheduled "latest build"). Plan: `release/v0.1-plan.md` on the project mount.
- **Process:** one pull request per piece of work, one reviewer for lesson, docs and CI changes, reviewer plus gate for app code.
  CI is tiered (`docs/testing/ci-tiers.md`): a pull request runs what it changes, main runs the Linux workspace, the nightly runs
  Windows, CFD, add-ons, performance, the full QA gate and the crane option matrix. The owner's PC also runs an "express" lane.

## Phases

| Phase | Gate at the end | State |
| --- | --- | --- |
| 0 Foundation | Model API v0 frozen, canvas draws it | Done |
| 1 Schematics | Motor starter drawn over 2 pages, saved, printed to PDF | Done |
| 2 Intelligence | Terminal, cable and report pages generate live | Done: terminals, cables, reports, checks, wire numbering, CLI, Python, part numbers written on the drawing |
| 3 Physical design | Cabinet laid out, wires routed, drawing set out | In the app: cabinet plate, rails, ducts, busbars, Place all (heat aware), enclosure sizing, door, wire routing and lengths, 3D view with heat and airflow, bench output (cut list, drilling, ferrules, labels), PLC and I/O, revisions with compare, multi-section cabinets, IEC 61439 assembly records |
| 4 Simulation | Star-delta starter simulates and animates | In the app: live view with coils, contacts, timers, lamps, motors, protective devices (relay, RCD, MCB trips), motor starting and voltage dip, transformer taps and regulation, fault injection, drive and hoist/crane co-simulation, heat, airflow and CFD for enclosures, EMC rule engine and field view |
| 5 AI and interop | | In the app: DXF, STEP and AutomationML import, DXF export, Ask Claude (chat; the editing assistant waits for a real-key test), Dutch reports, commissioning and field mode, Python and CLI, add-on manager. Paused: EPLAN connectivity and PLC program export beyond what exists |

## Done since the October roadmap

- **Machine safety:** safety requirements per function, validation plans with simulated fault pre-tests, validation record PDF,
  Dutch documentation pack, ISO 12100 risk assessment, safe distance and interlock checks, e-stop rules, STO and SS1.
  All are calculation aids and not certification.
- **Protection and power:** selectivity map, per-device short-circuit current, rating and breaking-capacity checks, transformer
  models, motor starting, supply terminals.
- **Examples and templates:** spec-built shipped examples (production hall, site cabinet, pump station, water treatment, cranes,
  motor starters and more) with a scorecard gate; templates for overhead crane, pump station and motor control centre.
- **UI restructure:** workspaces, unified project tree, window framework, UI kit with lint, quiet problem markers, Learn
  full-screen, Ctrl+K command search, docked panes that keep 1366x768 usable.
- **Add-on platform:** `.kcaddon` packages with host kinds (example, template, wizard, parts, lesson pack, safety set, machine
  module, PLC library, site template), companions and "Install selected", sandboxed add-on host.

## Learning (four programmes)

Lead (1xx), Tin (2xx), Aluminium (3xx) and Koper (4xx), about 315 lesson folders in `assets/lessons`, written to the single
rulebook `docs/learning/PIPELINE.md` and the plan in `docs/learning/CURRICULUM.md`. Lessons are walked by hand as a diligent
learner; every finding goes in the closing ledger (`handoff/lesson-walk-literal/LEDGER.md`) and closes only after a re-walk on
a build that has the fix. Rule: no lesson rests on a standard we hold no readable copy of. Still open: the last re-walk rounds,
Dutch for every lesson, capstones and self-checks per programme, and the courses listed as "pending" in the lesson plan.

## Add-on kits

| Kit | State |
| --- | --- |
| Crane kit | Wizards, generated crane projects, crane workspace (answer rail, page set, problems strip), maker tables feeding drive design, STO and external fault, per-direction cut-off circuits, external device pages, outlet sizing and additions, project gate, option-matrix gate (nightly). The full port of the original crane configurator continues (see below) |
| MCC and switchgear | Lineup generator and configurator, lineup check, short-circuit compare against two maker references, machine-module descriptors. Lineup documents built; open: Excel round trip, 3D walkthrough, fault simulation |
| PLC kit, Controllers | In the add-ons list; Controllers is unsigned until a signing key is published |
| Factory builder | Merged: core crate `novo-site` (site data model, stand-in machines with the mini-site, site plan page and checks) and machine-module kits for process and pumping, conveyor and packaging, MCC and building boards. Next: the builder UI and the flagship examples (pump station plus fluid packaging, water plus packaging, warehouse plus crane) |

Crane configurator port: plan in `handoff/crane-configurator-port/` on the project mount. Merged: the crane workspace shell (L1),
the project gate and page quality (P), sizing from maker tables (L2a), outlets and additions (L3c), the option-matrix gate and
privacy screen (L8, L9). Open pull request: 3184 (extension as addition, declared outside points). No merged pull request yet for
the cabinet result (L4) and the live preview with parts alternatives (L5); preset configurations (L6) and the project library
search (L7) are later. Everything derived from the original tool passes two privacy screeners before any push.

## Now and next

1. Get the open pull requests through review and keep main green (a red main is fixed before new work lands).
2. Real-hardware pass on Windows by the owner; decide the 0.1.0 tag and publish rc17 or its successor.
3. Crane cabinet result (L4) and live preview (L5); then preset configurations and a project library search.
4. Factory builder UI and flagship examples; MCC lineup documents and Excel round trip.
5. Lessons: finish re-walks, close ledger rows, capstones and self-checks, Dutch.
6. Crane norms: only what is held (EN 12077-2, EN 15011, ISO 10245-5); values from unread standards stay marked estimated.

## Parked or not built

- AI assistant that edits through the command path (WS-23): after the owner's real-key test.
- Dutch for the whole program (decided against for menus; reports and PDF are Dutch-capable).
- Symbol editor and label sticker printing (parked on purpose), multi-user editing and comments, single-line and fluid diagrams.
- Installer auto-update and code signing (needs a signing key).
- EPLAN connectivity and PLC program export: paused by decision.
- Real part data at scale: a data-sheet value may be used as a fact with a source link; unread values stay `estimated`.
- Validated 3D airflow and verified ampacity or ISO 13849-1 tables: need a measured cabinet and licensed standards.
- Smaller items: mouse-drag section plane in 3D, heat arrow hover values, custom symbol folder, read-only open.
- The older list with owners is `plans/parked-and-not-done.md` on the project mount (2026-10-30; some lanes there have since landed).

## Where to look

- `docs/DESIGN.md` and `docs/design/`: how the program is meant to work.
- `docs/TESTER-README.md`, `docs/WINDOWS-CHECK.md`: what testers do and what only a Windows PC can confirm.
- `docs/audit/TEST_REPORT.md`: the tester's rounds.
- `docs/testing/ci-tiers.md`, `docs/testing/selective-gate.md`: what CI and QA evidence mean.
- `handoff/MAIN-HANDOFF.md` and `handoff/<thread>/`: the state of every workstream.
