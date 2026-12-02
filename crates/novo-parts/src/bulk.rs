//! Bulk import of everything in one folder (the "inbox"), for the
//! user-run `kopercad-cli parts import`.
//!
//! The user drops the catalog files they obtained from the makers or from a
//! wholesaler (BMEcat XML, CSV tables, or ZIPs holding BMEcat) into
//! `inbox/<maker>/`. One run reads every file through the same readers and
//! maker recipes as the one-click import, checks each part, merges the
//! parts into the user's catalog and returns a report per maker.
//!
//! Nothing here touches the network: the files are the user's own downloads,
//! so the limits in `docs/PARTS-LIBRARY-DESIGN.md` (no crawl, no bulk fetch)
//! hold. Re-running is safe: a part is identified by maker and order number,
//! so the same file again changes nothing, and a newer file updates.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::bmecat::{BmecatRead, read_bmecat};
use crate::cadmatch::CadLinks;
use crate::catalog::{Catalog, CatalogError, CatalogPart, user_catalog_path};
use crate::csv::import_catalog;
use crate::dataportal::{PORTAL_SOURCE, PortalFile, looks_like_portal, read_portal};
use crate::etim::EtimModel;
use crate::import::{decode_text, looks_like_bmecat, read_zip};
use crate::library::FileKind;
use crate::quality::{Grade, assess};
use crate::recipes::{ApplyContext, GENERIC, Login, MakerRecipe, RECIPES};
use crate::search::normalize_code;

/// Largest plausible outer size of a part, in mm (a cabinet is ~2200).
const MAX_DIMENSION_MM: f64 = 3000.0;
/// Most per-file lines of one kind in the report.
const MAX_DROPPED_LINES: usize = 5;

#[derive(Debug, Error)]
pub enum InboxError {
    #[error("cannot read {}: {}", path.display(), crate::plain::plain_io_error(source))]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error("no profile folder is known, so there is no default place for the catalog")]
    NoProfile,
}

/// What a run does.
#[derive(Debug, Clone, Default)]
pub struct InboxOptions {
    /// Date stored in the parts' provenance, `2026-10-16`.
    pub today: String,
    /// Read and report, change nothing.
    pub dry_run: bool,
}

/// Counts for one maker.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MakerSummary {
    pub files: usize,
    /// Parts read (after dropping duplicates inside the run).
    pub read: usize,
    pub added: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub no_dimensions: usize,
    pub no_etim: usize,
    pub no_price: usize,
    pub no_terminals: usize,
    pub good: usize,
    pub fair: usize,
    pub poor: usize,
    /// Parts with at least one warning.
    pub flagged: usize,
}

/// The result of a run.
#[derive(Debug, Clone, Default)]
pub struct InboxReport {
    pub makers: BTreeMap<String, MakerSummary>,
    /// Files that held no parts, with why.
    pub rejected: Vec<String>,
    /// Files left alone on purpose (geometry, readmes, spreadsheets).
    pub ignored: Vec<String>,
    /// Per-part warnings, `maker order: text`, capped for display.
    pub warnings: Vec<String>,
    /// Recipe lines (unmapped features and so on).
    pub notes: Vec<String>,
    pub dry_run: bool,
    pub catalog_size: usize,
    /// CAD file names the makers' catalogs list for the parts read, kept so
    /// Add CAD files can tell a downloaded file belongs to a part.
    pub cad_files_listed: usize,
}

impl InboxReport {
    pub fn total_read(&self) -> usize {
        self.makers.values().map(|m| m.read).sum()
    }

    pub fn total_added(&self) -> usize {
        self.makers.values().map(|m| m.added).sum()
    }

    /// Plain-text report for the console and `import-report.txt`.
    pub fn render(&self) -> String {
        let mut t = String::new();
        if self.makers.is_empty() {
            t.push_str("No parts were read.\n");
        } else {
            // The maker column is as wide as the longest name, so none is cut.
            let w = self
                .makers
                .keys()
                .map(|m| m.chars().count() + 1)
                .max()
                .unwrap_or(0)
                .max(18);
            t.push_str(&format!(
                "{:<w$}{:>6}{:>6}{:>5}{:>8}{:>6}{:>8}{:>8}{:>9}{:>6}\n",
                "Maker",
                "files",
                "parts",
                "new",
                "updated",
                "same",
                "no size",
                "no ETIM",
                "no price",
                "flags"
            ));
            for (maker, m) in &self.makers {
                t.push_str(&format!(
                    "{:<w$}{:>6}{:>6}{:>5}{:>8}{:>6}{:>8}{:>8}{:>9}{:>6}\n",
                    maker,
                    m.files,
                    m.read,
                    m.added,
                    m.updated,
                    m.unchanged,
                    m.no_dimensions,
                    m.no_etim,
                    m.no_price,
                    m.flagged
                ));
            }
            t.push_str(
                "\nno size: no width, height or depth. no ETIM: no ETIM class. no price: no usable\n\
                 price. flags: parts with a warning (listed under Parts to check).\n",
            );
            t.push_str(&format!(
                "\nTotal: {} parts read, {} new. Catalog now holds {} parts{}.\n",
                self.total_read(),
                self.total_added(),
                self.catalog_size,
                if self.dry_run {
                    " (dry run: nothing was written)"
                } else {
                    ""
                }
            ));
            if self.cad_files_listed > 0 {
                t.push_str(&format!(
                    "\n{} CAD file name{} listed by the catalogs {} remembered: Add CAD files uses {} to match downloaded files to parts.\n",
                    self.cad_files_listed,
                    if self.cad_files_listed == 1 { "" } else { "s" },
                    if self.dry_run { "would be" } else { "are" },
                    if self.cad_files_listed == 1 { "it" } else { "them" },
                ));
            }
            t.push_str("\nCompleteness (Good 80%+, Fair 40-79%, Poor under 40%):\n");
            for (maker, m) in &self.makers {
                t.push_str(&format!(
                    "  {maker}: {} good, {} fair, {} poor; {} without terminals\n",
                    m.good, m.fair, m.poor, m.no_terminals
                ));
            }
        }
        section(&mut t, "Files with no parts", &self.rejected, usize::MAX);
        section(&mut t, "Files left alone", &self.ignored, usize::MAX);
        section(&mut t, "Features the recipes did not map", &self.notes, 40);
        section(&mut t, "Parts to check", &self.warnings, 60);
        t
    }
}

fn section(out: &mut String, title: &str, lines: &[String], cap: usize) {
    if lines.is_empty() {
        return;
    }
    out.push_str(&format!("\n{title} ({}):\n", lines.len()));
    for l in lines.iter().take(cap) {
        out.push_str(&format!("  {l}\n"));
    }
    if lines.len() > cap {
        out.push_str(&format!("  ... and {} more\n", lines.len() - cap));
    }
}

