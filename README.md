<p align="center">
  <img src="assets/branding/lockup.png" alt="KoperCAD by KoperVonk" width="420">
</p>

# KoperCAD

Website and downloads: [kopercad.com](https://kopercad.com)

KoperCAD is an electrical CAD program for people who design control cabinets and machines. One project
carries the design from the first schematic to the workshop:

- **Draw** schematics with the keyboard; tags, wire numbers, potentials, cross references, terminal strips,
  cables and parts lists stay in step with the drawing.
- **Lay out the cabinet** on the mounting plate and look at it in 3D, with rails, ducts, doors and walls.
- **Route the wires** through the ducts and get real cut lengths.
- **See the heat and the airflow** before anything is built: heat field, hot spots, fans, vents and streamlines.
- **Simulate live**: watch contactors, timers, lamps and motors behave, and try fault scenarios.
- **Check the design** against selected IEC 60204-1, NFPA 79 and UL 508A rules, with wire sizing and protection.
- **Hand over**: drawing set, parts list, wire list, terminal and cable plans, and a workshop pack with cut
  list, labels and drilling template.
- **Ask Claude** (with your own API key) to build or edit circuits: it writes the connections and KoperCAD
  places and routes them.

<p align="center">
  <img src="docs/images/kopercad-cfd-airflow.webp" alt="KoperCAD: airflow through a packed cabinet, seen from low down. Streamlines run from a filter fan at the bottom to a grille at the top right, over a heat cloud with the hot transformer and drives glowing" width="760">
  <br>
  <sub>Airflow and heat in a packed cabinet with a filter fan at the bottom and a grille at the top right:
  streamlines coloured by speed over the heat cloud. Heat and airflow are models, marked "not validated" in the program.</sub>
</p>

## Under the hood

- **Fully local.** One SQLite project file, no account, no cloud service, works offline.
- **Native.** Rust, egui and wgpu. No web technology. Python is a scripting layer on top, never the core.
- **Windows first.** It installs, runs and updates as a standard user. **No administrator rights are ever
  needed**: everything is written under `%LOCALAPPDATA%`, `%APPDATA%`, Documents and `HKCU`. Linux builds and
  tests run in CI; the program itself is developed and checked mainly through automated Linux runs and
  needs more real Windows testing (see "Weaknesses and limits").
- **Open source.** The licence is `MIT OR Apache-2.0` as stated in `Cargo.toml`; the texts are in
  [`LICENSE-MIT`](LICENSE-MIT) and [`LICENSE-APACHE`](LICENSE-APACHE). The copyright holder of record is
  KoperVonk; see the AI statement below. Third-party licences are in
  [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt).
- **Its own design.** It is built around the problems of working in large commercial electrical CAD suites
  (slow workflows, windows and menus that fight you, generated data that cannot be trusted), not as a copy
  of any of them. It does not read or write their project formats today.

> **Name.** The product is KoperCAD and the maker is KoperVonk; it was called NovoElectric before. The
> repository is `kopercad`, but the `novo-*` crate names, the `novoelectric` Python compatibility shim and
> the release asset names keep the old name for now. The program is `kopercad.exe`, the command-line tool
> `kopercad-cli`, the Python module `kopercad`. Project files end in `.kopercad`; older `.novo` files still
> open.

## Status

**Pre-release.** The code base is large (about 795,000 lines of Rust in 43 crates, 9,000+ test functions) and
most of the planned areas exist in the program. The latest release candidate is `0.1.0-rc16` (installer, portable
zip and checksums on the Releases page, rebuilt often, so the number moves); `v0.1.0` has **not** been tagged. The project is not yet a daily
driver for professional work, and we say so in the weaknesses section rather than hide it. A written plan to
get from here to "ready for daily use" exists (finish, consistency and Windows verification, rather than
more engines); it is summarised under "Roadmap".

Verified by automation on every pull request (Linux): `cargo fmt`, `cargo clippy -D warnings`, the whole
workspace test suite, and a UI scenario harness that drives the real program at 1366x768 and 1920x1080
(about 1,300 scenario files under `qa/scenarios`). The Windows job builds and tests on pushes to main and
nightly.

## What exists today, and where to find it

"Where" is the menu or entry point in the program. `Ctrl+K` opens command search and finds every command.

| Area | What it does | Where |
| --- | --- | --- |
| Schematic drawing | IEC 60617 symbols (NFPA set available), IEC 81346 tags (`=plant +location -device`), automatic tags, automatic potentials, interruption points, blocks and macros. `Q` places, `W` wires, `R` rotates, `Ctrl+D` duplicates and continues a pattern, `Tab` cycles connection points | Canvas, tool dock, `Q` palette |
| Two wiring modes | **Corners**: you set corners or drag pin to pin and the router finds the path. **Lines**: you draw straight segments. Wires of different conductors never share length; an overlap is refused with the reason. | `Shift+W`, chip next to Connect |
| Numbering | Wire and potential numbering with schemes, locks and conflict reports | Ctrl+K "numbering" |
| Cross references | Coil/contact references with jumps, contact images | Inspector, Ctrl+K |
| Terminals and cables | Terminal strips with connection screens, cables with cores and shields, proposals placed on strips by kind | Generated Terminal plan and Cable schedule pages, Ctrl+K |
| PLC and I/O | Cards, channels, address tables, I/O lists | Ctrl+K "PLC" |
| Parts | Catalogue you fill by importing maker data (nothing is bundled), assignment with a fit check, bulk edit | Parts window, Assign parts |
| Reports and output | Contents, parts list, device list, wire list, terminal and cable diagrams, I/O list as generated pages; vector PDF with bookmarks and links; Excel and CSV; Dutch for the reports and the assembly checklist | Reports menu, File > Export |
| Workshop output | Cut list, ferrule table, labels, assembly checklist, drilling template and full-size plate | Reports menu, handover export (File > Export) |
| Checks | Design checks with severity and location, a subset of IEC 60204-1, NFPA 79 and UL 508A rules, protection curves and selectivity, wire and cable sizing, functional safety (ISO 13849-1 estimate) | Issues panel, Check menu |
| Cabinet | Mounting plate, rails and ducts, "Place all", clash checks, enclosure sizing, door parts, drill rows, duct-routed wire lengths | Cabinet workspace |
| 3D view | Orbit, measure, align, section plane, walls, roof, floor and extra plates, wire runs, device shapes | Cabinet workspace, 3D view |
| Heat and airflow | Heat field in the cabinet (2D and 3D), hot spots, compare, move-and-solve, per-face surface maps (Faces menu with Peel and Section), held colour scale saved in the project | Heat strip in the Cabinet and 3D views, Faces menu |
| EMC | Rule engine: 11 of the 20 planned rules built, findings go to the Issues panel | Check menu |
| Live simulation | Coils, contacts, timers, lamps and motors animate; motor start estimate; fault scenarios; frequency drive, motor and crane/machine models | Simulate menu, `Shift+L` |
| Revisions | Issue a revision, freeze and lock pages, compare two revisions, restore a page or the project | File > Revisions |
| Commissioning | Check list, punch list with photos and signatures, field mode with redlines | Commissioning mode |
| Ask Claude | An assistant that edits the project through the same command path as you (so undo works). It writes the connections; KoperCAD places and routes. It can edit existing pages, build multi-page machines with cross references, PLC pages, terminal strips and cable plans, and lay out the cabinet from the schematic. Needs your own Anthropic API key; nothing is sent unless you use it | Help > Ask Claude |
| Learn | 33 lessons that run inside the program and check your work (10 finished, the rest marked "Early access") | Start screen, Help |
| Import / scripting | DXF export, DXF as an underlay, STEP import for parts, spreadsheet import, `kopercad-cli`, Python module, add-on packages (`.kcaddon`) | File > Import, `kopercad-cli`, `import kopercad` |

Shipped example projects (motor starter, MCC, crane, pump station, PLC, door and more) are on the start
screen under **Open example**, and under **File > New from template** for the crane, pump station and
motor control centre generators.

More detail: [`RELEASE_NOTES.md`](RELEASE_NOTES.md) (what the beta contains and does not),
[`docs/manual/`](docs/manual/README.md), [`docs/TESTER-README.md`](docs/TESTER-README.md).

## What is exact and what is an estimate

The program labels estimates with "(estimate)" and has a Help page "About the numbers". The same split here:

| Result | Status |
| --- | --- |
| Tags, cross references, wire and terminal lists, bill of materials, schematic connectivity | Exact, derived from the model |
| Wire lengths before routing | Placeholder, shown with `~` |
| Wire lengths after Route all | Geometric from the layout and duct model (devices are footprints, a 50 mm service loop per end, slot positions are a pitch you state, not maker data) |
| Cable ampacity, derating, voltage drop, wire sizing from load current | Planning values; the tables are not verified against the standards |
| Heat, airflow, device temperatures | A physical model with a stated accuracy ([`docs/thermal-validation.md`](docs/thermal-validation.md)); the 3D airflow result is marked "not validated" |
| PFHd and performance level | Closed-form estimate, "model, not exact". Not a replacement for SISTEMA; the ISO 13849 Table K.1 lookup is not sourced |
| Motor start current, motor current from kW | Estimate (400 V default) |
| Standards checks | A subset of the rules, not a certification |
| EMC rules | Analytic estimates, 9 of 20 rules not built |
| Weights and prices | Only from part data that has them |

## Build and run

You need a recent stable Rust toolchain (`rust-toolchain.toml` pins it) and, on Linux, the usual GUI
libraries for egui and wgpu.

```
cargo build                      # debug build
cargo run -p novo-app            # launch the app
cargo fmt --all
scripts/fmt.sh                   # rustfmt on every .rs file (cargo fmt misses the files in app/modules.rs)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The workspace is large. Use one shared `CARGO_TARGET_DIR`, test only the crates you changed while
iterating, and run `scripts/free-disk.sh` when disk runs low.

**Using it without building:** the installer (`KoperCAD-0.1.0-setup.exe`, per user, no admin prompt) or
the portable zip are on the Releases page; check them against `SHA256SUMS`. The binaries are not
code-signed, so Windows SmartScreen warns on first start ("More info", "Run anyway"). An `experimental`
pre-release is rebuilt when someone starts the build by hand (main plus all open
pull requests merged in order); `scripts/setup-new-pc.ps1` sets up a "KoperCAD (latest)" shortcut that
follows it. Building on your own PC: [`docs/LOCAL-BUILDS.md`](docs/LOCAL-BUILDS.md).

## Architecture

The rules that shape everything (full page: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)):

- `novo-core` holds the data model and is the single source of truth. Other crates read it through queries
  and change it only through commands, so **undo, scripts, imports and AI edits share one path**.
- Engines are pure crates with no UI dependencies and are tested without a window. The shell (`novo-app`)
  stays thin over them. An engine without a place in the UI is not done.
- Python (`novo-py`) and the CLI (`novo-cli`) are integration layers. `unsafe` is denied workspace-wide.
- Units: millimetres for geometry, SI for electrical values. Symbols follow IEC 60617 first.

| Layer | Crates |
| --- | --- |
| Shells | `novo-app` (the program), `novo-cli`, `novo-py`, `novo-ai` |
| Outputs and interchange | `novo-pdf`, `novo-interop` (DXF, STEP, spreadsheets), `novo-revisions`, `novo-commissioning` |
| Results and checks | `novo-reports`, `novo-checks`, `novo-view3d`, `novo-scene3d`, `novo-heatview` |
| Domain engines | `novo-editor`, `novo-wiring`, `novo-plc`, `novo-sim`, `novo-emc`, `novo-cfd`, `novo-thermal`, `novo-routing`, `novo-cables`, `novo-terminals`, `novo-xref`, `novo-numbering`, `novo-parts`, `novo-workflow`, `novo-learn`, `novo-machine`, `novo-layout` |
| Foundation | `novo-core`, `novo-symbols` (IEC 60617), `novo-storage` (SQLite, autosave, migrations), `novo-canvas`, `novo-drive`, `novo-controller`, `novo-addons`, `novo-flags`, `novo-safety`, `novo-theme`, `novo-util` |
| Test support, examples | `novo-tests` (cross-crate tests, the Gate 1 fixture), `novo-examples` |

Each crate's owner and one-line purpose are in [`CLAUDE.md`](CLAUDE.md). The design of the interface is in
[`docs/DESIGN.md`](docs/DESIGN.md) and [`docs/design/`](docs/design/); the documentation index is
[`docs/README.md`](docs/README.md).

## In progress now

Work in flight as of 2026-12-04. Some of this is merged, some is in open pull requests.

- **App crate restructure.** `novo-app` is about a third of the code and grew as one big `NovoApp` struct.
  It is being split into per-area folders (`app/parts/`, `app/bench/`, `app/pdf/`, ...), the state is being
  grouped into sub-structs, and shared pieces move into their own crates (`novo-wiring`, `novo-scene3d`,
  `novo-util`). No behaviour change; the aim is faster builds and code a new contributor can find their way in.
- **Claude integration.** The root cause of poor assistant builds was that the model drew blind. The fix
  adopted: Claude writes connections only (`build_circuit`), KoperCAD places and routes; a `view_page`
  picture tool, a program-computed score and a benchmark harness exist. Multi-page builds and page editing
  are merged. Open: a batch edit tool and a higher request limit, automatic wire numbering and design-check
  feedback after edits, a fix for "no symbol with id" when applying a change set, and prompt rules for exact
  names and page counts.
- **Cabinet wiring from the schematic.** Routing through ducts with wires leaving terminals across the
  device edge, incoming supply terminals and supply cable on the motor-starter example, **real phase
  potentials** (L1, L2, L3, N, PE, DC+, 0 V declared at the source: drives, supplies, transformers, PLC
  outputs) instead of guesses from pin names, wire sizing from real load current, and the cabinet wire
  drawing with lanes, potential colours, widths and hover in 2D and 3D. These are open pull requests.
- **3D heat view with all enclosure faces.** Surface maps for the walls, door, roof, floor and now the rear
  wall behind the plate, Peel and Section to look inside from any side, a colour scale held in the project.
- **Fixes for high-DPI grid dots and for circuits placed from a macro landing off the grid.**
- **Readiness work.** A shared UI kit and window framework so that windows, controls and menus behave the
  same everywhere, one project tree for pages and cabinet items, and a quieter policy for problem markers.

## Weaknesses and limits

Plainly, in rough order of importance:

1. **Not yet proven in daily use.** Nobody has done a complete real job in it on a Windows PC with a real
   GPU from start to finish. Windows hands-on checks (no-GPU and remote desktop machines, DPI scaling,
   first-run behaviour, installer upgrade and uninstall) are not finished. The binaries are unsigned.
2. **Finish, not features.** An internal critical audit and a readiness plan found inconsistent windows
   (floating and docked behave differently), two navigation models that never meet (the page manager and
   the Cabinet), amber used for several meanings, tiny symbols at fit zoom, menu entries enabled with
   nothing to act on, and several overlapping help and onboarding entries. These are being fixed on a plan,
   not yet fixed.
3. **No professional-suite interoperability yet.** EPLAN project import/export and PLC program export were
   started and are paused. DXF export and import (as an underlay), STEP import and spreadsheet import work.
   STEP import approximates some curved surfaces.
4. **Standards coverage is a subset.** IEC 60204-1, NFPA 79 and UL 508A checks are selected rules, not a
   certification. Ampacity and derating tables are planning values. Functional-safety figures are estimates.
5. **Heat and airflow are models.** Accuracy is stated in [`docs/thermal-validation.md`](docs/thermal-validation.md),
   but the three-dimensional airflow result is not validated against measurement. Do not size equipment from
   it without your own margin.
6. **Ask Claude creates less reliably than it edits.** In the most recent real-model benchmark (28 prompts,
   model `claude-opus-5-5`, 2026-12-04): 20 of 28 passed and the mean program score of the 22 scored
   prompts was 91.9 out of 100. Edits are strong (14 of 16 passed); whole-circuit creation is weak (6 of 12).
   Failures were mostly the step limit on large builds, not running the checks after the last edit, and one
   engine bug in how draft steps refer to new symbols (a fix is in an open pull request). It costs real
   money per prompt on your own key. It is a single run per prompt, so expect about one prompt of noise.
7. **Parts library is empty by design.** It holds only what you import. No maker catalogues or other vendors'
   data are bundled; wire routing treats parts without terminal data as footprints.
8. **Windows only in practice.** The program is supported on Windows 10 and 11 (64 bit). The dark theme is
   the supported one. Report language is English, with Dutch covering the reports and the assembly checklist
   but not the whole program.
9. **Scale.** Very large projects (about 1,500 symbols and wires or more) run the design check in the
   background, so issue counts can trail an edit by a moment. Wire routing on large plates tries only the
   nearest ducts and rail channels, so lengths can differ slightly from an exhaustive search.
10. **Not built.** Symbol editor, label printer drivers (label CSV and PDF exist), several people editing at
    once, automatic updates, nine of the twenty EMC rules, a verified ISO 13849 table, a custom symbol folder, and automatic jumper numbering choices.
11. **Quality process is young.** About 1,300 UI scenarios exist and a few are known to fail on main;
    hundreds of feature-test rows were still untested at the last count.

## Roadmap

The detailed roadmap is [`docs/ROADMAP.md`](docs/ROADMAP.md). Foreseeable direction, in order:

1. **Daily-use readiness** (planned about 12 weeks): one UI kit and window framework, one project tree,
   simulation panels with a common contract (heat and airflow in one place), a quiet problem-marker policy,
   Windows verification on real machines, onboarding. Then a tagged `v0.1.0`.
2. **Release hardening:** code signing, installer auto-update, a real signing key for add-ons.
3. **Cabinet wiring finished:** wire colours and sizes from potentials and current everywhere, cable entry
   and supply handled in every shipped example, a smarter circuit layout for assistant builds (aligned pins,
   rungs between rails).
4. **Assistant:** batch tools and templates for common circuits (DOL, reversing, star-delta), higher
   reliability for whole-machine creation, a re-run of the benchmark after each change.
5. **Validation:** verified ampacity and ISO 13849 tables, a validated 3D airflow result, the remaining EMC rules.
6. **Interoperability:** EPLAN connectivity and PLC program export after the pause, more import formats.
7. **Wider reach:** Dutch for the whole program, single-line and fluid diagrams, multi-user editing, a symbol editor.

## Contributing

Contributions are welcome, and the project is young enough that early contributors shape it. Please:

1. **Open an issue first** for anything larger than a fix, so we can say which crate and design page it
   touches. Crate ownership is in [`CLAUDE.md`](CLAUDE.md).
2. Read [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) ("Where to add a feature") and
   [`docs/DESIGN.md`](docs/DESIGN.md). The shell stays thin; logic goes in a pure engine crate with tests.
3. Changes to the data model (`novo-core`) are discussed in an issue, not sent as a surprise pull request.
   The crate list is fixed; a new crate is agreed in advance.
4. Edits go through commands so undo, scripts and the assistant keep working. No `unsafe` code.
5. Run `cargo fmt --all`, `scripts/fmt.sh`, `cargo clippy --workspace --all-targets -- -D warnings` and the
   tests of the crates you changed before you push; CI runs the whole suite on Linux.
6. A feature pull request says **where the user finds it in the program**. Interface text stays minimal;
   estimates carry an "(estimate)" label.
7. **Nothing may need administrator rights**, and nothing from commercial suites or customers (project
   files, part data, catalogues) belongs in the repository. GPL-licensed tools are ideas or separate
   processes only, never linked code; keep dependencies compatible with `MIT OR Apache-2.0`.
8. Bug reports are most useful with Help > Copy problem report, the steps, and the project file if you can
   share it.

How the maintainers work: parallel workstreams, one crate per owner, pull requests merged once a reviewer
has approved the current head and CI is green. Per-workstream handoff notes are in [`handoff/`](handoff/),
and the project-wide one is [`handoff/MAIN-HANDOFF.md`](handoff/MAIN-HANDOFF.md).

## AI statement

Large sections of this program were written with AI assistance. That assistance was trained on the work of
many gifted engineers, who wrote careful, highly optimised code by hand and moved the fields of engineering
and modelling forward. Because of how AI-assisted development works, those foundations cannot be traced to
individuals, so they cannot be credited or rewarded as they deserve.

In recognition of that, the developer has chosen not to accept monetisation of this program, such as
donations or advertising. For the time being the program remains authorless: the true authors of its
foundations are unknown. The copyright holder cannot fairly claim the program as their own work, 
cannot monetise it, and may never prevent engineers, artists and other tinkerers from using it.

This is an opinion of the holder, not an extra condition on you. The licence stays `MIT OR Apache-2.0`:
you may use, change and distribute the program freely, and commercial application of your designs is permitted. 

## Repository map

| Path | What |
| --- | --- |
| `crates/novo-*` | The Rust workspace |
| `docs/` | Index in `docs/README.md`: design, manual, models and their validation |
| `docs/DESIGN.md`, `docs/design/` | How the program is meant to work, per feature |
| `qa/scenarios/` | UI scenarios the test harness drives in the real program |
| `assets/` | Branding and lessons |
| `addons/` | Controller add-ons and trusted keys |
| `packaging/`, `scripts/` | Installer, launchers, build and CI helpers |
| `handoff/` | Per-workstream hand-over files |
| `RELEASE_NOTES.md` | What the current pre-release contains and what it does not |
