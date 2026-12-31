//! The crane kit files and the generator call, shared by the crane tests.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use novo_examples::crane_profile::run::KitFiles;

pub fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/crane-kit/pack/data")
}

pub fn read(rel: &str) -> String {
    std::fs::read_to_string(data().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

pub fn read_dir_with(dir: &str, suffix: &str) -> Vec<String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(data().join(dir))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(suffix))
        .collect();
    files.sort();
    files
        .iter()
        .map(|p| std::fs::read_to_string(p).unwrap())
        .collect()
}

pub struct Kit {
    pub module_sets: Vec<String>,
    pub profile: String,
    pub rules: String,
    pub symbol_map: String,
    pub library: novo_symbols::Library,
}

impl Kit {
    pub fn load() -> Self {
        Self {
            module_sets: read_dir_with("modules", ".module-set.toml"),
            profile: read("standards/neutral-crane-basic.standard.toml"),
            rules: read_dir_with("rules", ".rules.toml").remove(0),
            symbol_map: read_dir_with("symbols", ".symbols.toml").remove(0),
            library: novo_symbols::Library::builtin().unwrap(),
        }
    }

    pub fn files(&self) -> KitFiles<'_> {
        KitFiles {
            module_sets: self.module_sets.iter().map(String::as_str).collect(),
            profile: &self.profile,
            rules: &self.rules,
            symbol_map: &self.symbol_map,
            parts: Vec::new(),
        }
    }
}

/// The default crane as it ships in the kit.
#[allow(dead_code)]
pub fn default_crane_project() -> novo_core::Project {
    let kit = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/crane-kit/pack/data/examples/default-crane");
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches("default-crane/")))
            .map_err(|e| e.to_string())
    };
    let example =
        novo_examples::external::load_one("crane-kit", "default-crane/example.toml", &read)
            .unwrap_or_else(|e| panic!("default crane: {e:?}"));
    let mut doc = novo_core::Document::new(novo_core::Project::new(""));
    novo_examples::build::build_spec(&mut doc, &example.spec).expect("builds");
    doc.project().clone()
}
