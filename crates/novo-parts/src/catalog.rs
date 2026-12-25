//! The part catalog: manufacturer articles the user can assign to devices.
//!
//! The catalog lives outside any project, in the user's profile
//! ([`user_catalog_path`]), so every project draws from the same parts. A
//! project keeps its own copy of each part it uses (`novo_core::Part`), so a
//! project file is complete without the catalog.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use novo_core::{Part, PartId, Properties, Value};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use std::collections::{BTreeMap, HashMap};

use crate::schema::{
    Accessory, Asset, Classification, DataSource, DrillHole, LetThroughPoint, Lifecycle, PartRef,
    PartTerminal, Price, Provenance,
};
use crate::search::{Matcher, SearchDoc, normalize_code};

/// Version of the catalog file format written by [`Catalog::save`].
/// Version 2 adds classification, terminals, price, lifecycle, assets and
/// provenance; version 1 files still load.
/// Version 1 files also get the panel-building keys migrated (legacy names
/// renamed, mounting text normalized) when read.
pub const CATALOG_FORMAT_VERSION: u32 = 2;

/// Maker name of the generic sample parts. They rank after real maker parts at equal fit.
const GENERIC_MAKER: &str = "Generic";

/// Property keys this crate writes into `novo_core::Part::properties`. Other
/// workstreams read them (cabinet layout reads the dimensions, cables read
/// the cores), so they are stable.
pub mod keys {
    /// `true` on a part whose values no second reader has checked.
    pub const NOT_CONFIRMED: &str = "not_confirmed";
    /// Width in mm (along the DIN rail).
    pub const WIDTH_MM: &str = "width_mm";
    /// Height in mm.
    pub const HEIGHT_MM: &str = "height_mm";
    /// Depth in mm (away from the mounting plate).
    pub const DEPTH_MM: &str = "depth_mm";
    /// Comma-separated core names of a cable part, in order: `BK,BN,GY,GNYE`.
    pub const CORES: &str = "cores";
    /// Cross-section of each core of a cable part, in mm².
    pub const CORE_CROSS_SECTION_MM2: &str = "core_cross_section_mm2";
    /// Comma-separated IEC 81346-2 letter codes the part fits: `K,Q`.
    pub const LETTER_CODES: &str = "letter_codes";
    /// Power loss at rated load in W; feeds the heat estimate.
    pub const POWER_LOSS_W: &str = "power_loss_w";
    /// `estimated` when the loss figure is a planning estimate, not a maker figure.
    pub const POWER_LOSS_SOURCE: &str = "power_loss_source";
    /// Share of the rated loss that occurs in operation, 0 to 1 (default 1).
    pub const LOAD_FACTOR: &str = "load_factor";
    /// Highest air temperature around the part the maker allows, degrees C.
    pub const MAX_AMBIENT_C: &str = "max_ambient_c";
    /// Highest housing surface temperature allowed, degrees C.
    pub const MAX_SURFACE_C: &str = "max_surface_c";
    /// How the part is fixed: `din_rail`, `screw`, `plate`, `door_cutout`.
    pub const MOUNTING: &str = "mounting";
    /// Free space the part wants above it, in mm (upright part).
    pub const CLEARANCE_ABOVE_MM: &str = "clearance_above_mm";
    /// Free space below, in mm.
    pub const CLEARANCE_BELOW_MM: &str = "clearance_below_mm";
    /// Free space to the left, in mm.
    pub const CLEARANCE_LEFT_MM: &str = "clearance_left_mm";
    /// Free space to the right, in mm.
    pub const CLEARANCE_RIGHT_MM: &str = "clearance_right_mm";
}

/// Outer size of a part in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Dimensions {
    pub width_mm: f64,
    pub height_mm: f64,
    pub depth_mm: f64,
}