/// The default inbox: `inbox` next to the user's catalog
/// (`%APPDATA%\KoperCAD\inbox` on Windows).
pub fn default_inbox() -> Option<PathBuf> {
    user_catalog_path().and_then(|p| p.parent().map(|d| d.join("inbox")))
}

/// Folder name for a maker: `phoenix-contact`.
fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'ü' => 'u',
            'ö' => 'o',
            'ä' => 'a',
            c if c.is_ascii_alphanumeric() => c,
            _ => '-',
        };
        if c != '-' || !s.ends_with('-') {
            s.push(c);
        }
    }
    s.trim_matches('-').to_owned()
}

/// Creates the inbox with one folder per known maker and a `_wholesaler`
/// folder, and writes a short README. Returns the folders created. Safe to
/// run again.
pub fn prepare_inbox(inbox: &Path) -> Result<Vec<PathBuf>, InboxError> {
    let io = |path: &Path| {
        let path = path.to_owned();
        move |source| InboxError::Io { path, source }
    };
    let mut made = Vec::new();
    for name in RECIPES
        .iter()
        .map(|r| slug(r.manufacturer))
        .chain(std::iter::once("_wholesaler".to_owned()))
    {
        let dir = inbox.join(&name);
        if !dir.exists() {
            fs::create_dir_all(&dir).map_err(io(&dir))?;
            made.push(dir);
        }
    }
    let readme = inbox.join("README.txt");
    if !readme.exists() {
        fs::write(
            &readme,
            "KoperCAD parts inbox\r\n\r\n\
Drop the catalog files you downloaded (BMEcat .xml, .csv, or .zip holding BMEcat)\r\n\
into the folder of the maker, then run:  import-parts.cmd (in the KoperCAD-latest folder)\r\n\
\r\n\
A file from a wholesaler or a maker without a folder: make a new folder named after\r\n\
the maker (its name is used as the manufacturer) or use _wholesaler when the file\r\n\
names the maker in every row.\r\n\
\r\n\
Files stay here; running again only adds or updates parts.\r\n",
        )
        .map_err(io(&readme))?;
    }
    Ok(made)
}

/// The makers whose inbox folder under `inbox` already holds a file: the
/// `have` of [`maker_guide`].
pub fn makers_with_files(inbox: &Path) -> Vec<String> {
    let mut makers = Vec::new();
    for entry in std::fs::read_dir(inbox).into_iter().flatten().flatten() {
        let path = entry.path();
        let Some(recipe) = path
            .is_dir()
            .then(|| crate::recipe_for(&entry.file_name().to_string_lossy().replace('-', " ")))
            .flatten()
        else {
            continue;
        };
        let filled = std::fs::read_dir(&path).is_ok_and(|d| d.flatten().next().is_some());
        if filled && !makers.iter().any(|m| m == recipe.manufacturer) {
            makers.push(recipe.manufacturer.to_owned());
        }
    }
    makers
}

/// What to download and where to put it, per maker, as lines for the console.
/// `have` lists makers whose folder already holds files.
pub fn maker_guide(have: &[String]) -> Vec<String> {
    let mut lines = Vec::new();
    for r in RECIPES {
        let state = if have.iter().any(|h| h == r.manufacturer) {
            "files found"
        } else {
            "nothing yet"
        };
        let login = match r.route.login {
            Login::None => "no login",
            Login::Free => "free login",
            Login::Required => "LOGIN NEEDED",
            Login::Unknown => "login unknown",
        };
        lines.push(format!(
            "{} ({state}; {login}): {}  ->  save into inbox\\{}",
            r.manufacturer,
            r.route.home,
            slug(r.manufacturer)
        ));
        for s in r.steps {
            if !s.contains("{order}") && !s.contains("imported by itself") {
                lines.push(format!("    {s}"));
            }
        }
        lines.push(format!("    {}", r.account_note()));
    }
    lines
}

#[derive(Default)]
struct Run {
    report: InboxReport,
    parts: Vec<CatalogPart>,
    /// The ETIM release the user installed, for codes in BMEcat files.
    etim: Option<EtimModel>,
    /// CAD files the BMEcat files list for their articles.
    listed: Vec<crate::bmecat::ListedCadFile>,
    /// Maker parts XML files, by the maker their folder names. They are read
    /// together because a part's connection points, drilling and accessories
    /// are in files of their own.
    portal: BTreeMap<String, Vec<PortalFile>>,
}

