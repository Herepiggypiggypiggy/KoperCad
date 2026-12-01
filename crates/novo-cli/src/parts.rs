//! `kopercad-cli parts`: bulk import of the catalog files in one folder (the
//! inbox) into the user's parts catalog. Reads only the inbox and writes only
//! the catalog, its `.bak` and `import-report.txt`; no network.

use std::io::Write;
use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};
use novo_parts::{
    Bundle, BundleMode, Catalog, Choices, EtimModel, ExportOptions, InboxOptions, LocalLibrary,
    default_inbox, default_library_root, export_bundle, import_inbox, maker_guide, prepare_inbox,
    user_catalog_path,
};

use crate::{Failure, exit, print};

#[derive(Debug, Args)]
pub(crate) struct Where {
    /// Folder holding the downloaded catalog files, one subfolder per maker.
    /// Default: `inbox` next to the catalog (`%APPDATA%\KoperCAD\inbox`).
    #[arg(long, value_name = "DIR", global = true)]
    inbox: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Parts {
    /// Read every BMEcat, CSV and ZIP in the inbox, check the parts and merge
    /// them into the parts catalog. Safe to run again.
    Import {
        #[command(flatten)]
        at: Where,
        /// The catalog file to update. Default: the user's parts catalog.
        #[arg(long, value_name = "FILE")]
        catalog: Option<PathBuf>,
        /// Read and report only; change nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Create the inbox with one folder per maker.
    Prepare {
        #[command(flatten)]
        at: Where,
    },
    /// Install the ETIM release you downloaded from ETIM International, so
    /// ETIM codes in BMEcat files (feature EF..., unit EU..., value EV...)
    /// are read as words. Name its ZIP, its folder or a CSV file; without a
    /// name, show which release is installed. KoperCAD does not ship ETIM.
    Etim {
        /// The release: a ZIP, a folder of CSV files, or one CSV file.
        path: Option<PathBuf>,
        /// The catalog the release is kept beside. Default: the user's.
        #[arg(long, value_name = "FILE")]
        catalog: Option<PathBuf>,
    },
    /// Check how well KoperCAD reads STEP models: for every `.stp`, `.step` or `.p21` file (also inside ZIPs) in a
    /// folder, say whether it reads cleanly, what is approximated or missing, its
    /// size, its product names and colours. Reads only; the files stay where they
    /// are. Exit 1 when a file cannot be read.
    StepHealth {
        /// The folder of STEP files. Default: `KOPERCAD_STEP_SAMPLES`, else
        /// `Documents\KoperCAD-tests\step-samples`.
        dir: Option<PathBuf>,
        /// Also write the report here as Markdown (`.md`).
        #[arg(long, value_name = "FILE")]
        report: Option<PathBuf>,
    },
    /// Split a STEP model into its parts and say what each one is (wheel, drum, hook block, ...),
    /// guessed from its name, with its size. This is what the crane picture will use when you
    /// give it your own crane model. Reads only; the file stays where it is. Exit 3 when it
    /// cannot be read.
    #[command(name = "step-parts")]
    CraneModel {
        /// The STEP file (`.stp`, `.step` or `.p21`).
        file: PathBuf,
        /// Also write the list here as Markdown (`.md`).
        #[arg(long, value_name = "FILE")]
        report: Option<PathBuf>,
    },
    /// Which file to download from which maker, and what needs a login.
    Guide {
        #[command(flatten)]
        at: Where,
    },
    /// Write your parts, and optionally their CAD files, into one bundle file
    /// to move to another computer (`--backup`) or to give to a colleague.
    /// A shared bundle holds only the parts you wrote yourself.
    ExportLibrary {
        /// The bundle file to write (`.kcpl`).
        out: PathBuf,
        /// Everything, including the files from makers' sites, for your own
        /// use on another computer. Without it only your own parts go in.
        #[arg(long)]
        backup: bool,
        /// Put CAD files in the bundle. A shared bundle also needs
        /// `--files-are-mine`.
        #[arg(long)]
        files: bool,
        /// Confirm that the CAD files are yours to share: you made them, or
        /// the maker allows passing them on.
        #[arg(long)]
        files_are_mine: bool,
        /// The catalog file to read. Default: the user's parts catalog.
        #[arg(long, value_name = "FILE")]
        catalog: Option<PathBuf>,
        /// The parts library folder. Default: the user's library.
        #[arg(long, value_name = "DIR")]
        library: Option<PathBuf>,
    },
    /// Read a bundle written by `export-library` into your catalog and library.
    ImportLibrary {
        /// The bundle file.
        bundle: PathBuf,
        /// Say what would change; change nothing.
        #[arg(long)]
        dry_run: bool,
        /// Replace a part that exists with different data (default: keep yours).
        #[arg(long)]
        replace: bool,
        /// Confirm that a backup bundle is your own. Needed before its files
        /// from makers' sites are stored.
        #[arg(long)]
        confirm_own_backup: bool,
        /// The catalog file to update. Default: the user's parts catalog.
        #[arg(long, value_name = "FILE")]
        catalog: Option<PathBuf>,
        /// The parts library folder. Default: the user's library.
        #[arg(long, value_name = "DIR")]
        library: Option<PathBuf>,
    },
}

fn inbox(at: &Where) -> Result<PathBuf, Failure> {
    at.inbox
        .clone()
        .or_else(default_inbox)
        .ok_or_else(|| Failure::new(exit::READ, "no profile folder; name one with --inbox"))
}

fn fail(code: i32, e: impl std::fmt::Display) -> Failure {
    Failure::new(code, e.to_string())
}

pub(crate) fn run(cmd: Parts, out: &mut dyn Write) -> Result<i32, Failure> {
    match cmd {
        Parts::Prepare { at } => {
            let dir = inbox(&at)?;
            let made = prepare_inbox(&dir).map_err(|e| fail(exit::WRITE, e))?;
            print(out, &format!("Inbox: {}", dir.display()))?;
            print(out, &format!("{} new folders.", made.len()))?;
            Ok(exit::OK)
        }
        Parts::Etim { path, catalog } => {
            let dir = EtimModel::dir_for(catalog.as_deref()).ok_or_else(|| {
                Failure::new(
                    exit::READ,
                    "no profile folder; name a catalog with --catalog",
                )
            })?;
            let Some(path) = path else {
                match EtimModel::load_installed(&dir) {
                    Some(m) => print(out, &format!("Installed: {}", m.summary()))?,
                    None => print(
                        out,
                        "No ETIM release is installed. Download one from ETIM International and run `kopercad-cli parts etim <file or folder>`.",
                    )?,
                }
                return Ok(exit::OK);
            };
            let model = EtimModel::install(&path, &dir).map_err(|e| fail(exit::READ, e))?;
            print(out, &format!("Installed: {}", model.summary()))?;
            print(out, &format!("Kept in {}", dir.display()))?;
            Ok(exit::OK)
        }
        Parts::StepHealth { dir, report } => {
            let dir = dir
                .or_else(novo_interop::part3d::health::default_samples_folder)
                .ok_or_else(|| Failure::new(exit::READ, "no Documents folder; name a folder"))?;
            if !dir.is_dir() {
                return Err(Failure::new(
                    exit::READ,
                    format!("{} is not a folder", dir.display()),
                ));
            }
            let results = novo_interop::part3d::health::health_of_folder(&dir);
            let md = novo_interop::part3d::health::markdown_report(&results, &dir);
            print(out, &md)?;
            if let Some(path) = report {
                std::fs::write(&path, &md).map_err(|e| fail(exit::WRITE, e))?;
            }
            let bad = results
                .iter()
                .any(|(_, h)| h.verdict == novo_interop::part3d::health::Verdict::Unreadable);
            Ok(if bad { exit::PROBLEMS } else { exit::OK })
        }
        Parts::CraneModel { file, report } => {
            let text = std::fs::read_to_string(&file).map_err(|e| fail(exit::READ, e))?;
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let (parts, _) = novo_interop::part3d::build::placed_crane_parts(
                &text,
                &cancel,
                &novo_interop::part3d::build::Progress::new(),
                std::time::Duration::from_secs(150),
            )
            .map_err(|e| Failure::new(exit::READ, format!("{}: {e}", file.display())))?;
            let md = novo_interop::part3d::crane_roles::parts_report(&parts);
            print(out, &md)?;
            if let Some(path) = report {
                std::fs::write(&path, &md).map_err(|e| fail(exit::WRITE, e))?;
            }
            Ok(exit::OK)
        }
        Parts::Guide { at } => {
            let dir = inbox(&at)?;
            let have: Vec<String> = novo_parts::RECIPES
                .iter()
                .filter(|r| has_files(&dir, r.manufacturer))
                .map(|r| r.manufacturer.to_owned())
                .collect();
            print(out, &format!("Put downloads in: {}\n", dir.display()))?;
            for l in maker_guide(&have) {
                print(out, &l)?;
            }
            Ok(exit::OK)
        }
        Parts::ExportLibrary {
            out: target,
            backup,
            files,
            files_are_mine,
            catalog,
            library,
        } => {
            let (catalog_path, cat) = load_catalog(catalog)?;
            let lib = open_library(library);
            let mode = if backup {
                BundleMode::Backup
            } else {
                BundleMode::Share
            };
            let opts = ExportOptions {
                mode,
                include_files: files || backup,
                files_are_shareable: files_are_mine,
                today: today(),
                app_version: env!("CARGO_PKG_VERSION").to_owned(),
            };
            let r = export_bundle(&cat, lib.as_ref(), &opts, &target)
                .map_err(|e| fail(exit::WRITE, e))?;
            print(
                out,
                &format!(
                    "Wrote {} ({} parts, {} files) from {}.",
                    target.display(),
                    r.parts,
                    r.files,
                    catalog_path.display()
                ),
            )?;
            if r.listed_only > 0 {
                print(
                    out,
                    &format!(
                        "{} parts from makers' catalogs are listed by order number only.",
                        r.listed_only
                    ),
                )?;
            }
            for n in &r.notes {
                print(out, n)?;
            }
            Ok(exit::OK)
        }
        Parts::ImportLibrary {
            bundle,
            dry_run,
            replace,
            confirm_own_backup,
            catalog,
            library,
        } => {
            let (catalog_path, mut cat) = load_catalog(catalog)?;
            let lib = open_library(library);
            let mut b = Bundle::open(&bundle).map_err(|e| fail(exit::READ, e))?;
            print(
                out,
                &format!(
                    "{} bundle from {}: {}",
                    match b.manifest.mode {
                        BundleMode::Share => "Shared",
                        BundleMode::Backup => "Backup",
                    },
                    b.manifest.created,
                    b.manifest.notice
                ),
            )?;
            let p = b.preview(&cat, lib.as_ref());
            print(
                out,
                &format!(
                    "{} new parts, {} the same, {} different from yours; {} files ({} new).",
                    p.new_parts.len(),
                    p.same,
                    p.different.len(),
                    p.files,
                    p.files_new
                ),
            )?;
            if !b.manifest.needs.is_empty() {
                print(
                    out,
                    &format!(
                        "{} parts the sender used are not included; import them from the maker.",
                        b.manifest.needs.len()
                    ),
                )?;
            }
            if dry_run {
                return Ok(exit::OK);
            }
            let choices = Choices {
                replace_different: replace,
                confirmed_own_backup: confirm_own_backup,
            };
            let done = b
                .apply(&mut cat, lib.as_ref(), &choices)
                .map_err(|e| fail(exit::PROBLEMS, e))?;
            cat.save(&catalog_path).map_err(|e| fail(exit::WRITE, e))?;
            print(
                out,
                &format!(
                    "Added {}, replaced {}, kept {} of yours that differ, {} files stored.",
                    done.added, done.replaced, done.kept, done.files_stored
                ),
            )?;
            for n in &done.notes {
                print(out, n)?;
            }
            Ok(if done.notes.is_empty() {
                exit::OK
            } else {
                exit::PROBLEMS
            })
        }
        Parts::Import {
            at,
            catalog,
            dry_run,
        } => {
            let dir = inbox(&at)?;
            let fresh = !dir.exists();
            prepare_inbox(&dir).map_err(|e| fail(exit::WRITE, e))?;
            let opts = InboxOptions {
                today: today(),
                dry_run,
            };
            let report =
                import_inbox(&dir, catalog.as_deref(), &opts).map_err(|e| fail(exit::READ, e))?;
            let text = report.render();
            print(out, &text)?;
            if !dry_run {
                let target = catalog.or_else(user_catalog_path);
                if let Some(folder) = target.as_deref().and_then(Path::parent) {
                    let _ = std::fs::write(folder.join("import-report.txt"), &text);
                }
            }
            if fresh || report.total_read() == 0 {
                print(
                    out,
                    &format!(
                        "\nNo catalog files were found. Put downloads in {} (run `kopercad-cli parts guide` for where to get them) and run this again.",
                        dir.display()
                    ),
                )?;
                return Ok(exit::PROBLEMS);
            }
            Ok(exit::OK)
        }
    }
}

/// The catalog file and its parts; a catalog that does not exist yet is empty.
fn load_catalog(path: Option<PathBuf>) -> Result<(PathBuf, Catalog), Failure> {
    let path = path.or_else(user_catalog_path).ok_or_else(|| {
        Failure::new(
            exit::READ,
            "no profile folder; name a catalog with --catalog",
        )
    })?;
    let catalog = if path.exists() {
        Catalog::load(&path).map_err(|e| fail(exit::READ, e))?
    } else {
        Catalog::new()
    };
    Ok((path, catalog))
}

fn open_library(path: Option<PathBuf>) -> Option<LocalLibrary> {
    path.or_else(default_library_root).map(LocalLibrary::at)
}

fn has_files(inbox: &Path, maker: &str) -> bool {
    std::fs::read_dir(inbox)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter(|e| {
            novo_parts::recipe_for(&e.file_name().to_string_lossy().replace('-', " "))
                .is_some_and(|r| r.manufacturer == maker)
        })
        .any(|e| {
            std::fs::read_dir(e.path())
                .map(|d| d.flatten().next().is_some())
                .unwrap_or(false)
        })
}

fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}