/// One article in the catalog.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CatalogPart {
    pub manufacturer: String,
    /// Order (article) number, unique per manufacturer.
    pub order_number: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub type_number: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// IEC 81346-2 letter codes of devices this part fits, most typical
    /// first (`["K", "Q"]` for a contactor). Used to suggest parts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub letter_codes: Vec<String>,
    /// Extra search words: `contactor`, `coil 24V`, `mpcb`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimensions: Option<Dimensions>,
    /// Where `dimensions` came from. No entry reads as not confirmed. A
    /// program that does not know this field skips it.
    #[serde(default, skip_serializing_if = "is_unknown_source")]
    pub dimensions_source: DataSource,
    /// No second reader has checked this row's values against the maker's
    /// data. The app says so wherever it shows or adds up its heat.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_confirmed: bool,
    /// Technical data with SI units in the key: `rated_current_a`,
    /// `coil_voltage_v`, `power_kw`, `poles`.
    #[serde(default, skip_serializing_if = "Properties::is_empty")]
    pub data: Properties,
    /// ETIM and ECLASS codes.
    #[serde(default, skip_serializing_if = "Classification::is_empty")]
    pub class: Classification,
    /// What the part does (`terminal`, `contactor`, `mcb`), the key to a symbol.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub function: String,
    /// Connection points of the part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terminals: Vec<PartTerminal>,
    /// Holes to drill in the mounting plate, from the maker's construction data.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drilling: Vec<DrillHole>,
    /// Parts that go with this one (end plates, jumpers, markers).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accessories: Vec<Accessory>,
    /// List price as imported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<Price>,
    #[serde(default, skip_serializing_if = "is_unknown_lifecycle")]
    pub lifecycle: Lifecycle,
    /// The part that replaces this one when it is phased out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<PartRef>,
    /// Parts that can stand in for this one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternatives: Vec<PartRef>,
    /// Local files (STEP, DXF, mesh) in the user's library.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assets: Vec<Asset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<Provenance>,
    /// Source of individual `data` values, by key. A key with no entry has
    /// an unknown source.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sources: BTreeMap<String, DataSource>,
    /// Let-through table of a protective device at 400 V, ascending in Ik.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub let_through: Vec<LetThroughPoint>,
}

fn is_unknown_source(value: &DataSource) -> bool {
    *value == DataSource::Unknown
}

fn is_unknown_lifecycle(value: &Lifecycle) -> bool {
    *value == Lifecycle::Unknown
}

/// Identity of a part: manufacturer and order number, compared without
/// case, spaces, dashes or dots (`3RT2016-1BB41` equals `3rt2016 1bb41`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PartKey {
    manufacturer: String,
    order_number: String,
}

impl PartKey {
    pub fn new(manufacturer: &str, order_number: &str) -> Self {
        PartKey {
            manufacturer: normalize_code(manufacturer),
            order_number: normalize_code(order_number),
        }
    }

    pub fn of_model(part: &Part) -> Self {
        PartKey::new(&part.manufacturer, &part.order_number)
    }

    /// The normalized manufacturer.
    pub fn manufacturer(&self) -> &str {
        &self.manufacturer
    }

    /// The normalized order number.
    pub fn order_number(&self) -> &str {
        &self.order_number
    }
}

impl CatalogPart {
    pub fn new(manufacturer: impl Into<String>, order_number: impl Into<String>) -> Self {
        CatalogPart {
            manufacturer: manufacturer.into(),
            order_number: order_number.into(),
            ..Default::default()
        }
    }

    /// Longest text kept in a name field and in the description.
    pub const MAX_NAME_CHARS: usize = 200;
    pub const MAX_DESCRIPTION_CHARS: usize = 2000;
    /// Largest side of a part, in mm (a 100 m part is a typing slip).
    pub const MAX_SIDE_MM: f64 = 100_000.0;

    /// Takes control characters out of the text fields (a tab or line break
    /// becomes a space) and cuts them to their limits. A cell of 5 million
    /// characters or a NUL from a maker file never reaches the catalog.
    pub fn tidy(&mut self) {
        fn clean(text: &mut String, max: usize) {
            if text.chars().any(char::is_control) || text.chars().count() > max {
                *text = text
                    .chars()
                    .map(|c| if c.is_control() { ' ' } else { c })
                    .take(max)
                    .collect();
            }
            let trimmed = text.trim();
            if trimmed.len() != text.len() {
                *text = trimmed.to_owned();
            }
        }
        clean(&mut self.manufacturer, Self::MAX_NAME_CHARS);
        clean(&mut self.order_number, Self::MAX_NAME_CHARS);
        clean(&mut self.type_number, Self::MAX_NAME_CHARS);
        clean(&mut self.description, Self::MAX_DESCRIPTION_CHARS);
    }

