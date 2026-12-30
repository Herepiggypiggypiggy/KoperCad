//! The command line: every subcommand and flag, as `clap` definitions. The help text of
//! `kopercad-cli` is these doc comments, so they are user-visible text.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::{addons, audit, eplan, macros, parts, qa, testuser, userdata};

#[derive(Debug, Parser)]
#[command(
    name = "kopercad-cli",
    version,
    about = "KoperCAD command-line tool: inspect, check and export project files",
    long_about = "KoperCAD command-line tool: inspect, check and export project files.\n\n\
                  Project files are only read, never changed (`import sheet --output` writes a new one).\n\
                  Exit codes: 0 done, 1 check found problems, 2 bad command line, \
                  3 project not readable, 4 output not writable, 5 not available in this build.\n\
                  An export is never written over a project file."
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Cmd,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Cmd {
    /// Add-ons: list, inspect, install, turn on and off, remove, roll back, and pack a folder
    /// into a `.kcaddon`.
    #[command(subcommand)]
    Addons(addons::Addons),
    /// Audit a project or a symbol folder for a script or CI: sheet links with
    /// no partner, symbol file lint, nets, search. Exit 0 clean, 1 findings.
    #[command(subcommand)]
    Audit(audit::Audit),
    /// The macro library: list, export, import, install the starter set.
    #[command(subcommand)]
    Macros(macros::Macros),
    /// The parts catalog: import every downloaded catalog file in one folder.
    #[command(subcommand)]
    Parts(parts::Parts),
    /// The user-run "Export from EPLAN" helper: write the script, check an
    /// export.
    #[command(subcommand)]
    Eplan(eplan::Eplan),
    /// Remove KoperCAD's own settings, caches, logs and add-ons for this user, as the
    /// uninstaller does when asked. Project files, recovery copies, unsaved projects, signing
    /// keys and every file KoperCAD did not make are kept.
    RemoveUserData(userdata::Options),
    /// An MCP server that lets an AI assistant use the real KoperCAD window
    /// (screenshots, mouse, keyboard) as a first-time user. See
    /// docs/testing/visual-test-user.md.
    TestUser(testuser::TestUser),
    /// The test and screenshot suite: run scenario files against the real
    /// app, save screenshots, write an audit report. See docs/testing/qa-suite.md.
    #[command(subcommand)]
    Qa(qa::Qa),
    /// Run the Ask Claude evaluation scenarios (scripted model by default; add
    /// `--real` to use your own API key). See docs/CLAUDE-ASSISTANT-TEST.md.
    #[command(name = "ask-claude-eval", disable_help_flag = true)]
    AskClaudeEval {
        /// Options: --real, --only ID, --list, --model ID, --effort LEVEL,
        /// --budget USD, --out DIR, --verbose, --replay.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        options: Vec<String>,
    },
    /// Write the user manual (HTML, works offline) to a folder. The same pages
    /// open from Help > User manual in the program.
    Manual {
        /// The folder to write into (created if needed).
        dir: PathBuf,
        /// A folder of screenshots (`<name>.png`) to include; the pages name
        /// the ones they want. Without it pages show a caption instead.
        #[arg(long, value_name = "DIR")]
        images: Option<PathBuf>,
    },
    /// Show a summary of a project file.
    Info {
        file: PathBuf,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Compare two project files: what matches and where they differ (devices,
    /// terminals, cables, parts, pages, drawn symbols, nets). Exit 1 when they
    /// differ, so a script can check that an export read back equals the
    /// original.
    Compare {
        /// The project as it was.
        before: PathBuf,
        /// The project to compare with it.
        after: PathBuf,
    },
    /// Read the project with a query (a read-only SQL subset over the tables
    /// pages, devices, terminals, wires, cables, cores, parts), or run a
    /// report saved in the project. Exits with 2 when the query is wrong.
    Query {
        file: PathBuf,
        /// The query, e.g. "SELECT tag FROM devices WHERE order_number IS NULL".
        sql: Option<String>,
        /// Run the saved report with this name instead of a query.
        #[arg(long, value_name = "NAME", conflicts_with = "sql")]
        preset: Option<String>,
        /// List the saved reports of the project.
        #[arg(long, conflicts_with_all = ["sql", "preset"])]
        presets: bool,
        /// List the tables and their columns.
        #[arg(long, conflicts_with_all = ["sql", "preset", "presets"])]
        tables: bool,
        /// Write `.csv` or `.xlsx` (by the extension) instead of printing.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Print JSON instead of a text table.
        #[arg(long)]
        json: bool,
        /// CSV field separator; `;` suits Excel in locales with a decimal comma.
        #[arg(long, default_value_t = ',')]
        delimiter: char,
    },
    /// Export a project.
    #[command(subcommand)]
    Export(Export),
    /// Revisions: list them, or compare two states of the project.
    #[command(subcommand)]
    Revisions(Revisions),
    /// Bring edited data back into a project.
    #[command(subcommand)]
    Import(Import),
    /// Convert a DWG to DXF with the free converter on this computer
    /// (LibreDWG's dwg2dxf or the ODA File Converter), ready for the DXF
    /// import. KoperCAD never bundles either one.
    ConvertDwg {
        /// The DWG file.
        file: PathBuf,
        /// Output `.dxf` file.
        #[arg(short, long)]
        output: PathBuf,
        /// The converter program, when it is not found by itself.
        #[arg(long, value_name = "PROGRAM")]
        converter: Option<PathBuf>,
    },
    /// The commissioning report: progress per cabinet and page, every
    /// check, the punch list and a sign-off block. `.pdf`, `.csv` or
    /// `.xlsx` by the output's extension; CSV on standard output when left
    /// out.
    CommissioningReport {
        file: PathBuf,
        /// Output file.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// CSV field separator; `;` suits Excel in locales with a decimal
        /// comma.
        #[arg(long, default_value_t = ',')]
        delimiter: char,
        /// Language of titles and headers (`en`, `nl`); the project's
        /// report language when left out.
        #[arg(long, value_name = "CODE")]
        language: Option<String>,
    },
    /// Run the design checks; exits with 1 when there are errors or
    /// warnings (infos such as missing parts do not count).
    Check {
        file: PathBuf,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// The shipped examples and templates: build one, measure it against the quality gates, count
    /// what it holds, print the scorecard (docs/examples/PIPELINE.md).
    #[command(subcommand)]
    Example(Example),
    /// The lessons: list them, measure them, keep the scorecard from getting worse, start a new
    /// one, retire a bad one (docs/learning/PIPELINE.md).
    #[command(subcommand)]
    Lesson(Lesson),
    /// Judge the circuits of a supply described in a JSON file: cable
    /// rating, voltage drop, breaking capacity, short-circuit withstand,
    /// disconnection and protective conductor, each Pass, Fail or Unknown.
    /// Exits with 1 when a circuit fails (unknown does not fail).
    /// A single-phase circuit off a three-phase feeder (voltage about 1/sqrt(3)
    /// of it) is taken from a phase, no transformer between, and carries the
    /// feeder's drop; give it another voltage to stop that.
    Calc {
        /// The supply and circuits as JSON (see the novo-checks `calc::spec`
        /// documentation).
        file: PathBuf,
        /// Cable tables from your licensed copy of IEC 60364-5-52 (CSV).
        #[arg(long)]
        tables: Option<PathBuf>,
        /// Maker selectivity and back-up tables (CSV).
        #[arg(long)]
        pairs: Option<PathBuf>,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum Example {
    /// List the example and template ids.
    List,
    /// Write the skeleton of a new example spec to `<dir>/<id>/` (never over an existing folder).
    New {
        /// Lowercase id of the example (`pump-station`).
        id: String,
        /// Where the spec folders live.
        #[arg(long, default_value = "examples")]
        dir: PathBuf,
    },
    /// Build one example and save it as a project file. `id` is a registry id, or a spec folder
    /// (`examples/roller-door`): the spec is checked first and its problems listed (exit 1).
    Build {
        id: String,
        /// Output `.kopercad` file.
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Measure one example against every gate. Exits with 1 when a gate is not done, unless
    /// `--report` is given (report mode never fails).
    Verify {
        id: String,
        #[command(flatten)]
        opts: ExampleOptions,
    },
    /// What one example holds per component group.
    Inventory {
        id: String,
        #[command(flatten)]
        opts: ExampleOptions,
    },
    /// Rewrite `examples/<id>/golden/` from the current build. Only in a pull request that is
    /// meant to change the example's output.
    UpdateGolden {
        id: String,
        #[command(flatten)]
        opts: ExampleOptions,
    },
    /// Write a registered example (built by hand-written code) as spec files in `<dir>/<id>/`,
    /// to edit as data from then on. What the spec cannot hold is listed on stderr. Never over an
    /// existing folder.
    Export {
        id: String,
        /// The folder the spec folder goes into.
        #[arg(long, default_value = "examples")]
        dir: std::path::PathBuf,
    },
    /// Print the QA scenario for an example (open, first page, cabinet, 3D, live view; layout
    /// checked at each stop). Save it as `qa/scenarios/<number>-gallery-<id>.qa`.
    Scenario {
        id: String,
        /// The scenario number; it must be unique among `qa/scenarios`.
        #[arg(long)]
        number: u32,
    },
    /// The design-review defect project of an example (motor-starter, pump-station, conveyor-line,
    /// ventilation-unit): build the flawed project with `--output`, or score a findings file with `--grade`. With neither, list
    /// how many defects of each kind are planted (not which). The clean example is not changed.
    Defects {
        /// An example id that has a defect project.
        id: String,
        /// Write the flawed project here (never over an existing file).
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// A findings file (`[[finding]]` with `subject`, optional `kind` and `text`) to score:
        /// found, missed and false. Exits with 1 unless every defect is found and nothing is false.
        #[arg(long)]
        grade: Option<PathBuf>,
        /// With `--grade`: name what the missed defects were. Spoils the review; off by default.
        #[arg(long)]
        reveal: bool,
    },
    /// Compare the scorecard with `examples/baseline.txt`: exits with 1 when any gate or component
    /// group is worse than recorded. With `--update` it records the current state instead.
    Baseline {
        #[command(flatten)]
        opts: ExampleOptions,
        /// Rewrite the baseline from the current scorecard (only when cells got better or an
        /// example was added or removed on purpose).
        #[arg(long)]
        update: bool,
    },
    /// Every example and template against every gate and group, as Markdown (or JSON).
    Scorecard {
        #[command(flatten)]
        opts: ExampleOptions,
        /// Write to this file instead of standard output.
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum Lesson {
    /// List the lessons with status, steps and grade.
    List {
        /// The lessons folder.
        #[arg(long, default_value = "assets/lessons")]
        dir: PathBuf,
    },
    /// Every lesson against every quality column, as Markdown.
    Scorecard {
        #[arg(long, default_value = "assets/lessons")]
        dir: PathBuf,
        /// Write to this file instead of standard output.
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// The rewrite queue: lessons worst first, with the columns to fix.
    Queue {
        #[arg(long, default_value = "assets/lessons")]
        dir: PathBuf,
    },
    /// Compare with `baseline.txt`; exits with 1 when a lesson got worse. `--update` records
    /// the better state.
    Baseline {
        #[arg(long, default_value = "assets/lessons")]
        dir: PathBuf,
        #[arg(long)]
        update: bool,
    },
    /// The full lesson lint (parse, reading order, and every command, anchor and signal a step
    /// names) against the registry the app exported to `<dir>/registry.json`. Exits with 1 on
    /// an error. Refresh the registry with
    /// `UPDATE_LESSON_REGISTRY=1 cargo test -p novo-app the_lesson_registry_file_is_current`.
    Lint {
        #[arg(long, default_value = "assets/lessons")]
        dir: PathBuf,
        /// The registry file; default `<dir>/registry.json`.
        #[arg(long)]
        registry: Option<PathBuf>,
        /// Also print the warnings.
        #[arg(long)]
        warnings: bool,
    },
    /// The quality checks a literal learner would notice (rings, hold wording, feed names, ticks,
    /// done card; docs/learning/PIPELINE.md). Lists every finding, then those the ratchet file
    /// `<dir>/quality-baseline.txt` does not allow; exits with 1 when there is one of those.
    /// `--strict` ignores the ratchet. `--update` rewrites the ratchet to today's findings.
    Quality {
        #[arg(long, default_value = "assets/lessons")]
        dir: PathBuf,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        update: bool,
        /// Only this lesson.
        lesson: Option<String>,
    },
    /// One line per step of a lesson: id, kind, what ticks it, and how it is scripted.
    Steps {
        id: String,
        #[arg(long, default_value = "assets/lessons")]
        dir: PathBuf,
    },
    /// Start KoperCAD on the lesson, reading the lessons from `--dir` so an unsaved edit shows.
    Preview {
        id: String,
        #[arg(long, default_value = "assets/lessons")]
        dir: PathBuf,
        /// The program to start; default the `kopercad` beside this tool, else on the path.
        #[arg(long)]
        app: Option<PathBuf>,
        /// Print the command instead of starting the program.
        #[arg(long)]
        dry_run: bool,
    },
    /// Write the skeleton of a new lesson to `<dir>/<id>/` (never over an existing folder).
    New {
        /// Lowercase id (`pump-station-tour`).
        id: String,
        /// The track from tracks.toml.
        #[arg(long, default_value = "start")]
        track: String,
        /// The spec-built example the lesson starts from.
        #[arg(long, default_value = "motor-starter")]
        example: String,
        #[arg(long, default_value = "assets/lessons")]
        dir: PathBuf,
    },
    /// Write a QA scenario that walks a lesson by real input (keys, clicks, a shot per step,
    /// `check_layout`; never "Do it for me"). Steps real input cannot reach yet are listed.
    Qa {
        /// The lesson id.
        id: String,
        /// The scenario number (unique in `qa/scenarios`; 4000 to 4099 are for generated walks).
        #[arg(long)]
        number: u32,
        #[arg(long, default_value = "assets/lessons")]
        dir: PathBuf,
        /// Where scenarios live.
        #[arg(long, default_value = "qa/scenarios")]
        out: PathBuf,
    },
    /// Check every device, pin and page that a lesson's solve steps name against the project it
    /// opens (`@example`, `@example:<id>` built from its spec, or its `project.json`), without the
    /// app. Names the step and the device that is gone; exits with 1 when something drifted.
    Drift {
        /// One lesson id; every lesson when left out.
        id: Option<String>,
        #[arg(long, default_value = "assets/lessons")]
        dir: PathBuf,
    },
    /// Withdraw a lesson: status becomes `retired`, with the lesson that replaces it and why.
    Retire {
        id: String,
        #[arg(long)]
        by: String,
        #[arg(long)]
        reason: String,
        #[arg(long, default_value = "assets/lessons")]
        dir: PathBuf,
    },
}

#[derive(Debug, clap::Args)]
pub(crate) struct ExampleOptions {
    /// The repository root, where `examples/<id>/` and `qa/scenarios` live.
    #[arg(long, default_value = ".")]
    pub repo: PathBuf,
    /// A QA run's folder (or its results.json) from `scripts/qa.sh`, for G-visual: the example's
    /// scenarios must have passed at both sizes with no blocking finding.
    #[arg(long)]
    pub evidence: Option<PathBuf>,
    /// Print JSON instead of text.
    #[arg(long)]
    pub json: bool,
    /// Report mode: print the result and exit with 0 whatever the gates say.
    #[arg(long)]
    pub report: bool,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Revisions {
    /// List the issued revisions: index, date, author, description.
    List {
        file: PathBuf,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// What changed between two states: a revision index (`B`) or `now`.
    /// Differences are not an error; the exit code is 0 either way.
    Diff {
        file: PathBuf,
        /// The older state: a revision index, or `now`.
        from: String,
        /// The newer state: a revision index, or `now`.
        to: String,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
    },
}

/// Where a report goes.
#[derive(Debug, clap::Args)]
pub(crate) struct ReportArgs {
    pub(crate) file: PathBuf,
    /// Output file, `.xlsx` or `.csv`; CSV on standard output when left out.
    #[arg(short, long)]
    pub(crate) output: Option<PathBuf>,
    /// CSV field separator; `;` suits Excel in locales with a decimal comma.
    /// `,` when left out, except for `export wirecut` into a file, which
    /// writes `;` like File > Export wire cut in the app.
    #[arg(long)]
    pub(crate) delimiter: Option<char>,
    /// CSV only: leave all text exactly as it is. By default text starting
    /// with `=`, `+`, `-` or `@` (every device tag, as in `-K1`) is written
    /// as `="-K1"`, so Excel shows it as text instead of reading a formula;
    /// use this for CSV that other programs read. `.xlsx` files never need it.
    #[arg(long)]
    pub(crate) plain_text: bool,
    /// CSV only: guard such text with a leading apostrophe instead of the
    /// `="..."` form (Excel then shows the apostrophe).
    #[arg(long, conflicts_with = "plain_text")]
    pub(crate) apostrophe: bool,
    /// Language of titles and headers (`en`, `nl`); the project's report
    /// language when left out.
    #[arg(long, value_name = "CODE")]
    pub(crate) language: Option<String>,
}

/// Which labels, and in which layout.
#[derive(Debug, clap::Args)]
pub(crate) struct LabelArgs {
    pub(crate) file: PathBuf,
    /// Output file (.csv); standard output when left out.
    #[arg(short, long)]
    pub(crate) output: Option<PathBuf>,
    /// Which labels: wires, terminals, devices or cables. Repeat for
    /// several; all when left out.
    #[arg(short, long = "kind")]
    pub(crate) kinds: Vec<String>,
    /// CSV layout: `generic` (header row, for any software) or `brother`
    /// (P-touch Editor database: no header, tab separated). Use one kind
    /// per file with `brother`.
    #[arg(long, default_value = "generic")]
    pub(crate) layout: String,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Export {
    /// Labels for a label printer: wire, terminal, device and cable labels.
    Labels(LabelArgs),
    /// Bill of materials: every part with its quantity, plus devices
    /// without a part.
    Bom(ReportArgs),
    /// Device list.
    Devices(ReportArgs),
    /// Wire list, with the cut length of every wire.
    Wires(ReportArgs),
    /// Cut list: the wires grouped by size and colour, with end allowances.
    Cutlist(ReportArgs),
    /// Wire production: the wires to cut in machine order with end
    /// processing and labels. CSV is the plain job file (one row per
    /// wire); .xlsx adds the stock, ferrule and duct fill sheets.
    Wirecut(ReportArgs),
    /// Terminal diagram: every terminal strip with wires in and out, bridges,
    /// destinations and pages.
    Terminals(ReportArgs),
    /// Table of contents (the pages).
    Toc(ReportArgs),
    /// Cable schedule: one row per cable core with its two ends.
    Cables(ReportArgs),
    /// Plug connection lists: every pin of every plug with its wire.
    Plugs(ReportArgs),
    /// Single-line diagram schedule: protection, cable, current and voltage drop per feeder.
    SingleLine(ReportArgs),
    /// "My reports": the reports saved in the project, as one table each
    /// (CSV holds the first only when there is one; use .xlsx for several).
    Queries(ReportArgs),
    /// Every report in one workbook, one sheet each.
    Reports {
        file: PathBuf,
        /// Output file (.xlsx).
        #[arg(short, long)]
        output: PathBuf,
    },
    /// The project as an EPLAN PXF file (`.epj`) for EPLAN 2024 to import.
    /// Devices and terminals on drawn symbols, pages, cables and cores;
    /// wires and texts are counted as not written. Never opened in a real
    /// EPLAN yet: import it into a test project first.
    Eplan {
        file: PathBuf,
        /// Output file (.epj); never replaces an existing file.
        #[arg(short, long)]
        output: PathBuf,
    },
    /// The whole project as diffable JSON.
    Json {
        file: PathBuf,
        /// Output file; standard output when left out.
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// The schematic pages as one vector PDF, with bookmarks and
    /// cross-reference links.
    Pdf {
        file: PathBuf,
        /// Output file.
        #[arg(short, long)]
        output: PathBuf,
        /// Only this page (by name, e.g. `3`); repeat for several. All pages
        /// when left out.
        #[arg(long = "page", value_name = "NAME")]
        pages: Vec<String>,
    },
    /// The cabinet as a STEP assembly (AP214, millimetres) for mechanical
    /// CAD: housing, mounting plate, rails, ducts, devices and door, each a
    /// named, coloured solid.
    Step {
        file: PathBuf,
        /// Output: a `.stp` file for one enclosure, otherwise a directory
        /// that gets one `<tag>.stp` per enclosure.
        #[arg(short, long)]
        output: PathBuf,
        /// Only this enclosure (its tag, e.g. `+CAB1`); all with a mounting
        /// plate when left out.
        #[arg(long, value_name = "TAG")]
        enclosure: Option<String>,
    },
    /// The cabinet as a binary glTF (`.glb`, metres) for web viewers and
    /// 3D tools: housing, plate, rails, ducts, devices, door and wires as
    /// the 3D view shows them.
    Glb {
        file: PathBuf,
        /// Output: a `.glb` file for one enclosure, otherwise a directory
        /// that gets one `<tag>.glb` per enclosure.
        #[arg(short, long)]
        output: PathBuf,
        /// Only this enclosure (its tag, e.g. `+CAB1`); all with a mounting
        /// plate when left out.
        #[arg(long, value_name = "TAG")]
        enclosure: Option<String>,
    },
    /// The plant (structure, devices, terminals, cables, nets) as
    /// AutomationML (IEC 62714, CAEX 2.15).
    Aml {
        file: PathBuf,
        /// Output file (`.aml`).
        #[arg(short, long)]
        output: PathBuf,
    },
    /// The mounting plate drawing of an enclosure as a PDF, or as DXF for a
    /// CNC or the panel builder's CAD: plate, door sheet when devices need
    /// one, and the drill table. A DXF output writes one file per
    /// sheet: `<name>.dxf`, then `<name> 2.dxf` for the door.
    Plate {
        file: PathBuf,
        /// Output file (.pdf or .dxf).
        #[arg(short, long)]
        output: PathBuf,
        /// The enclosure by tag (e.g. `+CAB1`); not needed when the project
        /// has exactly one enclosure with a plate.
        #[arg(long, value_name = "TAG")]
        enclosure: Option<String>,
    },
    /// The hand drilling plan of an enclosure as an A4 PDF: datum, tools
    /// and a check-off list of holes and cut-outs (Cabinet > Output >
    /// Export > Drill plan in the app).
    DrillPlan {
        file: PathBuf,
        /// Output file (.pdf).
        #[arg(short, long)]
        output: PathBuf,
        /// The enclosure by tag (e.g. `+CAB1`); not needed when the project
        /// has exactly one enclosure with a plate.
        #[arg(long, value_name = "TAG")]
        enclosure: Option<String>,
    },
    /// The 1:1 drilling template of an enclosure: the plate (and any door
    /// or wall with holes) tiled on A4 or A3 to print at 100 %. Print the
    /// scale check first (`--scale-check`).
    Template {
        file: PathBuf,
        /// Output file (.pdf).
        #[arg(short, long)]
        output: PathBuf,
        /// The enclosure by tag (e.g. `+CAB1`); not needed when the project
        /// has exactly one enclosure with a plate.
        #[arg(long, value_name = "TAG")]
        enclosure: Option<String>,
        /// Paper size of the tiles: `a4` or `a3`.
        #[arg(long, default_value = "a4")]
        paper: String,
        /// Also write one A4 card per cut-out shape (doors, walls) here.
        #[arg(long, value_name = "FILE")]
        cards: Option<PathBuf>,
        /// Also write the print-scale check page here.
        #[arg(long, value_name = "FILE")]
        scale_check: Option<PathBuf>,
    },
    /// The PLC I/O as the file a PLC programming tool imports: one file per
    /// station for `plcopen`, `tia` and `studio5000`, one table for `csv`.
    Plc {
        file: PathBuf,
        /// `csv`, `plcopen` (CODESYS and compatible), `tia` (TIA Portal
        /// tag table, .xlsx), `studio5000` (tag CSV) or `hardware` (the
        /// address plan).
        #[arg(long, default_value = "csv")]
        format: String,
        /// Directory to write into; it is created when missing.
        #[arg(short, long)]
        output: PathBuf,
        /// Also write a tag for every spare channel.
        #[arg(long)]
        spares: bool,
    },
    /// Schematic pages as DXF drawings (millimetres, y up), for CAD
    /// programs and laser or plotter shops.
    Dxf {
        file: PathBuf,
        /// Output: a `.dxf` file for one page, otherwise a directory that
        /// gets one `<page>.dxf` per page.
        #[arg(short, long)]
        output: PathBuf,
        /// Only this page (by name, e.g. `3`); repeat for several. All pages
        /// when left out.
        #[arg(long = "page", value_name = "NAME")]
        pages: Vec<String>,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum Import {
    /// Preview an edited spreadsheet against a project. The sheet comes from
    /// File > Export interchange > Export for bulk edit (.xlsx) in the app
    /// (`kopercad-cli export reports` writes report workbooks, which this
    /// cannot read). It takes the `.xlsx` or CSV made that way: every cell that would change, conflicts
    /// with later edits and rows that cannot be used, with line and reason.
    /// Nothing is written unless `--output` names a new project file; the
    /// project given is never changed. Exits with 1 when rows were rejected.
    Sheet {
        /// The project the sheet was exported from.
        project: PathBuf,
        /// The edited `.xlsx` or CSV file.
        sheet: PathBuf,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
        /// Write the project with the import applied (one undo step) to
        /// this new `.novo` file. It must not exist yet.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Settle conflicts (cells the project changed since the export):
        /// take the sheet's value or keep the project's. Left unsettled,
        /// conflicts are not applied.
        #[arg(long, value_enum)]
        resolve: Option<ResolveSide>,
        /// Leave out one row, as `Devices:5` (sheet name, row); repeat for
        /// several.
        #[arg(long = "skip", value_name = "SHEET:ROW")]
        skip: Vec<String>,
    },
    /// Preview an EPLAN project export (`.epj`) or page macro (`.emp`, both
    /// PXF) as a KoperCAD import: what would be added, what already exists
    /// and what is not carried, counted. Nothing is written unless
    /// `--output` names a new project file; the project given is never
    /// changed.
    Eplan {
        /// The PXF file.
        pxf: PathBuf,
        /// Add to this project; a new empty project when left out.
        #[arg(long)]
        project: Option<PathBuf>,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
        /// Write the project with the import applied (one undo step) to
        /// this new `.novo` file. It must not exist yet.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Language of titles and type texts, e.g. `en_US`.
        #[arg(long, default_value = "en_US")]
        lang: String,
    },
    /// Preview a crane configurator project as a KoperCAD import. Give the
    /// `.epj`, a version folder (`v3`), the project folder (the newest
    /// version is read) or the configurator's `output` folder. Same report
    /// as `eplan`, plus the configurator's own project check and what is
    /// exact and what is inferred. Nothing is written unless `--output`
    /// names a new project file.
    Crane {
        /// The configurator output folder or its `.epj`.
        path: PathBuf,
        /// Add to this project; a new project named from the file when left out.
        #[arg(long)]
        project: Option<PathBuf>,
        /// Print JSON instead of text.
        #[arg(long)]
        json: bool,
        /// Write the project with the import applied (one undo step) to
        /// this new `.novo` file. It must not exist yet.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Language of titles and type texts, e.g. `en_US`.
        #[arg(long, default_value = "en_US")]
        lang: String,
    },
}

/// Which side wins a conflict.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub(crate) enum ResolveSide {
    Sheet,
    Project,
}