/// Reads every file under `inbox`, checks the parts and merges them into
/// the catalog at `catalog_path` (default: [`user_catalog_path`]).
pub fn import_inbox(
    inbox: &Path,
    catalog_path: Option<&Path>,
    opts: &InboxOptions,
) -> Result<InboxReport, InboxError> {
    let catalog_path = match catalog_path {
        Some(p) => p.to_owned(),
        None => user_catalog_path().ok_or(InboxError::NoProfile)?,
    };
    let mut files = Vec::new();
    collect(inbox, &mut files)?;
    files.sort();

    let mut run = Run {
        etim: EtimModel::dir_for(Some(&catalog_path)).and_then(|d| EtimModel::load_installed(&d)),
        ..Run::default()
    };
    for file in &files {
        read_file(inbox, file, opts, &mut run);
    }
    read_portal_files(opts, &mut run);

    // Duplicates inside the run: the later file wins.
    let mut unique: BTreeMap<_, CatalogPart> = BTreeMap::new();
    // One name per maker: `SE` and `SCHNEI` are Schneider Electric, so the same article from two
    // files is one part (the user's own codes sit beside the catalog).
    let aliases = crate::MakerAliases::load(&catalog_path.with_file_name(crate::ALIAS_FILE_NAME));
    for (maker, m) in std::mem::take(&mut run.report.makers) {
        run.report
            .makers
            .entry(aliases.display(&maker))
            .or_default()
            .files += m.files;
    }
    for mut p in std::mem::take(&mut run.parts) {
        p.manufacturer = aliases.display(&p.manufacturer);
        if let Some(old) = unique.get(&p.key())
            && let Some(what) = differs(old, &p)
        {
            run.report.warnings.push(format!(
                "{} {}: in {} and in {} with {what}; the later file ({}) was used",
                p.manufacturer,
                p.order_number,
                file_of(old),
                file_of(&p),
                file_of(&p),
            ));
        }
        unique.insert(p.key(), p);
    }
    let mut parts: Vec<CatalogPart> = Vec::new();
    for mut p in unique.into_values() {
        p.tidy();
        // A size that is not a real length is left out; the part is kept.
        let bad_size = p.dimensions.as_ref().is_some_and(|d| {
            ![d.width_mm, d.height_mm, d.depth_mm]
                .iter()
                .all(|v| v.is_finite() && *v > 0.0 && *v <= CatalogPart::MAX_SIDE_MM)
        });
        if bad_size {
            p.dimensions = None;
            run.report.warnings.push(format!(
                "{} {}: a dimension is zero, negative or absurdly large, so the size was left out",
                p.manufacturer, p.order_number
            ));
        }
        match p.check() {
            Ok(()) => parts.push(p),
            Err(why) => run.report.warnings.push(format!(
                "{} {} was not added: {why}",
                p.manufacturer, p.order_number
            )),
        }
    }
    // Only the files of parts that are kept.
    let kept: std::collections::BTreeSet<_> = parts.iter().map(CatalogPart::key).collect();
    let listed: Vec<_> = std::mem::take(&mut run.listed)
        .into_iter()
        .filter(|l| kept.contains(&l.key))
        .collect();

    let mut catalog = if catalog_path.exists() {
        Catalog::load(&catalog_path)?
    } else {
        Catalog::new()
    };
    let preview = catalog.preview_merge(&parts);
    let mut report = run.report;
    report.dry_run = opts.dry_run;
    report.cad_files_listed = listed.len();

    for p in &parts {
        let m = report.makers.entry(p.manufacturer.clone()).or_default();
        m.read += 1;
        let key = p.key();
        if preview.added.contains(&key) {
            m.added += 1;
        } else if preview.changed.contains(&key) {
            m.updated += 1;
        } else {
            m.unchanged += 1;
        }
        let flags = check(p);
        if p.dimensions.is_none() {
            m.no_dimensions += 1;
        }
        if p.class.etim.is_none() {
            m.no_etim += 1;
        }
        if p.price.is_none() {
            m.no_price += 1;
        }
        if p.terminals.is_empty() {
            m.no_terminals += 1;
        }
        match assess(p).grade() {
            Grade::Good => m.good += 1,
            Grade::Fair => m.fair += 1,
            Grade::Poor => m.poor += 1,
        }
        if !flags.is_empty() {
            m.flagged += 1;
            for f in flags {
                report
                    .warnings
                    .push(format!("{} {}: {f}", p.manufacturer, p.order_number));
            }
        }
    }

    if !opts.dry_run && !parts.is_empty() {
        if catalog_path.exists() {
            // One backup of the catalog as it was before this run.
            let _ = fs::copy(&catalog_path, catalog_path.with_extension("json.bak"));
        }
        for p in parts {
            upsert_merged(&mut catalog, p);
        }
        catalog.save(&catalog_path)?;
        // The library folder is beside the catalog, as `default_library_root`
        // has it. A links file that cannot be written only loses a hint.
        if !listed.is_empty()
            && let Some(dir) = catalog_path.parent()
            && let Err(e) = CadLinks::remember_listed(&dir.join("library"), &listed)
        {
            report.warnings.push(format!(
                "The CAD file names the catalogs list could not be remembered: {e}"
            ));
            report.cad_files_listed = 0;
        }
    } else {
        for p in parts {
            upsert_merged(&mut catalog, p);
        }
    }
    report.catalog_size = catalog.len();
    Ok(report)
}

/// Adds a part. Maker parts XML adds to a part that is already there (its
/// price and classification stay); anything else replaces it, except that a
/// part without a price keeps the price of the one it replaces.
fn upsert_merged(catalog: &mut Catalog, p: CatalogPart) {
    let from_xml = p
        .provenance
        .as_ref()
        .is_some_and(|x| x.source == PORTAL_SOURCE);
    let merged = if from_xml {
        catalog.get(&p.key()).map(|old| old.with_maker_xml(&p))
    } else {
        None
    };
    catalog.upsert_import(merged.unwrap_or(p));
}

fn file_of(p: &CatalogPart) -> String {
    p.provenance
        .as_ref()
        .map(|x| x.file.clone())
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| "another file".into())
}

/// How two readings of the same part differ in what matters when one
/// replaces the other, or `None` when the later adds nothing different.
fn differs(old: &CatalogPart, new: &CatalogPart) -> Option<String> {
    let show = |p: &CatalogPart| match &p.price {
        Some(pr) => format!(
            "{:.*} {} {}",
            if pr.amount < 1.0 { 4 } else { 2 },
            pr.amount,
            pr.currency,
            pr.per_label()
        )
        .trim_end()
        .to_owned(),
        None => "no price".to_owned(),
    };
    if show(old) != show(new) {
        return Some(format!(
            "a different price ({} against {})",
            show(old),
            show(new)
        ));
    }
    (old.description.trim() != new.description.trim()
        && !old.description.trim().is_empty()
        && !new.description.trim().is_empty())
    .then(|| "a different description".to_owned())
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), InboxError> {
    let entries = fs::read_dir(dir).map_err(|source| InboxError::Io {
        path: dir.to_owned(),
        source,
    })?;
    for e in entries.flatten() {
        let path = e.path();
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        match e.file_type() {
            Ok(t) if t.is_dir() => collect(&path, out)?,
            Ok(t) if t.is_file() => out.push(path),
            _ => {}
        }
    }
    Ok(())
}

/// The recipe whose name or alias starts the given maker text
/// ("Phoenix Contact GmbH & Co. KG" -> Phoenix Contact).
fn recipe_by_name(text: &str) -> Option<&'static MakerRecipe> {
    let m = normalize_code(text);
    if m.len() < 3 {
        return None;
    }
    RECIPES.iter().find(|r| {
        std::iter::once(r.manufacturer)
            .chain(r.aliases.iter().copied())
            .map(normalize_code)
            .any(|n| n.len() >= 3 && m.starts_with(&n))
    })
}

