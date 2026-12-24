//! Writes the signal recorder QA fixture: the finished project of the
//! star-delta lesson (line, delta and star contactors with an 8 s star timer).
//!
//!   cargo run -p novo-tests --example recorder_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/recorder-star-delta.kopercad`.

use novo_core::Project;
use novo_storage::Session;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    let json = include_str!("../../../assets/lessons/star-delta-starter/finished.json");
    let project = Project::from_json(json).expect("the lesson project");
    let path = out.join("recorder-star-delta.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, &project).expect("project file");
    println!("wrote {}", path.display());
}
