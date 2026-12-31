//! Findings of the lesson walks: the refusal in words and the feed's Inspector.

use eframe::egui;
use novo_core::{Placement, Point, SymbolRole};

use super::Drive;
use crate::actions::Action;
use crate::app::Level;

fn project(dir: &std::path::Path) -> Drive {
    let mut d = Drive::new(&dir.join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d
}

#[test]
fn a_refusal_is_kept_in_words_until_the_next_input() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = project(dir.path());
    d.app
        .refuse(Level::Warning, "Select a wire first".to_owned());
    d.frame();
    assert_eq!(
        d.app.refusal_words().as_deref(),
        Some("Select a wire first")
    );
    d.frame_with(vec![egui::Event::Text("z".to_owned())]);
    d.frame();
    assert_eq!(d.app.refusal_words(), None);
}

#[test]
fn the_inspector_of_a_feed_renames_its_potential() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = project(dir.path());
    let page = d.page();
    let (feed, _) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("setup", |tx| {
            let potential = tx.add_potential("L1", novo_core::PotentialKind::Line)?;
            tx.place_symbol(
                page,
                "t/feed",
                Placement::at(Point::new(60.0, 60.0)),
                vec![novo_core::Pin::new("1", 0.0, 0.0)],
                SymbolRole::PotentialFeed { potential },
            )
        })
        .unwrap();
    d.frame();
    d.select(feed);
    d.frame();
    let field = egui::Id::new("feed_potential");
    d.ctx.memory_mut(|m| m.request_focus(field));
    d.frame();
    let all = egui::Modifiers::COMMAND;
    d.frame_held(
        all,
        vec![egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: all,
        }],
    );
    d.frame_held(
        egui::Modifiers::NONE,
        vec![egui::Event::Text("N".to_owned())],
    );
    d.key(egui::Key::Enter, egui::Modifiers::NONE);
    d.frame();
    let project = d.doc().project();
    let SymbolRole::PotentialFeed { potential } = project.symbol(feed).unwrap().role else {
        panic!("still a feed");
    };
    assert_eq!(project.potential(potential).unwrap().name, "N");
}

#[test]
fn a_feed_states_in_the_inspector_which_conductor_it_is_a_second_name_of() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = project(dir.path());
    let page = d.page();
    let (feed, _) = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("setup", |tx| {
            let earlier = tx.add_potential("MA1", novo_core::PotentialKind::Line)?;
            tx.place_symbol(
                page,
                "t/feed",
                Placement::at(Point::new(100.0, 60.0)),
                vec![novo_core::Pin::new("1", 0.0, 0.0)],
                SymbolRole::PotentialFeed { potential: earlier },
            )?;
            let potential = tx.add_potential("MB1", novo_core::PotentialKind::Line)?;
            tx.place_symbol(
                page,
                "t/feed",
                Placement::at(Point::new(60.0, 60.0)),
                vec![novo_core::Pin::new("1", 0.0, 0.0)],
                SymbolRole::PotentialFeed { potential },
            )
        })
        .unwrap();
    d.frame();
    d.select(feed);
    d.frame();
    let field = egui::Id::new("feed_same_conductor");
    let enter = |d: &mut Drive, text: &str| {
        d.ctx.memory_mut(|m| m.request_focus(field));
        d.frame();
        let all = egui::Modifiers::COMMAND;
        d.frame_held(
            all,
            vec![egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: all,
            }],
        );
        if text.is_empty() {
            d.key(egui::Key::Backspace, egui::Modifiers::NONE);
        } else {
            d.frame_held(
                egui::Modifiers::NONE,
                vec![egui::Event::Text(text.to_owned())],
            );
        }
        d.key(egui::Key::Enter, egui::Modifiers::NONE);
        d.frame();
    };
    let stated = |d: &Drive| {
        let project = d.doc().project();
        let SymbolRole::PotentialFeed { potential } = project.symbol(feed).unwrap().role else {
            panic!("still a feed");
        };
        project
            .potential(potential)
            .unwrap()
            .properties
            .get(novo_sim::CONTINUES_KEY)
            .map(|v| {
                let novo_core::Value::Int(raw) = v else {
                    panic!("an id: {v:?}");
                };
                let id = novo_core::PotentialId(u64::try_from(*raw).unwrap());
                project.potential(id).unwrap().name.clone()
            })
    };
    enter(&mut d, "MA1");
    assert_eq!(stated(&d), Some("MA1".to_owned()));
    // A name that no potential has is refused and leaves what was stated.
    enter(&mut d, "MA9");
    assert_eq!(stated(&d), Some("MA1".to_owned()));
    // Renaming the second name itself makes a new potential: nothing moves the statement.
    enter(&mut d, "MA1");
    let name_field = egui::Id::new("feed_potential");
    d.ctx.memory_mut(|m| m.request_focus(name_field));
    d.frame();
    let all = egui::Modifiers::COMMAND;
    d.frame_held(
        all,
        vec![egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: all,
        }],
    );
    d.frame_held(
        egui::Modifiers::NONE,
        vec![egui::Event::Text("MB1a".to_owned())],
    );
    d.key(egui::Key::Enter, egui::Modifiers::NONE);
    d.frame();
    assert_eq!(stated(&d), None);
    // The field still shows what was stated; Enter on the same name states it again here.
    enter(&mut d, "MA1");
    assert_eq!(stated(&d), Some("MA1".to_owned()));
    let said = novo_sim::same::statements(d.doc().project());
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].holds.is_ok(), "{said:?}");
    enter(&mut d, "");
    assert_eq!(stated(&d), None);
}
