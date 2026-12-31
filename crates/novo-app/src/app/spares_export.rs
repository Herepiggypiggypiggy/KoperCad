//! Spare parts list: what to keep on the shelf for this project.
//!
//! Where the user finds it: Reports > Export centre > Export spare parts list, or Ctrl+K
//! "spare parts".

use std::path::PathBuf;

use novo_reports::{spare_parts, spare_parts_csv};

use super::{Level, NovoApp};

impl NovoApp {
    /// Writes the list as CSV next to the project.
    pub(super) fn export_spares(&mut self) -> Option<PathBuf> {
        let project = self.machine()?;
        let lines = spare_parts(&project);
        if lines.is_empty() {
            self.message(
                Level::Info,
                "No spare parts to list yet: assign parts to the devices first",
            );
            return None;
        }
        let path = self.bench_path("spare parts", "csv")?;
        let types = if lines.len() == 1 { "type" } else { "types" };
        let what = format!("spare parts list ({} part {types})", lines.len());
        self.bench_write(
            "export.spares",
            &path,
            spare_parts_csv(&lines).as_bytes(),
            &what,
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::app::gate1_tests::Drive;

    #[test]
    fn the_command_writes_the_list_of_an_example() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run_command(&ctx, "file.example_starter", None);
        d.frame();
        d.app.set_output_folder(Some(dir.path().to_owned()));
        assert!(crate::app::workbench::app_runs("export.spares"));
        let path = d.app.export_spares().expect("a list is written");
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.starts_with("Maker,Order number"), "{text}");
        assert!(text.lines().count() > 1, "{text}");
    }
}
