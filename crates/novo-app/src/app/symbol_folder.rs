//! The person's own symbol folder (Preferences > Symbols > My symbol
//! folder): its valid `*.toml` symbols are added to the editor's catalog
//! beside the built-in pack of the project's standard, and drawn from it.
//! Per user and read only; a bad file is listed, the rest still load.

use std::path::PathBuf;

use novo_parts::custom_device::{self as cd, DeviceSpec};
use novo_symbols::{Library, LoadError, Pack};

use super::NovoApp;

/// What was last loaded from the folder and the project.
#[derive(Debug, Default)]
pub(super) struct CustomSymbols {
    /// The pack and folder the catalog was built for; `None`: build again.
    pub key: Option<(Pack, Option<PathBuf>)>,
    /// What the project's custom devices looked like then (0: none).
    pub project_sig: u64,
    /// Symbols added from the folder.
    pub loaded: usize,
    /// One line per file or symbol that was left out.
    pub problems: Vec<String>,
}

impl CustomSymbols {
    /// "3 symbols loaded" for the Preferences row; `None` without a folder.
    pub(super) fn summary(&self) -> Option<String> {
        let (_, folder) = self.key.as_ref()?;
        folder.as_ref()?;
        Some(match self.loaded {
            1 => "1 symbol loaded".to_owned(),
            n => format!("{n} symbols loaded"),
        })
    }
}

/// What a rebuilt catalog is made of.
pub(super) struct Built {
    pub library: Library,
    /// How many symbols the folder and the project added.
    pub loaded: usize,
    pub problems: Vec<String>,
    /// The properties new devices of custom symbols start with, by symbol id.
    pub defaults: std::collections::BTreeMap<String, novo_core::Properties>,
}

/// The library of `pack` with the project's custom devices and the folder's
/// symbols added. The project's copy of a custom device wins over the
/// library's, so a drawing keeps looking as it was drawn.
pub(super) fn build_library(
    pack: Pack,
    folder: Option<&std::path::Path>,
    project: &[(String, DeviceSpec)],
    blocks: &[novo_core::TerminalBlockDef],
) -> Built {
    let base = Library::builtin_pack(pack).expect("the built-in symbol library is valid");
    let before = base.len();
    let mut problems = Vec::new();
    let mut defaults = std::collections::BTreeMap::new();
    if let Some(folder) = folder {
        for (slug, spec) in cd::load_folder(folder).0 {
            defaults.insert(cd::symbol_id(&slug), spec.device_properties());
        }
    }
    for (slug, spec) in project {
        defaults.insert(cd::symbol_id(slug), spec.device_properties());
    }
    let (custom, custom_problems) = cd::library_of(project);
    problems.extend(custom_problems);
    let (library, left_out) = base.layered(&custom);
    problems.extend(left_out.iter().map(describe));
    // The project's terminal blocks, drawn from their definitions.
    let (block_symbols, block_problems) = novo_terminals::configurator::library_of(blocks);
    problems.extend(block_problems);
    let (library, left_out) = library.layered(&block_symbols);
    problems.extend(left_out.iter().map(describe));
    let Some(folder) = folder else {
        let loaded = library.len() - before;
        return Built {
            library,
            loaded,
            problems,
            defaults,
        };
    };
    let extra = match Library::load_dir_lenient(folder) {
        Ok((extra, bad)) => {
            problems.extend(bad.iter().map(describe));
            extra
        }
        Err(e) => {
            problems.push(describe(&e));
            Library::default()
        }
    };
    let (library, left_out) = library.layered(&extra);
    // A device the project already holds is not a problem in the library.
    problems.extend(
        left_out
            .iter()
            .filter(|e| !matches!(e, LoadError::Duplicate { id } if cd::is_custom_id(id)))
            .map(describe),
    );
    let loaded = library.len() - before;
    Built {
        library,
        loaded,
        problems,
        defaults,
    }
}

