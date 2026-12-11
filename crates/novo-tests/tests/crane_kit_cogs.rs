//! The cogs of the crane kit (`addons/crane-kit/pack/data/cogs`, kind `cogs-library`): each model
//! loads with the program it names, and the package that `scripts/build-crane-kit-addon.sh` writes
//! lists every one of them as a contribution.

use std::path::Path;

use novo_sim::cog::Cog;

fn dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/crane-kit/pack/data/cogs")
}

fn models() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".cog.toml"))
        .collect();
    v.sort();
    v
}

#[test]
fn every_crane_kit_cog_loads_with_its_program() {
    let found = models();
    for want in ["phase-monitor-relay.cog.toml", "safety-relay-2ch.cog.toml"] {
        assert!(found.iter().any(|f| f == want), "the kit lacks {want}");
    }
    for file in &found {
        let toml = std::fs::read_to_string(dir().join(file)).unwrap();
        let spec = novo_sim::cog::CogSpec::parse(&toml).unwrap_or_else(|e| panic!("{file}: {e}"));
        let stem = file.strip_suffix(".cog.toml").unwrap();
        assert_eq!(
            spec.program,
            format!("{stem}.st"),
            "{file}: one cog, one program"
        );
        let st = std::fs::read_to_string(dir().join(&spec.program)).unwrap();
        Cog::from_texts(file, &toml, &st).unwrap_or_else(|e| panic!("{file}: {e}"));
    }
}
