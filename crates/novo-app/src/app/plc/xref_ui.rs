//! The "Cross-reference" section of the PLC program window: every variable of the program with
//! the lines that read and write it, and, for an I/O variable, the channel it is on in the drawing
//! (card, pin, signal, page). Channels the program never names are listed after. The program side
//! is `novo_sim::program::check::references`, the drawing side the I/O rows of `novo_plc`.

use eframe::egui;
use novo_core::{AnyId, Project, SymbolId};
use novo_plc::{Functions, PlcIndex};
use novo_sim::program::check::references;
use novo_sim::program::{Address, Program};
use novo_theme::widgets;

struct Drawn {
    card: String,
    pin: String,
    signal: String,
    page: String,
    symbol: Option<SymbolId>,
}

struct Row {
    name: String,
    address: Option<String>,
    reads: String,
    writes: String,
    drawn: Option<Drawn>,
}

struct Free {
    address: String,
    card: String,
    pin: String,
    signal: String,
    page: String,
    symbol: Option<SymbolId>,
}

/// What the section remembers: the rows for the project revision and program text they were built
/// from.
#[derive(Default)]
pub(super) struct XrefUi {
    key: Option<(u64, String)>,
    rows: Vec<Row>,
    free: Vec<Free>,
    error: Option<String>,
}

fn lines(v: &[u32]) -> String {
    if v.is_empty() {
        "-".to_owned()
    } else {
        v.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")
    }
}

impl XrefUi {
    /// For tests: name, address, reads text, whether a drawn channel was found.
    #[cfg(test)]
    pub(super) fn rows(&self) -> Vec<(String, Option<String>, String, bool)> {
        self.rows
            .iter()
            .map(|r| {
                (
                    r.name.clone(),
                    r.address.clone(),
                    r.reads.clone(),
                    r.drawn.is_some(),
                )
            })
            .collect()
    }

    #[cfg(test)]
    pub(super) fn free_count(&self) -> usize {
        self.free.len()
    }

    pub(super) fn refresh(&mut self, project: &Project, functions: &dyn Functions, text: &str) {
        let key = (project.revision(), text.to_owned());
        if self.key.as_ref() == Some(&key) {
            return;
        }
        self.key = Some(key);
        self.rows.clear();
        self.free.clear();
        self.error = None;
        let program = match Program::parse(text) {
            Ok(p) => p,
            Err(e) => {
                self.error = Some(format!("Program not read: {e}"));
                return;
            }
        };
        let index = PlcIndex::build(project, functions);
        let io: Vec<_> = index
            .io_rows(project)
            .into_iter()
            .filter(|r| !r.spare)
            .map(|r| {
                let a = r.address.as_deref().and_then(Address::parse);
                (a, r)
            })
            .collect();
        let mut seen: Vec<Address> = Vec::new();
        for v in references(&program) {
            let drawn = v.address.and_then(|a| {
                seen.push(a);
                io.iter().find(|(x, _)| *x == Some(a)).map(|(_, r)| Drawn {
                    card: r.card_tag.clone(),
                    pin: r.pin.clone(),
                    signal: r.signal.clone(),
                    page: r.drawn_at.as_ref().map(|d| d.0.clone()).unwrap_or_default(),
                    symbol: match r.drawn_at {
                        Some((_, AnyId::Symbol(s))) => Some(s),
                        _ => None,
                    },
                })
            });
            self.rows.push(Row {
                name: v.name,
                address: v.address.map(|a| a.to_string()),
                reads: lines(&v.reads),
                writes: lines(&v.writes),
                drawn,
            });
        }
        for a in &program.addresses {
            seen.push(*a);
        }
        for (a, r) in &io {
            if a.is_some_and(|a| seen.contains(&a)) {
                continue;
            }
            self.free.push(Free {
                address: r.address.clone().unwrap_or_default(),
                card: r.card_tag.clone(),
                pin: r.pin.clone(),
                signal: r.signal.clone(),
                page: r.drawn_at.as_ref().map(|d| d.0.clone()).unwrap_or_default(),
                symbol: match r.drawn_at {
                    Some((_, AnyId::Symbol(s))) => Some(s),
                    _ => None,
                },
            });
        }
    }
}

/// Draws the section; returns the channel symbol the user asked to see on the drawing.
pub(super) fn section(ui: &mut egui::Ui, st: &XrefUi) -> Option<SymbolId> {
    let mut jump = None;
    let summary = if st.error.is_some() {
        String::new()
    } else {
        format!(
            "{} variable(s), {} unused channel(s)",
            st.rows.len(),
            st.free.len()
        )
    };
    widgets::collapsing_section(ui, "plc_xref", "Cross-reference", &summary, false, |ui| {
        ui.weak(
            "Every variable with the lines that read and write it, and the channel it is wired to in the drawing. Show opens the channel on its page.",
        );
        if let Some(e) = &st.error {
            ui.colored_label(crate::theme::ui_palette().error, e);
            return;
        }
        for r in &st.rows {
            ui.horizontal_wrapped(|ui| {
                ui.strong(&r.name);
                ui.label(r.address.as_deref().unwrap_or("no address"));
                ui.weak(format!("read {}  written {}", r.reads, r.writes));
                match &r.drawn {
                    Some(d) => {
                        ui.label(format!(
                            "on {}:{}  {}  (page {})",
                            d.card, d.pin, d.signal, d.page
                        ));
                        if let Some(s) = d.symbol
                            && ui.small_button("Show").clicked()
                        {
                            jump = Some(s);
                        }
                    }
                    None => {
                        ui.weak(if r.address.is_some() {
                            "no channel with this address in the drawing"
                        } else {
                            "program only"
                        });
                    }
                }
            });
        }
        if !st.free.is_empty() {
            ui.add_space(4.0);
            ui.strong("Channels the program never names");
            for f in &st.free {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "{}  {}:{}  {}  (page {})",
                        f.address, f.card, f.pin, f.signal, f.page
                    ));
                    if let Some(s) = f.symbol
                        && ui.small_button("Show").clicked()
                    {
                        jump = Some(s);
                    }
                });
            }
        }
    });
    jump
}