    /// The one check a part passes before it joins the catalog, whether it
    /// was typed in the New part form, came in a bundle or from a maker file:
    /// a maker and an order number, sizes that are real lengths, and no
    /// control characters or runaway text.
    pub fn check(&self) -> Result<(), String> {
        if self.manufacturer.trim().is_empty() || self.order_number.trim().is_empty() {
            return Err("Maker and order number are required".into());
        }
        let bad_text = [&self.manufacturer, &self.order_number, &self.type_number]
            .into_iter()
            .any(|t| t.chars().any(char::is_control) || t.chars().count() > Self::MAX_NAME_CHARS)
            || self.description.chars().any(char::is_control)
            || self.description.chars().count() > Self::MAX_DESCRIPTION_CHARS;
        if bad_text {
            return Err("Text has control characters or is too long".into());
        }
        if let Some(d) = &self.dimensions {
            let ok = |v: f64| v.is_finite() && v > 0.0 && v <= Self::MAX_SIDE_MM;
            if !(ok(d.width_mm) && ok(d.height_mm) && ok(d.depth_mm)) {
                return Err(format!(
                    "Width, height and depth must be between 0 and {} mm",
                    Self::MAX_SIDE_MM
                ));
            }
        }
        Ok(())
    }

    /// Where a `data` value came from; unknown when not recorded.
    pub fn source_of(&self, key: &str) -> DataSource {
        self.sources.get(key).copied().unwrap_or_default()
    }

    pub fn key(&self) -> PartKey {
        PartKey::new(&self.manufacturer, &self.order_number)
    }

    /// Whether this part suits a device with the given letter code. A part
    /// without letter codes suits anything.
    pub fn fits(&self, letter_code: &str) -> bool {
        self.letter_codes.is_empty()
            || self
                .letter_codes
                .iter()
                .any(|c| c.eq_ignore_ascii_case(letter_code))
    }

    /// Core names of a cable part (`BK,BN,GY,GNYE`), empty for other parts.
    pub fn cores(&self) -> Vec<String> {
        match self.data.get(keys::CORES) {
            Some(Value::Text(text)) => split_list(text),
            _ => Vec::new(),
        }
    }

    /// The project copy of this part, with dimensions and technical data in
    /// its properties.
    pub fn to_model(&self, id: PartId) -> Part {
        let mut properties = self.data.clone();
        if let Some(d) = self.dimensions {
            properties.insert(keys::WIDTH_MM.into(), Value::Float(d.width_mm));
            properties.insert(keys::HEIGHT_MM.into(), Value::Float(d.height_mm));
            properties.insert(keys::DEPTH_MM.into(), Value::Float(d.depth_mm));
        }
        if !self.letter_codes.is_empty() {
            properties.insert(
                keys::LETTER_CODES.into(),
                Value::Text(self.letter_codes.join(",")),
            );
        }
        if self.not_confirmed {
            properties.insert(keys::NOT_CONFIRMED.into(), Value::Bool(true));
        }
        crate::pins::write_properties(self, &mut properties);
        Part {
            id,
            manufacturer: self.manufacturer.clone(),
            order_number: self.order_number.clone(),
            type_number: self.type_number.clone(),
            description: self.description.clone(),
            properties,
        }
    }

    /// The catalog form of a project part (inverse of [`CatalogPart::to_model`]).
    pub fn from_model(part: &Part) -> Self {
        let mut data = part.properties.clone();
        let num = |data: &mut Properties, key: &str| match data.remove(key) {
            Some(Value::Float(v)) => Some(v),
            Some(Value::Int(v)) => Some(v as f64),
            Some(other) => {
                data.insert(key.into(), other);
                None
            }
            None => None,
        };
        let not_confirmed = matches!(data.get(keys::NOT_CONFIRMED), Some(Value::Bool(true)));
        data.remove(keys::NOT_CONFIRMED);
        let width = num(&mut data, keys::WIDTH_MM);
        let height = num(&mut data, keys::HEIGHT_MM);
        let depth = num(&mut data, keys::DEPTH_MM);
        let dimensions = match (width, height, depth) {
            (Some(width_mm), Some(height_mm), Some(depth_mm)) => Some(Dimensions {
                width_mm,
                height_mm,
                depth_mm,
            }),
            _ => {
                // Partial dimensions stay as plain data.
                for (key, v) in [
                    (keys::WIDTH_MM, width),
                    (keys::HEIGHT_MM, height),
                    (keys::DEPTH_MM, depth),
                ] {
                    if let Some(v) = v {
                        data.insert(key.into(), Value::Float(v));
                    }
                }
                None
            }
        };
        let letter_codes = match data.remove(keys::LETTER_CODES) {
            Some(Value::Text(text)) => split_list(&text),
            Some(other) => {
                data.insert(keys::LETTER_CODES.into(), other);
                Vec::new()
            }
            None => Vec::new(),
        };
        CatalogPart {
            manufacturer: part.manufacturer.clone(),
            order_number: part.order_number.clone(),
            type_number: part.type_number.clone(),
            description: part.description.clone(),
            letter_codes,
            keywords: Vec::new(),
            dimensions,
            data,
            not_confirmed,
            ..Default::default()
        }
    }

