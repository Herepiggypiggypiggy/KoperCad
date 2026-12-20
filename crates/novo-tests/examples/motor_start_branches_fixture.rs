//! Builds the branch dip QA fixture: the distribution board with Q3 moved behind Q2, a long thin
//! cable from Q1 to Q2 and the 5.5 kW motor M1 behind Q2 starting direct on line. The start
//! current drops across the shared cable, so the branch at -Q3 sags below the contactor level
//! while -Q4, beside Q2, sees only the busbar voltage.
//!
//!   cargo run -p novo-tests --example motor_start_branches_fixture -- qa/fixtures
//!
//! Writes `OUT_DIR/motor-start-branches.kopercad`.

use novo_core::{Document, Endpoint, SymbolRole, Wire};
use novo_storage::Session;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out).unwrap();
    let mut doc = Document::default();
    let board = novo_tests::distribution_board(&mut doc).expect("board");
    let q2_sym = doc
        .project()
        .symbols()
        .find(|s| matches!(s.role, SymbolRole::Device { device, .. } if device == board.q2))
        .map(|s| s.id)
        .expect("Q2 symbol");
    doc.transact("Q3 behind Q2, long Q1 to Q2", |tx| {
        for (i, w) in board.wires["q3"].iter().enumerate() {
            let load = [1u16, 3, 5][i];
            tx.update::<Wire>(*w, |w| w.from = Endpoint::pin(q2_sym, load))?;
        }
        for w in board.wires["q2"] {
            tx.update::<Wire>(w, |w| w.cross_section_mm2 = Some(4.0))?;
            tx.set_property(w, "length_m", Some(300.0.into()))?;
        }
        tx.set_property(board.m1, "power_kw", Some(5.5.into()))?;
        tx.set_property(board.m1, "locked_current_ratio", Some(7.0.into()))
    })
    .expect("numbers");
    let path = out.join("motor-start-branches.kopercad");
    let _ = std::fs::remove_file(&path);
    Session::create(&path, doc.project()).expect("project file");
    println!("wrote {}", path.display());
}
