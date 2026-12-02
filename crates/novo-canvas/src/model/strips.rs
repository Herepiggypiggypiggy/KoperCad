//! Terminal strips: bridge bars and strip heads.

use super::*;

/// Terminals of one strip further apart than this (mm, between symbol
/// origins) start a new run, which names its strip again.
pub(super) const STRIP_RUN_GAP: f64 = 20.0;

/// Along one line of terminals a bridge may skip terminals up to this far
/// (mm) and still be one bar.
const STRIP_SKIP_SPAN: f64 = 48.0;

/// Height of a connected terminal's bridge bar in its symbol, in mm
/// (`terminal_bridged.toml`: the dot sits on the upper lead at this height).
const BRIDGE_BAR_Y: f64 = 1.4;

/// One heavy bar per run of connected terminals on a page, from the first
/// lead to the last, never past them: the connected terminals of a jumper
/// group on one strip that are chained by neighbours at most
/// [`STRIP_RUN_GAP`] apart. A lone terminal gets none.
pub(super) fn bridge_bars(project: &Project, page: PageId) -> Vec<(Vec2, Vec2)> {
    let mut groups: HashMap<(novo_core::DeviceId, u32), Vec<Point>> = HashMap::new();
    for id in project.page_contents(page).symbols {
        let Some(sym) = project.symbol(id) else {
            continue;
        };
        let SymbolRole::Terminal { terminals } = &sym.role else {
            continue;
        };
        // Any terminal symbol of a jumper group carries the bar, not only the
        // feed-through one that has a dot variant: a strip styled with the
        // disconnect, fused, PE or N symbol keeps its bridge.
        let [t] = terminals.as_slice() else {
            continue;
        };
        if let Some((strip, group)) = project
            .terminal(*t)
            .and_then(|t| t.jumper.map(|j| (t.strip, j)))
        {
            groups
                .entry((strip, group))
                .or_default()
                .push(sym.placement.apply(Point::new(0.0, BRIDGE_BAR_Y)));
        }
    }
    let mut bars = Vec::new();
    for (_, mut leads) in groups {
        leads.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
        let mut start = 0;
        for i in 1..=leads.len() {
            let broken = i == leads.len() || {
                let (dx, dy) = (leads[i].x - leads[i - 1].x, leads[i].y - leads[i - 1].y);
                let gap = dx.hypot(dy);
                // Terminals on one line may skip a few between them (a jumper
                // across terminal 6): the bar still spans the gap.
                let aligned = dx.abs() < 0.5 || dy.abs() < 0.5;
                gap > if aligned {
                    STRIP_SKIP_SPAN
                } else {
                    STRIP_RUN_GAP
                }
            };
            if broken {
                if i - start >= 2 {
                    bars.push((vec(leads[start]), vec(leads[i - 1])));
                }
                start = i;
            }
        }
    }
    bars.sort_by(|a, b| a.0.x.total_cmp(&b.0.x).then(a.0.y.total_cmp(&b.0.y)));
    bars
}

/// The symbols that name their strip on `page`: the first terminal (left
/// most, then top most) of each run of adjacent terminals of one strip, as
/// IEC 61082 drawings name `-X1` once beside a group of its terminals.
/// Maps each to the strip's tag.
pub(super) fn strip_heads(project: &Project, page: PageId) -> HashMap<SymbolId, String> {
    let mut by_strip: HashMap<novo_core::DeviceId, Vec<(Point, SymbolId)>> = HashMap::new();
    for id in project.page_contents(page).symbols {
        let Some(sym) = project.symbol(id) else {
            continue;
        };
        let SymbolRole::Terminal { terminals } = &sym.role else {
            continue;
        };
        if let Some(t) = terminals.first().and_then(|t| project.terminal(*t)) {
            by_strip
                .entry(t.strip)
                .or_default()
                .push((sym.placement.origin, id));
        }
    }
    let mut heads = HashMap::new();
    for (strip, mut syms) in by_strip {
        let Some(tag) = project
            .device(strip)
            .map(|d| drawn_tag(project, page, &d.tag))
        else {
            continue;
        };
        if tag.is_empty() {
            continue;
        }
        syms.sort_by(|a, b| {
            a.0.x
                .total_cmp(&b.0.x)
                .then(a.0.y.total_cmp(&b.0.y))
                .then(a.1.cmp(&b.1))
        });
        // Runs are the groups of terminals chained by neighbours at most
        // STRIP_RUN_GAP apart, whatever their order (two rows side by side
        // stay two runs); each run is named at its first terminal in the
        // sort order (leftmost, then topmost).
        let near = |a: Point, b: Point| (a.x - b.x).hypot(a.y - b.y) <= STRIP_RUN_GAP;
        let mut run: Vec<usize> = (0..syms.len()).collect();
        fn root(run: &mut [usize], mut i: usize) -> usize {
            while run[i] != i {
                run[i] = run[run[i]];
                i = run[i];
            }
            i
        }
        // Neighbours come from a grid of STRIP_RUN_GAP cells, so a long
        // column of terminals costs a few comparisons each, not all pairs.
        let cell = |p: Point| {
            (
                (p.x / STRIP_RUN_GAP).floor() as i64,
                (p.y / STRIP_RUN_GAP).floor() as i64,
            )
        };
        let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (i, (p, _)) in syms.iter().enumerate() {
            grid.entry(cell(*p)).or_default().push(i);
        }
        for i in 0..syms.len() {
            let (cx, cy) = cell(syms[i].0);
            for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
                for &j in grid
                    .get(&(cx.saturating_add(dx), cy.saturating_add(dy)))
                    .into_iter()
                    .flatten()
                {
                    if j > i && near(syms[i].0, syms[j].0) {
                        let (a, b) = (root(&mut run, i), root(&mut run, j));
                        // The earlier terminal stays the root, so it heads the run.
                        run[a.max(b)] = a.min(b);
                    }
                }
            }
        }
        for (i, (_, id)) in syms.iter().enumerate() {
            if root(&mut run, i) == i {
                heads.insert(*id, tag.clone());
            }
        }
    }
    heads
}
