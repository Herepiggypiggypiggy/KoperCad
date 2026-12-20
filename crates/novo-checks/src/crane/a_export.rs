//! Group A: file and integrity (exchange-file export only).

use std::collections::BTreeMap;

use super::{ExportFile, Model, ObjectKind, Sink};

pub(super) fn check(model: &Model, sink: &mut Sink<'_>) {
    let Some(file) = &model.export else { return };
    ids(file, sink);
    texts(file, sink);
    symbols(file, sink);
    pages(file, sink);
    project_data(file, sink);
    placement(file, sink);
    file_name(file, sink);
}

fn kind_word(k: ObjectKind) -> &'static str {
    match k {
        ObjectKind::Device => "device",
        ObjectKind::Core => "core",
        ObjectKind::Junction => "junction",
        ObjectKind::InterruptionPoint => "interruption point",
        ObjectKind::Symbol => "symbol",
        ObjectKind::Other => "object",
    }
}

/// A01: devices, cores, junctions and interruption points share one id space.
fn ids(file: &ExportFile, sink: &mut Sink<'_>) {
    let mut seen: BTreeMap<u64, Vec<ObjectKind>> = BTreeMap::new();
    for o in &file.objects {
        seen.entry(o.id).or_default().push(o.kind);
    }
    for (id, kinds) in seen.into_iter().filter(|(_, k)| k.len() > 1) {
        let words: Vec<&str> = kinds.iter().map(|k| kind_word(*k)).collect();
        sink.add(
            "A01",
            format!("id {id}"),
            format!(
                "used {} times ({}); a duplicate id stops the import silently",
                kinds.len(),
                words.join(", ")
            ),
        );
    }
}

/// A02 empty language-tagged text, A04 semicolon in a text.
fn texts(file: &ExportFile, sink: &mut Sink<'_>) {
    for t in &file.texts {
        if !t.lang.is_empty() && t.text.trim().is_empty() {
            sink.add(
                "A02",
                format!("id {} [{}]", t.owner, t.lang),
                "empty language-tagged text; write a dash instead",
            );
        }
        if t.text.contains(';') {
            sink.add(
                "A04",
                format!("id {}", t.owner),
                format!(
                    "text `{}` contains a semicolon; the target program truncates it",
                    t.text
                ),
            );
        }
    }
}

/// A03: every symbol is in the target library.
fn symbols(file: &ExportFile, sink: &mut Sink<'_>) {
    let Some(library) = &file.library_symbols else {
        return;
    };
    for o in &file.objects {
        if let Some(name) = &o.symbol
            && !library.contains(name)
        {
            sink.add(
                "A03",
                format!("id {}", o.id),
                format!("symbol `{name}` is not in the target library"),
            );
        }
    }
}

/// A05 page numbers, A08 titles.
fn pages(file: &ExportFile, sink: &mut Sink<'_>) {
    let mut numbers: Vec<u32> = file.pages.iter().map(|p| p.number).collect();
    numbers.sort_unstable();
    let mut previous: Option<u32> = None;
    for &n in &numbers {
        match previous {
            Some(p) if p == n => sink.add(
                "A05",
                format!("page {n}"),
                "page number used more than once",
            ),
            Some(p) if n > p + 1 => {
                sink.add(
                    "A05",
                    format!("page {n}"),
                    format!("pages {} to {} are missing", p + 1, n - 1),
                );
            }
            _ => {}
        }
        previous = Some(n);
    }
    for p in &file.pages {
        if p.title.trim().is_empty() {
            sink.add("A08", format!("page {}", p.number), "page has no title");
        }
    }
}

/// A06 project data, A07 revision line.
fn project_data(file: &ExportFile, sink: &mut Sink<'_>) {
    let markers = &sink.settings.a.placeholder_markers;
    let mut found = Vec::new();
    for f in &file.project_fields {
        let lower = f.value.to_lowercase();
        if f.value.trim().is_empty() {
            found.push((f.name.clone(), "is empty".to_owned()));
        } else if let Some(m) = markers.iter().find(|m| lower.contains(m.as_str())) {
            found.push((
                f.name.clone(),
                format!("looks like a placeholder (`{}` in `{}`)", m, f.value),
            ));
        }
    }
    for (name, why) in found {
        sink.add("A06", name, format!("project data field {why}"));
    }
    if file.revision_line.trim().is_empty() {
        sink.add("A07", "revision line", "revision line is empty");
    }
}

/// A09 objects on the page, A10 two symbols on one spot.
fn placement(file: &ExportFile, sink: &mut Sink<'_>) {
    let sizes: BTreeMap<u32, (i64, i64)> = file
        .pages
        .iter()
        .filter_map(|p| p.size.map(|s| (p.number, s)))
        .collect();
    let mut spots: BTreeMap<(u32, i64, i64), Vec<u64>> = BTreeMap::new();
    for o in &file.objects {
        let needs_page = !matches!(o.kind, ObjectKind::Other | ObjectKind::Core);
        match (o.page, o.at) {
            (None, _) if needs_page => {
                sink.add(
                    "A09",
                    format!("id {}", o.id),
                    format!("{} is not on a page", kind_word(o.kind)),
                );
            }
            (Some(page), Some((x, y))) => {
                if let Some(&(w, h)) = sizes.get(&page)
                    && (x < 0 || y < 0 || x > w || y > h)
                {
                    sink.add(
                        "A09",
                        format!("id {}", o.id),
                        format!("{} lies outside page {page}", kind_word(o.kind)),
                    );
                }
                if o.kind == ObjectKind::Symbol || o.kind == ObjectKind::Device {
                    spots.entry((page, x, y)).or_default().push(o.id);
                }
            }
            _ => {}
        }
    }
    for ((page, x, y), ids) in spots.into_iter().filter(|(_, v)| v.len() > 1) {
        let list: Vec<String> = ids.iter().map(u64::to_string).collect();
        sink.add(
            "A10",
            format!("page {page}"),
            format!(
                "symbols {} sit on one spot ({:.2}, {:.2} mm)",
                list.join(", "),
                x as f64 / 100.0,
                y as f64 / 100.0
            ),
        );
    }
}

/// A11: a file name ending in a dot loses it.
fn file_name(file: &ExportFile, sink: &mut Sink<'_>) {
    let n = &file.file_name;
    if n.ends_with('.') || n.ends_with(' ') {
        sink.add(
            "A11",
            n.clone(),
            "file name ends in a dot or a space; the target system drops it",
        );
    }
}
