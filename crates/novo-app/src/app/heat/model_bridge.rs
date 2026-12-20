//! The three heat set-ups (openings and door seal, fans inside, shell) live
//! in the structure's `HeatSetup` (novo-core), not in text properties. The
//! panel keeps its own types and a text form of each as the change token
//! (see `sync_openings_now`); this module converts between the two. The
//! shapes are the same on purpose: a test pins that.

use novo_core::{HeatSetup, Project, StructureId, Tx};
use serde::{Serialize, de::DeserializeOwned};

use crate::app::heat::settings::VentSpec;
use novo_thermal::gaps::Seal;

/// `a` as a `U` through its serde form; `None` when the shapes do not fit.
fn convert<T: Serialize, U: DeserializeOwned>(a: &T) -> Option<U> {
    serde_json::from_value(serde_json::to_value(a).ok()?).ok()
}

fn setup(project: &Project, id: StructureId) -> HeatSetup {
    project
        .get::<novo_core::Structure>(id)
        .map(|s| s.heat_setup())
        .unwrap_or_default()
}

/// The openings and seal the project holds for `id`, in the panel's text form.
pub(in crate::app) fn openings_text(project: &Project, id: StructureId) -> String {
    let h = setup(project, id);
    let vents: Vec<VentSpec> = convert(&h.openings).unwrap_or_default();
    let seal: Option<Seal> = h.seal.as_ref().and_then(convert);
    crate::app::heat::openings_store::text(&vents, seal)
}

/// The fans inside the project holds for `id`, in the panel's text form.
pub(in crate::app) fn fans_text(project: &Project, id: StructureId) -> String {
    let fans: Vec<crate::app::heat::inside_fans::InsideFan> =
        convert(&setup(project, id).inside_fans).unwrap_or_default();
    crate::app::heat::inside_fans::text(&fans)
}

/// The shell set-up the project holds for `id`, in the panel's text form.
pub(in crate::app) fn shell_text(project: &Project, id: StructureId) -> String {
    let shell: crate::app::heat::shell::ShellSetup =
        convert(&setup(project, id).shell).unwrap_or_default();
    crate::app::heat::shell::text(&shell)
}

/// Stores the openings and seal in `text` (empty clears them), keeping the rest.
pub(in crate::app) fn write_openings(
    tx: &mut Tx<'_>,
    id: StructureId,
    text: &str,
) -> novo_core::Result<()> {
    let (vents, seal) = crate::app::heat::openings_store::parse(text);
    let mut h = setup_in(tx, id);
    h.openings = convert(&vents).unwrap_or_default();
    h.seal = seal.as_ref().and_then(convert);
    tx.set_heat_setup(id, h)
}

/// Stores the fans inside in `text` (empty clears them), keeping the rest.
pub(in crate::app) fn write_fans(
    tx: &mut Tx<'_>,
    id: StructureId,
    text: &str,
) -> novo_core::Result<()> {
    let fans = crate::app::heat::inside_fans::parse(text);
    let mut h = setup_in(tx, id);
    h.inside_fans = convert(&fans).unwrap_or_default();
    tx.set_heat_setup(id, h)
}

/// Stores the shell set-up in `text` (empty clears it), keeping the rest.
pub(in crate::app) fn write_shell(
    tx: &mut Tx<'_>,
    id: StructureId,
    text: &str,
) -> novo_core::Result<()> {
    let shell = crate::app::heat::shell::parse(text);
    let mut h = setup_in(tx, id);
    h.shell = convert(&shell).unwrap_or_default();
    tx.set_heat_setup(id, h)
}

fn setup_in(tx: &Tx<'_>, id: StructureId) -> HeatSetup {
    setup(tx.project(), id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::heat::inside_fans::InsideFan;
    use crate::app::heat::settings::{Kind, Wall};
    use crate::app::heat::shell::{Mat, Paint, ShellSetup};

    #[test]
    fn the_panel_types_and_the_model_types_have_the_same_shape() {
        let mut v = VentSpec::new(Wall::Door);
        v.kind = Kind::FilterFan;
        v.filter = Some(novo_thermal::gaps::FilterClass::M5);
        v.filter_load = 0.3;
        let m: Vec<novo_core::Opening> = convert(&vec![v]).unwrap();
        assert_eq!(convert::<_, Vec<VentSpec>>(&m).unwrap(), vec![v]);
        let seal = Seal {
            ip: novo_thermal::gaps::IpClass::Ip66,
            glands: 7,
        };
        let ms: novo_core::HeatSeal = convert(&seal).unwrap();
        assert_eq!(convert::<_, Seal>(&ms).unwrap(), seal);
        let f = InsideFan {
            dir: crate::app::heat::inside_fans::Dir::ToPlate,
            ..InsideFan::default()
        };
        let mf: Vec<novo_core::InsideFan> = convert(&vec![f]).unwrap();
        assert_eq!(convert::<_, Vec<InsideFan>>(&mf).unwrap(), vec![f]);
        let s = ShellSetup {
            material: Some(Mat::Plastic),
            paint: Some(Paint::PowderDark),
            insulation_mm: 20.0,
            measured: vec!["wall".into()],
            ..ShellSetup::default()
        };
        let ms: novo_core::HeatShell = convert(&s).unwrap();
        assert_eq!(convert::<_, ShellSetup>(&ms).unwrap(), s);
    }
}
