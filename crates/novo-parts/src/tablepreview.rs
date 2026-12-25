//! The preview and validation of a table import: what every row of the file
//! becomes, row by row, before the catalog is touched.
//!
//! [`build_preview`] reads each row through the [`Mapping`], converts values
//! to the units KoperCAD stores, checks them and reports what it did in
//! words. Nothing is guessed: a value that cannot be read or is implausible
//! is left out of the part (and said so), and a field the file has no column
//! for stays unknown. [`ImportPreview::coverage`] lists how many parts have
//! each field, so the person sees what the file does not tell.

use std::collections::{BTreeSet, HashMap};

use novo_core::Value;

use crate::catalog::{Catalog, CatalogPart, Dimensions, MergePreview, PartKey, keys, split_list};
use crate::csv::cell_value;
use crate::recipes::{
    connection_kind, currency_of, lifecycle_of, local_keys as lk, parse_quantity, recipe_for,
};
use crate::schema::{
    ConnectionKind, DataSource, Lifecycle, PartTerminal, Price, Provenance, Side, eng,
};
use crate::tablefile::Sheet;
use crate::tablemap::{DuplicateRule, Mapping, Target, is_eclass_code, is_etim_class, stored_unit};

/// How serious a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Information: an assumption or a value left unknown.
    Note,
    /// A value was left out or looks wrong; the row is still imported.
    Warning,
    /// The row is not imported.
    Error,
}

/// One finding about a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub severity: Severity,
    /// Header of the column, empty for a finding about the whole row.
    pub column: String,
    pub message: String,
}

/// What the import does with a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowStatus {
    /// A part the catalog does not have.
    New,
    /// A part the catalog has, with different data: the entry is replaced.
    Changed,
    /// Already in the catalog exactly like this.
    Unchanged,
    /// Not imported (see the issues).
    Skipped,
}

/// One row of the file as the import sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewRow {
    /// Row number in the sheet, 1-based, as the spreadsheet shows it.
    pub line: usize,
    pub status: RowStatus,
    pub manufacturer: String,
    pub order_number: String,
    pub description: String,
    pub issues: Vec<Issue>,
    /// Position in [`ImportPreview::parts`] when the row is imported.
    pub part: Option<usize>,
}

impl PreviewRow {
    pub fn worst(&self) -> Option<Severity> {
        self.issues.iter().map(|i| i.severity).max()
    }
}

/// How many of the imported parts have one field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coverage {
    pub label: &'static str,
    pub have: usize,
    pub total: usize,
}

/// Counts for the summary line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub new: usize,
    pub changed: usize,
    pub unchanged: usize,
    pub skipped: usize,
    /// Rows a repeated-order-number rule left out or merged into another
    /// row: a choice, not an error.
    pub repeated: usize,
    /// Rows imported with at least one warning.
    pub warned: usize,
}

/// Everything the dialog shows before Import.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ImportPreview {
    /// Mapping problems that stop the import. When not empty there are no
    /// rows and no parts.
    pub problems: Vec<String>,
    pub rows: Vec<PreviewRow>,
    /// The parts that would be added or replaced, one per maker and order
    /// number.
    pub parts: Vec<CatalogPart>,
    /// What merging the parts into the catalog would do.
    pub merge: MergePreview,
    pub coverage: Vec<Coverage>,
    /// Units that were assumed because neither header nor cell had one.
    pub assumptions: Vec<String>,
    /// Order numbers that appear in more than one row, and what was done.
    pub repeated: Vec<RepeatedPart>,
    /// The rule the repeated rows were read with.
    pub rule: DuplicateRule,
}

/// One part that several rows describe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatedPart {
    pub manufacturer: String,
    pub order_number: String,
    /// Rows (1-based) that carry it, in file order.
    pub lines: Vec<usize>,
    /// The row whose data is used (the first for a merge).
    pub used: usize,
}

impl ImportPreview {
    pub fn counts(&self) -> Counts {
        let mut c = Counts::default();
        for row in &self.rows {
            match row.status {
                RowStatus::New => c.new += 1,
                RowStatus::Changed => c.changed += 1,
                RowStatus::Unchanged => c.unchanged += 1,
                RowStatus::Skipped if row.worst() < Some(Severity::Error) => c.repeated += 1,
                RowStatus::Skipped => c.skipped += 1,
            }
            if row.status != RowStatus::Skipped && row.worst() >= Some(Severity::Warning) {
                c.warned += 1;
            }
        }
        c
    }

    /// Whether Import would change the catalog.
    pub fn can_import(&self) -> bool {
        let c = self.counts();
        self.problems.is_empty() && c.new + c.changed > 0
    }

    /// Adds the parts to `catalog`. Returns how many were new.
    pub fn apply(&self, catalog: &mut Catalog) -> usize {
        self.parts
            .iter()
            .filter(|p| catalog.upsert((*p).clone()))
            .count()
    }

    /// The one-line summary: `12 new, 3 changed, 1 unchanged, 2 skipped`.
    pub fn summary(&self) -> String {
        let c = self.counts();
        let mut parts = vec![format!("{} new", c.new), format!("{} changed", c.changed)];
        if c.unchanged > 0 {
            parts.push(format!("{} already in the catalog", c.unchanged));
        }
        if c.skipped > 0 {
            parts.push(format!("{} not imported", c.skipped));
        }
        if !self.repeated.is_empty() {
            let n = self.repeated.len();
            let rows = c.repeated;
            parts.push(format!(
                "{n} repeated order {} ({rows} {} {})",
                if n == 1 { "number" } else { "numbers" },
                if rows == 1 { "row" } else { "rows" },
                if self.rule == DuplicateRule::Merge {
                    "merged into the first row"
                } else {
                    "not used"
                }
            ));
        }
        parts.join(", ")
    }