    /// Text the search matches against, besides the structured fields.
    pub(crate) fn data_text(&self) -> String {
        let mut text = String::new();
        for (key, value) in &self.data {
            text.push_str(key);
            text.push(' ');
            text.push_str(&crate::sheet::display_value(value));
            text.push(' ');
        }
        text
    }
}

impl fmt::Display for CatalogPart {
    /// `Siemens 3RT2016-1BB41`
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.manufacturer, self.order_number)
    }
}

pub(crate) fn split_list(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Why a catalog file could not be read or written.
#[derive(Debug, Error)]
pub enum CatalogError {
    #[error("cannot access the parts catalog {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("the parts catalog {path} is not valid: {source}")]
    Format {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error(
        "the parts catalog {path} has a part that cannot be read: part {number} of {total}, {part}: {source}; the file is unchanged and its other parts are not loaded"
    )]
    BadPart {
        path: PathBuf,
        /// 1-based place of the part in the file.
        number: usize,
        total: usize,
        /// Manufacturer and order number as far as they can be read.
        part: String,
        source: serde_json::Error,
    },
    #[error("the parts catalog {path} was written by a newer KoperCAD (format {found})")]
    TooNew { path: PathBuf, found: u32 },
}

#[derive(Serialize, Deserialize)]
struct CatalogFile {
    format: u32,
    parts: Vec<CatalogPart>,
}

/// What importing parts into a catalog would change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MergePreview {
    /// Parts the catalog does not have yet.
    pub added: Vec<PartKey>,
    /// Parts whose catalog entry would be replaced.
    pub changed: Vec<PartKey>,
    /// Parts already in the catalog exactly as imported.
    pub unchanged: usize,
}

/// A searchable set of parts, unique by [`PartKey`].
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    ///
    /// The four collections are shared between clones and copied only when one
    /// of them is edited, so handing out the loaded catalog costs nothing.
    parts: Arc<Vec<CatalogPart>>,
    /// Position of each part by key, so `get` and `upsert` stay constant
    /// time when a maker catalog brings 100,000 rows.
    index: Arc<HashMap<PartKey, usize>>,
    /// Order number alone (normalised) to positions, ascending.
    by_order: Arc<HashMap<String, Vec<usize>>>,
    /// Pre-lowered search text per part, same positions as `parts`.
    docs: Arc<Vec<SearchDoc>>,
    /// Changes with every edit, from a counter shared by all catalogs, so a
    /// view can keep what it worked out and redo it only when this differs.
    revision: u64,
}

fn next_revision() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl PartialEq for Catalog {
    fn eq(&self, other: &Self) -> bool {
        self.parts == other.parts
    }
}

impl Catalog {
    pub fn new() -> Self {
        Catalog::default()
    }

    /// The starter catalog shipped with the program: common IEC parts for
    /// motor starters and control circuits (contactors, breakers, overload
    /// relays, push buttons, terminals, cables), and a set of generic parts
    /// (manufacturer `Generic`: frequency converters, power supplies, PLC,
    /// Ethernet switches, main switches, pilot lamps, fans, vents,
    /// enclosures, motors) with typical sizes and losses so a whole machine
    /// can be assigned and its heat estimated. Example data to check
    /// against the manufacturer's current catalogue before ordering.
    pub fn starter() -> Self {
        let mut catalog = Catalog::new();
        for json in [
            include_str!("../catalog/starter.json"),
            include_str!("../catalog/generic.json"),
            include_str!("../catalog/library-gaps.json"),
        ] {
            let file: CatalogFile =
                serde_json::from_str(json).expect("the built-in starter catalog is valid");
            for part in file.parts {
                catalog.upsert(part);
            }
        }
        catalog
    }

    /// The catalog the program uses: the starter parts plus the user's own
    /// catalog file, whose entries win. A missing user file is not an error.
    ///
    /// Built once and shared until the add-on rows or the user's file change.
    pub fn load_default() -> Result<Self, CatalogError> {
        Self::load_with(user_catalog_path().as_deref())
    }

