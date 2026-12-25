//! Swap connections: the `wire.swap_ends` command. Two selected wires change places at the device
//! they both end on: a motor turns the other way, or the drawing follows what was built. The work is
//! `novo_editor::swap_ends`.
//!
//! Where the user finds it: select two wires, right-click > Swap connections, or Ctrl+K "swap
//! connections". Between two devices they change places at the lower one; with one of the devices
//! selected too, at that one.

use novo_core::{AnyId, WireId};
use novo_editor::swap_ends;

use super::{Level, NovoApp};

impl NovoApp {
    pub(super) fn swap_connections(&mut self) {
        let selection: Vec<AnyId> = self.selection().to_vec();
        let wires: Vec<WireId> = selection
            .iter()
            .filter_map(|id| match id {
                AnyId::Wire(w) => Some(*w),
                _ => None,
            })
            .collect();
        let &[a, b] = &wires[..] else {
            self.message(Level::Info, "Select two wires first");
            return;
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let project = doc.project();
        let places = swap_ends::places(project, [a, b]);
        let chosen = places
            .iter()
            .find(|p| selection.contains(&p.symbol.into()))
            .or(places.first());
        let Some(&place) = chosen else {
            self.message(
                Level::Info,
                "These two wires do not end on the same device, so there is no place to swap them",
            );
            return;
        };
        let name = novo_editor::look_check::name_of(project, catalog, place.symbol);
        let pins = project.symbol(place.symbol).map(|s| {
            let pin = |i: u16| s.pins.get(usize::from(i)).map_or("", |p| p.name.as_str());
            format!("{} and {}", pin(place.pins[0]), pin(place.pins[1]))
        });
        let done = doc.transact("Swap connections", |tx| {
            swap_ends::swap(tx, catalog, [a, b], place)
        });
        match done {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                let pins = pins.unwrap_or_default();
                self.message(Level::Info, format!("Wires swapped at {name}: {pins}"));
            }
            Err(e) => self.message(Level::Info, e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn two_phases_of_the_starter_example_change_places_at_the_motor() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        let ends = |d: &Drive| -> Vec<(novo_core::WireId, String)> {
            let project = d.app.backend.document().unwrap().project();
            let motor = project
                .symbols()
                .find(|s| s.symbol.0.contains("/motors/"))
                .unwrap();
            let mut found = Vec::new();
            for (i, pin) in motor.pins.iter().enumerate() {
                let end = novo_core::Endpoint::pin(motor.id, i as u16);
                found.extend(project.wires_at(end).map(|w| (w, pin.name.clone())));
            }
            found.sort();
            found
        };
        let before = ends(&d);
        let (u, v) = (before[0].clone(), before[1].clone());
        d.app
            .canvas
            .schematic()
            .unwrap()
            .select_ids(&[u.0.into(), v.0.into()]);
        d.frame();
        assert!(crate::app::workbench::app_runs("wire.swap_ends"));
        d.app.run_command(&ctx, "wire.swap_ends", None);
        d.frame();
        let after = ends(&d);
        assert_eq!(after[0], (u.0, v.1));
        assert_eq!(after[1], (v.0, u.1));
        assert_eq!(after[2..], before[2..]);
    }
}