    /// A plain-text report of the preview, for saving next to the file.
    pub fn render(&self, file: &str) -> String {
        use std::fmt::Write as _;
        let mut out = format!("Parts table import: {file}\n{}\n", self.summary());
        for problem in &self.problems {
            let _ = writeln!(out, "PROBLEM  {problem}");
        }
        for a in &self.assumptions {
            let _ = writeln!(out, "ASSUMED  {a}");
        }
        for c in &self.coverage {
            let _ = writeln!(out, "FIELD    {}: {} of {} parts", c.label, c.have, c.total);
        }
        for row in &self.rows {
            for i in &row.issues {
                let level = match i.severity {
                    Severity::Error => "ERROR  ",
                    Severity::Warning => "WARNING",
                    Severity::Note => "NOTE   ",
                };
                let column = if i.column.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", i.column)
                };
                let _ = writeln!(
                    out,
                    "{level} row {} {}{column}: {}",
                    row.line, row.order_number, i.message
                );
            }
        }
        out
    }
}

/// Reads every row below the header through `mapping`. `file` and `today`
/// go into each part's provenance. `catalog` decides new, changed or
/// unchanged and is not modified.
pub fn build_preview(
    sheet: &Sheet,
    mapping: &Mapping,
    file: &str,
    today: &str,
    catalog: &Catalog,
) -> ImportPreview {
    let aliases = crate::MakerAliases::default_path()
        .map(|p| crate::MakerAliases::load(&p))
        .unwrap_or_default();
    build_preview_with(sheet, mapping, file, today, catalog, &aliases)
}

/// [`build_preview`] with the maker aliases already loaded, so a caller
/// that rebuilds the preview after every change reads the file once.
pub fn build_preview_with(
    sheet: &Sheet,
    mapping: &Mapping,
    file: &str,
    today: &str,
    catalog: &Catalog,
    aliases: &crate::MakerAliases,
) -> ImportPreview {
    let problems = mapping.problems();
    if !problems.is_empty() {
        return ImportPreview {
            problems,
            ..Default::default()
        };
    }
    let mut rows: Vec<PreviewRow> = Vec::new();
    let mut built: Vec<Option<CatalogPart>> = Vec::new();
    let mut by_key: HashMap<PartKey, usize> = HashMap::new();
    let mut lines_of: HashMap<PartKey, Vec<usize>> = HashMap::new();
    let mut order: Vec<(PartKey, String, String)> = Vec::new();
    let mut assumed: BTreeSet<usize> = BTreeSet::new();
    let body = sheet.rows.get(mapping.header_row + 1..).unwrap_or_default();
    for (i, cells) in body.iter().enumerate() {
        if cells.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        let line = sheet.line_of(mapping.header_row + 1 + i);
        let mut row = PreviewRow {
            line,
            status: RowStatus::Skipped,
            manufacturer: String::new(),
            order_number: String::new(),
            description: String::new(),
            issues: Vec::new(),
            part: None,
        };
        match read_row(cells, mapping, file, today, aliases, &mut row, &mut assumed) {
            Some(part) => {
                row.manufacturer = part.manufacturer.clone();
                row.order_number = part.order_number.clone();
                row.description = part.description.clone();
                let key = part.key();
                let seen = lines_of.entry(key.clone()).or_default();
                if seen.is_empty() {
                    order.push((
                        key.clone(),
                        part.manufacturer.clone(),
                        part.order_number.clone(),
                    ));
                }
                seen.push(line);
                let index = built.len();
                built.push(Some(part));
                match by_key.get(&key).copied() {
                    None => {
                        by_key.insert(key, index);
                        row.part = Some(index);
                    }
                    Some(earlier) => match mapping.duplicates {
                        DuplicateRule::KeepLast => {
                            built[earlier] = None;
                            if let Some(old) = rows.iter_mut().find(|r| r.part == Some(earlier)) {
                                old.part = None;
                                old.status = RowStatus::Skipped;
                            }
                            by_key.insert(key, index);
                            row.part = Some(index);
                        }
                        DuplicateRule::KeepFirst => built[index] = None,
                        DuplicateRule::Merge => {
                            if let Some(later) = built[index].take()
                                && let Some(first) = built[earlier].as_mut()
                            {
                                fill_gaps(first, &later);
                            }
                        }
                    },
                }
            }
            None => {
                row.manufacturer = text_at(cells, mapping.column_of(&Target::Manufacturer));
                row.order_number = text_at(cells, mapping.column_of(&Target::OrderNumber));
                row.description = text_at(cells, mapping.column_of(&Target::Description));
            }
        }
        rows.push(row);
    }
    // Compact the parts and point the rows at the new positions.
    let mut remap = vec![None; built.len()];
    let mut parts = Vec::new();
    for (old, part) in built.into_iter().enumerate() {
        if let Some(part) = part {
            remap[old] = Some(parts.len());
            parts.push(part);
        }
    }
    for row in &mut rows {
        row.part = row.part.and_then(|p| remap[p]);
        if let Some(p) = row.part {
            row.status = match catalog.get(&parts[p].key()) {
                None => RowStatus::New,
                Some(existing) if *existing != parts[p] => RowStatus::Changed,
                Some(_) => RowStatus::Unchanged,
            };
        }
    }
    let merge = catalog.preview_merge(&parts);
    let coverage = coverage_of(&parts);
    let repeated = order
        .into_iter()
        .filter_map(|(key, manufacturer, order_number)| {
            let lines = lines_of.remove(&key)?;
            (lines.len() > 1).then(|| RepeatedPart {
                manufacturer,
                order_number,
                used: match mapping.duplicates {
                    DuplicateRule::KeepLast => lines[lines.len() - 1],
                    _ => lines[0],
                },
                lines,
            })
        })
        .collect::<Vec<RepeatedPart>>();
    // Every row of a repeated part that is not the one used says so, with
    // the row that is.
    for group in &repeated {
        let first = group.lines[0];
        for &l in &group.lines {
            let others: Vec<usize> = group.lines.iter().copied().filter(|x| *x != l).collect();
            let (severity, message) = match mapping.duplicates {
                DuplicateRule::Merge if l != first => (
                    Severity::Note,
                    format!(
                        "the same part is in {}; this row only fills what row {first} leaves empty",
                        rows_text(&others)
                    ),
                ),
                DuplicateRule::Merge => (
                    Severity::Note,
                    format!(
                        "the same part is in {}; what this row leaves empty is filled from them",
                        rows_text(&others)
                    ),
                ),
                _ if l != group.used => (
                    Severity::Warning,
                    format!(
                        "the same part is in row {}, which is used instead",
                        group.used
                    ),
                ),
                _ => (
                    Severity::Note,
                    format!(
                        "the same part is also in {}; this row is used",
                        rows_text(&others)
                    ),
                ),
            };
            if let Some(row) = rows.iter_mut().find(|r| r.line == l) {
                row.issues.push(Issue {
                    severity,
                    column: String::new(),
                    message,
                });
            }
        }
    }
    let assumptions = assumed
        .into_iter()
        .filter_map(|c| {
            let column = &mapping.columns[c];
            let unit = stored_unit(column.target.dim()?);
            (!unit.is_empty()).then(|| {
                format!(
                    "Column \"{}\" has no unit in its header or in some cells: those values are taken as {unit}.",
                    column.header
                )
            })
        })
        .collect();
    ImportPreview {
        problems,
        rows,
        parts,
        merge,
        coverage,
        assumptions,
        repeated,
        rule: mapping.duplicates,
    }
}