    fn load_with(user: Option<&Path>) -> Result<Self, CatalogError> {
        // Read the key before building, so a change during the build is seen next time.
        let key = LoadKey::now(user);
        if let Some((cached, catalog)) = &*LOADED.lock().unwrap_or_else(|e| e.into_inner())
            && *cached == key
        {
            return Ok(catalog.clone());
        }
        let mut catalog = Catalog::starter();
        if let Some(path) = user
            && path.exists()
        {
            catalog.merge(Catalog::load(path)?);
        }
        let catalog = catalog.with_addon_rows();
        *LOADED.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, catalog.clone()));
        Ok(catalog)
    }

    /// A number that differs after every change of the catalog (and between
    /// catalogs), for views that cache what they derive from it.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn len(&self) -> usize {
        self.parts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    pub fn parts(&self) -> &[CatalogPart] {
        &self.parts
    }

    pub fn get(&self, key: &PartKey) -> Option<&CatalogPart> {
        self.index.get(key).map(|&i| &self.parts[i])
    }

    pub fn find(&self, manufacturer: &str, order_number: &str) -> Option<&CatalogPart> {
        self.get(&PartKey::new(manufacturer, order_number))
    }

    /// Finds a part by order number alone (any manufacturer). Order numbers
    /// rarely collide between manufacturers; the first match wins.
    pub fn find_order_number(&self, order_number: &str) -> Option<&CatalogPart> {
        let wanted = normalize_code(order_number);
        let &first = self.by_order.get(&wanted)?.first()?;
        Some(&self.parts[first])
    }

    /// Adds a part, or replaces the one with the same key. Returns `true`
    /// when the part is new.
    pub fn upsert(&mut self, part: CatalogPart) -> bool {
        self.revision = next_revision();
        let key = part.key();
        match self.index.get(&key) {
            Some(&i) => {
                // The order number is part of the key, so `by_order` is unchanged.
                Arc::make_mut(&mut self.docs)[i] = SearchDoc::new(&part);
                Arc::make_mut(&mut self.parts)[i] = part;
                false
            }
            None => {
                let i = self.parts.len();
                Arc::make_mut(&mut self.by_order)
                    .entry(normalize_code(&part.order_number))
                    .or_default()
                    .push(i);
                Arc::make_mut(&mut self.docs).push(SearchDoc::new(&part));
                Arc::make_mut(&mut self.parts).push(part);
                Arc::make_mut(&mut self.index).insert(key, i);
                true
            }
        }
    }

    /// [`upsert`](Self::upsert) for a part read from a file: a part without a
    /// price takes the price of the one it replaces, so a file that states no
    /// price never wipes a price imported or typed before. Returns `true` when
    /// the part is new.
    pub fn upsert_import(&mut self, mut part: CatalogPart) -> bool {
        if part.price.is_none()
            && let Some(old) = self.get(&part.key())
        {
            part.price = old.price.clone();
        }
        self.upsert(part)
    }

    /// Removes a part. Returns it if it was there.
    pub fn remove(&mut self, key: &PartKey) -> Option<CatalogPart> {
        let index = self.index.get(key).copied()?;
        self.revision = next_revision();
        let part = Arc::make_mut(&mut self.parts).remove(index);
        Arc::make_mut(&mut self.docs).remove(index);
        self.reindex();
        Some(part)
    }

    /// Keeps the parts for which `keep` is true and returns how many were
    /// removed. One pass and one re-index, so removing thousands of parts from
    /// a large catalog stays linear.
    pub fn retain(&mut self, mut keep: impl FnMut(&CatalogPart) -> bool) -> usize {
        let before = self.parts.len();
        self.revision = next_revision();
        let mut flags = Vec::with_capacity(before);
        Arc::make_mut(&mut self.parts).retain(|p| {
            let k = keep(p);
            flags.push(k);
            k
        });
        let mut flags = flags.into_iter();
        Arc::make_mut(&mut self.docs).retain(|_| flags.next().unwrap_or(true));
        self.reindex();
        before - self.parts.len()
    }

    fn reindex(&mut self) {
        let index = Arc::make_mut(&mut self.index);
        let by_order = Arc::make_mut(&mut self.by_order);
        index.clear();
        by_order.clear();
        for (i, part) in self.parts.iter().enumerate() {
            index.insert(part.key(), i);
            by_order
                .entry(normalize_code(&part.order_number))
                .or_default()
                .push(i);
        }
    }

    /// Adds every part of `other`; its entries replace equal keys here.
    /// Returns how many parts were new.
    pub fn merge(&mut self, other: Catalog) -> usize {
        Arc::unwrap_or_clone(other.parts)
            .into_iter()
            .map(|p| self.upsert(p))
            .filter(|&new| new)
            .count()
    }

    /// What [`Catalog::merge`] would do with `parts`, without doing it: the
    /// import preview the user accepts before the catalog changes.
    pub fn preview_merge(&self, parts: &[CatalogPart]) -> MergePreview {
        let mut preview = MergePreview::default();
        for part in parts {
            match self.get(&part.key()) {
                None => preview.added.push(part.key()),
                Some(existing) if existing != part => preview.changed.push(part.key()),
                Some(_) => preview.unchanged += 1,
            }
        }
        preview
    }

    /// Parts matching every word of `query`, best match first. An empty
    /// query returns nothing.
    ///
    /// Exact order and type numbers rank first, then letter codes and
    /// keywords (`no`, `mpcb`, `K`), then words in the description,
    /// manufacturer or technical data. Order numbers match without spaces
    /// and dashes, so `3rt20161bb41` finds `3RT2016-1BB41`.
    pub fn search(&self, query: &str, limit: usize) -> Vec<&CatalogPart> {
        let matcher = Matcher::new(query);
        if matcher.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<(u32, &CatalogPart)> = self
            .parts
            .iter()
            .zip(self.docs.iter())
            .filter_map(|(p, doc)| matcher.score_doc(doc).map(|s| (s, p)))
            .collect();
        hits.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| {
                    (a.1.manufacturer == GENERIC_MAKER).cmp(&(b.1.manufacturer == GENERIC_MAKER))
                })
                .then_with(|| a.1.manufacturer.cmp(&b.1.manufacturer))
                .then_with(|| novo_core::natural_cmp(&a.1.order_number, &b.1.order_number))
        });
        hits.into_iter().take(limit).map(|(_, p)| p).collect()
    }

    /// Parts that fit a device with this letter code, optionally narrowed by
    /// a query, best first. With an empty query, the parts that list the
    /// letter code first come first.
    pub fn suggest(&self, letter_code: &str, query: &str, limit: usize) -> Vec<&CatalogPart> {
        if letter_code.is_empty() {
            return self.search(query, limit);
        }
        let matcher = Matcher::new(query);
        let mut hits: Vec<(u32, &CatalogPart)> = self
            .parts
            .iter()
            .zip(self.docs.iter())
            .filter(|(p, _)| !p.letter_codes.is_empty() && p.fits(letter_code))
            .filter_map(|(p, doc)| {
                let rank = p
                    .letter_codes
                    .iter()
                    .position(|c| c.eq_ignore_ascii_case(letter_code))
                    .unwrap_or(0) as u32;
                let base = 100u32.saturating_sub(rank * 10);
                if matcher.is_empty() {
                    Some((base, p))
                } else {
                    matcher.score_doc(doc).map(|s| (s * 10 + base, p))
                }
            })
            .collect();
        hits.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| {
                    (a.1.manufacturer == GENERIC_MAKER).cmp(&(b.1.manufacturer == GENERIC_MAKER))
                })
                .then_with(|| a.1.manufacturer.cmp(&b.1.manufacturer))
                .then_with(|| novo_core::natural_cmp(&a.1.order_number, &b.1.order_number))
        });
        hits.into_iter().take(limit).map(|(_, p)| p).collect()
    }

    /// Reads a catalog file.
    pub fn load(path: &Path) -> Result<Self, CatalogError> {
        let text = fs::read_to_string(path).map_err(|source| CatalogError::Io {
            path: path.into(),
            source,
        })?;
        Catalog::from_json(&text).map_err(|e| match e {
            FromJsonError::Format(source) => match bad_part(&text) {
                Some((number, total, part, source)) => CatalogError::BadPart {
                    path: path.into(),
                    number,
                    total,
                    part,
                    source,
                },
                None => CatalogError::Format {
                    path: path.into(),
                    source,
                },
            },
            FromJsonError::TooNew(found) => CatalogError::TooNew {
                path: path.into(),
                found,
            },
        })
    }

    /// Writes the catalog as JSON. The file is replaced only once the new
    /// one is complete, so a crash never leaves half a catalog. Parent
    /// folders are created (under the user's profile; no admin rights).
    pub fn save(&self, path: &Path) -> Result<(), CatalogError> {
        *SAVES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(path.to_path_buf())
            .or_insert(0) += 1;
        let io_err = |source| CatalogError::Io {
            path: path.into(),
            source,
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(io_err)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, self.to_json()).map_err(io_err)?;
        fs::rename(&tmp, path).map_err(io_err)
    }

    /// The catalog file contents.
    pub fn to_json(&self) -> String {
        let mut parts = self.parts.to_vec();
        parts.sort_by(|a, b| {
            a.manufacturer
                .cmp(&b.manufacturer)
                .then_with(|| novo_core::natural_cmp(&a.order_number, &b.order_number))
        });
        let file = CatalogFile {
            format: CATALOG_FORMAT_VERSION,
            parts,
        };
        serde_json::to_string_pretty(&file).expect("catalog serializes")
    }

    /// Reads catalog text that is not a file of ours (a part of a bundle):
    /// the same format and migrations as [`Catalog::load`].
    pub fn parse(text: &str) -> Result<Self, String> {
        Catalog::from_json(text).map_err(|e| match e {
            FromJsonError::Format(e) => e.to_string(),
            FromJsonError::TooNew(v) => format!("written by a newer KoperCAD (format {v})"),
        })
    }

    fn from_json(text: &str) -> Result<Self, FromJsonError> {
        let file: CatalogFile = serde_json::from_str(text).map_err(FromJsonError::Format)?;
        if file.format > CATALOG_FORMAT_VERSION {
            return Err(FromJsonError::TooNew(file.format));
        }
        let mut catalog = Catalog::new();
        for mut part in file.parts {
            if file.format < 2 {
                crate::panel::migrate_properties(&mut part.data);
            }
            catalog.upsert(part);
        }
        Ok(catalog)
    }
}

