//! The `kopercad-cli` command-line tool (owned by WS-28).
//!
//! Every subcommand opens the project read-only ([`ProjectFile::read`]): it
//! never writes to the project file (`import sheet` writes a new project
//! file only when given `--output`, never over an existing one), takes no lock that outlives the run,
//! and writes nothing but the output path it was given. Edits belong to the
//! app and to Python scripts, which go through the command API.
//!
//! Exit codes are stable so batch files can test them; see [`exit`].

use std::io::Write;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use novo_checks::{Problem, Severity, Summary};
use novo_core::{PageId, Project};
use novo_editor::art::LibraryArt;
use novo_pdf::{NoteAnchor, NoteDensity, NoteGlyph, NoteRow, PageSet, PdfOptions, SymbolNote};
use novo_py::ReportFormat;
use novo_py::{comparison_json, group_name, kind_name, page_label, revisions_json};
use novo_reports::CsvOptions;
use novo_revisions::{Comparison, FieldChange, Side, group_of};
use novo_storage::ProjectFile;
use serde_json::{Value, json};

mod addon_keys;
mod addons;
mod audit;
mod eplan;
mod font_pack;
mod macros;
mod parts;
mod qa;
mod testuser;

/// Process exit codes.
pub mod exit {
    /// Done.
    pub const OK: i32 = 0;
    /// `kopercad-cli check` found problems.
    pub const PROBLEMS: i32 = 1;
    /// The command line was not understood.
    pub const USAGE: i32 = 2;
    /// The project file could not be read.
    pub const READ: i32 = 3;
    /// The output could not be written.
    pub const WRITE: i32 = 4;
    /// The subcommand is not available in this build (kept for scripts that
    /// test for it; nothing returns it at the moment but a symbol library
    /// that fails to load).
    pub const UNAVAILABLE: i32 = 5;
}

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
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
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
enum Revisions {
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
struct ReportArgs {
    file: PathBuf,
    /// Output file, `.xlsx` or `.csv`; CSV on standard output when left out.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// CSV field separator; `;` suits Excel in locales with a decimal comma.
    /// `,` when left out, except for `export wirecut` into a file, which
    /// writes `;` like File > Export wire cut in the app.
    #[arg(long)]
    delimiter: Option<char>,
    /// CSV only: leave all text exactly as it is. By default text starting
    /// with `=`, `+`, `-` or `@` (every device tag, as in `-K1`) is written
    /// as `="-K1"`, so Excel shows it as text instead of reading a formula;
    /// use this for CSV that other programs read. `.xlsx` files never need it.
    #[arg(long)]
    plain_text: bool,
    /// CSV only: guard such text with a leading apostrophe instead of the
    /// `="..."` form (Excel then shows the apostrophe).
    #[arg(long, conflicts_with = "plain_text")]
    apostrophe: bool,
    /// Language of titles and headers (`en`, `nl`); the project's report
    /// language when left out.
    #[arg(long, value_name = "CODE")]
    language: Option<String>,
}

/// Which labels, and in which layout.
#[derive(Debug, clap::Args)]
struct LabelArgs {
    file: PathBuf,
    /// Output file (.csv); standard output when left out.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Which labels: wires, terminals, devices or cables. Repeat for
    /// several; all when left out.
    #[arg(short, long = "kind")]
    kinds: Vec<String>,
    /// CSV layout: `generic` (header row, for any software) or `brother`
    /// (P-touch Editor database: no header, tab separated). Use one kind
    /// per file with `brother`.
    #[arg(long, default_value = "generic")]
    layout: String,
}

#[derive(Debug, Subcommand)]
enum Export {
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
    /// one, and the drill table (PDF only). A DXF output writes one file per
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
enum Import {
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
enum ResolveSide {
    Sheet,
    Project,
}

/// A failure with its exit code.
struct Failure {
    code: i32,
    message: String,
}

impl Failure {
    fn new(code: i32, message: impl Into<String>) -> Failure {
        Failure {
            code,
            message: message.into(),
        }
    }
}

/// Runs the tool with `args` (including the program name) and returns the
/// exit code. Normal output goes to `out`, messages to `err`.
pub fn run<I, T>(args: I, out: &mut dyn Write, err: &mut dyn Write) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    font_pack::install();
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) => {
            // Plain text: batch logs and old consoles show escape codes raw.
            let text = e.render().to_string();
            return if e.use_stderr() {
                let _ = write!(err, "{text}");
                exit::USAGE
            } else {
                let _ = write!(out, "{text}");
                exit::OK
            };
        }
    };
    match dispatch(cli.command, out) {
        Ok(code) => code,
        Err(failure) => {
            let _ = writeln!(err, "kopercad-cli: {}", failure.message);
            failure.code
        }
    }
}

/// `manual`: writes the site, with the screenshots found in `images`.
fn manual(dir: &Path, images: Option<&Path>, out: &mut dyn Write) -> Result<i32, Failure> {
    let mut found: Vec<(String, Vec<u8>)> = Vec::new();
    if let Some(images) = images {
        let entries = std::fs::read_dir(images)
            .map_err(|e| Failure::new(exit::READ, format!("{}: {e}", images.display())))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "png")
                && let (Some(stem), Ok(bytes)) = (
                    path.file_stem().and_then(|s| s.to_str()),
                    std::fs::read(&path),
                )
            {
                found.push((stem.to_string(), bytes));
            }
        }
        found.sort();
    }
    let borrowed: Vec<(&str, &[u8])> = found
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    let index = novo_workflow::manual::write_site(dir, env!("CARGO_PKG_VERSION"), &borrowed)
        .map_err(|e| Failure::new(exit::WRITE, format!("{}: {e}", dir.display())))?;
    writeln!(out, "Manual written: {}", index.display())
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
    Ok(exit::OK)
}