fn describe(e: &LoadError) -> String {
    e.to_string()
}

impl NovoApp {
    /// The folder of the person's own symbols: the one chosen in
    /// Preferences, else the default library folder once something was
    /// saved there.
    fn effective_symbol_folder(&self) -> Option<PathBuf> {
        if let Some(chosen) = &self.settings.symbol_folder {
            return Some(chosen.clone());
        }
        self.user_symbol_folder()
            .filter(|f| f.join(cd::CATEGORY).is_dir())
    }

    /// A number that changes when the project's custom devices change; 0
    /// when it has none. Cheap enough to ask every frame.
    fn project_custom_sig(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let Some(doc) = self.backend.document() else {
            return 0;
        };
        let props = &doc.project().info().properties;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let mut any = false;
        for (key, value) in props.range(cd::PROJECT_PREFIX.to_owned()..) {
            if !key.starts_with(cd::PROJECT_PREFIX) {
                break;
            }
            any = true;
            key.hash(&mut hasher);
            if let novo_core::Value::Text(t) = value {
                t.hash(&mut hasher);
            }
        }
        if let Some(novo_core::Value::Text(t)) = props.get(novo_core::BLOCK_DEFS_KEY) {
            any = true;
            t.hash(&mut hasher);
        }
        if any { hasher.finish() | 1 } else { 0 }
    }

    /// Keeps the catalog in step with the symbol folder and the project's
    /// custom devices. Returns true while either is (or just was) in use, so
    /// the plain pack sync stays out of the way. Rebuilds when the folder,
    /// its reload button, the project's devices or the project's standard
    /// changed.
    pub(super) fn sync_symbol_folder(&mut self, pack: Pack) -> bool {
        let folder = self.effective_symbol_folder();
        let sig = self.project_custom_sig();
        let used_before = self
            .wb
            .custom_symbols
            .key
            .as_ref()
            .is_some_and(|k| k.1.is_some())
            || self.wb.custom_symbols.project_sig != 0
            // Forgotten after a Clear: the folder's symbols are still in the
            // catalog and must go.
            || (self.wb.custom_symbols.key.is_none() && self.wb.custom_symbols.loaded > 0);
        if folder.is_none() && sig == 0 && !used_before {
            return false;
        }
        let want = (pack, folder.clone());
        if self.wb.custom_symbols.key.as_ref() == Some(&want)
            && self.wb.custom_symbols.project_sig == sig
        {
            return true;
        }
        if self.canvas.schematic().is_none() {
            return true;
        }
        let project = self.project_custom_specs();
        let blocks = self
            .backend
            .document()
            .map(|d| d.project().block_defs())
            .unwrap_or_default();
        let built = build_library(pack, folder.as_deref(), &project, &blocks);
        let Some(view) = self.canvas.schematic() else {
            return true;
        };
        let mut catalog = novo_editor::Catalog::new(built.library);
        for id in view.editor.catalog.recent().iter().rev() {
            let id = catalog.in_pack(id);
            if catalog.get(&id).is_some() {
                catalog.used(&id);
            }
        }
        let favourites: Vec<String> = view
            .editor
            .catalog
            .favourites()
            .iter()
            .map(|id| catalog.in_pack(id))
            .filter(|id| catalog.get(id).is_some())
            .collect();
        catalog.set_favourites(favourites);
        for (id, props) in built.defaults {
            if catalog.get(&id).is_some() {
                catalog.set_device_defaults(&id, props);
            }
        }
        view.editor.catalog = catalog;
        view.refresh_art();
        self.wb.custom_symbols = CustomSymbols {
            key: Some(want),
            project_sig: sig,
            loaded: built.loaded,
            problems: built.problems,
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUMP: &str = r#"
format = 1
id = "my/pump"
name = "My pump"
description = "A pump."
standard = "IEC 60617"
category = "my"
function = "motor.pump"
keywords = ["pump"]
aliases = ["mypump"]

connections = [
  { id = "1", at = [0, 0], dir = "up" },
  { id = "2", at = [0, 16], dir = "down" },
]

anchors = [
  { role = "tag", at = [-6, 8], align = "right" },
]

graphics = [
  { kind = "line", from = [0, 0], to = [0, 5] },
  { kind = "circle", center = [0, 8], r = 3 },
  { kind = "line", from = [0, 11], to = [0, 16] },
]

[behavior]
kind = "motor"
phases = 0
ports = [["1", "2"]]
"#;

    #[test]
    fn a_folder_adds_valid_symbols_and_lists_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("my")).unwrap();
        std::fs::write(dir.path().join("my/pump.toml"), PUMP).unwrap();
        std::fs::write(dir.path().join("broken.toml"), "not a symbol").unwrap();
        let Built {
            library: lib,
            loaded,
            problems,
            ..
        } = build_library(Pack::Iec, Some(dir.path()), &[], &[]);
        assert_eq!(loaded, 1, "{problems:?}");
        assert!(lib.get("my/pump").is_some());
        assert!(lib.by_alias("mypump").is_some());
        assert!(!problems.is_empty(), "the broken file is listed");
        assert!(lib.get("iec/contacts/no").is_some(), "built-ins stay");
    }

