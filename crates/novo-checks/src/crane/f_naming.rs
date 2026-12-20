//! Group F: naming.

use std::collections::{BTreeMap, BTreeSet};

use super::{Context, DeviceClass, Model, Sink, TagSlot};

pub(super) fn check(model: &Model, ctx: &Context<'_>, sink: &mut Sink<'_>) {
    if model.tagged.is_empty() && model.plug_numbers.is_empty() {
        return;
    }
    naming_rule(model, ctx, sink);
    same_tag(model, sink);
    displayed(model, sink);
    plugs(model, sink);
}

/// F01: device names follow the naming rule of the active profile. Slots go to the rule in model
/// order, so a device placed above another in one column comes first.
fn naming_rule(model: &Model, ctx: &Context<'_>, sink: &mut Sink<'_>) {
    let Some(rule) = ctx.rule else { return };
    let devices: Vec<&super::Tagged> = model
        .tagged
        .iter()
        .filter(|d| d.class == DeviceClass::Device)
        .collect();
    let slots: Vec<TagSlot> = devices
        .iter()
        .map(|d| TagSlot {
            letters: d.letters.clone(),
            page: d.page,
            column: d.column,
        })
        .collect();
    for (d, expected) in devices.iter().zip(rule.expected_tags(&slots)) {
        match expected {
            Some(e) if e.trim_start_matches('-') == d.short_tag() => {}
            Some(e) => sink.add(
                "F01",
                &d.tag,
                format!(
                    "name should be {e} (letters {}, page {}, column {})",
                    d.letters, d.page, d.column
                ),
            ),
            None => sink.add(
                "F01",
                &d.tag,
                format!(
                    "no name possible for letters `{}` in column {}",
                    d.letters, d.column
                ),
            ),
        }
    }
}

/// F02 one tag, one type and one article; F03 a short tag under two codes.
fn same_tag(model: &Model, sink: &mut Sink<'_>) {
    let mut by_tag: BTreeMap<&str, Vec<&super::Tagged>> = BTreeMap::new();
    for d in &model.tagged {
        by_tag.entry(d.tag.as_str()).or_default().push(d);
    }
    for (tag, list) in &by_tag {
        let types: BTreeSet<&str> = list
            .iter()
            .map(|d| d.type_text.as_str())
            .filter(|t| !t.is_empty())
            .collect();
        let articles: BTreeSet<&str> = list.iter().filter_map(|d| d.article.as_deref()).collect();
        if types.len() > 1 {
            sink.add(
                "F02",
                *tag,
                format!(
                    "one tag with {} different types: {}",
                    types.len(),
                    join(&types)
                ),
            );
        }
        if articles.len() > 1 {
            sink.add(
                "F02",
                *tag,
                format!(
                    "one tag with {} different articles: {}",
                    articles.len(),
                    join(&articles)
                ),
            );
        }
    }
    let mut by_short: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for d in model
        .tagged
        .iter()
        .filter(|d| d.class == DeviceClass::Device)
    {
        by_short
            .entry(d.short_tag())
            .or_default()
            .insert(d.function_code.as_str());
    }
    for (short, codes) in by_short.into_iter().filter(|(_, c)| c.len() > 1) {
        sink.add(
            "F03",
            short,
            format!(
                "short tag used under {} codes: {}",
                codes.len(),
                join(&codes)
            ),
        );
    }
}

fn join(set: &BTreeSet<&str>) -> String {
    set.iter().copied().collect::<Vec<_>>().join(", ")
}

/// F04: the displayed tag letters equal the real tag.
fn displayed(model: &Model, sink: &mut Sink<'_>) {
    for d in model
        .tagged
        .iter()
        .filter(|d| d.class == DeviceClass::Device)
    {
        if let Some(shown) = &d.displayed_tag
            && shown.trim_start_matches('-') != d.short_tag()
        {
            sink.add(
                "F04",
                &d.tag,
                format!("symbol shows `{shown}`, the device is {}", d.tag),
            );
        }
    }
}

/// F05: both halves of a plug connection keep one number.
fn plugs(model: &Model, sink: &mut Sink<'_>) {
    for p in &model.plug_numbers {
        if p.plug != p.socket {
            sink.add(
                "F05",
                &p.connection,
                format!("plug half is {}, socket half is {}", p.plug, p.socket),
            );
        }
    }
}

/// F06 and H02: cable numbers and strips follow the standard.
pub(super) fn standard_names(model: &Model, ctx: &Context<'_>, sink: &mut Sink<'_>) {
    let Some(rule) = ctx.rule else { return };
    for c in &model.cable_names {
        if !rule.cable_ok(c) {
            sink.add("H02", c, "cable number does not follow the standard");
        }
    }
    for s in &model.strip_names {
        if !rule.strip_ok(s) {
            sink.add("H02", s, "terminal strip name does not follow the standard");
        }
    }
}