fn dispatch(command: Cmd, out: &mut dyn Write) -> Result<i32, Failure> {
    match command {
        Cmd::Addons(cmd) => addons::run(cmd, out),
        Cmd::Audit(cmd) => audit::run(cmd, out),
        Cmd::Macros(cmd) => macros::run(cmd, out),
        Cmd::Eplan(cmd) => eplan::run(cmd, out),
        Cmd::TestUser(opts) => testuser::run(opts, out),
        Cmd::Qa(cmd) => qa::run(cmd, out),
        Cmd::AskClaudeEval { options } => Ok(novo_ai::eval_cli::run(&options, out)),
        Cmd::Parts(cmd) => parts::run(cmd, out),
        Cmd::Manual { dir, images } => manual(&dir, images.as_deref(), out),
        Cmd::Compare { before, after } => {
            let (a, b) = (read(&before)?, read(&after)?);
            let c = novo_interop::compare::compare_projects(&a, &b);
            print(out, &c.text())?;
            Ok(if c.is_equal() {
                exit::OK
            } else {
                exit::PROBLEMS
            })
        }
        Cmd::Info { file, json } => {
            let project = read(&file)?;
            let info = novo_py::info_json(&project, Some(&file));
            if json {
                let mut value = info;
                value["page_list"] = novo_py::pages_json(&project);
                print(out, &format!("{value:#}"))?;
            } else {
                print(out, &info_text(&project, &file))?;
            }
            Ok(exit::OK)
        }
        Cmd::Query {
            file,
            sql,
            preset,
            presets,
            tables,
            output,
            json,
            delimiter,
        } => query_command(
            &file,
            QueryArgs {
                sql,
                preset,
                presets,
                tables,
                output,
                json,
                delimiter,
            },
            out,
        ),
        Cmd::CommissioningReport {
            file,
            output,
            delimiter,
            language,
        } => commissioning_report(
            &file,
            output.as_deref(),
            delimiter,
            language.as_deref(),
            out,
        ),
        Cmd::Export(Export::Eplan { file, output }) => {
            if novo_storage::reserved_device_name(&output) {
                return Err(Failure::new(
                    exit::WRITE,
                    format!(
                        "cannot write {}: the name is reserved by Windows for a device; pick another file name",
                        output.display()
                    ),
                ));
            }
            if output.exists() {
                return Err(Failure::new(
                    exit::WRITE,
                    format!(
                        "cannot write {}: it already exists; export never replaces a file",
                        output.display()
                    ),
                ));
            }
            let project = read(&file)?;
            let export = novo_interop::eplan::pxf::write_pxf(
                &project,
                &novo_interop::eplan::pxf::PxfWriteOptions::default(),
            );
            std::fs::write(&output, export.text).map_err(|e| {
                Failure::new(
                    exit::WRITE,
                    format!("cannot write {}: {e}", output.display()),
                )
            })?;
            print(out, &export.report.text())?;
            Ok(exit::OK)
        }
        Cmd::Export(Export::Json { file, output }) => {
            let project = read(&file)?;
            let text = project.to_json();
            match output {
                Some(path) => write_output(&file, &path, text.as_bytes(), out)?,
                None => print(out, &text)?,
            }
            Ok(exit::OK)
        }
        Cmd::Export(Export::Labels(args)) => export_labels(&args, out),
        Cmd::Export(Export::Bom(args)) => export_reports(&args.file, &["bom"], &args, out),
        Cmd::Export(Export::Devices(args)) => export_reports(&args.file, &["devices"], &args, out),
        Cmd::Export(Export::Wires(args)) => export_reports(&args.file, &["wires"], &args, out),
        Cmd::Export(Export::Queries(args)) => export_reports(&args.file, &["queries"], &args, out),
        Cmd::Export(Export::Cutlist(args)) => export_reports(&args.file, &["cutlist"], &args, out),
        Cmd::Export(Export::Wirecut(args)) => export_wirecut(&args, out),
        Cmd::Export(Export::Terminals(args)) => {
            export_reports(&args.file, &["terminals"], &args, out)
        }
        Cmd::Export(Export::Toc(args)) => export_reports(&args.file, &["toc"], &args, out),
        Cmd::Export(Export::Cables(args)) => {
            export_reports(&args.file, &["cableschedule"], &args, out)
        }
        Cmd::Export(Export::Plugs(args)) => export_reports(&args.file, &["plugs"], &args, out),
        Cmd::Export(Export::SingleLine(args)) => {
            export_reports(&args.file, &["singleline"], &args, out)
        }
        Cmd::Export(Export::Reports { file, output }) => {
            let args = ReportArgs {
                file,
                output: Some(output),
                delimiter: Some(','),
                plain_text: false,
                apostrophe: false,
                language: None,
            };
            if !matches!(
                args.output.as_deref().map(ReportFormat::from_path),
                Some(Ok(ReportFormat::Xlsx))
            ) {
                return Err(Failure::new(
                    exit::USAGE,
                    "`kopercad-cli export reports` writes one workbook: give an .xlsx output",
                ));
            }
            export_reports(&args.file, &[], &args, out)
        }
        Cmd::Export(Export::Pdf {
            file,
            output,
            pages,
        }) => {
            let project = read_machine(&file)?;
            let bytes = pdf(&project, &pages)?;
            write_output(&file, &output, &bytes, out)?;
            Ok(exit::OK)
        }
        Cmd::Export(Export::Plate {
            file,
            output,
            enclosure,
        }) => {
            let project = read(&file)?;
            match output_kind(&output, "export plate")? {
                OutputKind::Dxf => {
                    let (id, tag) = pick_enclosure(&project, enclosure.as_deref())?;
                    let (docs, _table) = novo_layout::model::plate_documents(&project, id)
                        .ok_or_else(|| {
                            Failure::new(exit::USAGE, format!("{tag} has no mounting plate"))
                        })?;
                    for (n, doc) in docs.iter().enumerate() {
                        let path = numbered(&output, n);
                        let text =
                            novo_interop::dxf::write_dxf(&novo_interop::plate::plate_dxf(doc));
                        write_output(&file, &path, text.as_bytes(), out)?;
                    }
                }
                OutputKind::Pdf => {
                    let bytes = plate_pdf(&project, enclosure.as_deref())?;
                    write_output(&file, &output, &bytes, out)?;
                }
            }
            Ok(exit::OK)
        }
        Cmd::Export(Export::DrillPlan {
            file,
            output,
            enclosure,
        }) => {
            pdf_only(&output, "export drill-plan")?;
            let project = read(&file)?;
            let chosen = pick_enclosure(&project, enclosure.as_deref())?;
            let plan = novo_layout::model::drill_plan(&project, chosen.0, &project.info().name)
                .ok_or_else(|| {
                    Failure::new(exit::USAGE, format!("{} has no mounting plate", chosen.1))
                })?;
            if plan.sheets.is_empty() {
                return Err(Failure::new(
                    exit::USAGE,
                    format!(
                        "nothing to drill on {} yet: place devices that have a hole pattern, or add a rail",
                        chosen.1
                    ),
                ));
            }
            let bytes = novo_pdf::drill_plan::export_drill_plan_pdf(&plan);
            write_output(&file, &output, &bytes, out)?;
            Ok(exit::OK)
        }
        Cmd::Export(Export::Template {
            file,
            output,
            enclosure,
            paper,
            cards,
            scale_check,
        }) => {
            let paper = match paper.to_lowercase().as_str() {
                "a4" => novo_layout::template::Paper::A4,
                "a3" => novo_layout::template::Paper::A3,
                other => {
                    return Err(Failure::new(
                        exit::USAGE,
                        format!("unknown paper {other:?}: use a4 or a3"),
                    ));
                }
            };
            pdf_only(&output, "export template")?;
            let project = read(&file)?;
            let chosen = pick_enclosure(&project, enclosure.as_deref())?;
            let name = project.info().name.clone();
            let (sheets, _) = novo_layout::model::template_documents(&project, chosen.0)
                .ok_or_else(|| {
                    Failure::new(exit::USAGE, format!("{} has no mounting plate", chosen.1))
                })?;
            let pages = sheets.iter().fold(0usize, |n, sh| {
                n.saturating_add(novo_pdf::template::page_count(sh, paper))
            });
            if pages > novo_layout::template::MAX_TEMPLATE_PAGES {
                // Refuse before drawing anything: a plate this large is a data entry slip
                // (metres typed as millimetres) and the file would be hundreds of megabytes.
                return Err(Failure::new(
                    exit::USAGE,
                    format!(
                        "the drilling template of {} would take {pages} pages (the limit is {}): check the plate size, or use `export plate` for the one-sheet drawing",
                        chosen.1,
                        novo_layout::template::MAX_TEMPLATE_PAGES
                    ),
                ));
            }
            let bytes = novo_pdf::template::export_template_pdf(&sheets, &name, paper);
            write_output(&file, &output, &bytes, out)?;
            if let Some(first) = sheets.first()
                && let Some(note) =
                    novo_layout::template::large_template_note(pages, first.width, first.height)
            {
                print(out, &note)?;
            }
            if let Some(path) = cards {
                match novo_pdf::template_cards::export_cutout_cards_pdf(&sheets, &name) {
                    Some(c) => {
                        write_output(&file, &path, &c.pdf, out)?;
                        print(out, &format!("{} cut-outs on {} cards", c.cutouts, c.pages))?;
                    }
                    None => print(out, "No cut-outs to put on cards")?,
                }
            }
            if let Some(path) = scale_check {
                let bytes = novo_pdf::template_cards::export_scale_check_pdf(&name);
                write_output(&file, &path, &bytes, out)?;
            }
            Ok(exit::OK)
        }
        Cmd::Export(Export::Plc {
            file,
            format,
            output,
            spares,
        }) => {
            let project = read(&file)?;
            export_plc(&project, &file, &format, &output, spares, out)?;
            Ok(exit::OK)
        }
        Cmd::Export(Export::Dxf {
            file,
            output,
            pages,
        }) => {
            let project = read(&file)?;
            export_dxf(&project, &file, &output, &pages, out)?;
            Ok(exit::OK)
        }
        Cmd::Export(Export::Step {
            file,
            output,
            enclosure,
        }) => {
            let project = read(&file)?;
            export_step(&project, &file, &output, enclosure.as_deref(), out)?;
            Ok(exit::OK)
        }
        Cmd::Export(Export::Aml { file, output }) => {
            let project = read(&file)?;
            let export = novo_interop::aml::export_project(
                &project,
                &novo_interop::aml::AmlOptions {
                    created: novo_interop::step::iso_utc(now_secs()),
                    ..Default::default()
                },
            );
            write_output(&file, &output, export.text.as_bytes(), out)?;
            print(out, &export.report.text())?;
            Ok(exit::OK)
        }
        Cmd::ConvertDwg {
            file,
            output,
            converter,
        } => {
            let Some(conv) = novo_interop::dwg::find_installed(converter.as_deref()) else {
                return Err(Failure::new(
                    exit::UNAVAILABLE,
                    format!("no DWG converter found; {}", novo_interop::dwg::guidance()),
                ));
            };
            let work = std::env::temp_dir().join(format!("kopercad-dwg-{}", std::process::id()));
            let result = conv
                .convert(&file, &work, std::time::Duration::from_secs(180))
                .map_err(|e| Failure::new(exit::READ, e.to_string()))
                .and_then(|dxf| {
                    let bytes = std::fs::read(&dxf)
                        .map_err(|e| Failure::new(exit::READ, format!("{}: {e}", dxf.display())))?;
                    write_output(&file, &output, &bytes, out)
                });
            let _ = std::fs::remove_dir_all(&work);
            result?;
            print(out, &format!("Converted with {}", conv.kind.label()))?;
            Ok(exit::OK)
        }
        Cmd::Revisions(Revisions::List { file, json }) => {
            let project = read(&file)?;
            let file_ = ProjectFile::read_only(&file).map_err(|e| read_failure(&file, &e))?;
            let kept = file_.snapshot_revisions().unwrap_or_default();
            let rows: Vec<_> = project
                .revisions()
                .map(|r| (r, kept.contains(&r.id)))
                .collect();
            if json {
                print(out, &format!("{:#}", revisions_json(&project, &kept)))?;
            } else if rows.is_empty() {
                print(out, "No revisions issued yet")?;
            } else {
                for (r, kept) in rows {
                    let copy = if kept { "" } else { "  (no kept copy)" };
                    print(
                        out,
                        &format!(
                            "{}  {}  {}  {}{copy}",
                            r.index, r.date, r.author, r.description
                        ),
                    )?;
                    if !r.note().is_empty() {
                        print(out, &format!("    Note: {}", r.note().replace('\n', " ")))?;
                    }
                }
            }
            Ok(exit::OK)
        }
        Cmd::Revisions(Revisions::Diff {
            file,
            from,
            to,
            json,
        }) => {
            let file_ = ProjectFile::read_only(&file).map_err(|e| read_failure(&file, &e))?;
            let project = file_.load().map_err(|e| read_failure(&file, &e))?;
            let side = |name: &str| -> Result<Side, Failure> {
                if name.eq_ignore_ascii_case("now") {
                    return Ok(Side::Now);
                }
                project
                    .revision_by_index(name)
                    .map(|r| Side::Revision(r.id))
                    .ok_or_else(|| {
                        Failure::new(
                            exit::USAGE,
                            format!("no revision `{name}` (use an index from `revisions list`, or `now`)"),
                        )
                    })
            };
            let (a, b) = (side(&from)?, side(&to)?);
            let comparison = novo_revisions::compare(&project, |id| file_.snapshot(id), a, b)
                .map_err(|e| Failure::new(exit::READ, e.to_string()))?;
            if json {
                print(
                    out,
                    &format!("{:#}", comparison_json(&project, &from, &to, &comparison)),
                )?;
            } else {
                for line in comparison_text(&project, &from, &to, &comparison) {
                    print(out, &line)?;
                }
            }
            Ok(exit::OK)
        }
        Cmd::Import(Import::Sheet {
            project,
            sheet,
            json,
            output,
            resolve,
            skip,
        }) => import_sheet(
            &project,
            &sheet,
            json,
            output.as_deref(),
            resolve,
            &skip,
            out,
        ),
        Cmd::Import(Import::Eplan {
            pxf,
            project,
            json,
            output,
            lang,
        }) => import_eplan(
            &pxf,
            project.as_deref(),
            json,
            output.as_deref(),
            &lang,
            out,
        ),
        Cmd::Import(Import::Crane {
            path,
            project,
            json,
            output,
            lang,
        }) => import_crane(
            &path,
            project.as_deref(),
            json,
            output.as_deref(),
            &lang,
            out,
        ),
        Cmd::Calc {
            file,
            tables,
            pairs,
            json,
        } => calc(&file, tables.as_deref(), pairs.as_deref(), json, out),
        Cmd::Check { file, json } => {
            let project = read(&file)?;
            let problems = novo_reports::issues::open(&project);
            let summary = Summary::of(&problems);
            if json {
                print(out, &format!("{:#}", novo_py::problems_json(&project)))?;
            } else {
                for p in &problems {
                    print(out, &problem_text(&project, p))?;
                }
                print(out, &summary.pill_text())?;
            }
            Ok(if summary.is_clean() {
                exit::OK
            } else {
                exit::PROBLEMS
            })
        }
    }
}

