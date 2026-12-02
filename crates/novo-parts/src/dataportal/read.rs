//! Part of the former single-file `dataportal.rs`; no behaviour change.

use super::*;

/// One part being put together from its files.
pub(super) struct Draft {
    pub(super) part: CatalogPart,
    /// Accessory list names the part file refers to, normalized.
    pub(super) list_refs: BTreeSet<String>,
    pub(super) file: String,
}

#[derive(Default)]
pub(super) struct Build {
    pub(super) drafts: Vec<Draft>,
    /// Normalized id to draft index; `None` when two parts share it.
    pub(super) by_id: HashMap<String, Option<usize>>,
    /// Maker code to long name from manufacturer files.
    pub(super) makers: HashMap<String, String>,
    /// Property id to display name from property definitions.
    pub(super) prop_names: HashMap<String, String>,
    pub(super) out: PortalRead,
    pub(super) today: String,
}

/// Reads a set of maker parts XML files into catalog parts. A companion file
/// (connection points, drilling, accessories) is joined to its part by the
/// part number inside it, else by its file name. `default_maker` is used
/// when neither the file nor the part number names one.
pub fn read_portal(
    files: &[PortalFile],
    default_maker: &str,
    today: &str,
) -> Result<PortalRead, PortalError> {
    let mut me = Build {
        today: today.to_owned(),
        ..Build::default()
    };
    // (file name, kind, element) for the companion kinds, read after parts.
    let mut trees: Vec<(String, Node)> = Vec::new();
    for f in files {
        if !looks_like_portal(&f.text) {
            me.out.skipped.push(format!(
                "{}: not a maker parts XML (no `partsmanagement` root)",
                f.name
            ));
            continue;
        }
        match parse_tree(&f.text) {
            Ok(root) if root.name == "partsmanagement" => trees.push((f.name.clone(), root)),
            Ok(_) => me.out.skipped.push(format!(
                "{}: not a maker parts XML (the root element is not `partsmanagement`)",
                f.name
            )),
            Err(e) => me
                .out
                .skipped
                .push(format!("{}: the XML is not valid ({e})", f.name)),
        }
    }
    if trees.is_empty() {
        return Err(PortalError::NoPortalFiles(files.len()));
    }
    me.out.counts.files = trees.len();

    // Pass 1: manufacturers and property names, which the parts use.
    for (file, root) in &trees {
        for el in kinds(root, file) {
            match el.0 {
                Kind::Manufacturer => me.manufacturer(el.1),
                Kind::PropertyDefinition => me.property_definition(el.1),
                _ => {}
            }
        }
    }
    // Pass 2: parts.
    for (file, root) in &trees {
        let units = Units::of(root, &mut me.out.assumed);
        for el in kinds(root, file) {
            if el.0 == Kind::Part {
                me.part(file, el.1, &units, default_maker);
            }
        }
    }
    if me.drafts.is_empty() {
        return Err(PortalError::NoParts);
    }
    // Pass 3: companion files.
    for (file, root) in &trees {
        let units = Units::of(root, &mut Vec::new());
        for el in kinds(root, file) {
            match el.0 {
                Kind::ConnectionPoints => me.connection_points(file, el.1, &units),
                Kind::Construction => me.construction(file, el.1, &units),
                Kind::AccessoryList => me.accessory_list(file, el.1),
                Kind::AccessoryPlacement => me.placement(file, el.1, &units),
                _ => {}
            }
        }
    }
    Ok(me.finish())
}

/// The kind of every top-level record of a file: its children by element
/// name, else the file name's kind for the children it cannot place.
pub(super) fn kinds<'a>(root: &'a Node, file: &str) -> Vec<(Kind, &'a Node)> {
    let by_name = Kind::of_file_name(file);
    let mut out = Vec::new();
    for c in &root.children {
        if let Some(k) = Kind::of_element(&c.name).or(by_name) {
            out.push((k, c));
        }
    }
    out
}

/// The units the root element declares.
pub(super) struct Units {
    /// mm per file length unit.
    pub(super) length: f64,
    /// kg per file weight unit.
    pub(super) weight: f64,
}

impl Units {
    pub(super) fn of(root: &Node, assumed: &mut Vec<String>) -> Units {
        let length = match root.attr("length-unit") {
            Some(u) => match Dim::Length.factor(&u.to_ascii_lowercase()) {
                Some(f) => {
                    if f != 1.0 {
                        note_once(
                            assumed,
                            format!(
                                "Lengths are in {u} as the file's length-unit says; converted to mm."
                            ),
                        );
                    }
                    f
                }
                None => {
                    note_once(
                        assumed,
                        format!(
                            "The file's length-unit \"{u}\" is not known; lengths were read as mm."
                        ),
                    );
                    1.0
                }
            },
            None => {
                note_once(
                    assumed,
                    "A file without length-unit: lengths were read as mm.",
                );
                1.0
            }
        };
        let weight = match root
            .attr("weight-unit")
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("g") => 0.001,
            Some("t") => 1000.0,
            Some("lb" | "lbs") => 0.453_592,
            _ => 1.0,
        };
        Units { length, weight }
    }
}