/// How many times this process has written the catalog file at `path`. A view that caches
/// a catalog file compares it as well as the file's size and time, so a write that changes
/// neither (the same size within one clock tick) is never missed.
pub fn catalog_saves(path: &Path) -> u64 {
    SAVES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(path)
        .copied()
        .unwrap_or(0)
}

/// What [`Catalog::load_default`] was built from. The save count covers a write
/// by this program that leaves the file's time and size as they were.
#[derive(PartialEq)]
struct LoadKey {
    addon_rows: u64,
    path: Option<PathBuf>,
    file: Option<(std::time::SystemTime, u64)>,
    saves: u64,
}

impl LoadKey {
    fn now(path: Option<&Path>) -> Self {
        LoadKey {
            addon_rows: crate::addon_rows::generation(),
            path: path.map(Path::to_owned),
            file: path
                .and_then(|p| fs::metadata(p).ok())
                .and_then(|m| Some((m.modified().ok()?, m.len()))),
            saves: path.map_or(0, |p| {
                let saves = SAVES.lock().unwrap_or_else(|e| e.into_inner());
                saves.get(p).copied().unwrap_or(0)
            }),
        }
    }
}

static LOADED: std::sync::Mutex<Option<(LoadKey, Catalog)>> = std::sync::Mutex::new(None);