fn read_file(inbox: &Path, file: &Path, opts: &InboxOptions, run: &mut Run) {
    let rel = file.strip_prefix(inbox).unwrap_or(file);
    let label = rel.display().to_string();
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    // Maker from the first folder (not `_wholesaler`), else from the file name.
    let folder = rel
        .components()
        .next()
        .filter(|_| rel.components().count() > 1)
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .filter(|f| !f.starts_with('_'));
    let hint_recipe = folder
        .as_deref()
        .map(|f| f.replace('-', " "))
        .and_then(|f| recipe_by_name(&f))
        .or_else(|| recipe_by_name_in(&name));
    let hint_name = match (&hint_recipe, &folder) {
        (Some(r), _) => r.manufacturer.to_owned(),
        (None, Some(f)) => f.replace('-', " "),
        (None, None) => String::new(),
    };

    let kind = FileKind::of_file_name(&name);
    if kind == FileKind::Bmecat && starts_like_portal(file) {
        match fs::read(file) {
            Ok(b) => run
                .portal
                .entry(hint_name.clone())
                .or_default()
                .push(PortalFile {
                    name: label,
                    text: decode_text(&b),
                }),
            Err(e) => run.report.rejected.push(format!("{label}: {e}")),
        }
        return;
    }
    // Rows and articles the reader left out; each one is reported by line.
    let mut dropped: Vec<String> = Vec::new();
    let lower = name.to_ascii_lowercase();
    let mut extras = Extras::default();
    let parts: Result<Vec<(CatalogPart, &'static str)>, String> = match kind {
        FileKind::Bmecat => fs::read(file).map_err(|e| e.to_string()).and_then(|b| {
            bmecat(
                &String::from_utf8_lossy(&b),
                &hint_name,
                run.etim.as_ref(),
                &mut extras,
            )
        }),
        FileKind::Csv => fs::read(file)
            .map_err(|e| e.to_string())
            .and_then(|b| csv(&decode_text(&b), &hint_name, &mut dropped)),
        FileKind::Zip | FileKind::Edz => fs::read(file)
            .map_err(|e| e.to_string())
            .and_then(|b| read_zip(&b))
            .and_then(|z| {
                let mut all = Vec::new();
                for (member, text) in z.xml {
                    if looks_like_bmecat(&text) {
                        all.extend(
                            bmecat(&text, &hint_name, run.etim.as_ref(), &mut extras)
                                .map_err(|e| format!("{member}: {e}"))?,
                        );
                    }
                }
                if all.is_empty() {
                    Err("the ZIP holds no BMEcat catalog (a STEP or DXF ZIP belongs to the one-click Import in the app)".into())
                } else {
                    Ok(all)
                }
            }),
        FileKind::Step | FileKind::Dxf => {
            run.report.ignored.push(format!(
                "{label}: geometry file, import it with the part in the app"
            ));
            return;
        }
        FileKind::Other => {
            if lower.ends_with(".xlsx") || lower.ends_with(".xls") {
                run.report.ignored.push(format!(
                    "{label}: a spreadsheet; save it as CSV (File > Save As > CSV) and drop that"
                ));
            } else if !lower.starts_with("readme") && !lower.ends_with(".txt") {
                run.report.ignored.push(format!("{label}: not a catalog file"));
            }
            return;
        }
    };
    let parts = match parts {
        Ok(p) => p,
        Err(e) => {
            run.report.rejected.push(format!("{label}: {e}"));
            return;
        }
    };
    let mut listed = std::mem::take(&mut extras.listed);
    for n in extras.notes {
        run.report.warnings.push(format!("{label}: {n}"));
    }
    if !extras.unread.is_empty() {
        run.report.notes.push(format!(
            "{label}: {}",
            crate::etim::unread_note(&extras.unread, run.etim.as_ref())
        ));
    }
    for d in dropped.iter().take(MAX_DROPPED_LINES) {
        run.report.warnings.push(format!("{label}: {d}"));
    }
    if dropped.len() > MAX_DROPPED_LINES {
        run.report.warnings.push(format!(
            "{label}: and {} more left out",
            dropped.len() - MAX_DROPPED_LINES
        ));
    }
    for w in odd_order_numbers(&parts)
        .into_iter()
        .take(MAX_DROPPED_LINES)
    {
        run.report.warnings.push(format!("{label}: {w}"));
    }
    if parts.is_empty() {
        let why = if kind == FileKind::Csv && hint_recipe.is_none() {
            "no parts read: the maker of this CSV is not known. Put the file in the maker's inbox folder (such as inbox/wago) or use Import table"
        } else {
            "no parts"
        };
        run.report.rejected.push(format!("{label}: {why}"));
        return;
    }

    // Group per recipe so each maker's rules read its own parts.
    let mut groups: BTreeMap<&'static str, (&'static MakerRecipe, Vec<CatalogPart>, &'static str)> =
        BTreeMap::new();
    for (p, source) in parts {
        let recipe = recipe_by_name(&p.manufacturer)
            .or(hint_recipe)
            .unwrap_or(&GENERIC);
        groups
            .entry(recipe.manufacturer)
            .or_insert_with(|| (recipe, Vec::new(), source))
            .1
            .push(p);
    }
    let mut counted: Vec<String> = Vec::new();
    let mut moved = BTreeMap::new();
    for (_, (recipe, mut group, source)) in groups {
        let ctx = ApplyContext {
            source,
            file: &name,
            imported: &opts.today,
        };
        let before: Vec<_> = group.iter().map(CatalogPart::key).collect();
        let rep = recipe.apply(&mut group, &ctx);
        moved.extend(before.into_iter().zip(group.iter().map(CatalogPart::key)));
        for (feature, n) in rep.unmapped {
            run.report
                .notes
                .push(format!("{} \"{feature}\": {n} parts", maker_label(recipe)));
        }
        for w in rep.warnings.iter().take(5) {
            run.report.warnings.push(format!("{label}: {w}"));
        }
        for p in group {
            if !counted.contains(&p.manufacturer) {
                counted.push(p.manufacturer.clone());
                run.report
                    .makers
                    .entry(p.manufacturer.clone())
                    .or_default()
                    .files += 1;
            }
            run.parts.push(p);
        }
    }
    crate::bmecat::ListedCadFile::follow(&mut listed, &moved);
    run.listed.append(&mut listed);
}

/// Whether the first bytes of an XML file say it is a maker parts XML.
fn starts_like_portal(file: &Path) -> bool {
    use std::io::Read;
    let mut head = vec![0u8; 4096];
    let Ok(mut f) = fs::File::open(file) else {
        return false;
    };
    let n = f.read(&mut head).unwrap_or(0);
    looks_like_portal(&String::from_utf8_lossy(&head[..n]))
}

/// Reads the maker parts XML files the run collected, one set per maker
/// folder, and adds their parts and notes to the run.
fn read_portal_files(opts: &InboxOptions, run: &mut Run) {
    for (maker, files) in std::mem::take(&mut run.portal) {
        match read_portal(&files, &maker, &opts.today) {
            Ok(read) => {
                for s in read.skipped.iter().take(MAX_DROPPED_LINES * 4) {
                    run.report.warnings.push(s.clone());
                }
                for s in read.unattached.iter().take(MAX_DROPPED_LINES * 4) {
                    run.report.warnings.push(s.clone());
                }
                let c = &read.counts;
                run.report.notes.push(format!(
                    "Maker parts XML ({} file(s)): {} parts, {} connection points, {} holes, {} accessories",
                    c.files, c.parts, c.terminals, c.holes, c.accessories
                ));
                for a in &read.assumed {
                    run.report.notes.push(format!("Assumed: {a}"));
                }
                for (name, n) in &read.unrecognised {
                    run.report
                        .notes
                        .push(format!("Kept as written, not understood: {name} ({n}x)"));
                }
                let mut counted: Vec<String> = Vec::new();
                for p in read.parts {
                    if !counted.contains(&p.manufacturer) {
                        counted.push(p.manufacturer.clone());
                        run.report
                            .makers
                            .entry(p.manufacturer.clone())
                            .or_default()
                            .files += 1;
                    }
                    run.parts.push(p);
                }
            }
            Err(e) => run.report.rejected.push(format!(
                "maker parts XML in {}: {e}",
                if maker.is_empty() {
                    "the inbox"
                } else {
                    &maker
                }
            )),
        }
    }
}

