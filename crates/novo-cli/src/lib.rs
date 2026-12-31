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

use clap::Parser;

mod addon_keys;
mod addons;
mod audit;
mod cli;
mod commands;
mod eplan;
mod font_pack;
mod macros;
mod parts;
mod qa;
mod testuser;
mod userdata;

use cli::{Cli, Cmd, Export, Import, Revisions};
use commands::export::{interchange, pdf, plate, reports};
use commands::{
    calc, check, commissioning, example, import, info, lesson, manual, query, revisions,
};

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
        Cmd::RemoveUserData(options) => userdata::run(options, out),
        Cmd::Manual { dir, images } => manual::manual(&dir, images.as_deref(), out),
        Cmd::Compare { before, after } => info::compare(before, after, out),
        Cmd::Info { file, json } => info::info(file, json, out),
        Cmd::Query {
            file,
            sql,
            preset,
            presets,
            tables,
            output,
            json,
            delimiter,
        } => query::query_command(
            &file,
            query::QueryArgs {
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
        } => commissioning::commissioning_report(
            &file,
            output.as_deref(),
            delimiter,
            language.as_deref(),
            out,
        ),
        Cmd::Export(export) => dispatch_export(export, out),
        Cmd::ConvertDwg {
            file,
            output,
            converter,
        } => interchange::convert_dwg(file, output, converter, out),
        Cmd::Revisions(Revisions::List { file, json }) => revisions::list(file, json, out),
        Cmd::Revisions(Revisions::Diff {
            file,
            from,
            to,
            json,
        }) => revisions::diff(file, from, to, json, out),
        Cmd::Import(Import::Sheet {
            project,
            sheet,
            json,
            output,
            resolve,
            skip,
        }) => import::import_sheet(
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
        }) => import::import_eplan(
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
        }) => import::import_crane(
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
        } => calc::calc(&file, tables.as_deref(), pairs.as_deref(), json, out),
        Cmd::Check { file, json } => check::check(file, json, out),
        Cmd::Example(command) => example::run(command, out),
        Cmd::Lesson(command) => lesson::run(command, out),
    }
}

fn dispatch_export(command: Export, out: &mut dyn Write) -> Result<i32, Failure> {
    match command {
        Export::Eplan { file, output } => interchange::eplan(file, output, out),
        Export::Json { file, output } => interchange::json(file, output, out),
        Export::Aml { file, output } => interchange::aml(file, output, out),
        Export::Labels(args) => reports::export_labels(&args, out),
        Export::Bom(args) => reports::export_reports(&args.file, &["bom"], &args, out),
        Export::Devices(args) => reports::export_reports(&args.file, &["devices"], &args, out),
        Export::Wires(args) => reports::export_reports(&args.file, &["wires"], &args, out),
        Export::Queries(args) => reports::export_reports(&args.file, &["queries"], &args, out),
        Export::Cutlist(args) => reports::export_reports(&args.file, &["cutlist"], &args, out),
        Export::Wirecut(args) => reports::export_wirecut(&args, out),
        Export::Terminals(args) => reports::export_reports(&args.file, &["terminals"], &args, out),
        Export::Toc(args) => reports::export_reports(&args.file, &["toc"], &args, out),
        Export::Cables(args) => reports::export_reports(&args.file, &["cableschedule"], &args, out),
        Export::Plugs(args) => reports::export_reports(&args.file, &["plugs"], &args, out),
        Export::SingleLine(args) => {
            reports::export_reports(&args.file, &["singleline"], &args, out)
        }
        Export::Reports { file, output } => reports::workbook(file, output, out),
        Export::Pdf {
            file,
            output,
            pages,
        } => pdf::drawing_set(file, output, pages, out),
        Export::Plate {
            file,
            output,
            enclosure,
        } => plate::plate(file, output, enclosure, out),
        Export::DrillPlan {
            file,
            output,
            enclosure,
        } => plate::drill_plan(file, output, enclosure, out),
        Export::Template {
            file,
            output,
            enclosure,
            paper,
            cards,
            scale_check,
        } => plate::template(file, output, enclosure, paper, cards, scale_check, out),
        Export::Plc {
            file,
            format,
            output,
            spares,
        } => {
            let project = commands::read(&file)?;
            interchange::export_plc(&project, &file, &format, &output, spares, out)?;
            Ok(exit::OK)
        }
        Export::Dxf {
            file,
            output,
            pages,
        } => {
            let project = commands::read(&file)?;
            interchange::export_dxf(&project, &file, &output, &pages, out)?;
            Ok(exit::OK)
        }
        Export::Glb {
            file,
            output,
            enclosure,
        } => {
            let project = commands::read(&file)?;
            interchange::export_glb(&project, &file, &output, enclosure.as_deref(), out)?;
            Ok(exit::OK)
        }
        Export::Step {
            file,
            output,
            enclosure,
        } => {
            let project = commands::read(&file)?;
            interchange::export_step(&project, &file, &output, enclosure.as_deref(), out)?;
            Ok(exit::OK)
        }
    }
}