static SAVES: std::sync::Mutex<std::collections::BTreeMap<PathBuf, u64>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Finds the first part of a catalog file that does not read, for the
/// message: its place, how many there are, its maker and order number.
fn bad_part(text: &str) -> Option<(usize, usize, String, serde_json::Error)> {
    let file: serde_json::Value = serde_json::from_str(text).ok()?;
    let parts = file.get("parts")?.as_array()?;
    parts.iter().enumerate().find_map(|(i, v)| {
        let source = serde_json::from_value::<CatalogPart>(v.clone()).err()?;
        let field = |name: &str| v.get(name).and_then(|x| x.as_str()).unwrap_or("").trim();
        let name = format!("{} {}", field("manufacturer"), field("order_number"));
        let name = name.trim();
        let name = if name.is_empty() {
            "no maker or order number".to_owned()
        } else {
            name.to_owned()
        };
        Some((i + 1, parts.len(), name, source))
    })
}

enum FromJsonError {
    Format(serde_json::Error),
    TooNew(u32),
}

impl FromIterator<CatalogPart> for Catalog {
    fn from_iter<I: IntoIterator<Item = CatalogPart>>(iter: I) -> Self {
        let mut catalog = Catalog::new();
        for part in iter {
            catalog.upsert(part);
        }
        catalog
    }
}

/// Where the user's own parts catalog lives: `%APPDATA%\KoperCAD\parts.json`
/// on Windows (the app moves it there from the old `NovoElectric` folder at
/// start; until then the old file is used), `$XDG_DATA_HOME/novoelectric/parts.json` (or
/// `~/.local/share/...`) elsewhere. Always inside the user's profile, so it
/// is writable without admin rights. With a profile folder (`--profile-dir`,
/// `KOPERCAD_PROFILE_DIR` or a portable install) it is
/// `<profile>/roaming/KoperCAD/parts.json`, so the inbox, library and saved
/// mappings beside it follow the profile too. `None` if no profile folder is known.
pub fn user_catalog_path() -> Option<PathBuf> {
    catalog_path_for(novo_storage::profile::root().as_deref())
}