/// `row 4`, `rows 4 and 6`, `rows 4, 5 and 6`.
pub fn rows_text(lines: &[usize]) -> String {
    match lines {
        [] => "no row".into(),
        [one] => format!("row {one}"),
        [init @ .., last] => format!(
            "rows {} and {last}",
            init.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// Fills what `first` leaves empty from `later` (same part, another row).
fn fill_gaps(first: &mut CatalogPart, later: &CatalogPart) {
    if first.type_number.is_empty() {
        first.type_number = later.type_number.clone();
    }
    if first.description.is_empty() {
        first.description = later.description.clone();
    }
    if first.letter_codes.is_empty() {
        first.letter_codes = later.letter_codes.clone();
    }
    if first.keywords.is_empty() {
        first.keywords = later.keywords.clone();
    }
    if first.function.is_empty() {
        first.function = later.function.clone();
    }
    if first.dimensions.is_none() {
        first.dimensions = later.dimensions;
        first.dimensions_source = later.dimensions_source;
    }
    first.not_confirmed |= later.not_confirmed;
    if first.price.is_none() {
        first.price = later.price.clone();
    }
    if first.class.etim.is_none() {
        first.class.etim = later.class.etim.clone();
    }
    if first.class.eclass.is_none() {
        first.class.eclass = later.class.eclass.clone();
    }
    if first.lifecycle == Lifecycle::Unknown {
        first.lifecycle = later.lifecycle;
    }
    if first.terminals.is_empty() {
        first.terminals = later.terminals.clone();
    }
    for (key, value) in &later.data {
        first
            .data
            .entry(key.clone())
            .or_insert_with(|| value.clone());
    }
    for (key, source) in &later.sources {
        first.sources.entry(key.clone()).or_insert(*source);
    }
}

fn text_at(cells: &[String], column: Option<usize>) -> String {
    column
        .and_then(|c| cells.get(c))
        .map(|t| t.trim().to_owned())
        .unwrap_or_default()
}

/// Everything one row says, before it becomes a part.
#[derive(Default)]
struct Draft {
    manufacturer: String,
    order_number: String,
    type_number: String,
    description: String,
    letter_codes: Vec<String>,
    keywords: Vec<String>,
    function: String,
    size: [Option<f64>; 3],
    measures: Vec<(&'static str, f64)>,
    etim: Option<String>,
    eclass: Option<String>,
    price: Option<(f64, String)>,
    price_date: Option<String>,
    price_per: Option<u32>,
    /// A price basis that is not "pieces" (per metre ...): the price is left out.
    price_basis_other: Option<String>,
    lifecycle: Lifecycle,
    connection: Option<ConnectionKind>,
    connection_count: Option<usize>,
    wire_min: Option<f64>,
    wire_max: Option<f64>,
    custom: Vec<(String, Value)>,
}

/// One cell of a row: its text, its column and the column's place.
struct Field<'a> {
    raw: &'a str,
    column: &'a crate::tablemap::ColumnMap,
    index: usize,
}

fn read_row(
    cells: &[String],
    mapping: &Mapping,
    file: &str,
    today: &str,
    aliases: &crate::MakerAliases,
    row: &mut PreviewRow,
    assumed: &mut BTreeSet<usize>,
) -> Option<CatalogPart> {
    let mut d = Draft::default();
    for (index, column) in mapping.columns.iter().enumerate() {
        let raw = cells.get(index).map(|c| c.trim()).unwrap_or_default();
        if raw.is_empty() || column.target == Target::Ignore {
            continue;
        }
        let mut warn = |severity: Severity, message: String| {
            row.issues.push(Issue {
                severity,
                column: column.header.clone(),
                message,
            });
        };
        let f = Field { raw, column, index };
        read_cell(&mut d, &f, (mapping, assumed), &mut warn);
    }

    if !check_draft(&mut d, mapping, aliases, row) {
        return None;
    }
    Some(make_part(d, mapping, file, today))
}

/// Puts what a cell says where its column says.
fn read_cell(
    d: &mut Draft,
    f: &Field<'_>,
    (mapping, assumed): (&Mapping, &mut BTreeSet<usize>),
    warn: &mut impl FnMut(Severity, String),
) {
    let (raw, column, index) = (f.raw, f.column, f.index);
    match &column.target {
        Target::Ignore => {}
        Target::Manufacturer => d.manufacturer = raw.to_owned(),
        Target::OrderNumber => {
            d.order_number = raw.to_owned();
            if raw.chars().count() > 40 {
                warn(
                    Severity::Warning,
                    "an order number this long is unusual; check the column".into(),
                );
            }
        }
        Target::TypeNumber => d.type_number = raw.to_owned(),
        Target::Description => d.description = raw.to_owned(),
        Target::LetterCodes => {
            d.letter_codes = split_list(&raw.replace([';', ' '], ","))
                .into_iter()
                .map(|c| c.trim_start_matches('-').to_uppercase())
                .collect();
        }
        Target::Keywords => d.keywords = split_list(&raw.replace(';', ",")),
        Target::Function => d.function = raw.to_lowercase(),
        Target::Width | Target::Height | Target::Depth => {
            let slot = match column.target {
                Target::Width => 0,
                Target::Height => 1,
                _ => 2,
            };
            if let Some(v) = number(raw, column, warn, assumed, index)
                && plausible(v, 3000.0, "size in mm", warn, false, false)
            {
                d.size[slot] = Some(v);
            }
        }
        Target::Measure(key) => read_measure(d, f, assumed, key, warn),
        Target::Etim | Target::Eclass => read_class(d, f, warn),
        Target::Price | Target::PriceDate | Target::PricePer => {
            read_price(d, f, mapping, warn);
        }
        Target::Lifecycle | Target::Connection | Target::ConnectionCount => {
            read_kind(d, f, assumed, warn);
        }
        Target::WireMin | Target::WireMax | Target::WireRange => {
            read_wire(d, f, assumed, warn);
        }
        Target::Custom(key) => d.custom.push((key.clone(), cell_value(raw))),
    }
}

fn read_measure(
    d: &mut Draft,
    f: &Field<'_>,
    assumed: &mut BTreeSet<usize>,
    key: &'static str,
    warn: &mut impl FnMut(Severity, String),
) {
    let (raw, column, index) = (f.raw, f.column, f.index);
    if let Some(v) = number(raw, column, warn, assumed, index) {
        let bounds = match key {
            eng::POWER_LOSS_W => Some((5000.0, "power loss in W")),
            eng::RATED_CURRENT_A | eng::AC3_CURRENT_A | eng::AC1_CURRENT_A => {
                Some((10_000.0, "current in A"))
            }
            "rated_voltage_v" | eng::COIL_VOLTAGE_V => Some((36_000.0, "voltage in V")),
            eng::POLES => Some((8.0, "pole count")),
            _ => None,
        };
        let ok = bounds.is_none_or(|(hi, what)| {
            // Too high is a warning and the value is kept;
            // zero (except a loss) or negative is dropped.
            plausible(v, hi, what, warn, true, key == eng::POWER_LOSS_W)
        });
        let poles_whole = key != eng::POLES || (v.fract() == 0.0 && v >= 1.0);
        if !poles_whole {
            warn(
                Severity::Warning,
                format!("{raw} is not a pole count; the value is left unknown"),
            );
        } else if ok {
            d.measures.push((key, v));
        }
    }
}

/// An ETIM or ECLASS code.
fn read_class(d: &mut Draft, f: &Field<'_>, warn: &mut impl FnMut(Severity, String)) {
    let (raw, column) = (f.raw, f.column);
    match &column.target {
        Target::Etim => {
            let code = raw.trim().to_uppercase();
            if is_etim_class(&code) {
                d.etim = Some(code);
            } else {
                warn(
                    Severity::Warning,
                    format!(
                        "\"{raw}\" is not an ETIM class (EC and six digits); the class is left unknown"
                    ),
                );
            }
        }
        Target::Eclass => {
            if is_eclass_code(raw) {
                let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
                d.eclass = Some(format!(
                    "{}-{}-{}-{}",
                    &digits[0..2],
                    &digits[2..4],
                    &digits[4..6],
                    &digits[6..8]
                ));
            } else {
                warn(
                    Severity::Warning,
                    format!(
                        "\"{raw}\" is not an ECLASS code (eight digits); the code is left unknown"
                    ),
                );
            }
        }
        _ => {}
    }
}

/// A price, its date and the number of pieces it is for.
fn read_price(
    d: &mut Draft,
    f: &Field<'_>,
    mapping: &Mapping,
    warn: &mut impl FnMut(Severity, String),
) {
    let (raw, column) = (f.raw, f.column);
    match &column.target {
        Target::Price => {
            let currency = currency_of(raw).unwrap_or_else(|| mapping.currency.clone());
            if let Some(v) = price(raw, warn) {
                d.price = Some((v, currency));
            }
        }
        Target::PriceDate => match parse_price_date(raw) {
            Ok((date, note)) => {
                d.price_date = Some(date);
                if let Some(note) = note {
                    warn(Severity::Note, note);
                }
            }
            Err(why) => warn(
                Severity::Warning,
                format!("{why}; the price is dated with the day of the import"),
            ),
        },
        Target::PricePer => match price_basis(raw) {
            Ok(n) => d.price_per = Some(n),
            Err(PriceBasis::Other) => d.price_basis_other = Some(raw.to_owned()),
            Err(PriceBasis::Unreadable) => warn(
                Severity::Warning,
                format!("\"{raw}\" is not a number of pieces; the price is taken as per piece"),
            ),
        },
        _ => {}
    }
}

/// Lifecycle, connection kind and connection count.
fn read_kind(
    d: &mut Draft,
    f: &Field<'_>,
    assumed: &mut BTreeSet<usize>,
    warn: &mut impl FnMut(Severity, String),
) {
    let (raw, column, index) = (f.raw, f.column, f.index);
    match &column.target {
        Target::Lifecycle => {
            d.lifecycle = lifecycle_of(raw);
            if d.lifecycle == Lifecycle::Unknown {
                warn(
                    Severity::Note,
                    format!("status \"{raw}\" is not recognised; left unknown"),
                );
            }
        }
        Target::Connection => {
            let kind = connection_kind(raw);
            if kind == ConnectionKind::Unknown {
                warn(
                    Severity::Note,
                    format!("connection \"{raw}\" is not recognised; left unknown"),
                );
            } else {
                d.connection = Some(kind);
            }
        }
        Target::ConnectionCount => {
            if let Some(v) = number(raw, column, warn, assumed, index)
                && v.fract() == 0.0
                && v >= 1.0
            {
                d.connection_count = Some(v as usize);
            } else {
                warn(
                    Severity::Warning,
                    format!("\"{raw}\" is not a number of connections"),
                );
            }
        }
        _ => {}
    }
}

/// Conductor sizes: smallest, largest or a range.
fn read_wire(
    d: &mut Draft,
    f: &Field<'_>,
    assumed: &mut BTreeSet<usize>,
    warn: &mut impl FnMut(Severity, String),
) {
    let (raw, column, index) = (f.raw, f.column, f.index);
    match &column.target {
        Target::WireMin | Target::WireMax
            if crate::wiresize::parse(raw, &column.unit).is_some() =>
        {
            match crate::wiresize::parse(raw, &column.unit) {
                Some(Ok(w)) => {
                    // A single size in a "smallest" or "largest" column is that size.
                    let mm2 = w.min.unwrap_or(w.max);
                    if column.target == Target::WireMin {
                        d.wire_min = Some(mm2);
                    } else {
                        d.wire_max = Some(w.max);
                    }
                    warn(
                        Severity::Note,
                        format!("\"{raw}\" is {} mm² ({} converted)", fmt_mm2(mm2), w.unit),
                    );
                }
                Some(Err(why)) => warn(Severity::Warning, why),
                None => {}
            }
        }
        Target::WireMin | Target::WireMax => {
            if let Some(v) = number(raw, column, warn, assumed, index)
                && plausible(v, 1000.0, "conductor size in mm²", warn, false, false)
            {
                if column.target == Target::WireMin {
                    d.wire_min = Some(v);
                } else {
                    d.wire_max = Some(v);
                }
            }
        }
        Target::WireRange if crate::wiresize::parse(raw, &column.unit).is_some() => {
            match crate::wiresize::parse(raw, &column.unit) {
                Some(Ok(w)) => {
                    d.wire_min = w.min;
                    d.wire_max = Some(w.max);
                    let converted = match w.min {
                        Some(lo) => format!("{} ... {}", fmt_mm2(lo), fmt_mm2(w.max)),
                        None => fmt_mm2(w.max),
                    };
                    warn(
                        Severity::Note,
                        format!("\"{raw}\" is {converted} mm² ({} converted)", w.unit),
                    );
                    if w.min.is_none() {
                        warn(
                            Severity::Note,
                            "one value, taken as the largest conductor; the smallest is unknown"
                                .into(),
                        );
                    }
                }
                Some(Err(why)) => warn(Severity::Warning, why),
                None => {}
            }
        }
        Target::WireRange => match parse_quantity(raw) {
            Some(q) => {
                let unit = if q.unit.is_empty() {
                    column.unit.to_lowercase().replace('²', "2")
                } else {
                    q.unit.clone()
                };
                match crate::recipes::Dim::Area.factor(&unit) {
                    Some(f) => {
                        if q.unit.is_empty() && column.unit.is_empty() {
                            assumed.insert(index);
                        }
                        d.wire_min = q.range.then_some(q.low * f);
                        d.wire_max = Some(q.high * f);
                        if !q.range {
                            warn(
                                    Severity::Note,
                                    "one value, taken as the largest conductor; the smallest is unknown".into(),
                                );
                        }
                    }
                    None => warn(
                        Severity::Warning,
                        format!("the unit {unit} is not a conductor size; left unknown"),
                    ),
                }
            }
            None => warn(
                Severity::Warning,
                format!("\"{raw}\" holds no conductor size; left unknown"),
            ),
        },
        _ => {}
    }
}

/// Row-level checks; false when the row is not imported.
fn check_draft(
    d: &mut Draft,
    mapping: &Mapping,
    aliases: &crate::MakerAliases,
    row: &mut PreviewRow,
) -> bool {
    // Row-level checks.
    if d.manufacturer.is_empty() {
        d.manufacturer = mapping.default_manufacturer.trim().to_owned();
    }
    // `SE` and `SCHNEI` are Schneider Electric: one name per maker.
    d.manufacturer = aliases.display(&d.manufacturer);
    if d.order_number.is_empty() {
        row.issues.push(Issue {
            severity: Severity::Error,
            column: String::new(),
            message: "no order number; the row is not imported".into(),
        });
        return false;
    }
    // The digits of a number Excel turned into a power of ten are gone: a part
    // under that order number could never be ordered, so the row stays out.
    if looks_like_excel_exponent(&d.order_number) {
        row.issues.push(Issue {
            severity: Severity::Error,
            column: String::new(),
            message: format!(
                "order number \"{}\" looks like Excel turned a long number into a power of ten and the digits are lost; the row is not imported. Format the column as text in the source and export again",
                d.order_number
            ),
        });
        return false;
    }
    if d.manufacturer.is_empty() {
        row.issues.push(Issue {
            severity: Severity::Error,
            column: String::new(),
            message: "no manufacturer in the row and no default maker set; the row is not imported"
                .into(),
        });
        return false;
    }
    // The same check the folder import runs: an order number that does not
    // look like the maker's (a date Excel made out of 2002-12, a type name).
    if let Some(r) = recipe_for(&d.manufacturer)
        && let Some(w) = r.check_order(&d.order_number)
    {
        row.issues.push(Issue {
            severity: Severity::Warning,
            column: String::new(),
            message: w,
        });
    }
    if let Some(basis) = d.price_basis_other.take()
        && d.price.take().is_some()
    {
        row.issues.push(Issue {
            severity: Severity::Warning,
            column: String::new(),
            message: format!(
                "the price is for \"{basis}\", not for pieces; the price is left out because it could not be compared"
            ),
        });
    }
    if let (Some(lo), Some(hi)) = (d.wire_min, d.wire_max)
        && lo > hi
    {
        row.issues.push(Issue {
            severity: Severity::Warning,
            column: String::new(),
            message: format!("smallest conductor {lo} mm² is larger than the largest {hi} mm²; both are left unknown"),
        });
        d.wire_min = None;
        d.wire_max = None;
    }
    true
}

fn make_part(d: Draft, mapping: &Mapping, file: &str, today: &str) -> CatalogPart {
    let mut part = CatalogPart::new(d.manufacturer, d.order_number);
    part.type_number = d.type_number;
    part.description = d.description;
    part.letter_codes = d.letter_codes;
    part.keywords = d.keywords;
    part.function = d.function;
    let mut source_keys: Vec<String> = Vec::new();
    match d.size {
        [Some(width_mm), Some(height_mm), Some(depth_mm)] => {
            part.dimensions = Some(Dimensions {
                width_mm,
                height_mm,
                depth_mm,
            });
        }
        sizes => {
            for (key, v) in [keys::WIDTH_MM, keys::HEIGHT_MM, keys::DEPTH_MM]
                .into_iter()
                .zip(sizes)
            {
                if let Some(v) = v {
                    part.data.insert(key.into(), Value::Float(round(v)));
                    source_keys.push(key.into());
                }
            }
        }
    }
    for (key, v) in d.measures {
        let value = if key == eng::POLES {
            Value::Int(v as i64)
        } else {
            Value::Float(round(v))
        };
        part.data.insert(key.into(), value);
        source_keys.push(key.into());
    }
    for (key, v) in d.custom {
        part.data.entry(key).or_insert(v);
    }
    for (key, v) in [
        (lk::WIRE_MIN_MM2, d.wire_min),
        (lk::WIRE_MAX_MM2, d.wire_max),
    ] {
        if let Some(v) = v {
            part.data.insert(key.into(), Value::Float(round(v)));
            source_keys.push(key.into());
        }
    }
    // A list that only has a description column still states data in it
    // (`Spoel 24 V DC / 2 hulpcontacten 1 NO + 1 NC`): read what the text says
    // outright; a column of its own wins over the text.
    for (key, v) in crate::stated_data(&[part.description.as_str()]) {
        if !part.data.contains_key(&key) {
            part.data.insert(key.clone(), v);
            source_keys.push(key);
        }
    }
    if let Some(n) = d.connection_count {
        part.data
            .insert(lk::CONNECTION_COUNT.into(), Value::Int(n as i64));
    }
    if part.function == "terminal"
        && let Some(n) = d.connection_count.filter(|n| (1..=8).contains(n))
    {
        let wire = d
            .wire_min
            .zip(d.wire_max)
            .map(|(a, b)| (round(a), round(b)));
        part.terminals = (1..=n)
            .map(|i| PartTerminal {
                name: i.to_string(),
                kind: d.connection.unwrap_or_default(),
                wire_mm2: wire,
                side: Side::Unknown,
                position_mm: None,
                ..Default::default()
            })
            .collect();
    }
    part.class.etim = d.etim;
    part.class.eclass = d.eclass;
    part.lifecycle = d.lifecycle;
    if let Some((amount, currency)) = d.price {
        part.price = Some(Price {
            amount: round(amount),
            currency,
            per: d.price_per.unwrap_or(1),
            date: d.price_date.unwrap_or_else(|| today.to_owned()),
            unit: String::new(),
        });
    }
    // The person says what the file is; not saying it leaves the source of
    // every value unstated.
    if mapping.origin != DataSource::Unknown {
        for key in source_keys {
            part.sources.insert(key, mapping.origin);
        }
    }
    part.provenance = Some(Provenance {
        source: "import:table".into(),
        file: file.to_owned(),
        imported: today.to_owned(),
        licence_note: format!("user-supplied table {file}; not redistributable"),
    });
    crate::panel::migrate_properties(&mut part.data);
    part
}

/// A price list date as the date `2026-10-15`, with a note when the reading
/// is a guess. Reads `2026-10-15`, `15.10.2026`, `15/10/2026` (day first, as
/// in the German and Dutch lists), `10/2026` (the first of the month) and an
/// Excel date number.
pub(crate) fn parse_price_date(raw: &str) -> Result<(String, Option<String>), String> {
    let t = raw.trim();
    let date_part = t.split(['T', ' ']).next().unwrap_or(t);
    let num = |s: &str| s.parse::<u32>().ok();
    let parts: Vec<&str> = date_part.split(['-', '.', '/']).collect();
    let valid = |y: u32, m: u32, d: u32| -> Option<String> {
        let leap = (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400);
        let days = match m {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return None,
        };
        ((1990..=2100).contains(&y) && (1..=days).contains(&d))
            .then(|| format!("{y:04}-{m:02}-{d:02}"))
    };
    let bad = || format!("\"{raw}\" is not a date");
    // An Excel date number (days since 1899-12-30).
    if let Ok(serial) = t.replace(',', ".").parse::<f64>()
        && (25_000.0..80_000.0).contains(&serial)
    {
        // Days since 1970-01-01, then the civil date (Howard Hinnant's algorithm).
        let z = serial.floor() as i64 - 25_569 + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = (if m <= 2 { y + 1 } else { y }) as u32;
        return valid(y, m, d).map(|v| (v, None)).ok_or_else(bad);
    }
    match parts.as_slice() {
        [a, b, c] if a.len() == 4 => {
            let (y, m, d) = (num(a), num(b), num(c));
            match (y, m, d) {
                (Some(y), Some(m), Some(d)) => valid(y, m, d).map(|v| (v, None)).ok_or_else(bad),
                _ => Err(bad()),
            }
        }
        [a, b, c] if c.len() == 4 => {
            match (num(a), num(b), num(c)) {
                (Some(d), Some(m), Some(y)) => {
                    let note = (d <= 12 && m <= 12 && d != m).then(|| {
                    format!("\"{raw}\" read as day.month.year; month first would be a different date")
                });
                    valid(y, m, d).map(|v| (v, note)).ok_or_else(bad)
                }
                _ => Err(bad()),
            }
        }
        [a, b] if b.len() == 4 => match (num(a), num(b)) {
            (Some(m), Some(y)) => valid(y, m, 1)
                .map(|v| {
                    (
                        v,
                        Some(format!(
                            "\"{raw}\" has no day; the first of the month is used"
                        )),
                    )
                })
                .ok_or_else(bad),
            _ => Err(bad()),
        },
        [a, b] if a.len() == 4 => match (num(a), num(b)) {
            (Some(y), Some(m)) => valid(y, m, 1)
                .map(|v| {
                    (
                        v,
                        Some(format!(
                            "\"{raw}\" has no day; the first of the month is used"
                        )),
                    )
                })
                .ok_or_else(bad),
            _ => Err(bad()),
        },
        _ => Err(bad()),
    }
}

pub(crate) enum PriceBasis {
    /// A unit that is not pieces (metre, kilogram ...).
    Other,
    Unreadable,
}

/// The pieces a price is for: `100`, `per 100`, `100 pcs`, `1000 Stk.`.
pub(crate) fn price_basis(raw: &str) -> Result<u32, PriceBasis> {
    const PIECES: &[&str] = &[
        "piece", "pieces", "pcs", "pc", "stk", "st", "stuk", "stuks", "stck", "stuck", "stück",
        "e", "ea", "each", "x",
    ];
    const OTHER_UNITS: &[&str] = &[
        "m", "metre", "meter", "mtr", "kg", "l", "litre", "liter", "set", "pair", "pack", "box",
        "roll", "rol", "paar", "pak", "doos",
    ];
    let t = raw.trim().to_lowercase();
    let t = t
        .strip_prefix("per ")
        .or_else(|| t.strip_prefix("pro "))
        .unwrap_or(&t)
        .trim();
    let digits: String = t.chars().take_while(char::is_ascii_digit).collect();
    let rest = t[digits.len()..].trim().trim_end_matches('.');
    if digits.is_empty() {
        return if PIECES.contains(&rest) {
            Ok(1)
        } else if OTHER_UNITS.contains(&rest) {
            Err(PriceBasis::Other)
        } else {
            Err(PriceBasis::Unreadable)
        };
    }
    let n = digits.parse::<u32>().map_err(|_| PriceBasis::Unreadable)?;
    if !(1..=100_000).contains(&n) {
        return Err(PriceBasis::Unreadable);
    }
    if rest.is_empty() || PIECES.contains(&rest) {
        Ok(n)
    } else {
        Err(PriceBasis::Other)
    }
}

/// Reads a numeric cell in the column's unit. Pushes the reason and returns
/// `None` when the cell is not one number in a unit that fits.
/// A conductor area for a note: at most three decimals, no trailing zeros.
fn fmt_mm2(v: f64) -> String {
    novo_util::fmt::trim_decimals(v, 3)
}

fn number(
    raw: &str,
    column: &crate::tablemap::ColumnMap,
    warn: &mut impl FnMut(Severity, String),
    assumed: &mut BTreeSet<usize>,
    index: usize,
) -> Option<f64> {
    let dim = column.target.dim()?;
    let (text, ambiguous) = normalise_number_text(raw);
    if let Some(note) = ambiguous {
        warn(Severity::Warning, note);
    }
    let Some(q) = parse_quantity(&text) else {
        warn(
            Severity::Warning,
            format!("\"{raw}\" is not a number; the value is left unknown"),
        );
        return None;
    };
    if q.range {
        warn(
            Severity::Warning,
            if dim == crate::recipes::Dim::Area {
                format!(
                    "\"{raw}\" is a range, not one value; the value is left unknown. Choose \"Conductor range (mm²)\" for this column to take both ends"
                )
            } else {
                format!("\"{raw}\" is a range, not one value; the value is left unknown")
            },
        );
        return None;
    }
    let unit = if q.unit.is_empty() {
        column.unit.to_lowercase().replace('²', "2")
    } else {
        q.unit.clone()
    };
    let Some(factor) = dim.factor(&unit) else {
        warn(
            Severity::Warning,
            format!(
                "the unit {} in \"{raw}\" does not fit {}; the value is left unknown",
                q.unit,
                column.target.label()
            ),
        );
        return None;
    };
    if q.unit.is_empty() && column.unit.is_empty() {
        assumed.insert(index);
    }
    Some(q.low * factor)
}

/// Bounds check after conversion. Zero, negative or beyond `hi` for sizes
/// drops the value; for ratings (`keep_high`) a high value is kept with a
/// warning.
fn plausible(
    v: f64,
    hi: f64,
    what: &str,
    warn: &mut impl FnMut(Severity, String),
    keep_high: bool,
    zero_ok: bool,
) -> bool {
    if !v.is_finite() || v < 0.0 || (v == 0.0 && !zero_ok) {
        warn(
            Severity::Warning,
            format!("{v} is not a possible {what}; the value is left unknown"),
        );
        return false;
    }
    if v > hi {
        if keep_high {
            warn(
                Severity::Warning,
                format!("{v} is unusually high for a {what}; imported, please check the unit"),
            );
            return true;
        }
        warn(
            Severity::Warning,
            format!("{v} is not a possible {what}; the value is left unknown"),
        );
        return false;
    }
    true
}

/// Whether what stands around an amount is a currency (`€ `, `EUR`) or
/// nothing; any other word or sign (`%`, `kr 100`) would be a guess.
pub(crate) fn decoration_is_currency(lead: &str, trail: &str) -> bool {
    let decoration = format!("{} {}", lead.trim(), trail.trim());
    // Only currency: signs and three-letter codes, nothing else.
    let only_currency = decoration
        .split(|c: char| c.is_whitespace() || matches!(c, '€' | '£' | '$'))
        .filter(|w| !w.is_empty())
        .all(|w| w.len() == 3 && currency_of(w).is_some());
    only_currency && (decoration.trim().is_empty() || currency_of(&decoration).is_some())
}

fn price(raw: &str, warn: &mut impl FnMut(Severity, String)) -> Option<f64> {
    let not_a_price = |warn: &mut dyn FnMut(Severity, String)| {
        warn(
            Severity::Warning,
            format!("\"{raw}\" is not a price; the price is left unknown"),
        );
        None
    };
    let t = raw.replace(['\u{a0}', '\u{202f}'], " ");
    let (Some(first), Some(last)) = (
        t.find(|c: char| c.is_ascii_digit()),
        t.rfind(|c: char| c.is_ascii_digit()),
    ) else {
        return not_a_price(warn);
    };
    // What stands around the amount is a currency (`€ 12,50`, `12,50 EUR`,
    // Swiss `1'250.-`) or nothing. Any other word or sign (`12.5%`, `ab12`,
    // `kr 100`, `12,50/100`) would be a guess at the price or its currency.
    let (lead, body, trail) = (&t[..first], &t[first..=last], &t[last + 1..]);
    let (sign, lead) = match lead.trim_end().strip_suffix('-') {
        Some(rest) => ("-", rest),
        None => ("", lead),
    };
    let trail = trail.trim_start();
    let trail = trail
        .strip_prefix(".-")
        .or_else(|| trail.strip_prefix(",-"))
        .unwrap_or(trail)
        .trim_start_matches(['.', ',']);
    if !decoration_is_currency(lead, trail) {
        return not_a_price(warn);
    }
    // The amount: digits with `.`, `,`, `'` or a space as separators. A space
    // separates thousands only (`1 234,50`); `1 2 3` or `1.5E3` are not read.
    let well_formed = body
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '\'' | ' '))
        && body
            .split(' ')
            .skip(1)
            .all(|g| g.chars().take_while(char::is_ascii_digit).count() == 3);
    if !well_formed {
        return not_a_price(warn);
    }
    let joined: String = body.chars().filter(|c| !matches!(c, ' ' | '\'')).collect();
    let (text, ambiguous) = normalise_number_text(&format!("{sign}{joined}"));
    if let Some(note) = ambiguous {
        warn(Severity::Warning, note);
    }
    match parse_quantity(&text) {
        Some(q) if q.low.is_finite() && q.low > 0.0 && !q.range => {
            // The same limit the folder import uses (`recipes/apply.rs`).
            if q.low > 1.0e8 {
                warn(
                    Severity::Warning,
                    format!("\"{raw}\" is too large to be a price; the price is left unknown"),
                );
                return None;
            }
            if q.low < 0.01 {
                warn(
                    Severity::Warning,
                    format!(
                        "\"{raw}\" is unusually low for a price; imported, please check the unit"
                    ),
                );
            }
            Some(q.low)
        }
        _ => not_a_price(warn),
    }
}

/// Makes the leading number of a cell readable by the quantity parser:
/// `1.234,56` and `1,234.56` lose their thousands separator. A single
/// separator followed by three digits (`1,500`) is ambiguous: it is read as
/// a decimal separator and a note says so.
pub(crate) fn normalise_number_text(raw: &str) -> (String, Option<String>) {
    let t = raw.replace(['\u{a0}', '\u{202f}'], " ");
    let t = t.trim();
    let end = t
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '+' | '-')))
        .unwrap_or(t.len());
    let (num, rest) = t.split_at(end);
    let dots = num.matches('.').count();
    let commas = num.matches(',').count();
    if dots > 0 && commas > 0 {
        let decimal = if num.rfind('.') > num.rfind(',') {
            '.'
        } else {
            ','
        };
        let thousands = if decimal == '.' { ',' } else { '.' };
        let fixed: String = num
            .chars()
            .filter(|c| *c != thousands)
            .map(|c| if c == decimal { '.' } else { c })
            .collect();
        return (format!("{fixed}{rest}"), None);
    }
    for sep in ['.', ','] {
        let count = num.matches(sep).count();
        if count > 1 {
            // `1.234.567`: thousands separators only.
            let fixed: String = num.chars().filter(|c| *c != sep).collect();
            return (format!("{fixed}{rest}"), None);
        }
        if count == 1
            && let Some((int, frac)) = num.split_once(sep)
            && frac.len() == 3
            && (1..=3).contains(&int.trim_start_matches(['+', '-']).len())
            && int.trim_start_matches(['+', '-']) != "0"
        {
            let value = format!("{int}.{frac}");
            return (
                format!("{value}{rest}"),
                Some(format!(
                    "\"{num}\" is read as {value} (a decimal separator); if it means {int}{frac}, remove the thousands separator in the file"
                )),
            );
        }
    }
    (t.to_owned(), None)
}

