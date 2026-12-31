//! Terminal strips and the names of terminals and interruption points.

use super::*;

pub(super) fn strip_exists(project: &Project, strip: DeviceId) -> bool {
    project
        .device(strip)
        .is_some_and(|d| d.kind == DeviceKind::TerminalStrip)
}

/// Terminals this close (mm between symbol origins) and in line belong to
/// one strip run, the same gap the canvas uses to name a strip once.
pub const STRIP_ADJACENT: f64 = 20.0;

/// How far off the line two terminals may sit and still be in line.
const IN_LINE: f64 = 2.0;

/// The strip of the terminal drawn next to `at` on the page: the nearest
/// terminal symbol within [`STRIP_ADJACENT`] along a row or a column.
/// `None` when the spot is not next to any strip.
pub fn adjacent_strip(project: &Project, page: PageId, at: Point) -> Option<DeviceId> {
    project
        .page_contents(page)
        .symbols
        .iter()
        .filter_map(|&s| project.symbol(s))
        .filter_map(|s| match &s.role {
            SymbolRole::Terminal { terminals } => {
                let strip = project.terminal(*terminals.first()?)?.strip;
                let o = s.placement.origin;
                let (dx, dy) = ((o.x - at.x).abs(), (o.y - at.y).abs());
                let near = (dy <= IN_LINE && dx <= STRIP_ADJACENT)
                    || (dx <= IN_LINE && dy <= STRIP_ADJACENT);
                near.then_some((dx + dy, strip))
            }
            _ => None,
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, strip)| strip)
}

/// The strip a placed terminal symbol belongs to.
pub fn strip_of_symbol(project: &Project, symbol: SymbolId) -> Option<DeviceId> {
    match &project.symbol(symbol)?.role {
        SymbolRole::Terminal { terminals } => Some(project.terminal(*terminals.first()?)?.strip),
        _ => None,
    }
}

/// The strip a terminal placed at `at` joins: the one it is drawn next to
/// (a terminal directly left of a strip joins it too, and the strip's name
/// moves to it as the new leftmost). Anywhere else it starts a new strip
/// with the next free `-X` number in the page's structure.
pub(super) fn strip_for(tx: &mut Tx<'_>, page: PageId, at: Point) -> Result<DeviceId> {
    if let Some(strip) = adjacent_strip(tx.project(), page, at) {
        return Ok(strip);
    }
    let structure = page_structure(tx.project(), page);
    let mut tag = structure.clone();
    tag.product.push("X1".into());
    let n = tx.project().next_tag_number(&structure, "X");
    tx.add_terminal_strip(tag.with_number(n))
}

/// Whether a terminal drawn at `at` comes before every numbered terminal of
/// `strip` already drawn on the page, along the way the strip runs.
pub(super) fn drawn_before_the_strip(
    project: &Project,
    page: PageId,
    strip: DeviceId,
    at: Point,
) -> bool {
    let existing: Vec<Point> = project
        .page_contents(page)
        .symbols
        .into_iter()
        .filter_map(|s| project.symbol(s))
        .filter(|s| match &s.role {
            SymbolRole::Terminal { terminals } => terminals
                .first()
                .and_then(|t| project.terminal(*t))
                .is_some_and(|t| {
                    t.strip == strip
                        && !t.name.is_empty()
                        && t.name.bytes().all(|b| b.is_ascii_digit())
                }),
            _ => false,
        })
        .map(|s| s.placement.origin)
        .collect();
    if existing.is_empty() {
        return false;
    }
    let spread = |f: fn(&Point) -> f64| {
        let all = existing.iter().chain(std::iter::once(&at)).map(f);
        let (lo, hi) = all.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        hi - lo
    };
    let down = spread(|p| p.y) >= spread(|p| p.x);
    let key = |p: &Point| if down { p.y } else { p.x };
    existing.iter().all(|p| key(&at) < key(p) - EPS)
}

/// Next terminal name on a strip: `PE` / `N` for those kinds (then `PE2`),
/// otherwise one more than the highest number.
pub fn next_terminal_name(project: &Project, strip: DeviceId, kind: TerminalKind) -> String {
    let names: BTreeSet<String> = project
        .terminals_of_strip(strip)
        .iter()
        .map(|t| t.name.clone())
        .collect();
    let base = match kind {
        TerminalKind::ProtectiveEarth => Some("PE"),
        TerminalKind::Neutral => Some("N"),
        _ => None,
    };
    if let Some(base) = base {
        if !names.contains(base) {
            return base.into();
        }
        return (2..)
            .map(|n| format!("{base}{n}"))
            .find(|n| !names.contains(n))
            .expect("some name is free");
    }
    let max = names.iter().filter_map(|n| n.parse::<u32>().ok()).max();
    (max.unwrap_or(0) + 1).to_string()
}

/// The first `IPn` no interruption point has yet.
pub fn free_interruption_name(project: &Project) -> String {
    next_interruption_name(project)
}

pub(super) fn next_interruption_name(project: &Project) -> String {
    let used: BTreeSet<&str> = project
        .symbols()
        .filter_map(|s| match &s.role {
            SymbolRole::Interruption { name } => Some(name.as_str()),
            _ => None,
        })
        .collect();
    (1..)
        .map(|n| format!("IP{n}"))
        .find(|n| !used.contains(n.as_str()))
        .expect("some name is free")
}