fn catalog_path_for(profile: Option<&std::path::Path>) -> Option<PathBuf> {
    if let Some(root) = profile {
        return Some(root.join("roaming").join("KoperCAD").join("parts.json"));
    }
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    if cfg!(windows) {
        var("APPDATA").map(|dir| {
            let dir = PathBuf::from(dir);
            let new = dir.join("KoperCAD").join("parts.json");
            let old = dir.join("NovoElectric").join("parts.json");
            if !new.exists() && old.exists() {
                old
            } else {
                new
            }
        })
    } else {
        var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| var("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
            .map(|dir| dir.join("novoelectric").join("parts.json"))
    }
}

#[cfg(test)]
mod check_tests {
    use super::*;

    #[test]
    fn one_check_refuses_what_the_new_part_form_refuses() {
        assert!(CatalogPart::new("Acme", "A-1").check().is_ok());
        assert!(CatalogPart::new("", "A-1").check().is_err());
        assert!(CatalogPart::new("Acme", "   ").check().is_err());
        assert!(CatalogPart::new("Ac\0me", "A-1").check().is_err());
        let mut p = CatalogPart::new("Acme", "A-1");
        p.dimensions = Some(Dimensions {
            width_mm: -5.0,
            height_mm: 10.0,
            depth_mm: 10.0,
        });
        assert!(p.check().is_err());
        p.dimensions = Some(Dimensions {
            width_mm: 5.0,
            height_mm: 1e308,
            depth_mm: 10.0,
        });
        assert!(p.check().is_err());
        p.dimensions = None;
        p.description = "x".repeat(5_000_000);
        assert!(p.check().is_err());
    }

    #[test]
    fn tidy_cuts_runaway_text_and_control_characters() {
        let mut p = CatalogPart::new("Acme\0Ltd", " A-1\t");
        p.description = format!("a\u{1b}b{}", "y".repeat(5_000_000));
        p.tidy();
        assert_eq!(p.manufacturer, "Acme Ltd");
        assert_eq!(p.order_number, "A-1");
        assert!(p.description.starts_with("a b"));
        assert_eq!(
            p.description.chars().count(),
            CatalogPart::MAX_DESCRIPTION_CHARS
        );
        assert!(p.check().is_ok());
    }
}

#[cfg(test)]
mod load_cache_tests {
    use super::*;

    fn part(order: &str) -> CatalogPart {
        CatalogPart {
            manufacturer: "Acme".into(),
            order_number: order.into(),
            ..CatalogPart::default()
        }
    }

    /// One test, because the cache and the add-on rows are shared by the process.
    #[test]
    fn a_loaded_catalog_is_reused_until_its_sources_change() {
        let dir = std::env::temp_dir().join(format!("kc-load-cache-{}", std::process::id()));
        let path = dir.join("parts.json");
        let _ = fs::remove_dir_all(&dir);

        let first = Catalog::load_with(Some(&path)).unwrap();
        let again = Catalog::load_with(Some(&path)).unwrap();
        assert!(Arc::ptr_eq(&first.parts, &again.parts));

        // An edit of a handed-out catalog stays with that catalog.
        let mut edited = again.clone();
        edited.upsert(part("EDIT-1"));
        assert!(edited.find("Acme", "EDIT-1").is_some());
        let after = Catalog::load_with(Some(&path)).unwrap();
        assert!(after.find("Acme", "EDIT-1").is_none());

        // A saved user file is read again.
        let mut user = Catalog::new();
        user.upsert(part("USER-1"));
        user.save(&path).unwrap();
        let saved = Catalog::load_with(Some(&path)).unwrap();
        assert!(saved.find("Acme", "USER-1").is_some());

        // So are new add-on rows.
        crate::set_addon_parts(vec![part("KIT-1")]);
        let with_kit = Catalog::load_with(Some(&path)).unwrap();
        assert!(with_kit.find("Acme", "KIT-1").is_some());
        crate::set_addon_parts(Vec::new());
        let without = Catalog::load_with(Some(&path)).unwrap();
        assert!(without.find("Acme", "KIT-1").is_none());

        let _ = fs::remove_dir_all(&dir);
    }
}