fn maker_label(r: &MakerRecipe) -> &str {
    if r.manufacturer.is_empty() {
        "(other)"
    } else {
        r.manufacturer
    }
}

/// A recipe named in a file name (`Weidmueller_BMEcat_2026.xml`).
fn recipe_by_name_in(file_name: &str) -> Option<&'static MakerRecipe> {
    let f = normalize_code(file_name);
    RECIPES.iter().find(|r| {
        std::iter::once(r.manufacturer)
            .chain(r.aliases.iter().copied())
            .map(normalize_code)
            .any(|n| n.len() >= 4 && f.contains(&n))
    })
}

/// What reading BMEcat files adds to the report.
#[derive(Default)]
struct Extras {
    notes: Vec<String>,
    unread: std::collections::BTreeSet<String>,
    listed: Vec<crate::bmecat::ListedCadFile>,
}

fn bmecat(
    text: &str,
    default_maker: &str,
    etim: Option<&EtimModel>,
    extras: &mut Extras,
) -> Result<Vec<(CatalogPart, &'static str)>, String> {
    read_bmecat(text, default_maker, etim)
        .map(|r: BmecatRead| {
            extras.notes.extend(r.notes);
            extras.unread.extend(r.etim_unread);
            extras.listed.extend(r.cad_files);
            r.parts.into_iter().map(|p| (p, "import:bmecat")).collect()
        })
        .map_err(|e| e.to_string())
}

fn csv(
    text: &str,
    default_maker: &str,
    dropped: &mut Vec<String>,
) -> Result<Vec<(CatalogPart, &'static str)>, String> {
    let r = import_catalog(text, default_maker).map_err(|e| e.to_string())?;
    dropped.extend(
        r.skipped
            .iter()
            .map(|(line, why)| format!("line {line} left out: {why}")),
    );
    Ok(r.parts.into_iter().map(|p| (p, "import:csv")).collect())
}

/// How an order number is built: the length of each run of digits, letters
/// and separators (`2002-1201` is 4 1 4 digits and a dash).
fn shape(order: &str) -> String {
    let mut out = String::new();
    let mut last = ' ';
    let mut n = 0;
    for c in order.trim().chars() {
        let class = if c.is_ascii_digit() {
            'd'
        } else if c.is_alphabetic() {
            'a'
        } else {
            c
        };
        if class == last {
            n += 1;
        } else {
            if n > 0 {
                out.push_str(&format!("{last}{n}"));
            }
            last = class;
            n = 1;
        }
    }
    if n > 0 {
        out.push_str(&format!("{last}{n}"));
    }
    out
}

