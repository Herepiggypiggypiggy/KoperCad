# KoperCAD

Product KoperCAD, maker KoperVonk (formerly NovoElectric; the `novo-*` crates, the `novoelectric` Python
module and the release asset name keep the old name, see README; the repository is `kopercad`).

A lightweight, local-first electrical CAD program (schematics, terminal and
cable connection screens, cross references, cabinet layout, simulation).
Native Rust, no web technology. Python is the scripting and integration layer
(WS-28), never the core.

Roadmap: https://claude.ai/code/artifact/8ff48512-c76a-4566-8937-166b4b128d2e
(summary in `docs/ROADMAP.md`).

## Build and check

```
cargo build                      # debug build
cargo run -p novo-app            # launch the app
cargo fmt --all
scripts/fmt.sh                   # rustfmt on every .rs file (cargo fmt misses the files in app/modules.rs)
scripts/walks.sh --check         # every generated lesson walk is current; without --check it rewrites them
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace   # nightly job's set; for a pull request run only its own tests (below)
```

Cloud sessions have a fixed disk allowance. Before a large build, and whenever a
write fails with "no space left", run `scripts/free-disk.sh` (`--deep` removes `target/`). Use one
shared `CARGO_TARGET_DIR` per session and test only the crates you changed while iterating.

Testing is minimal by the owner's decision of 2026-12-31 (`docs/testing/ci-tiers.md`): a pull request builds and lints
(clippy, warnings are errors) and runs only the tests it adds or changes, locally and on GitHub
(`scripts/ci/own-tests.py BASE HEAD` lists them); review carries the rest. Nothing runs after a merge; the nightly run
on main runs everything, and a red night opens an issue. Don't run the whole workspace for a pull request.
Add the label `full-ci` only when the owner or coordinator asks for the full set on a branch.

## What a pull request shows as QA evidence

CI green on the exact head, plus the pull request's own new and changed scenarios (`qa/scenarios`) at 1366x768 and
1920x1080, plus golden outputs only when the pull request changes outputs. No clean-main run and no comparison.
Build the folder with one command, on the pushed head: `scripts/qa-evidence-build.sh <PR number>` (it writes
`/mnt/project-files/qa/pr<N>-<sha8>/` and checks it with `scripts/qa-evidence-check.sh`). The full QA gate runs every
night on main (and by hand: Actions > Restructure gate > Run workflow); a red night opens an issue with the failing
scenarios and the pull requests merged since the last green night. Details: `docs/testing/selective-gate.md`.

## How parallel work is organised

Work is split into workstreams (WS-xx), each run by its own Claude thread.

The crate list below is fixed and already registered in `[workspace.dependencies]`;
pull requests never edit it or those lines (that used to make every new-crate PR
conflict with every other). A crate that is not on the list is added by the
coordinator in its own small PR first.

