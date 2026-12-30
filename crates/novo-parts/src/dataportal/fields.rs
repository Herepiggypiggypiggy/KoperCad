//! Part of the former single-file `dataportal.rs`; no behaviour change.

use super::*;

/// An attribute name as a catalog key.
pub(super) fn key_text(k: &str) -> String {
    k.trim_start_matches("P_ARTICLE_")
        .trim_start_matches("p_article_")
        .to_lowercase()
}

pub(super) fn part_field(k: &str) -> Option<&'static str> {
    Some(match k {
        "partnr" | "partnumber" | "partno" | "id" => "partnr",
        "ordernr" | "ordernumber" | "orderno" | "bestellnummer" => "order",
        "typenr" | "typenumber" | "type" | "typecode" | "typenummer" => "type",
        "erpnr" | "erpnumber" => "erp",
        "manufacturer" | "manufacturername" | "hersteller" => "manufacturer",
        "descr1" | "description1" | "description" | "designation" => "descr1",
        "descr2" | "description2" => "descr2",
        "descr3" | "description3" => "descr3",
        "ean" | "eannr" | "gtin" | "eancode" => "gtin",
        "width" => "width",
        "height" => "height",
        "depth" => "depth",
        "weight" => "weight",
        "datasheet" | "datasheeturl" | "datasheetlink" | "hyperlink" | "link" => "datasheet",
        "picturefile" | "picture" | "pictureshortname" => "picture",
        "macrofile" | "macro" | "macroname" => "macro",
        "producttopgroup" | "productgroup" | "productsubgroup" => "productgroup",
        _ if k.contains("eclass") || k.contains("eclss") => "eclass",
        _ => return None,
    })
}

#[derive(Clone, Copy)]
pub(super) enum TField {
    Name,
    Pos(char),
    Dir(char),
    Strip,
    Torque,
    Awg,
    Section,
    WireCount,
    Kind,
}

pub(super) fn terminal_field(k: &str) -> Option<TField> {
    let pos = |c: char| {
        (k == c.to_string()
            || k == format!("pos{c}")
            || k == format!("{c}pos")
            || k == format!("position{c}"))
        .then_some(TField::Pos(c))
    };
    let dir = |c: char| {
        (k == format!("dir{c}")
            || k == format!("{c}dir")
            || k == format!("direction{c}")
            || k == format!("{c}direction"))
        .then_some(TField::Dir(c))
    };
    for c in ['x', 'y', 'z'] {
        if let Some(t) = pos(c).or_else(|| dir(c)) {
            return Some(t);
        }
    }
    if matches!(
        k,
        "name"
            | "designation"
            | "connectionpointdesignation"
            | "connectiondesignation"
            | "pin"
            | "pinnumber"
            | "marking"
            | "label"
            | "terminalname"
    ) {
        return Some(TField::Name);
    }
    if k.contains("strip") {
        return Some(TField::Strip);
    }
    if k.contains("torque") {
        return Some(TField::Torque);
    }
    if k.contains("awg") {
        return Some(TField::Awg);
    }
    if k.contains("crosssection") || k.contains("wirerange") || k.contains("conductorsection") {
        return Some(TField::Section);
    }
    if (k.contains("wire") || k.contains("conductor"))
        && (k.contains("count") || k.contains("number"))
    {
        return Some(TField::WireCount);
    }
    if matches!(
        k,
        "typeofterminal"
            | "terminaltype"
            | "connectiontype"
            | "clamptype"
            | "connectiontechnology"
            | "type"
    ) {
        return Some(TField::Kind);
    }
    None
}

/// Torque in N·m. A value without a unit is N·m.
pub(super) fn torque_nm(value: &str) -> Option<(f64, f64)> {
    let q = parse_quantity(value)?;
    let f = match q.unit.as_str() {
        "" | "nm" => 1.0,
        "ncm" => 0.01,
        "nmm" => 0.001,
        "lbin" | "lb.in" | "lbfin" | "in-lb" | "inlb" => 0.112_985,
        _ => return None,
    };
    Some((q.low * f, q.high * f))
}

pub(super) fn connection_kind(v: &str) -> ConnectionKind {
    let t = v.to_ascii_lowercase();
    if t.contains("push") {
        ConnectionKind::PushIn
    } else if t.contains("spring")
        || t.contains("cage")
        || t.contains("clamp") && t.contains("tension")
    {
        ConnectionKind::Spring
    } else if t.contains("screwless") {
        ConnectionKind::Screwless
    } else if t.contains("screw") {
        ConnectionKind::Screw
    } else if t.contains("faston") || t.contains("flat") {
        ConnectionKind::Faston
    } else if t.contains("solder") {
        ConnectionKind::SolderPin
    } else if t.contains("lug") || t.contains("ring") {
        ConnectionKind::Lug
    } else if t.contains("pin") {
        ConnectionKind::Pin
    } else {
        ConnectionKind::Unknown
    }
}

// Lets a part found by a `PartKey` pick up what the import adds without
// losing what is already in the catalog.
impl CatalogPart {
    /// This part with what `incoming` (maker parts XML) knows laid over it:
    /// text, size, terminals, drilling and accessories from the file win; the
    /// price, lifecycle, classification, files and alternatives already here
    /// stay.
    pub fn with_maker_xml(&self, incoming: &CatalogPart) -> CatalogPart {
        let mut out = self.clone();
        if !incoming.type_number.is_empty() {
            out.type_number = incoming.type_number.clone();
        }
        if !incoming.description.is_empty() {
            out.description = incoming.description.clone();
        }
        if incoming.dimensions.is_some() {
            out.dimensions = incoming.dimensions;
            out.dimensions_source = incoming.dimensions_source;
        }
        out.not_confirmed |= incoming.not_confirmed;
        for (k, v) in &incoming.data {
            out.data.insert(k.clone(), v.clone());
        }
        for (k, v) in &incoming.sources {
            out.sources.insert(k.clone(), *v);
        }
        if incoming.class.eclass.is_some() {
            out.class.eclass = incoming.class.eclass.clone();
        }
        if !incoming.terminals.is_empty() {
            out.terminals = incoming.terminals.clone();
        }
        if !incoming.drilling.is_empty() {
            out.drilling = incoming.drilling.clone();
        }
        if !incoming.accessories.is_empty() {
            out.accessories = incoming.accessories.clone();
        }
        if incoming.provenance.is_some() {
            out.provenance = incoming.provenance.clone();
        }
        out
    }
}
