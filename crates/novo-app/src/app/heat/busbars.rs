//! Busbars of a cabinet as heat sources (IEC 61439-1 annex K).
//!
//! A busbar is a cabinet object of kind `RailKind::Busbar`: it lies on the
//! plate like a rail, `length` is the bar length, `width` x `height` the bar
//! cross-section in mm (wide face first). The electrical data are properties
//! of the object; none of them is a table value from a licensed standard,
//! the table values (`k3`, the tabulated current) are typed by the user.

use novo_core::{Project, Rail, RailKind, StructureId, Value};
use novo_thermal::assembly::{self, BusbarRun};
use novo_thermal::busbar::{Bar, Material};

/// `copper` (default) or `aluminium`.
pub(in crate::app) const MATERIAL: &str = "busbar.material";
/// Number of bars that carry the same current (three phases, N), default 3.
pub(in crate::app) const BARS: &str = "busbar.bars";
/// Distance between the centre lines of the phases, mm; used for the support forces.
pub(in crate::app) const PHASE_SPACING: &str = "busbar.phase_spacing_mm";
/// Design current of the busbar at the verified load, A; 0 or missing is "not stated".
pub(in crate::app) const CURRENT_A: &str = "busbar.current_a";
/// Displacement factor k3 of annex K for this bar size, read from the licensed table.
pub(in crate::app) const K3: &str = "busbar.k3";
/// Tabulated current of this bar size (K.1, 55 C air, 70 C bar), A.
pub(in crate::app) const TABLE_A: &str = "busbar.table_a";
/// The large face lies horizontal (annex K takes 20 % off the tabulated current).
pub(in crate::app) const FACE_HORIZONTAL: &str = "busbar.face_horizontal";

/// Default cross-section of a new busbar: 30 x 10 mm.
pub(in crate::app) const DEFAULT_WIDTH_MM: f64 = 30.0;
pub(in crate::app) const DEFAULT_THICKNESS_MM: f64 = 10.0;

fn number(r: &Rail, key: &str) -> Option<f64> {
    match r.properties.get(key) {
        Some(Value::Float(f)) if f.is_finite() && *f > 0.0 => Some(*f),
        Some(Value::Int(i)) if *i > 0 => Some(*i as f64),
        _ => None,
    }
}

/// Material of the busbar; copper unless it says aluminium.
pub(in crate::app) fn material_of(r: &Rail) -> Material {
    match r.properties.get(MATERIAL) {
        Some(Value::Text(t)) if t.trim().to_lowercase().starts_with("alu") => Material::ALUMINIUM,
        _ => Material::COPPER,
    }
}

/// Bars that carry the same current, 1 to 4.
pub(in crate::app) fn bars_of(r: &Rail) -> u32 {
    number(r, BARS).map_or(3, |n| n.round().clamp(1.0, 4.0) as u32)
}

/// Distance between the phases in mm, `None` while not stated.
pub(in crate::app) fn phase_spacing_of(r: &Rail) -> Option<f64> {
    number(r, PHASE_SPACING)
}

/// Design current in A, `None` while not stated.
pub(in crate::app) fn current_of(r: &Rail) -> Option<f64> {
    number(r, CURRENT_A)
}

/// The stored large-face-horizontal flag.
pub(in crate::app) fn face_horizontal(r: &Rail) -> bool {
    matches!(r.properties.get(FACE_HORIZONTAL), Some(Value::Bool(true)))
}

/// Every busbar of the cabinet as a run for the assembly verification. A
/// busbar with no stated current still counts for its cross-section and
/// length; with 0 A it adds no loss and the check says the current is open.
/// The second value counts busbars skipped because their size is not set.
pub(in crate::app) fn cabinet_busbar_runs(
    project: &Project,
    structure: StructureId,
) -> (Vec<BusbarRun>, usize) {
    let mut bars: Vec<&Rail> = project
        .all::<Rail>()
        .filter(|r| r.structure == structure && r.kind == RailKind::Busbar)
        .collect();
    bars.sort_by_key(|r| r.id.raw());
    let (mut out, mut skipped) = (Vec::new(), 0);
    for (n, r) in bars.into_iter().enumerate() {
        // The bare-bar annex is for copper: an aluminium bar keeps the
        // material's own resistivity and skin factor, and the typed table
        // values do not apply to it.
        let copper = material_of(r) == Material::COPPER;
        if !(r.width > 0.0 && r.height > 0.0 && r.length > 0.0) {
            skipped += 1;
            continue;
        }
        out.push(BusbarRun {
            label: format!("Busbar B{}", n + 1),
            bar: Bar {
                material: material_of(r),
                width_m: r.width / 1000.0,
                thickness_m: r.height / 1000.0,
                length_m: r.length / 1000.0,
            },
            current_a: current_of(r).unwrap_or(0.0),
            frequency_hz: 50.0,
            temperature_c: assembly::BUSBAR_TEMP_C,
            bars: bars_of(r),
            displacement_k3: number(r, K3).filter(|_| copper),
            table_current_a: number(r, TABLE_A).filter(|_| copper),
            derate_orientation: face_horizontal(r),
        });
    }
    (out, skipped)
}
