//! The function row of a page: the `page.function_row` command. Under each circuit stands what it is
//! for, taken from the description of the coil, motor, lamp or load the circuit ends in
//! (`novo_canvas::model::function_row`), so nobody types it twice and it follows every change.
//!
//! Where the user finds it: right-click a page in the Pages list, or Ctrl+K "function row";
//! "function row all" and "function row none" do every drawn page.

use novo_canvas::model::{FUNCTION_ROW_KEY, function_circuits, function_row_on};
use novo_core::{Page, PageId, PageKind, Value};

use super::{Level, NovoApp};

impl NovoApp {
    pub(super) fn function_row(&mut self, argument: Option<&str>) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let current = self.current_page.and_then(|p| project.page(p));
        let on = match argument.map(str::trim) {
            Some("all") => true,
            Some("none") => false,
            _ => !current.is_some_and(function_row_on),
        };
        let every = matches!(argument.map(str::trim), Some("all" | "none"));
        let pages: Vec<PageId> = if every {
            (project.pages_in_order().into_iter())
                .filter(|p| !matches!(p.kind, PageKind::Generated { .. }) && p.locked.is_none())
                .filter(|p| function_row_on(p) != on)
                .filter(|p| !on || !function_circuits(project, p.id).is_empty())
                .map(|p| p.id)
                .collect()
        } else {
            current.map(|p| p.id).into_iter().collect()
        };
        let named = pages.iter().map(|&p| function_circuits(project, p).len());
        let named: usize = named.sum();
        if on && named == 0 {
            self.message(
                Level::Info,
                "No coil, motor, lamp or load here has a description. Type one in the Inspector.",
            );
            return;
        }
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let done = doc.transact("Function row", |tx| {
            for &page in &pages {
                tx.update::<Page>(page, |p| {
                    if on {
                        let key = FUNCTION_ROW_KEY.to_owned();
                        p.properties.insert(key, Value::Bool(true));
                    } else {
                        p.properties.remove(FUNCTION_ROW_KEY);
                    }
                })?;
            }
            Ok(())
        });
        match done {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                let circuits = match named {
                    1 => "1 circuit named".to_owned(),
                    n => format!("{n} circuits named"),
                };
                let text = match (on, pages.len()) {
                    (true, 1) => format!("Function row: {circuits}"),
                    (true, n) => format!("Function row on {n} pages: {circuits}"),
                    (false, _) => "Function row hidden".to_owned(),
                };
                self.message(Level::Info, text);
            }
            Err(e) => self.refuse(Level::Error, format!("Function row: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn the_command_shows_and_hides_the_row_of_the_page_and_of_all_pages() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        let on = |app: &NovoApp| {
            let project = app.backend.document().unwrap().project();
            project.pages().filter(|p| function_row_on(p)).count()
        };
        d.app.run_command(&ctx, "page.function_row", None);
        assert_eq!(on(&d.app), 1);
        d.app.run_command(&ctx, "page.function_row", None);
        assert_eq!(on(&d.app), 0);
        d.app.run_command(&ctx, "page.function_row", Some("all"));
        assert!(on(&d.app) > 1, "main and control circuit both have loads");
        d.app.run_command(&ctx, "page.function_row", Some("none"));
        assert_eq!(on(&d.app), 0);
    }
}
