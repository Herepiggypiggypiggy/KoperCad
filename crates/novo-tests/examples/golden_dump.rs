//! Inputs for `scripts/golden-outputs.sh` (G5 of the restructure safety net): the example project
//! as a file, and plain text dumps of the command table and the default keymap.
//!
//! `cargo run -p novo-tests --example golden_dump -- project OUT.novo`
//! `cargo run -p novo-tests --example golden_dump -- commands`
//! `cargo run -p novo-tests --example golden_dump -- keymap`

use novo_core::Document;
use novo_tests::motor_starter::motor_starter;
use novo_workflow::{commands::COMMANDS, keymap::Keymap};

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("project") => {
            let out = args.next().expect("project needs an output file");
            let mut doc = Document::default();
            motor_starter(&mut doc).expect("the starter builds");
            doc.transact("Golden info", |tx| {
                tx.set_info(|i| i.name = "Motor starter (golden)".into())?;
                Ok(())
            })
            .expect("info");
            let _ = std::fs::remove_file(&out);
            novo_storage::ProjectFile::create(std::path::Path::new(&out), doc.project())
                .expect("save");
        }
        Some("commands") => {
            for c in COMMANDS {
                println!(
                    "{}\t{}\t{}\t{:?}\tverbs={}\tkeywords={}\targs={}",
                    c.id,
                    c.group,
                    c.label,
                    c.needs,
                    c.verbs.join(","),
                    c.keywords.join(","),
                    c.arguments.join(",")
                );
            }
        }
        Some("keymap") => {
            for b in Keymap::workflow().bindings() {
                println!("{}\t{:?}\t{}", b.chord, b.scope, b.command);
            }
        }
        _ => {
            eprintln!("usage: golden_dump project OUT.novo | commands | keymap");
            std::process::exit(2);
        }
    }
}