    #[test]
    fn no_folder_gives_the_plain_pack() {
        let Built {
            library: lib,
            loaded,
            problems,
            ..
        } = build_library(Pack::Iec, None, &[], &[]);
        assert_eq!(loaded, 0);
        assert!(problems.is_empty());
        assert_eq!(lib.len(), Library::builtin().unwrap().len());
    }

    #[test]
    fn a_missing_folder_is_a_problem_not_a_crash() {
        let Built {
            library: lib,
            loaded,
            problems,
            ..
        } = build_library(
            Pack::Iec,
            Some(std::path::Path::new("/no/such/folder")),
            &[],
            &[],
        );
        assert_eq!(loaded, 0);
        assert_eq!(problems.len(), 1);
        assert!(lib.get("iec/contacts/no").is_some());
    }

    #[test]
    fn choosing_a_folder_puts_its_symbols_in_the_insert_catalog_and_clearing_takes_them_out() {
        use crate::app::gate1_tests::Drive;
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("lib/my")).unwrap();
        std::fs::write(dir.path().join("lib/my/pump.toml"), PUMP).unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, crate::app::Action::NewProject);
        d.frame();
        d.frame();
        let has = |d: &mut Drive| d.app.library().is_some_and(|l| l.get("my/pump").is_some());
        assert!(!has(&mut d));
        d.app.settings.symbol_folder = Some(dir.path().join("lib"));
        d.frame();
        d.frame();
        assert!(has(&mut d));
        assert_eq!(d.app.wb.custom_symbols.loaded, 1);
        d.app.settings.symbol_folder = None;
        d.frame();
        d.frame();
        assert!(!has(&mut d), "cleared: back to the plain pack");
        assert!(d.app.library().unwrap().get("iec/contacts/no").is_some());
        // Preferences > Symbols > Clear also forgets the key.
        d.app.settings.symbol_folder = Some(dir.path().join("lib"));
        d.frame();
        d.frame();
        assert!(has(&mut d));
        d.app.settings.symbol_folder = None;
        d.app.wb.custom_symbols.key = None;
        d.frame();
        d.frame();
        assert!(!has(&mut d), "Clear in Preferences takes My symbols out");
        // A second project gets a new view: the folder's symbols are there too.
        d.app.settings.symbol_folder = Some(dir.path().join("lib"));
        d.frame();
        d.frame();
        assert!(has(&mut d));
        d.app.run(&ctx, crate::app::Action::NewProject);
        d.frame();
        d.frame();
        d.frame();
        assert!(has(&mut d), "a new view keeps the folder's symbols");
    }
}