/// `kopercad-cli import eplan`: previews a PXF file as an import, and with
/// `output` writes the imported project to a new file.
fn import_eplan(
    pxf: &Path,
    project: Option<&Path>,
    json: bool,
    output: Option<&Path>,
    lang: &str,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    use novo_interop::eplan::pxf::{PxfOptions, plan_pxf, read_pxf};

    check_import_output(output)?;
    let base = match project {
        Some(path) => read(path)?,
        None => Project::new(
            pxf.file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "EPLAN import".into()),
        ),
    };
    let file = std::fs::File::open(pxf)
        .map_err(|e| Failure::new(exit::READ, format!("cannot read {}: {e}", pxf.display())))?;
    let parsed = read_pxf(std::io::BufReader::new(file))
        .map_err(|e| Failure::new(exit::READ, format!("cannot import {}: {e}", pxf.display())))?;
    let plan = plan_pxf(
        &base,
        &parsed,
        &PxfOptions {
            lang: lang.to_string(),
            ..PxfOptions::default()
        },
    );
    finish_import(plan, base, json, output, out)
}

/// An import never replaces a project file: the output must be a new
/// `.novo` name.
fn check_import_output(output: Option<&Path>) -> Result<(), Failure> {
    if let Some(path) = output
        && (!novo_py::is_project_path(path) || path.exists())
    {
        let why = if path.exists() {
            "already exists; import never replaces a project file"
        } else {
            "is not a .novo project file name"
        };
        return Err(Failure::new(
            exit::WRITE,
            format!("cannot write {}: it {why}", path.display()),
        ));
    }
    Ok(())
}

/// Prints the plan's report and, with `output`, writes the project.
fn finish_import(
    plan: novo_interop::eplan::pxf::PxfPlan,
    base: Project,
    json: bool,
    output: Option<&Path>,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let report = plan.report();
    let mut written = false;
    if let Some(path) = output {
        let mut doc = novo_core::Document::new(base);
        plan.apply(&mut doc)
            .map_err(|e| Failure::new(exit::USAGE, e.to_string()))?;
        ProjectFile::create(path, doc.project()).map_err(|e| {
            Failure::new(exit::WRITE, format!("cannot write {}: {e}", path.display()))
        })?;
        written = true;
    }
    if json {
        let moved: Vec<Value> = report
            .moved
            .iter()
            .map(|(what, n)| json!({"what": what, "count": n}))
            .collect();
        let not_carried: Vec<Value> = report
            .lossy
            .iter()
            .map(|l| json!({"what": l.what, "count": l.count, "why": l.why}))
            .collect();
        let guessed: Vec<Value> = report
            .guessed
            .iter()
            .map(|l| json!({"what": l.what, "count": l.count, "why": l.why}))
            .collect();
        let doc = json!({
            "summary": plan.summary(),
            "creates": plan.creates(),
            "existing": plan.existing,
            "carried": moved,
            "not_carried": not_carried,
            "guessed": guessed,
            "notes": report.notes,
            "written": written,
        });
        print(out, &doc.to_string())?;
    } else {
        print(out, &report.text())?;
        if written {
            print(out, "Written.")?;
        }
    }
    Ok(exit::OK)
}

/// `kopercad-cli import crane`: previews a crane configurator output as an
/// import, and with `output` writes the imported project to a new file.
fn import_crane(
    path: &Path,
    project: Option<&Path>,
    json: bool,
    output: Option<&Path>,
    lang: &str,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    use novo_interop::eplan::crane::plan_crane;
    use novo_interop::eplan::pxf::PxfOptions;

    check_import_output(output)?;
    let base = match project {
        Some(p) => read(p)?,
        None => Project::new("Crane import"),
    };
    let (plan, _, _) = plan_crane(
        &base,
        path,
        &PxfOptions {
            lang: lang.to_string(),
            ..PxfOptions::default()
        },
    )
    .map_err(|e| Failure::new(exit::READ, format!("cannot import {}: {e}", path.display())))?;
    finish_import(plan, base, json, output, out)
}