/// Order numbers that are built differently from nearly all the others in
/// the same file (a cut-off `2002-12` among `2002-1201`).
fn odd_order_numbers(parts: &[(CatalogPart, &'static str)]) -> Vec<String> {
    if parts.len() < 5 {
        return Vec::new();
    }
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for (p, _) in parts {
        *count.entry(shape(&p.order_number)).or_default() += 1;
    }
    let Some((common, n)) = count.iter().max_by_key(|(_, n)| **n) else {
        return Vec::new();
    };
    // Only when the file is clearly uniform (four in five alike); a mixed range proves nothing.
    if *n * 5 < parts.len() * 4 {
        return Vec::new();
    }
    parts
        .iter()
        .filter(|(p, _)| shape(&p.order_number) != *common)
        .map(|(p, _)| {
            format!(
                "order number \"{}\" is built differently from the other {} (cut off or mistyped?)",
                p.order_number, n
            )
        })
        .collect()
}

/// Problems with one part. Returned as text; none stops the import.
fn check(p: &CatalogPart) -> Vec<String> {
    let mut f = Vec::new();
    if p.manufacturer.trim().is_empty() {
        f.push("no manufacturer (put the file in a folder named after the maker)".into());
    }
    if p.description.trim().is_empty() {
        f.push("no description".into());
    }
    if let Some(d) = p.dimensions {
        let v = [d.width_mm, d.height_mm, d.depth_mm];
        if v.iter().any(|x| !x.is_finite() || *x < 0.0) || v.iter().all(|x| *x == 0.0) {
            f.push("dimensions are zero or negative".into());
        } else if v.iter().any(|x| *x > MAX_DIMENSION_MM) {
            f.push(format!(
                "a dimension is over {MAX_DIMENSION_MM} mm (unit mix-up?)"
            ));
        }
    } else {
        // A file that gives only some of the three sizes keeps them as data.
        for (axis, key) in [
            ("width", crate::catalog::keys::WIDTH_MM),
            ("height", crate::catalog::keys::HEIGHT_MM),
            ("depth", crate::catalog::keys::DEPTH_MM),
        ] {
            let v = match p.data.get(key) {
                Some(novo_core::Value::Float(v)) => *v,
                Some(novo_core::Value::Int(i)) => *i as f64,
                _ => continue,
            };
            if !v.is_finite() || v <= 0.0 {
                f.push(format!("{axis} {v} mm is zero or negative"));
            } else if v > MAX_DIMENSION_MM {
                f.push(format!(
                    "{axis} {v} mm is over {MAX_DIMENSION_MM} mm (unit mix-up?)"
                ));
            }
        }
    }
    if let Some(e) = &p.class.etim
        && !is_etim_class(e)
    {
        f.push(format!("ETIM class \"{e}\" is not of the form EC000000"));
    }
    if let Some(poles) = pole_count(p)
        && !p.terminals.is_empty()
        && p.terminals.len() < poles
    {
        f.push(format!(
            "{} terminals listed for {poles} poles",
            p.terminals.len()
        ));
    }
    f
}

fn pole_count(p: &CatalogPart) -> Option<usize> {
    match p.data.get("poles")? {
        novo_core::Value::Int(n) if *n > 0 => Some(*n as usize),
        _ => None,
    }
}

fn is_etim_class(s: &str) -> bool {
    s.len() == 8 && s.starts_with("EC") && s[2..].bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_price_under_one_is_compared_to_four_digits() {
        let at = |amount: f64| {
            let mut p = CatalogPart::new("M", "X-1");
            p.price = Some(crate::Price::new(amount, "EUR", 1, ""));
            p
        };
        let d = differs(&at(0.0040), &at(0.0041)).expect("a different price");
        assert!(d.contains("0.0040 EUR") && d.contains("0.0041 EUR"), "{d}");
        assert!(differs(&at(12.341), &at(12.344)).is_none());
    }

    fn bmecat_file(supplier: &str, pid: &str, poles: i32) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<BMECAT version="2005"><HEADER><SUPPLIER><SUPPLIER_NAME>{supplier}</SUPPLIER_NAME></SUPPLIER></HEADER>
<T_NEW_CATALOG><PRODUCT><SUPPLIER_PID>{pid}</SUPPLIER_PID>
<PRODUCT_DETAILS><DESCRIPTION_SHORT>Terminal block</DESCRIPTION_SHORT></PRODUCT_DETAILS>
<PRODUCT_FEATURES><REFERENCE_FEATURE_SYSTEM_NAME>ETIM-8.0</REFERENCE_FEATURE_SYSTEM_NAME>
<REFERENCE_FEATURE_GROUP_ID>EC900001</REFERENCE_FEATURE_GROUP_ID>
<FEATURE><FNAME>Poles</FNAME><FVALUE>{poles}</FVALUE></FEATURE></PRODUCT_FEATURES>
</PRODUCT></T_NEW_CATALOG></BMECAT>"#
        )
    }

    fn priced(pid: &str, price: Option<&str>) -> String {
        let block = price.map_or(String::new(), |amount| {
            format!(
                r#"<PRODUCT_ORDER_DETAILS><ORDER_UNIT>C62</ORDER_UNIT><CONTENT_UNIT>C62</CONTENT_UNIT><NO_CU_PER_OU>1</NO_CU_PER_OU></PRODUCT_ORDER_DETAILS><PRODUCT_PRICE_DETAILS><PRODUCT_PRICE price_type="net_list"><PRICE_AMOUNT>{amount}</PRICE_AMOUNT><PRICE_CURRENCY>EUR</PRICE_CURRENCY></PRODUCT_PRICE></PRODUCT_PRICE_DETAILS>"#
            )
        });
        bmecat_file("Phoenix Contact GmbH &amp; Co. KG", pid, 2).replace(
            "</PRODUCT></T_NEW_CATALOG>",
            &format!("{block}</PRODUCT></T_NEW_CATALOG>"),
        )
    }

    #[test]
    fn a_later_file_without_a_price_keeps_the_price_already_there() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = dir.path().join("inbox");
        prepare_inbox(&inbox).unwrap();
        let cat = dir.path().join("parts.json");
        let price_of = || {
            let c = Catalog::load(&cat).unwrap();
            c.parts()
                .iter()
                .find(|p| p.order_number == "3044076")
                .and_then(|p| p.price.as_ref().map(|x| x.amount))
        };
        let file = inbox.join("phoenix-contact/cat.xml");
        fs::write(&file, priced("3044076", Some("42.00"))).unwrap();
        import_inbox(&inbox, Some(&cat), &opts()).unwrap();
        assert_eq!(price_of(), Some(42.0));
        fs::write(&file, priced("3044076", None)).unwrap();
        import_inbox(&inbox, Some(&cat), &opts()).unwrap();
        assert_eq!(price_of(), Some(42.0), "a file without a price keeps it");
        fs::write(&file, priced("3044076", Some("50.00"))).unwrap();
        import_inbox(&inbox, Some(&cat), &opts()).unwrap();
        assert_eq!(price_of(), Some(50.0), "a new price replaces it");
    }

    #[test]
    fn short_maker_codes_become_one_maker_name() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = dir.path().join("inbox");
        prepare_inbox(&inbox).unwrap();
        fs::write(
            inbox.join("phoenix-contact/a.xml"),
            bmecat_file("SE", "ZZ-1", 2),
        )
        .unwrap();
        fs::write(
            inbox.join("phoenix-contact/b.xml"),
            bmecat_file("SCHNEI", "ZZ-2", 2),
        )
        .unwrap();
        fs::write(
            inbox.join("phoenix-contact/c.xml"),
            bmecat_file("Schneider Electric", "ZZ-3", 2),
        )
        .unwrap();
        let cat = dir.path().join("parts.json");
        let r = import_inbox(&inbox, Some(&cat), &opts()).unwrap();
        let makers: Vec<_> = r.makers.keys().cloned().collect();
        assert_eq!(makers, ["Schneider Electric"], "{}", r.render());
        assert_eq!(Catalog::load(&cat).unwrap().len(), 3);
    }

    #[test]
    fn a_long_maker_name_is_not_cut_in_the_summary() {
        let mut r = InboxReport::default();
        r.makers
            .insert("Schneider Electric".into(), MakerSummary::default());
        assert!(r.render().contains("Schneider Electric "), "{}", r.render());
    }

    fn opts() -> InboxOptions {
        InboxOptions {
            today: "2026-10-16".into(),
            dry_run: false,
        }
    }

    fn bmecat_with_cad(pid: &str, file: &str) -> String {
        bmecat_file("Phoenix Contact GmbH &amp; Co. KG", pid, 2).replace(
            "</PRODUCT></T_NEW_CATALOG>",
            &format!(
                "<MIME_INFO><MIME><MIME_SOURCE>https://example.invalid/cad/{file}</MIME_SOURCE></MIME></MIME_INFO></PRODUCT></T_NEW_CATALOG>"
            ),
        )
    }

    #[test]
    fn cad_files_a_catalog_lists_are_remembered_beside_the_catalog_and_a_dry_run_keeps_none() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = dir.path().join("inbox");
        prepare_inbox(&inbox).unwrap();
        fs::write(
            inbox.join("phoenix-contact/cat.xml"),
            bmecat_with_cad("3044076", "Drawing-0042.stp"),
        )
        .unwrap();
        let cat = dir.path().join("parts.json");
        let links = dir.path().join("library");

        let dry = import_inbox(
            &inbox,
            Some(&cat),
            &InboxOptions {
                dry_run: true,
                ..opts()
            },
        )
        .unwrap();
        assert_eq!(dry.cad_files_listed, 1);
        assert!(
            dry.render().contains("would be remembered"),
            "{}",
            dry.render()
        );
        assert!(!CadLinks::path_in(&links).exists());

        let r = import_inbox(&inbox, Some(&cat), &opts()).unwrap();
        assert!(
            r.render().contains("1 CAD file name listed"),
            "{}",
            r.render()
        );
        let saved = CadLinks::load(&links);
        let key = crate::catalog::PartKey::new("Phoenix Contact", "3044076");
        assert_eq!(saved.listed_file("DRAWING-0042.STP"), &[key]);

        // A rerun adds nothing twice.
        import_inbox(&inbox, Some(&cat), &opts()).unwrap();
        assert_eq!(CadLinks::load(&links).listed_len(), 1);
    }

    #[test]
    fn a_catalog_without_cad_files_writes_no_links_file() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = dir.path().join("inbox");
        prepare_inbox(&inbox).unwrap();
        fs::write(
            inbox.join("phoenix-contact/cat.xml"),
            bmecat_file("Phoenix Contact GmbH &amp; Co. KG", "3044076", 2),
        )
        .unwrap();
        let cat = dir.path().join("parts.json");
        let r = import_inbox(&inbox, Some(&cat), &opts()).unwrap();
        assert_eq!(r.cad_files_listed, 0);
        assert!(!r.render().contains("CAD file name"));
        assert!(!CadLinks::path_in(&dir.path().join("library")).exists());
    }

    #[test]
    fn slugs_match_recipe_names() {
        assert_eq!(slug("Phoenix Contact"), "phoenix-contact");
        assert_eq!(slug("Weidmüller"), "weidmuller");
        assert!(recipe_by_name("weidmuller").is_some());
        assert_eq!(
            recipe_by_name("Phoenix Contact GmbH & Co. KG")
                .unwrap()
                .manufacturer,
            "Phoenix Contact"
        );
        assert!(recipe_by_name("Acme").is_none());
    }

    #[test]
    fn a_csv_outside_a_maker_folder_says_why_it_has_no_parts() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("sample.csv");
        fs::write(&file, "Artikelnummer;Bezeichnung\n2002-1201;Terminal\n").unwrap();
        let r = import_inbox(dir.path(), Some(&dir.path().join("p.json")), &opts()).unwrap();
        assert_eq!(r.rejected.len(), 1, "{}", r.render());
        assert!(r.rejected[0].contains("inbox folder"), "{}", r.rejected[0]);
    }

    #[test]
    fn imports_a_folder_and_a_rerun_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = dir.path().join("inbox");
        prepare_inbox(&inbox).unwrap();
        fs::write(
            inbox.join("phoenix-contact/cat.xml"),
            bmecat_file("Phoenix Contact GmbH &amp; Co. KG", "3044076", 2),
        )
        .unwrap();
        fs::write(
            inbox.join("wago/prices.csv"),
            "Order number;Description\n2002-1201;Terminal\n",
        )
        .unwrap();
        fs::write(inbox.join("wago/sheet.xlsx"), b"x").unwrap();
        fs::write(inbox.join("lapp/broken.xml"), "<a/>").unwrap();
        let cat = dir.path().join("parts.json");

        let r = import_inbox(&inbox, Some(&cat), &opts()).unwrap();
        assert_eq!(r.total_read(), 2, "{}", r.render());
        assert_eq!(r.total_added(), 2);
        assert_eq!(r.makers["Phoenix Contact"].added, 1);
        assert_eq!(r.makers["WAGO"].added, 1);
        assert_eq!(r.makers["Phoenix Contact"].no_etim, 0);
        assert_eq!(r.rejected.len(), 1);
        assert_eq!(r.ignored.len(), 1);
        assert_eq!(Catalog::load(&cat).unwrap().len(), 2);

        let again = import_inbox(&inbox, Some(&cat), &opts()).unwrap();
        assert_eq!(again.total_added(), 0);
        assert_eq!(again.makers["WAGO"].unchanged, 1);
        assert!(again.render().contains("Total: 2 parts read, 0 new"));
    }

    #[test]
    fn dry_run_writes_nothing_and_unknown_folder_names_the_maker() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = dir.path().join("inbox");
        fs::create_dir_all(inbox.join("Hager")).unwrap();
        fs::write(
            inbox.join("Hager/h.csv"),
            "Order number;Description\nMBN110;MCB 1P 10A\n",
        )
        .unwrap();
        let cat = dir.path().join("parts.json");
        let mut o = opts();
        o.dry_run = true;
        let r = import_inbox(&inbox, Some(&cat), &o).unwrap();
        assert_eq!(r.makers["Hager"].added, 1);
        assert!(!cat.exists());
    }

    #[test]
    fn checks_flag_bad_parts_without_dropping_them() {
        let mut p = CatalogPart::new("X", "1");
        p.class.etim = Some("EC12".into());
        p.dimensions = Some(crate::catalog::Dimensions {
            width_mm: 12000.0,
            height_mm: 1.0,
            depth_mm: 1.0,
        });
        let f = check(&p);
        assert!(f.iter().any(|s| s.contains("ETIM")));
        assert!(f.iter().any(|s| s.contains("unit mix-up")));
        assert!(f.iter().any(|s| s.contains("description")));
    }

    #[test]
    fn zip_with_bmecat_is_read_and_second_run_updates_a_changed_part() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let inbox = dir.path().join("inbox");
        fs::create_dir_all(inbox.join("siemens")).unwrap();
        let zip_path = inbox.join("siemens/export.zip");
        let mut w = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
        w.start_file("c.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(bmecat_file("Siemens AG", "3RT2016", 3).as_bytes())
            .unwrap();
        w.finish().unwrap();
        let cat = dir.path().join("parts.json");
        let r = import_inbox(&inbox, Some(&cat), &opts()).unwrap();
        assert_eq!(r.makers["Siemens"].added, 1, "{}", r.render());

        fs::remove_file(&zip_path).unwrap();
        fs::write(
            inbox.join("siemens/c.xml"),
            bmecat_file("Siemens AG", "3RT2016", 4),
        )
        .unwrap();
        let r = import_inbox(&inbox, Some(&cat), &opts()).unwrap();
        assert_eq!(r.makers["Siemens"].updated, 1);
        assert!(cat.with_extension("json.bak").exists());
    }

    #[test]
    fn guide_lists_every_maker_and_flags_logins() {
        let g = maker_guide(&["WAGO".into()]);
        assert!(
            g.iter()
                .any(|l| l.starts_with("WAGO (files found; LOGIN NEEDED)"))
        );
        assert!(g.iter().any(|l| l.starts_with("Rittal")));
    }

    #[test]
    fn only_makers_with_a_file_in_their_folder_count_as_found() {
        let dir = tempfile::tempdir().unwrap();
        assert!(makers_with_files(dir.path()).is_empty());
        std::fs::create_dir_all(dir.path().join("wago")).unwrap();
        assert!(makers_with_files(dir.path()).is_empty(), "empty folder");
        std::fs::write(dir.path().join("wago").join("a.csv"), "x").unwrap();
        assert_eq!(makers_with_files(dir.path()), vec!["WAGO".to_owned()]);
    }

    /// A BMEcat 1.2 file the way a maker with ETIM codes would write it. The
    /// codes are made up for the test.
    fn old_file(order: &str, price: &str, per: u32, markup: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<BMECAT version="1.2"><HEADER><CATALOG><CURRENCY>EUR</CURRENCY></CATALOG>
<SUPPLIER><SUPPLIER_NAME>WAGO GmbH &amp; Co. KG</SUPPLIER_NAME></SUPPLIER></HEADER>
<T_NEW_CATALOG><ARTICLE><SUPPLIER_AID>{order}</SUPPLIER_AID>
<ARTICLE_DETAILS><DESCRIPTION_SHORT>{markup}</DESCRIPTION_SHORT></ARTICLE_DETAILS>
<ARTICLE_FEATURES><REFERENCE_FEATURE_SYSTEM_NAME>ETIM-9.0</REFERENCE_FEATURE_SYSTEM_NAME>
<REFERENCE_FEATURE_GROUP_ID>EC900001</REFERENCE_FEATURE_GROUP_ID>
<FEATURE><FNAME>EF900001</FNAME><FVALUE>5.2</FVALUE><FUNIT>EU900001</FUNIT></FEATURE>
</ARTICLE_FEATURES>
<ARTICLE_ORDER_DETAILS><ORDER_UNIT>C62</ORDER_UNIT><PRICE_QUANTITY>{per}</PRICE_QUANTITY></ARTICLE_ORDER_DETAILS>
<ARTICLE_PRICE_DETAILS><ARTICLE_PRICE price_type="net_list"><PRICE_AMOUNT>{price}</PRICE_AMOUNT></ARTICLE_PRICE></ARTICLE_PRICE_DETAILS>
</ARTICLE></T_NEW_CATALOG></BMECAT>"#
        )
    }

    fn release() -> Vec<(String, Vec<u8>)> {
        vec![
            (
                "f.csv".into(),
                b"Code;Desc EN\nEF900001;Width\nEF900002;x\nEF900003;y\n".to_vec(),
            ),
            (
                "u.csv".into(),
                b"Code;Desc EN;Abbreviation\nEU900001;Millimetre;mm\nEU900002;x;y\n".to_vec(),
            ),
        ]
    }

    #[test]
    fn a_bmecat_1_2_file_with_etim_codes_gives_prices_and_sizes_when_the_release_is_installed() {
        let dir = tempfile::tempdir().unwrap();
        let catalog = dir.path().join("parts.json");
        let inbox = dir.path().join("inbox");
        prepare_inbox(&inbox).unwrap();
        fs::write(
            inbox.join("wago/old.xml"),
            old_file(
                "2002-1201",
                "42.00",
                100,
                "Terminal <b>2.5</b> &amp; marker",
            ),
        )
        .unwrap();

        // Without a release: the price and 1.2 are read, the codes are named.
        let first = import_inbox(
            &inbox,
            Some(&catalog),
            &InboxOptions {
                dry_run: true,
                ..opts()
            },
        )
        .unwrap();
        assert_eq!(first.total_read(), 1, "{}", first.render());
        assert_eq!(first.makers["WAGO"].no_price, 0);
        let notes = first.notes.join("\n");
        assert!(notes.contains("no ETIM release is installed"), "{notes}");
        assert!(notes.contains("EF900001"), "{notes}");

        // With the release installed beside the catalog, the width is read.
        let model = EtimModel::from_files("ETIM-9.0.zip", &release()).unwrap();
        fs::create_dir_all(dir.path().join("etim")).unwrap();
        fs::write(
            EtimModel::installed_path(&dir.path().join("etim")),
            serde_json::to_vec(&model).unwrap(),
        )
        .unwrap();
        let second = import_inbox(&inbox, Some(&catalog), &opts()).unwrap();
        assert!(
            !second.notes.join("\n").contains("ETIM code"),
            "{}",
            second.render()
        );
        let saved = Catalog::load(&catalog).unwrap();
        let part = saved.find("WAGO", "2002-1201").unwrap();
        assert_eq!(part.description, "Terminal 2.5 & marker");
        let price = part.price.as_ref().unwrap();
        assert_eq!((price.amount, price.per_label()), (42.0, "per 100".into()));
        assert!(
            part.data.contains_key("width") || part.data.contains_key("width_mm"),
            "{:?}",
            part.data
        );
    }

    #[test]
    fn a_part_in_two_files_says_which_one_won_when_they_differ() {
        let dir = tempfile::tempdir().unwrap();
        let catalog = dir.path().join("parts.json");
        let inbox = dir.path().join("inbox");
        prepare_inbox(&inbox).unwrap();
        fs::write(
            inbox.join("wago/a.xml"),
            old_file("2002-1201", "42.00", 100, "Terminal"),
        )
        .unwrap();
        fs::write(
            inbox.join("wago/b.xml"),
            old_file("2002-1201", "0.45", 1, "Terminal"),
        )
        .unwrap();
        fs::write(
            inbox.join("wago/c.xml"),
            old_file("2002-1202", "1.00", 1, "Same"),
        )
        .unwrap();
        fs::write(
            inbox.join("wago/d.xml"),
            old_file("2002-1202", "1.00", 1, "Same"),
        )
        .unwrap();
        let r = import_inbox(&inbox, Some(&catalog), &opts()).unwrap();
        let w = r.warnings.join("\n");
        assert!(w.contains("2002-1201: in a.xml and in b.xml"), "{w}");
        assert!(
            w.contains("42.00 EUR per 100") || w.contains("0.45 EUR"),
            "{w}"
        );
        assert!(
            !w.contains("2002-1202"),
            "identical copies are not news: {w}"
        );
        let saved = Catalog::load(&catalog).unwrap();
        let p = saved
            .find("WAGO", "2002-1201")
            .unwrap()
            .price
            .clone()
            .unwrap();
        assert_eq!(
            p.amount, 0.45,
            "the later file (b.xml sorts after a.xml) won"
        );
    }

    #[test]
    fn sizes_a_file_gives_only_in_part_are_checked_too() {
        let mut p = CatalogPart::new("X", "1");
        p.description = "d".into();
        p.data
            .insert("width_mm".into(), novo_core::Value::Float(-5.2));
        p.data
            .insert("height_mm".into(), novo_core::Value::Float(50000.0));
        let f = check(&p);
        assert!(
            f.iter()
                .any(|s| s.contains("width -5.2 mm is zero or negative")),
            "{f:?}"
        );
        assert!(
            f.iter().any(|s| s.contains("height 50000 mm is over 3000")),
            "{f:?}"
        );
    }

    #[test]
    fn dropped_rows_odd_numbers_and_bad_sizes_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = dir.path().join("inbox");
        let maker = inbox.join("Acme");
        fs::create_dir_all(&maker).unwrap();
        let mut csv = String::from("Order number;Description;Width;Height;Depth\n");
        for n in 1201..1207 {
            csv.push_str(&format!("2002-{n};Terminal;5;60;40\n"));
        }
        csv.push_str("2002-12;Cut off;5;60;40\n");
        csv.push_str(";No number;5;60;40\n");
        csv.push_str("2002-1300;Huge;50000;60;40\n");
        csv.push_str("2002-1301;Negative;-5;60;40\n");
        fs::write(maker.join("p.csv"), csv).unwrap();
        let r = import_inbox(
            &inbox,
            Some(&dir.path().join("cat.json")),
            &InboxOptions {
                dry_run: true,
                ..Default::default()
            },
        )
        .unwrap();
        let all = r.warnings.join("\n");
        assert!(all.contains("left out"), "{all}");
        assert!(all.contains("2002-12\" is built differently"), "{all}");
        assert!(all.contains("over 3000"), "{all}");
        assert!(all.contains("zero, negative"), "{all}");
    }
}
