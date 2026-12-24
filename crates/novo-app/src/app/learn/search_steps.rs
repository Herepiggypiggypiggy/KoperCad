//! Where a lesson says "open a search, type this, press Enter", the row the
//! search preselects must be the one the step needs; where it says "choose
//! X", X must be in the list. Checked for the English and the Dutch text,
//! with the project as the replay has it just before the step.

use novo_core::PageId;
use novo_learn::Step;
use novo_learn::check::Check;
use novo_learn::lesson::SolveOp;
use novo_workflow::palette::{Mode, Row, Target};

use crate::app::gate1_tests::Drive;

thread_local! {
    /// Filled while lessons replay; the replay gate asserts it is empty.
    pub(in crate::app) static SEARCH_MISSES: std::cell::RefCell<std::collections::BTreeSet<String>> =
        const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

/// One "type this" instruction.
#[derive(Debug, PartialEq)]
struct Typed {
    mode: Mode,
    text: String,
    /// The text goes on to "press Enter": the first row is what runs.
    enter: bool,
    /// The command the sentence names to choose (`{ui:cmd.X}`), if any.
    choose: Option<String>,
}

const SEARCHES: [(&str, Mode); 2] = [
    ("{key:view.command_palette}", Mode::All),
    ("{key:tool.place}", Mode::Place),
];

/// The typed instructions in the lines of a step, read as one paragraph.
fn typed_in(lines: &str) -> Vec<Typed> {
    let mut out = Vec::new();
    for (key, mode) in SEARCHES {
        let mut parts = lines.split(key);
        parts.next();
        for after in parts {
            // Up to the next key of either search.
            let after = SEARCHES
                .iter()
                .fold(after, |a, (k, _)| a.split(k).next().unwrap_or(a));
            let Some((lead, rest)) = after
                .split_once(" type ")
                .or_else(|| after.split_once(" typ "))
            else {
                continue;
            };
            // "Press X, type …", "press X and type …"; not a later sentence.
            if lead.len() > 20 {
                continue;
            }
            let (text, tail) = match rest.strip_prefix("**") {
                Some(bold) => bold.split_once("**").unwrap_or((bold, "")),
                None => {
                    let end = [" and ", " en ", ",", ". "]
                        .iter()
                        .filter_map(|s| rest.find(s))
                        .min()
                        .unwrap_or(rest.trim_end_matches('.').len());
                    rest.split_at(end)
                }
            };
            let choose = tail
                .split_once("{ui:cmd.")
                .filter(|(before, _)| before.len() < 40 && !before.contains("Enter"))
                .and_then(|(_, t)| t.split_once('}'))
                .map(|(id, _)| id.to_owned());
            let sentences: String = tail.splitn(3, ". ").take(2).collect::<Vec<_>>().join(". ");
            let enter = ["press Enter", "druk op Enter"]
                .iter()
                .any(|s| sentences.contains(s));
            if enter || choose.is_some() {
                out.push(Typed {
                    mode,
                    text: text.to_owned(),
                    enter,
                    choose,
                });
            }
        }
    }
    out
}

impl Drive {
    /// Types each search the step asks for and notes a wrong first row.
    pub(in crate::app) fn check_searches(&mut self, lesson: &str, step: &Step) {
        for (lang, lines) in [("en", &step.how), ("nl", &step.how_nl)] {
            let paragraph: Vec<&str> = lines.iter().map(|l| l.trim_end_matches('.')).collect();
            for typed in typed_in(&paragraph.join(". ")) {
                if let Some(why) = self.search_miss(step, &typed) {
                    SEARCH_MISSES.with(|m| {
                        m.borrow_mut().insert(format!(
                            "{lesson}/{} ({lang}), typing `{}`: {why}",
                            step.id, typed.text
                        ));
                    });
                }
            }
        }
    }

    fn search_miss(&mut self, step: &Step, typed: &Typed) -> Option<String> {
        let text = match typed.text.strip_prefix("{ui:") {
            Some(id) => {
                let id = id.trim_end_matches('}').trim_start_matches("cmd.");
                novo_workflow::commands::get(id)?.label.to_owned()
            }
            None => typed.text.clone(),
        };
        for op in &step.solve {
            if !matches!(op, SolveOp::Select(_)) || self.replay_op(op).is_err() {
                break;
            }
        }
        let before = std::mem::take(&mut self.app.wb.field);
        self.app.wb.field.open(typed.mode, None);
        self.app.wb.field.type_text(&text);
        let rows = self.app.with_field(|field, sources| field.rows(sources));
        self.app.wb.field = before;
        let pages: Vec<PageId> = step
            .solve
            .iter()
            .filter_map(|op| match op {
                SolveOp::Page(p) => self.app.solve_page(&p.page).ok(),
                _ => None,
            })
            .collect();
        let found = |row: &Row| {
            row.disabled.is_none()
                && match &typed.choose {
                    Some(id) => runs(&row.target, id),
                    None => step_needs(step, &pages, &text, row),
                }
        };
        let hit = if typed.enter {
            rows.first().is_some_and(found)
        } else {
            rows.iter().any(found)
        };
        (!hit).then(|| {
            let list: Vec<String> = rows
                .iter()
                .take(3)
                .map(|r| match r.disabled {
                    Some(why) => format!("{} (greyed: {why})", r.label),
                    None => r.label.clone(),
                })
                .collect();
            format!("the list starts with {list:?}")
        })
    }
}

/// Whether picking `row` is what the step needs: what its solve does, else
/// what its check waits for, else (nothing names a target) a row that is
/// called what was typed.
fn step_needs(step: &Step, pages: &[PageId], typed: &str, row: &Row) -> bool {
    let target = &row.target;
    let mut names_one = false;
    let by_solve = step.solve.iter().any(|op| {
        let (names, hit) = match op {
            SolveOp::Command(c) if c.command == "tool.place" => (
                true,
                matches!((target, &c.arg), (Target::Symbol(s), Some(a)) if s.contains(a.as_str())),
            ),
            // Selecting is what the learner does before the search, not with it.
            SolveOp::Command(c) if c.command != "sim.live" => (true, runs(target, &c.command)),
            SolveOp::IssueRevision(_) => (true, runs(target, "revision.issue")),
            SolveOp::FeedRow(_) => (
                true,
                matches!(target, Target::Symbol(s) if s.ends_with("potential_feed")),
            ),
            SolveOp::Page(_) => (
                true,
                matches!(target, Target::Page(id) if pages.contains(id)),
            ),
            SolveOp::Place(p) => (
                true,
                matches!(target, Target::Symbol(s) | Target::Child { symbol: s, .. } if *s == p.place.symbol),
            ),
            _ => (false, false),
        };
        names_one |= names;
        hit
    });
    if names_one {
        return by_solve;
    }
    if let Some(Check::Command(id)) = &step.expect {
        return runs(target, id);
    }
    let typed = typed.to_lowercase();
    // A typed command carries its argument (`option cooling fan on`).
    matches!(target, Target::Run { .. } | Target::MacroRun { .. })
        || row.label.to_lowercase().contains(&typed)
        || row.detail.to_lowercase().contains(&typed)
}

fn runs(target: &Target, id: &str) -> bool {
    matches!(target, Target::Command(c) | Target::Run { command: c, .. } if *c == id)
}

#[test]
fn the_search_instructions_are_read_from_the_step_text() {
    let one = |line: &str| {
        let found = typed_in(line);
        found
            .first()
            .map(|t| (t.text.clone(), t.enter, t.choose.clone()))
    };
    assert_eq!(
        one("Press {key:view.command_palette}, type **page 4** and press Enter."),
        Some(("page 4".into(), true, None))
    );
    assert_eq!(
        one("Druk op {key:view.command_palette}, typ io list en druk op Enter."),
        Some(("io list".into(), true, None))
    );
    assert_eq!(
        one(
            "Press {key:view.command_palette} and type **add-ons**. Pick {ui:cmd.addons.manage} and press Enter."
        ),
        Some(("add-ons".into(), true, Some("addons.manage".into())))
    );
    assert_eq!(
        one("Press {key:view.command_palette}, type cogs and choose {ui:cmd.sim.cogs}."),
        Some(("cogs".into(), false, Some("sim.cogs".into())))
    );
    assert_eq!(
        one("Tap {key:tool.place}, type **lamp** and pick the green lamp."),
        None
    );
}