/// `kopercad-cli import sheet`: previews the sheet, and with `output`
/// writes the imported project to a new file.
fn import_sheet(
    file: &Path,
    sheet: &Path,
    json: bool,
    output: Option<&Path>,
    resolve: Option<ResolveSide>,
    skip: &[String],
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    use novo_interop::sheets::{Resolution, plan_import_with, read_file};

    let project = read(file)?;
    let name = sheet
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let bytes = std::fs::read(sheet)
        .map_err(|e| Failure::new(exit::READ, format!("cannot read {}: {e}", sheet.display())))?;
    let book = read_file(&name, &bytes)
        .map_err(|e| Failure::new(exit::READ, format!("cannot import {name}: {e}")))?;
    let mut skipped = Vec::new();
    for spec in skip {
        let parsed = spec.split_once(':').and_then(|(table, line)| {
            let kind = novo_interop::sheets::TableKind::from_name(table)?;
            Some((kind, line.trim().parse::<usize>().ok()?))
        });
        match parsed {
            Some(row) => skipped.push(row),
            None => {
                return Err(Failure::new(
                    exit::USAGE,
                    format!("--skip wants SHEET:ROW such as Devices:5, not {spec:?}"),
                ));
            }
        }
    }
    // Check the output before any work is shown as done.
    if let Some(path) = output
        && (!novo_py::is_project_path(path) || path.exists())
    {
        let why = if path.exists() {
            "already exists; import never replaces a project file"
        } else {
            "is not a .novo project file name"
        };
        return Err(Failure::new(
            exit::WRITE,
            format!("cannot write {}: it {why}", path.display()),
        ));
    }
    let catalog = novo_parts::Catalog::load_default().unwrap_or_default();
    let mut plan = plan_import_with(&project, &book, &catalog);
    match resolve {
        Some(ResolveSide::Sheet) => plan.resolve(Resolution::Sheet),
        Some(ResolveSide::Project) => plan.resolve(Resolution::Project),
        None => {}
    }
    for index in 0..plan.changes.len() {
        let change = &plan.changes[index];
        if skipped.contains(&(change.table, change.line)) {
            plan.select(index, false);
        }
    }
    for index in 0..plan.new_devices.len() {
        if skipped.contains(&(
            novo_interop::sheets::TableKind::Devices,
            plan.new_devices[index].line,
        )) {
            plan.select_new(index, false);
        }
    }
    let mut written = false;
    if let Some(path) = output
        && let Some(command) = plan
            .command(&project)
            .map_err(|e| Failure::new(exit::USAGE, e.to_string()))?
    {
        let mut doc = novo_core::Document::new(project.clone());
        doc.execute(command)
            .map_err(|e| Failure::new(exit::USAGE, e.to_string()))?;
        ProjectFile::create(path, doc.project()).map_err(|e| {
            Failure::new(exit::WRITE, format!("cannot write {}: {e}", path.display()))
        })?;
        written = true;
    }
    if json {
        let changes: Vec<Value> = plan
            .changes
            .iter()
            .map(|c| {
                json!({
                    "sheet": c.table.name(),
                    "row": c.line,
                    "item": c.item,
                    "column": c.header,
                    "before": c.before,
                    "after": c.after,
                    "conflict": c.conflict.is_some(),
                    "applied": c.selected,
                })
            })
            .collect();
        let new_devices: Vec<Value> = plan
            .new_devices
            .iter()
            .map(|n| {
                json!({
                    "row": n.line,
                    "tag": n.tag.to_string(),
                    "description": n.description,
                    "kind": format!("{:?}", n.kind),
                    "order_number": n.order_number(),
                    "applied": n.selected,
                })
            })
            .collect();
        let rejected: Vec<Value> = plan
            .rejected
            .iter()
            .map(|r| {
                json!({
                    "sheet": r.table.name(),
                    "row": r.line,
                    "item": r.item,
                    "reasons": r.reasons,
                })
            })
            .collect();
        let value = json!({
            "summary": plan.summary(),
            "changes": changes,
            "new_devices": new_devices,
            "rejected": rejected,
            "warnings": plan.warnings,
            "notes": plan.notes,
            "rows_unchanged": plan.rows_unchanged,
            "written": written,
        });
        print(out, &format!("{value:#}"))?;
    } else {
        for c in &plan.changes {
            let mark = match (&c.conflict, c.selected) {
                (Some(_), _) => "conflict",
                (None, true) => "change",
                (None, false) => "skipped",
            };
            let shown = |v: &str| {
                if v.is_empty() {
                    "(empty)".to_owned()
                } else {
                    v.to_owned()
                }
            };
            print(
                out,
                &format!(
                    "{mark}: {} row {} {}: {} = {} -> {}",
                    c.table.name(),
                    c.line,
                    c.item,
                    c.header,
                    shown(&c.before),
                    shown(&c.after)
                ),
            )?;
        }
        for n in &plan.new_devices {
            let mark = if n.selected { "new" } else { "skipped" };
            let order = n
                .order_number()
                .map_or(String::new(), |o| format!(", order number {o}"));
            print(
                out,
                &format!(
                    "{mark}: Devices row {} {}: {:?}{order}, {:?}",
                    n.line, n.tag, n.description, n.kind
                ),
            )?;
        }
        for r in &plan.rejected {
            let item = if r.item.is_empty() {
                String::new()
            } else {
                format!(" ({})", r.item)
            };
            print(
                out,
                &format!(
                    "rejected: {} row {}{item}: {}",
                    r.table.name(),
                    r.line,
                    r.reasons.join("; ")
                ),
            )?;
        }
        for text in &plan.warnings {
            print(out, &format!("warning: {text}"))?;
        }
        for text in &plan.notes {
            print(out, &format!("note: {text}"))?;
        }
        print(out, &plan.summary())?;
        match (output, written) {
            (Some(path), true) => print(out, &format!("wrote {}", path.display()))?,
            (Some(_), false) => print(out, "nothing to apply, no file written")?,
            (None, _) => print(out, "preview only: give --output <new.novo> to apply")?,
        }
    }
    Ok(if plan.rejected.is_empty() {
        exit::OK
    } else {
        exit::PROBLEMS
    })
}

/// `kopercad-cli calc`: reads the plant JSON, optionally the licensed
/// tables, and prints one report per circuit.
fn calc(
    file: &Path,
    tables: Option<&Path>,
    pairs: Option<&Path>,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    use novo_checks::calc::selectivity::PairTable;
    use novo_checks::calc::spec;
    use novo_checks::calc::tables::TableSet;

    let usage = |m: String| Failure::new(exit::USAGE, m);
    let text = read_text(file)
        .map_err(|e| Failure::new(exit::READ, format!("cannot read {}: {e}", file.display())))?;
    let root: Value = serde_json::from_str(&text)
        .map_err(|e| usage(format!("{} is not valid JSON: {e}", file.display())))?;
    let plant = spec::parse(&root).map_err(|e| usage(format!("{}: {e}", file.display())))?;
    let set = match tables {
        None => TableSet::builtin(),
        Some(path) => {
            let csv = read_text(path).map_err(|e| {
                Failure::new(exit::READ, format!("cannot read {}: {e}", path.display()))
            })?;
            let name = path.file_name().map_or_else(
                || "licensed tables".to_owned(),
                |n| n.to_string_lossy().into_owned(),
            );
            TableSet::builtin()
                .with_csv(&format!("licensed copy {name}"), &csv)
                .map_err(|e| usage(format!("{}: {e}", path.display())))?
        }
    };
    let pair_table = match pairs {
        None => None,
        Some(path) => {
            let csv = read_text(path).map_err(|e| {
                Failure::new(exit::READ, format!("cannot read {}: {e}", path.display()))
            })?;
            let name = path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            Some(
                PairTable::from_csv(&name, &csv)
                    .map_err(|e| usage(format!("{}: {e}", path.display())))?,
            )
        }
    };
    let reports = spec::evaluate_all(&plant, &set, pair_table.as_ref());
    if json {
        let list: Vec<Value> = reports
            .iter()
            .map(|r| {
                json!({
                    "circuit": r.name,
                    "rows": r.rows.iter().map(|row| json!({
                        "check": row.title,
                        "status": format!("{:?}", row.status).to_lowercase(),
                        "value": row.value,
                        "limit": row.limit,
                        "unit": row.unit,
                        "text": row.text,
                    })).collect::<Vec<_>>(),
                    "assumptions": r.assumptions,
                    "tables": r.tables,
                })
            })
            .collect();
        print(out, &format!("{:#}", Value::Array(list)))?;
    } else {
        for r in &reports {
            print(out, r.to_text().trim_end())?;
        }
    }
    Ok(if reports.iter().any(|r| r.has_failure()) {
        exit::PROBLEMS
    } else {
        exit::OK
    })
}

