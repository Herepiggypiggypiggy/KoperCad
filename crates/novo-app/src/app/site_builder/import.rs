//! Builds a site from a machine list: one line per machine, `name, type, area, tag`, as it comes
//! out of a spreadsheet or an equipment list.

use eframe::egui;
use novo_site::model::{AreaKind, Rect, Site};
use novo_site::report::autowire::{apply, suggestions};

use super::SiteBuilder;
use super::logic::{self, Entry};

/// What the text box starts with.
pub(super) const EXAMPLE: &str = "name, type, area\n\
Main board, distribution board, Control room\n\
Line PLC, PLC, Control room\n\
Line E-stop, E-stop chain, Control room\n\
Feed pump, pump, Process hall\n\
Buffer tank, tank, Process hall\n\
Out-feed belt, belt, Packing\n";

/// The widest an area made by the import gets before a new row of machines starts.
const ROW_MM: f64 = 12_000.0;
const GAP_MM: f64 = 1000.0;
/// Room above the first row for the area's name.
const HEAD_MM: f64 = 1200.0;

#[derive(Debug, Default, PartialEq)]
pub(super) struct Imported {
    pub added: usize,
    /// One sentence per line that could not be used.
    pub problems: Vec<String>,
}

struct Row<'a> {
    name: String,
    entry: &'a Entry,
    area: String,
    tag: Option<String>,
}

fn plain(s: &str) -> String {
    let s = s.trim().to_lowercase();
    s.strip_prefix("generic ").unwrap_or(&s).replace('-', " ")
}

fn find<'a>(palette: &'a [Entry], kind: &str) -> Option<&'a Entry> {
    let want = plain(kind);
    palette.iter().find(|e| {
        let id = &e.snapshot.module_id;
        plain(&e.name) == want
            || id.eq_ignore_ascii_case(kind.trim())
            || id
                .rsplit('.')
                .next()
                .is_some_and(|last| plain(last) == want)
    })
}

/// Splits a line on commas, semicolons or tabs, whichever it uses.
fn fields(line: &str) -> Vec<&str> {
    let sep = if line.contains('\t') {
        '\t'
    } else if line.contains(';') {
        ';'
    } else {
        ','
    };
    line.split(sep)
        .map(|f| f.trim().trim_matches('"'))
        .collect()
}

fn parse<'a>(text: &str, palette: &'a [Entry], problems: &mut Vec<String>) -> Vec<Row<'a>> {
    let mut rows = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let f = fields(line);
        let name = f.first().copied().unwrap_or("");
        let kind = f.get(1).copied().unwrap_or("");
        if n == 0 && plain(name) == "name" && plain(kind) == "type" {
            continue;
        }
        if name.is_empty() || kind.is_empty() {
            problems.push(format!("Line {}: a name and a type are needed.", n + 1));
            continue;
        }
        let Some(entry) = find(palette, kind) else {
            problems.push(format!(
                "Line {}: no machine type \"{kind}\" in the palette.",
                n + 1
            ));
            continue;
        };
        rows.push(Row {
            name: name.to_string(),
            entry,
            area: f.get(2).copied().unwrap_or("").to_string(),
            tag: f.get(3).filter(|t| !t.is_empty()).map(|t| t.to_string()),
        });
    }
    rows
}

/// A short unused area code from the area's name.
fn code_for(site: &Site, name: &str) -> String {
    let words: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .collect::<String>()
        .to_uppercase();
    let base = if words.chars().count() >= 2 {
        words.chars().take(3).collect()
    } else {
        name.chars()
            .filter(|c| c.is_alphanumeric())
            .take(2)
            .collect::<String>()
            .to_uppercase()
    };
    let base = if base.is_empty() { "A".into() } else { base };
    let used = |c: &str| site.areas.values().any(|a| a.code == c);
    let mut code = base.clone();
    let mut n = 2;
    while used(&code) {
        code = format!("{base}{n}");
        n += 1;
    }
    code
}

/// Adds the machines of the list. Each area in the list that the site does not have yet is made
/// to the right of what is there, sized for its machines.
pub(super) fn import(site: &mut Site, palette: &[Entry], text: &str) -> Imported {
    let mut out = Imported::default();
    let rows = parse(text, palette, &mut out.problems);
    let mut areas: Vec<String> = Vec::new();
    for r in &rows {
        if !areas.contains(&r.area) {
            areas.push(r.area.clone());
        }
    }
    let mut left = site
        .areas
        .values()
        .filter_map(|a| a.outline)
        .chain(site.instances.values().map(|i| i.footprint()))
        .map(|r| r.x + r.w + GAP_MM)
        .fold(0.0, f64::max);
    for area in areas {
        // Lay the machines out in rows first, so the area can be sized to hold them.
        let mut spots = Vec::new();
        let (mut x, mut y, mut row_height, mut width) = (GAP_MM, HEAD_MM, 0.0f64, 0.0f64);
        for r in rows.iter().filter(|r| r.area == area) {
            let (w, d) = (r.entry.snapshot.width_mm, r.entry.snapshot.depth_mm);
            if x > GAP_MM && x + w > ROW_MM {
                x = GAP_MM;
                y += row_height + 2.0 * GAP_MM;
                row_height = 0.0;
            }
            spots.push((r, x + w / 2.0, y + d / 2.0));
            x += w + GAP_MM;
            row_height = row_height.max(d);
            width = width.max(x);
        }
        let height = y + row_height + GAP_MM;
        let existing = site
            .areas
            .values()
            .find(|a| a.name.eq_ignore_ascii_case(&area))
            .and_then(|a| a.outline);
        let origin = if area.is_empty() || existing.is_some() {
            (left, 0.0)
        } else {
            let code = code_for(site, &area);
            let outline = Rect::new(left, 0.0, width, height);
            if let Err(e) = site.add_area(&area, &code, AreaKind::Other, None, Some(outline)) {
                out.problems.push(e.to_string());
            }
            (left, 0.0)
        };
        for (r, cx, cy) in spots {
            let id = match logic::place(site, r.entry, origin.0 + cx, origin.1 + cy, 100.0) {
                Ok(id) => id,
                Err(e) => {
                    out.problems.push(format!("{}: {e}", r.name));
                    continue;
                }
            };
            out.added += 1;
            if let Some(tag) = &r.tag {
                let tag = format!("-{}", tag.trim_start_matches('-'));
                let taken = site
                    .instances
                    .values()
                    .any(|i| i.id != id && i.tag_prefix == tag);
                if taken {
                    out.problems
                        .push(format!("{}: the tag {tag} is already used.", r.name));
                } else if let Ok(i) = site.instance_mut(id) {
                    i.tag_prefix = tag;
                }
            }
            let has_board = site.instances.values().any(|i| i.fed_by_mains);
            if let Ok(i) = site.instance_mut(id) {
                i.name.clone_from(&r.name);
                let module = i.snapshot.module_id.clone();
                i.needs_estop = !matches!(
                    module.as_str(),
                    "core.board"
                        | "core.plc"
                        | "core.e-stop"
                        | "core.tank"
                        | "core.hmi"
                        | "core.remote-io"
                );
                i.fed_by_mains = module == "core.board" && !has_board;
            }
        }
        left += width + GAP_MM;
    }
    out
}