| Crate | Owner | Purpose |
| --- | --- | --- |
| `novo-core` | WS-02 | Data model: the single source of truth |
| `novo-canvas` | WS-03 | GPU canvas: pan, zoom, snap, hit testing, selection, marks, page frame |
| `novo-storage` | WS-04 | SQLite project file, autosave, migrations |
| `novo-symbols` | WS-05 | IEC 60617 symbols, connection points, behavior slots |
| `novo-editor` | WS-06 | Schematic editor: tools, auto tags, wiring, potentials |
| `novo-parts` | WS-07 | Part catalog, part assignment, property sheet model, bulk edit |
| `novo-workflow` | WS-08 | Keyboard workflow: keymap, commands, palette search, R/X orientation, smart duplicate |
| `novo-pdf` | WS-09 | Vector PDF export: pages, title block, bookmarks, links |
| `novo-xref` | WS-10 | Cross references: contact images, jumps, linking |
| `novo-terminals` | WS-11 | Terminal strips, same-name join rule, terminal connection screens |
| `novo-cables` | WS-12 | Cables: proposals at location boundaries, cores, shields, cable screens |
| `novo-reports` | WS-13 | Generated pages and reports: BOM, device list, wire list, contents, Excel |
| `novo-checks` | WS-14 | Design checks: problems with severity and location |
| `novo-layout` | WS-15 | Cabinet layout (Phase 3) |
| `novo-routing` | WS-16 | Wire routing through ducts (Phase 3) |
| `novo-plc` | WS-17 | PLC and I/O (Phase 3) |
| `novo-revisions` | WS-18 | Revisions and visual diff (Phase 3) |
| `novo-sim` | WS-19 | Simulation engine (Phase 4) |
| `novo-ai` | WS-23 | AI assistant (Phase 5) |
| `novo-interop` | WS-24 | Import and export: DXF, EPLAN parts, Excel round trip (Phase 5) |
| `novo-cli` | WS-28 | `kopercad-cli` command-line tool |
| `novo-py` | WS-28 | Python bindings (PyO3) |
| `novo-theme` | Layout and branding | Dark theme, design tokens, icons, logo (`assets/branding`) |
| `novo-view3d` | WS-29 | 3D cabinet view: renderer, camera, picking, culling (design `docs/design/3d-view.md`) |
| `novo-scene3d` | WS-29 | 3D scene model: scene, meshes, device shapes, palette and the project-to-scene builder; novo-view3d re-exports it (pure, no GPU) |
| `novo-commissioning` | Commissioning | Commissioning mode: checks, progress and punch list (pure engine; design PR #399) |
| `novo-learn` | Learning | Learning modules engine: lessons, steps, checks, progress (design `docs/design/learning-modules.md`) |
| `novo-heatview` | Thermal visuals | Heat field engine: contours, hot spots, streamlines, compare, synthetic field (pure, no UI deps) |
| `novo-thermal` | Thermal simulation | Physical heat and airflow simulation engine (pure, depends on novo-layout) |
| `novo-cfd` | Thermal CFD | Three-dimensional finite-volume flow and heat solver for enclosures: result contract, solver trait, flow core (pure, depends on novo-layout and novo-thermal; design `docs/design/thermal-cfd.md`) |
| `novo-safety` | Functional safety | ISO 13849-1 performance level, PFHd and subsystem combination, a calculation aid and not a certification (pure, no internal dependencies; `docs/functional-safety.md`) |
| `novo-numbering` | Wire numbering | Wire and potential numbering: schemes, stable fill, renumber, locks, conflicts (design `docs/design/wire-numbering.md`) |
| `novo-emc` | EMC rule engine | EMC classification, geometric indices, analytic estimates and the EMC-01..20 rules (eleven built, the rest listed as not built); findings go to `novo-checks` (plan `docs/EMC.md`, pure, depends on novo-core, novo-routing, novo-layout) |
| `novo-flags` | Problem triangles | Problem triangles: flags with severity and location (pure, empty crate; design `docs/design/problem-triangles.md`) |
| `novo-drive` | Drive and motor | Frequency drive, motor at frequency, mechanics, holding brake (pure, averaged model; plan `docs/design/drive-crane-simulation.md`) |
| `novo-machine` | Machine and crane | Crane kinematics, schematic bindings, fixed-step co-simulation loop (pure, depends on novo-drive) |
| `novo-controller` | Controller | Virtual operator controller for the live view: controls, signals, interlocks from plain-data profiles (pure) |
| `novo-addons` | Add-ons | Add-on manager core: `.kcaddon` packages, per-user install registry, compatibility, permissions, sandboxed add-on host (pure; plan `plans/controller-live-view.md` section 5b) |
| `novo-util` | Shared helpers | Small helpers that several crates used to copy: slugs, CSV fields, trimmed number formatting and three-vector math (pure, no dependencies; restructure lane 3) |
| `novo-wiring` | Restructure lane 2 follow-up | Wiring editor core: routes, overlap, naming, catalog, potentials and the edits, headless (pure move out of `novo-editor`, which re-exports it) |
| `novo-tree` | Project tree | The unified project tree: locations, function groups, pages and cabinet items, filters, breadcrumb and landing (pure, depends on novo-core and novo-layout; handoff `project-tree`) |
| `novo-site` | Factory builder | Site core: machine module interface schema, port matcher, site world (pure, headless, no internal dependencies at first; plan `handoff/kits/factory-builder-plan.md`) |
| `novo-tests` | Tester | Cross-crate tests and the Gate 1 fixture |
| `novo-examples` | Restructure lane 2, example pipeline P2 | Shipped example projects and templates (headless builders in `gallery`), page filing, and the example gate runner and scorecard (`gates`); engine crates only, never the app or a UI crate (internal, not user-visible) |
| `novo-app` | WS-01 | Application shell, wiring crates together |

Rules:

- One branch and one pull request per workstream (`ws-02-data-model`,
  `ws-03-canvas`, ...). Keep pull requests focused on your own crate.
- Only the WS-02 thread changes the public API of `novo-core`. Other threads
  that need a model change describe it in their pull request or ask WS-02.
- Other crates read the model through queries and change it only through
  commands (undo/redo, scripts and AI edits share that path).
- New crates are added under `crates/` and picked up by the workspace glob;
  shared dependencies go in `[workspace.dependencies]`.
- `unsafe` is denied workspace-wide; justify any exception in the pull request.
- The integration lead thread merges pull requests once the main reviewer says
  READY on the current head (the review gate), and the build, the lint and the pull request's own tests are green. Don't ask the owner to review or
  merge.
- Once a pull request is marked READY, don't push to it again. Follow-up work
  goes in a new pull request from main. After every push, message the reviewer
  with the new head SHA. The thread roster with session ids is in
  `/mnt/project-files/coordination/threads.md`.
- Every thread keeps `handoff/<thread>/ROADMAP.md`, `HANDOFF.md` and
  `PROGRESS.md` current (convention in `handoff/README.md`; the project-wide
  handoff is `handoff/MAIN-HANDOFF.md`). The copy in this repository is what
  cloud sessions without the project mount read, so commit your updates here
  too.
- Until `docs/DESIGN.md` is merged, build engines and commands and keep UI code
  thin.

## Experimental builds

When started by hand (Actions > Experimental build > Run workflow; there is no schedule), the
`experimental` pre-release is rebuilt: main plus all open
pull requests merged in PR order (conflicting or non-compiling PRs are skipped).
It is not rebuilt per push, to stay inside the free Actions minutes. CI runs
Linux on every PR and main push; Windows only nightly and on `full-ci` (see the tiers above). The
owner's desktop shortcut runs `scripts/run-latest.ps1`, which always starts
the newest of these builds. Keep main and open PRs buildable on Windows.

## No admin rights, ever

Everything must install, run, update and be scripted by a standard Windows
user without admin rights. That covers the app, its installer
(`PrivilegesRequired=lowest`, per-user install), launchers, the Python layer
(WS-28) and any helper tool. Write only under the user's profile
(`%LOCALAPPDATA%`, `%APPDATA%`, Documents) and `HKCU`; never `Program Files`,
`HKLM`, services, drivers or system-wide installs, and never require a tool
that needs elevation to install.

## Conventions

- Device tags follow IEC 81346: `=plant +location -device`.
- Symbols follow IEC 60617 first; NFPA comes later as a standards pack.
- Units: millimetres for geometry, SI units for electrical values.