/// A text file as UTF-8 without a leading byte-order mark, which Windows
/// editors add and neither JSON nor CSV parsers expect.
fn read_text(path: &Path) -> std::io::Result<String> {
    let text = std::fs::read_to_string(path)?;
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    })
}

fn read(path: &Path) -> Result<Project, Failure> {
    ProjectFile::read(path).map_err(|e| read_failure(path, &e))
}

/// The project as outputs read it: with the machine's current choice of options applied, the
/// same variant the app lists and exports (what the choice leaves out is left out). A project
/// without options is read as it is.
fn read_machine(path: &Path) -> Result<Project, Failure> {
    let project = read(path)?;
    if novo_workflow::options::options(&project).is_empty() {
        return Ok(project);
    }
    let choice = novo_workflow::options::current(&project);
    novo_workflow::options::machine_project(&project, &choice).map_err(|e| {
        Failure::new(
            exit::READ,
            format!("cannot apply the options of {}: {e}", path.display()),
        )
    })
}

fn read_failure(path: &Path, e: &novo_storage::StorageError) -> Failure {
    Failure::new(exit::READ, format!("cannot read {}: {e}", path.display()))
}

/// One field as `name: old -> new`, with the plain-words note after it.
fn field_text(f: &FieldChange) -> String {
    let show = |v: &Option<String>| v.clone().unwrap_or_else(|| "(none)".into());
    let values = format!("{}: {} -> {}", f.name, show(&f.old), show(&f.new));
    match &f.note {
        Some(note) => format!("{values} ({note})"),
        None => values,
    }
}

fn comparison_text(project: &Project, from: &str, to: &str, c: &Comparison) -> Vec<String> {
    if c.is_empty() {
        return vec![format!("No differences between {from} and {to}")];
    }
    let mut lines = vec![format!("{from} -> {to}")];
    let mut rows: Vec<_> = c.rows.iter().collect();
    // Stable, so rows keep their page order within a group.
    rows.sort_by_key(|r| group_of(r.id));
    let mut group = None;
    for r in rows {
        let g = group_of(r.id);
        if group != Some(g) {
            lines.push(format!("{}:", group_name(g)));
            group = Some(g);
        }
        let page = page_label(project, r.page).map_or_else(String::new, |p| format!(" (page {p})"));
        lines.push(format!("  {} {}{page}", kind_name(&r.kind), r.label));
        for f in &r.fields {
            lines.push(format!("    {}", field_text(f)));
        }
    }
    for f in &c.info {
        lines.push(format!("project info {}", field_text(f)));
    }
    for s in &c.sheets {
        lines.push(format!("sheet {} ({}): {:?}", s.name, s.report, s.kind));
    }
    lines
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// STEP files of the project's enclosures: one `.stp` file, or a directory
/// with one file per enclosure.
fn export_step(
    project: &Project,
    input: &Path,
    output: &Path,
    only: Option<&str>,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let options = novo_interop::step::StepOptions {
        created: novo_interop::step::iso_utc(now_secs()),
        ..Default::default()
    };
    let mut files = novo_interop::step::export_all(project, &options);
    if let Some(tag) = only {
        let wanted = novo_core::DeviceTag::parse(tag)
            .map_err(|e| Failure::new(exit::USAGE, format!("--enclosure {tag}: {e}")))?
            .to_string();
        files.retain(|f| f.tag == wanted);
    }
    if files.is_empty() {
        return Err(Failure::new(
            exit::USAGE,
            "no enclosure with a mounting plate to export (set its plate size first)",
        ));
    }
    let is_file = output
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("stp") || e.eq_ignore_ascii_case("step"));
    if is_file {
        let [one] = files.as_slice() else {
            return Err(Failure::new(
                exit::USAGE,
                "several enclosures: give a directory as output, or pick one with --enclosure",
            ));
        };
        write_output(input, output, one.export.text.as_bytes(), out)?;
        print(out, &one.export.report.text())?;
    } else {
        std::fs::create_dir_all(output).map_err(|e| {
            Failure::new(
                exit::WRITE,
                format!("cannot create {}: {e}", output.display()),
            )
        })?;
        for f in &files {
            let name = format!("{}.stp", file_stem(&f.tag));
            write_output(input, &output.join(name), f.export.text.as_bytes(), out)?;
        }
        print(out, &format!("{} STEP files written", files.len()))?;
    }
    Ok(())
}

fn print(out: &mut dyn Write, text: &str) -> Result<(), Failure> {
    writeln!(out, "{text}")
        .map_err(|e| Failure::new(exit::WRITE, format!("cannot write output: {e}")))
}

/// Writes an export through the shared guard: never over the input or any
/// other project or recovery file, atomically.
struct QueryArgs {
    sql: Option<String>,
    preset: Option<String>,
    presets: bool,
    tables: bool,
    output: Option<PathBuf>,
    json: bool,
    delimiter: char,
}

/// `kopercad-cli query`: the read-only query layer from the command line.
fn query_command(file: &Path, args: QueryArgs, out: &mut dyn Write) -> Result<i32, Failure> {
    use novo_reports::query;
    let project = read(file)?;
    if args.tables {
        for table in query::schema(&project) {
            let columns: Vec<&str> = table.columns.iter().map(|c| c.name.as_str()).collect();
            print(out, &format!("{}: {}", table.name, table.about))?;
            print(out, &format!("  {}", columns.join(", ")))?;
        }
        return Ok(exit::OK);
    }
    let saved = query::Presets::of(&project);
    if args.presets {
        if let Some(problem) = &saved.unreadable {
            return Err(Failure::new(exit::READ, problem.clone()));
        }
        for p in &saved.list {
            print(out, &format!("{}\n  {}", p.name, p.sql.replace('\n', " ")))?;
        }
        return Ok(exit::OK);
    }
    let (title, sql) = match (&args.sql, &args.preset) {
        (Some(sql), _) => ("Query".to_owned(), sql.clone()),
        (None, Some(name)) => {
            let preset = saved.get(name).ok_or_else(|| {
                Failure::new(
                    exit::USAGE,
                    format!(
                        "this project has no saved report named `{name}` (kopercad-cli query --presets lists them)"
                    ),
                )
            })?;
            (preset.name.clone(), preset.sql.clone())
        }
        (None, None) => {
            return Err(Failure::new(
                exit::USAGE,
                "give a query, --preset NAME, --presets or --tables",
            ));
        }
    };
    let result =
        query::run(&project, &sql).map_err(|e| Failure::new(exit::USAGE, e.describe(&sql)))?;
    let section = query::to_section("query", &title, &result);
    let report = novo_reports::ReportOutput {
        report: "query".into(),
        title,
        revision: project.revision(),
        sections: vec![section],
    };
    if let Some(path) = &args.output {
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase);
        let bytes = match extension.as_deref() {
            Some("xlsx") => novo_reports::xlsx_bytes(&[&report])
                .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?,
            Some("csv") => novo_reports::to_csv(
                &report,
                &CsvOptions {
                    delimiter: args.delimiter,
                    ..CsvOptions::default()
                },
            )
            .into_bytes(),
            _ => {
                return Err(Failure::new(
                    exit::USAGE,
                    "the output file must end in .csv or .xlsx",
                ));
            }
        };
        write_output(file, path, &bytes, out)?;
        print(out, &format!("{} rows", result.rows.len()))?;
        return Ok(exit::OK);
    }
    if args.json {
        let rows: Vec<serde_json::Value> = result
            .rows
            .iter()
            .map(|row| {
                let mut map = serde_json::Map::new();
                for (column, value) in result.columns.iter().zip(row) {
                    map.insert(column.name.clone(), query_json(value));
                }
                serde_json::Value::Object(map)
            })
            .collect();
        print(out, &format!("{:#}", serde_json::Value::Array(rows)))?;
        return Ok(exit::OK);
    }
    let rows = report.sections[0].text_rows();
    let mut widths: Vec<usize> = result
        .columns
        .iter()
        .map(|c| c.name.chars().count())
        .collect();
    for row in &rows {
        for (w, cell) in widths.iter_mut().zip(row) {
            *w = (*w).max(cell.chars().count());
        }
    }
    let line = |cells: Vec<&str>| {
        cells
            .iter()
            .zip(&widths)
            .map(|(c, w)| format!("{c:<w$}"))
            .collect::<Vec<_>>()
            .join("  ")
            .trim_end()
            .to_owned()
    };
    print(
        out,
        &line(result.columns.iter().map(|c| c.name.as_str()).collect()),
    )?;
    for row in &rows {
        print(out, &line(row.iter().map(String::as_str).collect()))?;
    }
    print(out, &format!("({} rows)", rows.len()))?;
    Ok(exit::OK)
}