/// `1.23457E+11`: what Excel shows for a long number stored as a number. Excel
/// always writes a sign and a two-digit exponent; `3E10` or `100E3` are plain order numbers and stay valid.
fn looks_like_excel_exponent(text: &str) -> bool {
    let t = text.trim();
    let Some((mantissa, exp)) = t.split_once(['E', 'e']) else {
        return false;
    };
    let digits_exp = exp.strip_prefix(['+', '-']);
    mantissa.chars().any(|c| c.is_ascii_digit())
        && mantissa
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
        && digits_exp.is_some_and(|d| d.len() == 2 && d.chars().all(|c| c.is_ascii_digit()))
}

fn round(v: f64) -> f64 {
    (v * 1e9).round() / 1e9
}

fn coverage_of(parts: &[CatalogPart]) -> Vec<Coverage> {
    let total = parts.len();
    let count = |f: &dyn Fn(&CatalogPart) -> bool| parts.iter().filter(|p| f(p)).count();
    let has_data = |p: &CatalogPart, key: &str| p.data.contains_key(key);
    let rows: [(&'static str, usize); 10] = [
        ("Description", count(&|p| !p.description.is_empty())),
        (
            "Dimensions (width, height, depth)",
            count(&|p| p.dimensions.is_some()),
        ),
        ("Power loss", count(&|p| has_data(p, eng::POWER_LOSS_W))),
        (
            "Rated current",
            count(&|p| has_data(p, eng::RATED_CURRENT_A)),
        ),
        ("Coil voltage", count(&|p| has_data(p, eng::COIL_VOLTAGE_V))),
        (
            "Conductor range",
            count(&|p| has_data(p, lk::WIRE_MIN_MM2) && has_data(p, lk::WIRE_MAX_MM2)),
        ),
        ("Terminals", count(&|p| !p.terminals.is_empty())),
        ("ETIM or ECLASS class", count(&|p| !p.class.is_empty())),
        ("Price", count(&|p| p.price.is_some())),
        (
            "Lifecycle status",
            count(&|p| p.lifecycle != Lifecycle::Unknown),
        ),
    ];
    rows.into_iter()
        .map(|(label, have)| Coverage { label, have, total })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_and_decimals_are_told_apart_or_flagged() {
        assert_eq!(normalise_number_text("1.234,56").0, "1234.56");
        assert_eq!(normalise_number_text("1,234.56").0, "1234.56");
        assert_eq!(normalise_number_text("1.234.567").0, "1234567");
        assert_eq!(normalise_number_text("12,5 mm").0, "12,5 mm");
        let (text, note) = normalise_number_text("1,500 W");
        assert_eq!(text, "1.500 W");
        assert!(note.unwrap().contains("thousands"));
        // 0,500 is half, no doubt.
        assert!(normalise_number_text("0,500").1.is_none());
    }

    #[test]
    fn excel_powers_of_ten_are_spotted() {
        assert!(looks_like_excel_exponent("1.23457E+11"));
        assert!(looks_like_excel_exponent("4,0E+12"));
        assert!(!looks_like_excel_exponent("3RT2016-1BB41"));
        assert!(!looks_like_excel_exponent("E+11"));
        for plain in ["3E10", "2E4", "100E3", "5E1234", "1.5E3", "2E+5"] {
            assert!(!looks_like_excel_exponent(plain), "{plain}");
        }
    }
}