/// The machines of the site as a list the import reads back.
pub(super) fn export(site: &Site) -> String {
    let mut out = String::from("name, type, area, tag\n");
    for i in site.instances.values() {
        let area = i
            .area
            .and_then(|a| site.areas.get(&a))
            .map_or("", |a| a.name.as_str());
        out.push_str(&format!(
            "{}; {}; {}; {}\n",
            i.name,
            i.snapshot.module_id,
            area,
            i.tag_prefix.trim_start_matches('-')
        ));
    }
    // One separator throughout: the header matches the rows.
    out.replacen(", ", "; ", 3)
}

/// The open import window.
#[derive(Debug, Clone)]
pub(in crate::app) struct ImportBox {
    pub text: String,
    pub wire: bool,
    pub result: Option<String>,
    pub problems: Vec<String>,
}

impl Default for ImportBox {
    fn default() -> Self {
        Self {
            text: EXAMPLE.into(),
            wire: true,
            result: None,
            problems: Vec::new(),
        }
    }
}

/// Draws the window's content.
pub(super) fn show(ui: &mut egui::Ui, win: &mut SiteBuilder, form: &mut ImportBox) {
    let p = crate::theme::ui_palette();
    ui.label(
        egui::RichText::new(
            "One machine per line: name, type, area, tag. Commas, semicolons or tabs, so a paste from a spreadsheet works.",
        )
        .color(p.text_secondary),
    );
    egui::ScrollArea::vertical()
        .max_height(260.0)
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut form.text)
                    .desired_rows(12)
                    .desired_width(f32::INFINITY)
                    .code_editor(),
            );
        });
    ui.checkbox(
        &mut form.wire,
        "Wire supplies, commands, bus and emergency stop",
    );
    ui.horizontal(|ui| {
        if ui.button("Add these machines").clicked() {
            let done = import(&mut win.site, &win.palette, &form.text);
            let mut wired = 0;
            if form.wire && done.added > 0 {
                for fix in suggestions(&win.site, &win.ratings) {
                    if apply(&mut win.site, &fix.change).is_ok() {
                        wired += 1;
                    }
                }
            }
            form.result = Some(format!(
                "Added {} machines and made {wired} connections.",
                done.added
            ));
            form.problems = done.problems;
            if done.added > 0 {
                win.changed();
                win.fitted = false;
            }
        }
        if !win.site.instances.is_empty() && ui.button("Show the site's list").clicked() {
            form.text = export(&win.site);
        }
    });
    if let Some(r) = &form.result {
        ui.label(egui::RichText::new(r).strong());
    }
    for problem in &form.problems {
        ui.colored_label(p.warning, problem);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_list_makes_a_wired_site_and_reads_back() {
        let palette = logic::palette(None).0;
        let ratings = logic::ratings(None);
        let mut site = Site::new("Import");
        let done = import(&mut site, &palette, EXAMPLE);
        assert_eq!(done.problems, Vec::<String>::new());
        assert_eq!(done.added, 6);
        assert_eq!(site.areas.len(), 3);
        assert!(
            site.instances.values().all(|i| i.area.is_some()),
            "every machine stands in its area"
        );
        for fix in suggestions(&site, &ratings) {
            apply(&mut site, &fix.change).expect(&fix.title);
        }
        assert!(!site.links.is_empty());
        let mut again = Site::new("Again");
        let done = import(&mut again, &palette, &export(&site));
        assert_eq!((done.added, done.problems), (6, Vec::new()));
    }

    #[test]
    fn bad_lines_are_named_and_the_rest_is_added() {
        let palette = logic::palette(None).0;
        let mut site = Site::new("Import");
        let done = import(
            &mut site,
            &palette,
            "P1\tpump\tHall\tM7\nP2; warp core\nonly a name\nP3, pump, Hall, M7\n",
        );
        assert_eq!(done.added, 2);
        assert_eq!(done.problems.len(), 3, "{:?}", done.problems);
        assert!(site.instances.values().any(|i| i.tag_prefix == "-M7"));
    }
}