fn query_json(value: &novo_reports::query::QValue) -> serde_json::Value {
    use novo_reports::query::QValue;
    match value {
        QValue::Null => serde_json::Value::Null,
        QValue::Bool(b) => (*b).into(),
        QValue::Int(i) => (*i).into(),
        QValue::Num(n) => {
            serde_json::Number::from_f64(*n).map_or(serde_json::Value::Null, Into::into)
        }
        QValue::Text(t) => t.clone().into(),
    }
}

/// Writes an export file. Never over the input or another project or recovery
/// file (the shared guard in `novo_py::write_export`), atomically, and never
/// silently over a file that was already there:
///
/// - a PDF or DXF that KoperCAD wrote is replaced, with a note;
/// - a PDF or DXF that another program saved since (a viewer's markup, a CAD
///   program's header) is kept: the export goes to the next free
///   `<stem> (n).<ext>` and a note says so, the same rule as the app;
/// - other formats (CSV, Excel, text, PLC files) carry no marker to tell
///   ours from the person's own edits, so the file is replaced and a note
///   says which one.
fn write_output(
    input: &Path,
    output: &Path,
    bytes: &[u8],
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let write = |path: &Path| {
        novo_py::write_export(path, bytes, Some(input))
            .map_err(|e| Failure::new(exit::WRITE, e.to_string()))
    };
    novo_py::check_export_target(output, Some(input))
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
    if !output.is_file() {
        return write(output);
    }
    let kind = if bytes.starts_with(b"%PDF") {
        Marked::Pdf
    } else if novo_interop::dxf::is_written_by_us(bytes) {
        Marked::Dxf
    } else {
        Marked::None
    };
    if kind == Marked::None || is_ours(output, kind) {
        write(output)?;
        return print(out, &format!("note: replaced {}", output.display()));
    }
    let stem = output
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = output
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let path = (2..)
        .map(|n| output.with_file_name(format!("{stem} ({n}).{ext}")))
        .find(|p| !p.is_file() || is_ours(p, kind))
        .expect("an unbounded range has a free name");
    let replaced = path.is_file();
    write(&path)?;
    print(
        out,
        &format!(
            "note: {} was saved by another program and is kept; {} {} instead",
            output.display(),
            if replaced { "replaced" } else { "wrote" },
            path.display()
        ),
    )
}

/// What an export carries that shows KoperCAD wrote it.
#[derive(Clone, Copy, PartialEq)]
enum Marked {
    Pdf,
    Dxf,
    None,
}

/// Whether `path` is a file of `kind` that KoperCAD wrote and nobody saved
/// since: a DXF starts with our producer comment (a CAD program rewrites the
/// header); a PDF has our one Producer and one `%%EOF` (a viewer's markup
/// appends another).
fn is_ours(path: &Path, kind: Marked) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    match kind {
        Marked::Dxf => novo_interop::dxf::is_written_by_us(&bytes[..bytes.len().min(64)]),
        Marked::Pdf => {
            let count = |pattern: &[u8]| {
                bytes
                    .windows(pattern.len())
                    .filter(|w| *w == pattern)
                    .count()
            };
            count(b"/Producer (KoperCAD)") + count(b"/Producer (NovoElectric)") == 1
                && count(b"%%EOF") == 1
        }
        Marked::None => false,
    }
}

/// Writes reports (`ids`; every report when empty) to `output` as .xlsx or
/// .csv, or one report as CSV to `out` when there is no output path.
fn export_reports(
    file: &Path,
    ids: &[&str],
    args: &ReportArgs,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let project = read_machine(file)?;
    let usage = |e: novo_py::ScriptError| Failure::new(exit::USAGE, e.to_string());
    let csv = CsvOptions {
        delimiter: args.delimiter.unwrap_or(','),
        excel_safe: !args.plain_text,
        text_formula: !args.apostrophe,
        ..CsvOptions::default()
    };
    match &args.output {
        Some(path) => {
            if novo_py::is_project_path(path) {
                // Say why before complaining about the file type.
                return write_output(file, path, &[], out).map(|()| exit::OK);
            }
            let format = match ReportFormat::from_path(path).map_err(usage)? {
                ReportFormat::Csv(_) => ReportFormat::Csv(csv),
                xlsx => xlsx,
            };
            let bytes = novo_py::report_bytes_in(&project, ids, format, args.language.as_deref())
                .map_err(usage)?;
            write_output(file, path, &bytes, out)?;
            // A CSV of nothing is only the byte order mark: say so, so an
            // empty file is not taken for a failed export.
            if matches!(format, ReportFormat::Csv(_)) && bytes.len() <= 3 {
                print(out, "Nothing to list in this project: the file has no rows")?;
            }
        }
        None => {
            // On a terminal or in a pipe a byte order mark is only noise.
            let format = ReportFormat::Csv(CsvOptions { bom: false, ..csv });
            let bytes = novo_py::report_bytes_in(&project, ids, format, args.language.as_deref())
                .map_err(usage)?;
            out.write_all(&bytes)
                .map_err(|e| Failure::new(exit::WRITE, format!("cannot write output: {e}")))?;
        }
    }
    Ok(exit::OK)
}

