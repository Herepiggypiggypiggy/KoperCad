<p align="center">
  <img src="assets/branding/lockup.png" alt="KoperCAD by KoperVonk" width="420">
</p>

# KoperCAD

Website and downloads: [kopercad.com](https://kopercad.com)

KoperCAD is open source electrical CAD software, an alternative to EPLAN and AutoCAD Electrical for people who design control cabinets and machines. One project
carries the design from the first schematic to the workshop:

- **Draw** schematics with the keyboard; tags, wire numbers, potentials, cross references, terminal strips,
  cables and parts lists stay in step with the drawing.
- **Lay out the cabinet** on the mounting plate and look at it in 3D, with rails, ducts, doors and walls.
- **Route the wires** through the ducts and get real cut lengths.
- **See the heat and the airflow** before anything is built: heat field, hot spots, fans, vents and streamlines.
- **Simulate live**: watch contactors, timers, lamps and motors behave, and try fault scenarios.
- **Check the design** against selected IEC 60204-1, NFPA 79 and UL 508A rules, with wire sizing, protection
  and selectivity, motor starting, short-circuit levels and transformers.
- **Design safety functions**: a requirements specification per function, performance level estimates, safe
  distance and interlock checks, and a validation plan with simulated fault-injection pre-tests.
- **Hand over**: drawing set, parts list, wire list, terminal and cable plans, and a workshop pack with cut
  list, labels and drilling template.
- **Ask Claude** (with your own API key) to build or edit circuits: it writes the connections and KoperCAD
  places and routes them.
- **Learn inside the program**: lessons that check your work, planted-fault repair exercises and design
  reviews of flawed example projects.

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

## How to install

KoperCAD needs **no administrator rights**, ever. This is deliberate: installing and running it as a
standard Windows user was chosen so that nobody is blocked by a locked-down work PC or by waiting for IT.
Everything lives in your own profile (`%LOCALAPPDATA%`, `%APPDATA%`, Documents, `HKCU`), never in
`Program Files` or `HKLM`. Windows 10 and 11 (64 bit) are supported.

Pick one:

1. **Per-user installer** (easiest, once published on the [Releases](https://github.com/Herepiggypiggypiggy/KoperCad/releases)
   page). Download `KoperCAD-<version>-setup.exe` and double-click it. It installs to
   `%LOCALAPPDATA%\Programs\KoperCAD` without an admin prompt, and installing a newer one updates in place.
2. **Portable zip** (fallback if your company blocks installers). Download `KoperCAD-<version>-portable.zip` from Releases,
   unzip it into a folder you can write to, such as Documents, and double-click `run.cmd`. Nothing is
   installed; settings and recovery files stay in a `data` folder next to it, and deleting the folder
   removes everything.
3. **Latest build** (the newest, unverified build, for testers). Clone the `latest-build` branch once and
   double-click `run.cmd`; it fetches and starts the newest build each time. Git for Windows installs per
   user as well:

   ```
   git clone --branch latest-build --single-branch --depth 1 https://github.com/Herepiggypiggypiggy/KoperCad.git KoperCAD-latest
   ```

   If no window appears (a graphics driver crash), use `run-safe-graphics.cmd` in the same folder.
   Details: [`packaging/latest-build/README.md`](packaging/latest-build/README.md).

The binaries are not code-signed, so Windows SmartScreen warns on first start ("More info", "Run
anyway"). Check a download against `SHA256SUMS` on the Releases page. More in
[`docs/TESTER-README.md`](docs/TESTER-README.md).

## Status

**Pre-release.** The code base is large (about 870,000 lines of Rust in 44 crates, 10,000+ test functions) and
most of the planned areas exist in the program. The latest release candidate is `0.1.0-rc16` (installer, portable
zip and checksums on the Releases page; the number moves); `v0.1.0` has **not** been tagged. The project is not yet a daily
driver for professional work, and we say so in the weaknesses section rather than hide it. A written plan to
get from here to "ready for daily use" exists (finish, consistency and Windows verification, rather than
more engines); it is summarised under "Roadmap".

Checked by automation on every pull request (Linux): `cargo fmt`, `cargo clippy -D warnings` and the tests the
pull request itself adds or changes; review carries the rest. The whole workspace test suite (Linux and Windows)
and a UI scenario harness that drives the real program at 1366x768 and 1920x1080 (scenario files under
`qa/scenarios`) run every night on main, not per pull request.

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
| Checks | Design checks with severity and location, a subset of IEC 60204-1, NFPA 79 and UL 508A rules, wire and cable sizing, per-device short-circuit and earth-fault levels, transformer regulation, inrush and vector groups | Issues panel, Check menu |
| Protection | Protection curves, the Protection map with current and time selectivity (electronic trip units, delay up to Icw), starter coordination from maker pair data | Check menu, Reports > Single-line diagram |
| Functional safety | Safety functions linked to their devices and fail-safe PLC modules, requirements specification per function checked against the design, ISO 13849-1 performance level estimate with wear-out life and test interval, safe distance and interlock checks, safe stop from the drive simulation, response time summed from the parts, validation plan with simulated fault-injection pre-tests, Dutch safety documentation pack (PDF, CSV exchange) | Safety functions, handover export |
| Cabinet | Mounting plate, rails and ducts, "Place all", clash checks, enclosure sizing, door parts, drill rows, busbars, cable entries, multi-section cabinets, duct-routed wire lengths | Cabinet workspace |
| 3D view | Orbit, measure, align, section plane, walls, roof, floor and extra plates, wire runs, device shapes | Cabinet workspace, 3D view |
| Heat and airflow | Heat field in the cabinet (2D and 3D), hot spots, compare, move-and-solve, per-face surface maps (Faces menu with Peel and Section), held colour scale saved in the project | Heat strip in the Cabinet and 3D views, Faces menu |
| EMC | Rule engine: 11 of the 20 planned rules built, findings go to the Issues panel | Check menu |
| Live simulation | Coils, contacts, timers, lamps and motors animate; fault scenarios, including dead or stuck PLC channels; motor starting methods (direct, star-delta with changeover spike, voltage dip on every branch); frequency drive, motor and crane/machine models; custom device behaviour with Cogs (idea and file format by the GitHub user thetooth) | Simulate menu, `Shift+L`, Simulate > Cogs |
| Revisions | Issue a revision, freeze and lock pages, compare two revisions, restore a page or the project | File > Revisions |
| Commissioning | Check list, punch list with photos and signatures, field mode with redlines | Commissioning mode |
| Ask Claude | An assistant that edits the project through the same command path as you (so undo works). It writes the connections; KoperCAD places and routes. It can edit existing pages, build multi-page machines with cross references, PLC pages, terminal strips and cable plans, and lay out the cabinet from the schematic. Needs your own Anthropic API key; nothing is sent unless you use it | Help > Ask Claude |
| Learn | More than 70 lessons that run inside the program and check your work, grouped into tracks and a ladder of programmes (Lead, Tin, Aluminium, Koper). Fault-finding lessons plant a fault in the live circuit; a Design review window opens a flawed example project, takes your findings and grades them. The Lead programme is written first; lessons marked "Early access" run but are not finished | Start screen, Learn, Help |
| Import / scripting | DXF export, DXF as an underlay, STEP import for parts, spreadsheet import, `kopercad-cli`, Python module | File > Import, `kopercad-cli`, `import kopercad` |
| Add-ons | Optional features in `.kcaddon` packages, installed on demand and never bundled with the installer: per user, offline, signed or explicitly trusted, run in a sandbox. The first is the controller add-on (Radio panel for the live view); a crane kit and a PLC and controllers kit are designed | File > Add-ons (Ctrl+K "Add-ons"), `kopercad-cli addons`, [`docs/design/addons.md`](docs/design/addons.md) |

Shipped example projects (motor starter, motor control centre, pump station, PLC cabinet, conveyor
line, bottle filling line, ventilation unit, water treatment plant, a seven-section site plant and more) are
on the start screen under **Open example**, and under **File > New from template** for the crane, pump station and
motor control centre generators. The crane examples (crane cabinet, crane simulation) are in the optional Crane kit add-on: install it from the add-on catalogue (File > Add-ons) and they appear under Templates and examples and in Ctrl+K "Open example".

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

**Using it without building:** the installer (`KoperCAD-<version>-setup.exe`, per user, no admin prompt) or
the portable zip are on the Releases page; check them against `SHA256SUMS`. The binaries are not
code-signed, so Windows SmartScreen warns on first start ("More info", "Run anyway"). An unverified
`experimental` pre-release (main plus open pull requests merged in order) is built when a maintainer starts
the workflow by hand, not on a timer; `scripts/setup-new-pc.ps1` sets up a "KoperCAD (latest)" shortcut that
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

Work in flight as of 2026-12-10. Some of this is merged, some is in open pull requests.

- **Learning programme.** A university-style curriculum written from scratch in four programmes: Lead, Tin,
  Aluminium and Koper ([`docs/learning/CURRICULUM.md`](docs/learning/CURRICULUM.md)), with a lesson
  pipeline that checks claims, drift and screenshots. The first Lead lessons exist.
- **Functional safety.** The safety-circuit library, wiring checks (channels, feedback, reset bypass) and
  simulation with Cogs relays, on top of the merged safety function link and validation.
- **Power design.** Selectivity maps, braking and DC bus, earthing systems, harmonics and metering, on the
  same pattern as the motor-start and short-circuit work already merged.
- **Add-ons.** The add-on manager is merged; crane simulation and PLC features are designed as kit add-ons
  that install on demand ([`docs/design/crane-kit.md`](docs/design/crane-kit.md),
  [`docs/design/plc-kit.md`](docs/design/plc-kit.md)).
- **Example projects.** A pipeline with gates and a scorecard keeps shipped examples honest; larger plants,
  multi-section cabinets and projects with planted defects are being added.
- **Windows verification.** An install test on a real Windows PC and an installer that replaces an earlier
  install; real-GPU frame times and long soak runs are still open.
- **Readiness work.** A shared UI kit and window framework, one project tree for pages and cabinet items,
  and a quieter policy for problem markers.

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
   engine bug in how draft steps refer to new symbols. It costs real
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
11. **Quality process is young.** About 1,500 UI scenarios exist; a few are known to fail on main and
    hundreds of feature-test rows were still untested at the last count.

## Roadmap

The detailed roadmap is [`docs/ROADMAP.md`](docs/ROADMAP.md). Foreseeable direction, in order:

1. **Daily-use readiness:** one UI kit and window framework, one project tree,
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
   tests you added or changed before you push; CI runs those, and the whole suite runs at night on main.
   Put the tests of a fix in a new file of their own (in a `tests/suite/` folder, add its `mod` line in
   alphabetical order), not at the end of a shared `*_fixes.rs` file: two fixes appending there conflict.
6. A feature pull request says **where the user finds it in the program**. Interface text stays minimal;
   estimates carry an "(estimate)" label.
7. **Nothing may need administrator rights**, and nothing from commercial suites or customers (project
   files, part data, catalogues) belongs in the repository. GPL-licensed tools are ideas or separate
   processes only, never linked code; keep dependencies compatible with `MIT OR Apache-2.0`.
8. Bug reports are most useful with Help > Copy problem report, the steps, and the project file if you can
   share it.

How the maintainers work: parallel workstreams, one crate per owner, pull requests merged once a reviewer
has approved the current head and its checks are green. Per-workstream handoff notes are in [`handoff/`](handoff/),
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
| `assets/` | Branding, icons and what's-new entries |
| `addons/` | The controller add-on and trusted publisher keys |
| `examples/` | Shipped example projects |
| `assets/lessons/` | Lesson files, tracks and programmes |
| `packaging/`, `scripts/` | Installer, launchers, build and CI helpers |
| `handoff/` | Per-workstream hand-over files |
| `RELEASE_NOTES.md` | What the current pre-release contains and what it does not |