/// The wire production export: the plain job file as CSV (to a `.csv` path
/// or standard output), the whole report as a workbook for `.xlsx`.
fn export_wirecut(args: &ReportArgs, out: &mut dyn Write) -> Result<i32, Failure> {
    let csv_path = args
        .output
        .as_ref()
        .is_none_or(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")));
    if !csv_path {
        return export_reports(&args.file, &["wirecut"], args, out);
    }
    let project = read_machine(&args.file)?;
    let jobs = novo_reports::wire_cut_jobs(&project);
    // The same job file as the app writes: `;` and a byte order mark in a
    // file, nothing but the plain header and rows on standard output. Like
    // the app, no file is written when there is nothing to cut.
    if jobs.is_empty() && args.output.is_some() {
        print(out, "No wires to cut yet: connect two device pins")?;
        return Ok(exit::OK);
    }
    let options = CsvOptions {
        delimiter: args
            .delimiter
            .unwrap_or(if args.output.is_some() { ';' } else { ',' }),
        bom: args.output.is_some(),
        ..CsvOptions::default()
    };
    let text = novo_reports::wire_cut_csv(&jobs, &options);
    match &args.output {
        Some(path) => write_output(&args.file, path, text.as_bytes(), out)?,
        None => out
            .write_all(text.as_bytes())
            .map_err(|e| Failure::new(exit::WRITE, format!("cannot write output: {e}")))?,
    }
    Ok(exit::OK)
}

/// The commissioning report of `file`: its ticked checks from the
/// `commissioning` document, or an untouched list when nothing was ticked
/// yet.
fn commissioning_report(
    file: &Path,
    output: Option<&Path>,
    delimiter: char,
    language: Option<&str>,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let handle = ProjectFile::read_only(file).map_err(|e| read_failure(file, &e))?;
    let project = handle.load().map_err(|e| read_failure(file, &e))?;
    let json = handle
        .sidecar("commissioning")
        .map_err(|e| read_failure(file, &e))?;
    let store = match json {
        None => novo_commissioning::CommissioningStore::new(),
        Some(json) => novo_commissioning::CommissioningStore::from_json(&json).map_err(|e| {
            Failure::new(
                exit::READ,
                format!(
                    "cannot read the commissioning data of {}: {e}",
                    file.display()
                ),
            )
        })?,
    };
    let input = novo_commissioning::to_report_input(
        &project,
        &store,
        novo_reports::commissioning::default_sign_offs(""),
    );
    let report = novo_reports::commissioning::commissioning_report(&input);
    let translator = novo_py::report_translator(&project, language)
        .map_err(|e| Failure::new(exit::USAGE, e.to_string()))?;
    let csv = CsvOptions {
        delimiter,
        ..CsvOptions::default()
    };
    let options = novo_pdf::ReportPdfOptions {
        title: format!("{}, commissioning", project.info().name),
        language: translator.clone(),
        ..Default::default()
    };
    match output {
        Some(path) => {
            let format = match novo_pdf::ReportFileFormat::from_path(path) {
                Some(novo_pdf::ReportFileFormat::Csv(_)) => novo_pdf::ReportFileFormat::Csv(csv),
                Some(format) => format,
                None => {
                    return Err(Failure::new(
                        exit::USAGE,
                        "give an output ending in .pdf, .csv or .xlsx",
                    ));
                }
            };
            let bytes = novo_pdf::report_bytes(&report, format, &options)
                .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
            write_output(file, path, &bytes, out)?;
        }
        None => {
            let csv = CsvOptions { bom: false, ..csv };
            let report = novo_reports::i18n::translate_output(&report, &translator);
            out.write_all(novo_reports::to_csv(&report, &csv).as_bytes())
                .map_err(|e| Failure::new(exit::WRITE, format!("cannot write output: {e}")))?;
        }
    }
    Ok(exit::OK)
}

fn export_labels(args: &LabelArgs, out: &mut dyn Write) -> Result<i32, Failure> {
    let usage = |m: String| Failure::new(exit::USAGE, m);
    let layout = novo_reports::LabelLayout::parse(&args.layout).ok_or_else(|| {
        usage(format!(
            "unknown label layout `{}` (generic or brother)",
            args.layout
        ))
    })?;
    for kind in &args.kinds {
        if !novo_reports::Labels::KINDS.contains(&kind.as_str()) {
            return Err(usage(format!(
                "unknown label kind `{kind}` ({})",
                novo_reports::Labels::KINDS.join(", ")
            )));
        }
    }
    if layout == novo_reports::LabelLayout::Brother && args.kinds.len() != 1 {
        return Err(usage(format!(
            "the brother layout holds one kind of label per file: pick one with -k ({})",
            novo_reports::Labels::KINDS.join(", ")
        )));
    }
    let project = read_machine(&args.file)?;
    let labels = novo_reports::Report::generate(&novo_reports::Labels, &project);
    let kinds: Vec<&str> = args.kinds.iter().map(String::as_str).collect();
    let mut text = novo_reports::labels_csv(&labels, &kinds, layout);
    match &args.output {
        Some(path) => {
            if novo_py::is_project_path(path) {
                return write_output(&args.file, path, &[], out).map(|()| exit::OK);
            }
            // The file is a CSV job file; a workbook or PDF name would hold
            // CSV bytes under the wrong type.
            if path.extension().is_some_and(|e| {
                ["xlsx", "xlsm", "xls", "pdf"]
                    .iter()
                    .any(|x| e.eq_ignore_ascii_case(x))
            }) {
                return Err(usage(format!(
                    "labels are written as CSV: give an output ending in .csv, not {}",
                    path.display()
                )));
            }
            write_output(&args.file, path, text.as_bytes(), out)?;
        }
        None => {
            // A byte order mark is only noise on a terminal or in a pipe.
            if let Some(stripped) = text.strip_prefix('\u{feff}') {
                text = stripped.to_owned();
            }
            out.write_all(text.as_bytes())
                .map_err(|e| Failure::new(exit::WRITE, format!("cannot write output: {e}")))?;
        }
    }
    Ok(exit::OK)
}

/// The PDF of the given pages (all when empty), drawn with the symbol
/// library's artwork.
fn pdf(project: &Project, pages: &[String]) -> Result<Vec<u8>, Failure> {
    let mut options = PdfOptions::default();
    if !pages.is_empty() {
        let mut ids = Vec::new();
        for name in pages {
            let page = project
                .pages()
                .find(|p| &p.name == name)
                .ok_or_else(|| Failure::new(exit::USAGE, format!("there is no page `{name}`")))?;
            ids.push(page.id);
        }
        options.pages = PageSet::Pages(ids);
    }
    let library = novo_py::library().map_err(|e| Failure::new(exit::UNAVAILABLE, e.to_string()))?;
    let art = LibraryArt::new(library, options.style.symbol);
    // The cross references the canvas shows, printed the same way.
    let xref = novo_xref::XrefIndex::build(project, library);
    options.notes = project
        .pages()
        .map(|p| {
            let notes = xref.labels_on_page(p.id).into_iter().map(note_of);
            (p.id, notes.collect())
        })
        .collect();
    novo_pdf::export_pdf_with_art(project, &options, &art)
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))
}

/// A cross-reference label as a note: a coil's contact image becomes the
/// contact table, its warnings stay text below it.
fn note_of(l: novo_xref::Label) -> SymbolNote {
    use novo_xref::ContactKind;
    let glyph_of = |kind| match kind {
        ContactKind::Power => NoteGlyph::Power,
        ContactKind::NormallyClosed => NoteGlyph::NormallyClosed,
        ContactKind::Changeover => NoteGlyph::Changeover,
        ContactKind::NormallyOpen | ContactKind::Other => NoteGlyph::NormallyOpen,
    };
    let rows: Vec<NoteRow> = l
        .rows
        .iter()
        .map(|r| NoteRow {
            target: Some(r.symbol),
            ..NoteRow::new(glyph_of(r.kind), &r.pins, &r.location)
        })
        .chain(l.spare.iter().map(|r| NoteRow {
            spare: true,
            ..NoteRow::new(glyph_of(r.kind), &r.pins, "spare")
        }))
        .collect();
    let mut lines = if rows.is_empty() {
        l.lines.clone()
    } else {
        l.extra_lines().to_vec()
    };
    if !rows.is_empty() {
        lines.extend(l.spare_more_line());
    }
    SymbolNote {
        symbol: l.symbol,
        lines,
        warning: l.warning,
        anchor: match l.anchor {
            novo_xref::LabelAnchor::Below => NoteAnchor::Below,
            novo_xref::LabelAnchor::Right => NoteAnchor::Right,
        },
        rows,
        density: NoteDensity::default(),
        fade: Default::default(),
    }
}

/// The pages to export (all when `names` is empty), as (name, id).
fn select_pages(project: &Project, names: &[String]) -> Result<Vec<(String, PageId)>, Failure> {
    if names.is_empty() {
        return Ok(project.pages().map(|p| (p.name.clone(), p.id)).collect());
    }
    names
        .iter()
        .map(|name| {
            project
                .pages()
                .find(|p| &p.name == name)
                .map(|p| (p.name.clone(), p.id))
                .ok_or_else(|| Failure::new(exit::USAGE, format!("there is no page `{name}`")))
        })
        .collect()
}

/// A page name as a file name: path separators and other characters
/// Windows refuses are replaced.
fn file_stem(name: &str) -> String {
    let stem: String = name
        .chars()
        .map(|c| {
            if "\\/:*?\"<>|".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    if stem.trim().is_empty() {
        "page".into()
    } else {
        stem
    }
}

/// The enclosure named by `tag`, or the only enclosure that has a plate.
fn pick_enclosure(
    project: &Project,
    tag: Option<&str>,
) -> Result<(novo_core::StructureId, novo_core::DeviceTag), Failure> {
    let usage = |text: String| Failure::new(exit::USAGE, text);
    let with_plate: Vec<_> = project
        .structures()
        .filter(|s| s.enclosure && s.plate.is_some())
        .collect();
    let chosen = match tag {
        Some(tag) => {
            let wanted = tag.trim().to_lowercase();
            let all = project.structures().filter(|s| s.enclosure);
            let found = all
                .into_iter()
                .find(|s| s.tag.to_string().to_lowercase() == wanted);
            found.ok_or_else(|| usage(format!("there is no enclosure `{tag}`")))?
        }
        None => match with_plate.as_slice() {
            [one] => one,
            [] => return Err(usage("no enclosure has a mounting plate".into())),
            _ => {
                let tags: Vec<String> = with_plate.iter().map(|s| s.tag.to_string()).collect();
                return Err(usage(format!(
                    "several enclosures have a plate, pick one with --enclosure: {}",
                    tags.join(", ")
                )));
            }
        },
    };
    Ok((chosen.id, chosen.tag.clone()))
}

/// The plate PDF of one enclosure: the one named by `tag`, or the only
/// enclosure that has a plate.
/// What an export that writes drawings can be asked to write.
enum OutputKind {
    Pdf,
    Dxf,
}

/// `.pdf` or `.dxf` (any case); anything else is refused, so a file named
/// `.dxf` never holds a PDF and the other way round.
fn output_kind(output: &Path, command: &str) -> Result<OutputKind, Failure> {
    if novo_py::is_project_path(output) {
        // `write_output` says why a project file is never overwritten.
        return Ok(OutputKind::Pdf);
    }
    match output
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("pdf") => Ok(OutputKind::Pdf),
        Some("dxf") => Ok(OutputKind::Dxf),
        _ => Err(Failure::new(
            exit::USAGE,
            format!(
                "`kopercad-cli {command}` writes a .pdf or a .dxf: {} is neither",
                output.display()
            ),
        )),
    }
}

/// `output` must be a `.pdf`: these commands have no other format.
fn pdf_only(output: &Path, command: &str) -> Result<(), Failure> {
    if novo_py::is_project_path(output) {
        return Ok(());
    }
    match output
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("pdf") => Ok(()),
        _ => Err(Failure::new(
            exit::USAGE,
            format!(
                "`kopercad-cli {command}` writes a PDF: give a .pdf output, not {}",
                output.display()
            ),
        )),
    }
}

/// `plate.dxf` for sheet 0, `plate 2.dxf`, `plate 3.dxf` for the next sheets
/// (the names the app gives them).
fn numbered(output: &Path, sheet: usize) -> PathBuf {
    if sheet == 0 {
        return output.to_owned();
    }
    let stem = output
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = output
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    output.with_file_name(format!("{stem} {}.{ext}", sheet + 1))
}

fn plate_pdf(project: &Project, tag: Option<&str>) -> Result<Vec<u8>, Failure> {
    let (id, tag) = pick_enclosure(project, tag)?;
    let (docs, _table) = novo_layout::model::plate_documents(project, id)
        .ok_or_else(|| Failure::new(exit::USAGE, format!("{tag} has no mounting plate")))?;
    Ok(novo_pdf::plate::export_plate_pdf(
        &docs,
        &project.info().name,
    ))
}

/// Writes the pages as DXF: one `.dxf` file when `output` ends in `.dxf`
/// (exactly one page), otherwise one file per page in the directory.
fn export_plc(
    project: &Project,
    input: &Path,
    format: &str,
    output: &Path,
    spares: bool,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let format = novo_plc::link::LinkFormat::from_key(format).ok_or_else(|| {
        Failure::new(
            exit::USAGE,
            format!("unknown format {format:?}: use csv, plcopen, tia, studio5000 or hardware"),
        )
    })?;
    let library = novo_py::library().map_err(|e| Failure::new(exit::UNAVAILABLE, e.to_string()))?;
    let index = novo_plc::PlcIndex::build(project, library);
    if index.cards().is_empty() {
        return Err(Failure::new(exit::USAGE, "the project has no PLC cards"));
    }
    let options = novo_plc::link::ExportOptions {
        include_spares: spares,
        stamp: String::new(),
        project: project.info().name.clone(),
    };
    let exported = novo_plc::link::export(project, &index, format, &options);
    std::fs::create_dir_all(output).map_err(|e| {
        Failure::new(
            exit::WRITE,
            format!("cannot create {}: {e}", output.display()),
        )
    })?;
    let stem = file_stem(&input.file_stem().unwrap_or_default().to_string_lossy());
    for file in &exported.files {
        let name = if file.suffix.is_empty() {
            format!("{stem} PLC.{}", file.extension)
        } else {
            format!("{stem} PLC {}.{}", file_stem(&file.suffix), file.extension)
        };
        // Only an earlier export of ours is replaced; a file with the same
        // name that anyone else saved stays and the new one takes `... 2`.
        let wanted = output.join(&name);
        let mut path = wanted.clone();
        for n in 2.. {
            let ours = std::fs::read(&path)
                .map_or(true, |old| novo_plc::link::is_own_export(format, &old));
            if ours {
                break;
            }
            path = output.join(match name.rsplit_once('.') {
                Some((base, ext)) => format!("{base} {n}.{ext}"),
                None => format!("{name} {n}"),
            });
        }
        write_output(input, &path, &file.bytes, out)?;
        if path != wanted {
            print(
                out,
                &format!(
                    "note: {} is not an export of ours, so it was kept",
                    wanted.display()
                ),
            )?;
        }
        print(out, &format!("{} ({} tags)", path.display(), file.tags))?;
    }
    for warning in &exported.warnings {
        print(out, &format!("note: {warning}"))?;
    }
    let tool = match format {
        novo_plc::link::LinkFormat::PlcOpen => Some("CODESYS"),
        novo_plc::link::LinkFormat::Tia => Some("TIA Portal"),
        novo_plc::link::LinkFormat::Studio5000 => Some("Studio 5000"),
        _ => None,
    };
    if let Some(tool) = tool {
        print(
            out,
            &format!("note: not yet tried in {tool}; import it into a test project first"),
        )?;
    }
    Ok(())
}

fn export_dxf(
    project: &Project,
    input: &Path,
    output: &Path,
    names: &[String],
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let pages = select_pages(project, names)?;
    let library = novo_py::library().map_err(|e| Failure::new(exit::UNAVAILABLE, e.to_string()))?;
    let style = novo_pdf::print_style();
    let art = LibraryArt::new(library, style.symbol);
    let render = |id: PageId| {
        let drawing = novo_interop::bridge::page_drawing(project, id, &art, style)
            .ok_or_else(|| Failure::new(exit::USAGE, "the page does not exist"))?;
        Ok::<_, Failure>(novo_interop::dxf::write_dxf(&drawing))
    };
    let single = output
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("dxf"));
    if single {
        let [(_, id)] = pages.as_slice() else {
            return Err(Failure::new(
                exit::USAGE,
                "a .dxf output holds one page: pick it with --page, or give a directory",
            ));
        };
        return write_output(input, output, render(*id)?.as_bytes(), out);
    }
    std::fs::create_dir_all(output).map_err(|e| {
        Failure::new(
            exit::WRITE,
            format!("cannot create {}: {e}", output.display()),
        )
    })?;
    let mut used = std::collections::HashSet::new();
    for (name, id) in pages {
        let mut stem = file_stem(&name);
        while !used.insert(stem.to_lowercase()) {
            stem.push('_');
        }
        write_output(
            input,
            &output.join(format!("{stem}.dxf")),
            render(id)?.as_bytes(),
            out,
        )?;
    }
    Ok(())
}

fn info_text(p: &Project, path: &Path) -> String {
    let mut lines = vec![
        format!("Project:     {}", p.info().name),
        format!("File:        {}", path.display()),
    ];
    if !p.info().description.is_empty() {
        lines.push(format!("Description: {}", p.info().description));
    }
    let pages = p.pages_in_order();
    lines.push(format!("Pages:       {}", pages.len()));
    for page in pages {
        if page.title.is_empty() {
            lines.push(format!("  {}", page.name));
        } else {
            lines.push(format!("  {}  {}", page.name, page.title));
        }
    }
    lines.push(format!("Devices:     {}", p.devices().count()));
    lines.push(format!("Symbols:     {}", p.symbols().count()));
    lines.push(format!("Wires:       {}", p.wires().count()));
    lines.push(format!("Nets:        {}", p.netlist().nets().len()));
    lines.push(format!("Potentials:  {}", p.potentials().count()));
    lines.push(format!("Terminals:   {}", p.terminals().count()));
    lines.push(format!("Cables:      {}", p.cables().count()));
    lines.push(format!("Parts:       {}", p.parts().count()));
    lines.join("\n")
}

fn severity_name(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    }
}

fn page_name(project: &Project, problem: &Problem) -> Option<String> {
    problem
        .page
        .and_then(|id| project.page(id))
        .map(|p| p.name.clone())
}

fn problem_text(project: &Project, problem: &Problem) -> String {
    let at = page_name(project, problem)
        .map(|name| format!(" (page {name})"))
        .unwrap_or_default();
    format!(
        "{:<8}{}: {}{at}",
        severity_name(problem.severity),
        problem.kind.label(),
        problem.message
    )
}
