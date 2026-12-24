//! The incoming supply of a template project, and the connections between the circuits on its
//! pages. The library circuits leave their supply pins open ("you connect"), so a template that
//! only placed them could not run in the live view. Mains is brought in as potential feeds; what
//! one page hands to another goes through interruption points of the same name.

use novo_core::{
    Endpoint, ModelError, PageId, Point, PotentialId, PotentialKind, Result as ModelResult,
    SymbolId, Tx,
};

use crate::gallery::kit::{Kit, Pin};

/// The mains conductors every template brings in.
pub(super) struct Mains {
    phases: [PotentialId; 3],
    pe: PotentialId,
}

impl Mains {
    pub(super) fn add(tx: &mut Tx<'_>) -> ModelResult<Mains> {
        let mut line = |name: &str| tx.add_potential(name, PotentialKind::Line);
        let phases = [line("L1")?, line("L2")?, line("L3")?];
        let pe = tx.add_potential("PE", PotentialKind::ProtectiveEarth)?;
        Ok(Mains { phases, pe })
    }
}

/// A pin of a placed circuit, found by page, device tag ending, symbol and pin name. A symbol
/// without a device (a terminal) is found with an empty tag ending.
pub(super) fn pin(
    tx: &Tx<'_>,
    page: PageId,
    device: &str,
    symbol: &str,
    name: &str,
) -> ModelResult<(SymbolId, String, Point)> {
    let project = tx.project();
    let found = project
        .symbols()
        .filter(|s| s.page == page && s.symbol.0.ends_with(symbol))
        .filter(|s| {
            device.is_empty()
                || s.device()
                    .and_then(|d| project.device(d))
                    .is_some_and(|d| d.tag.to_string().ends_with(device))
        })
        .filter_map(|s| {
            let i = s.pins.iter().position(|p| p.name == name)?;
            let end = Endpoint::pin(s.id, i as u16);
            let wired = project.wires().any(|w| w.from == end || w.to == end);
            let at = project.endpoint_position(end)?;
            Some((wired, (s.id, name.to_owned(), at)))
        })
        // Two circuits of one page can carry the same symbol: the open pin is the one meant.
        .min_by_key(|(wired, _)| *wired)
        .map(|(_, found)| found);
    found.ok_or_else(|| ModelError::Refused {
        what: "Template supply".into(),
        reason: format!("no pin {device} {symbol} {name} on the page"),
    })
}

/// Draws the feeds and interruption points of one page.
pub(super) struct Page<'k, 'a, 't> {
    pub(super) kit: &'k mut Kit<'a, 't>,
    pub(super) page: PageId,
}

impl Page<'_, '_, '_> {
    pub(super) fn pin(
        &self,
        device: &str,
        symbol: &str,
        name: &str,
    ) -> ModelResult<(SymbolId, String, Point)> {
        pin(self.kit.tx(), self.page, device, symbol, name)
    }

    /// Whether a wire of the page runs through `at`.
    fn on_a_wire(&self, at: Point) -> bool {
        let project = self.kit.tx().project();
        let between = |v: f64, a: f64, b: f64| v > a.min(b) - 1e-6 && v < a.max(b) + 1e-6;
        project
            .wires()
            .filter(|w| w.page == self.page)
            .filter_map(|w| novo_wiring::geometry::wire_points(project, w.id))
            .any(|points| {
                points
                    .windows(2)
                    .any(|s| between(at.x, s[0].x, s[1].x) && between(at.y, s[0].y, s[1].y))
            })
    }

    fn join(&mut self, from: Pin<'_>, to: &(SymbolId, String, Point)) {
        self.kit.wire(from, (to.0, &to.1));
    }

    /// Feeds L1, L2 or L3 (`phase` 0 to 2) into a pin from above.
    pub(super) fn phase(
        &mut self,
        mains: &Mains,
        phase: usize,
        device: &str,
        symbol: &str,
        name: &str,
    ) -> ModelResult<()> {
        let to = self.pin(device, symbol, name)?;
        let feed = self.kit.feed(mains.phases[phase], (to.2.x, to.2.y - 20.0));
        self.join((feed, "1"), &to);
        Ok(())
    }

    /// Feeds protective earth into a pin from above.
    pub(super) fn earth(
        &mut self,
        mains: &Mains,
        device: &str,
        symbol: &str,
        name: &str,
    ) -> ModelResult<()> {
        let to = self.pin(device, symbol, name)?;
        // A feed's pin that lands on a wire joins it, and the reversing feeder's phase rails run
        // just above the PE terminal: the feed goes high enough to clear them.
        let mut rise = 16.0;
        while self.on_a_wire(Point::new(to.2.x, to.2.y - rise + 8.0)) {
            rise += 4.0;
        }
        let feed = self.kit.feed_pe(mains.pe, (to.2.x, to.2.y - rise));
        self.join((feed, "1"), &to);
        Ok(())
    }

    /// Brings the node `node` to a pin from above.
    pub(super) fn bring_down(
        &mut self,
        node: &str,
        device: &str,
        symbol: &str,
        name: &str,
    ) -> ModelResult<()> {
        let to = self.pin(device, symbol, name)?;
        let ip = self.kit.ip(node, (to.2.x, to.2.y - 12.0), true);
        self.join((ip, "1"), &to);
        Ok(())
    }

    /// Takes a pin down to the node `node`.
    pub(super) fn take_down(
        &mut self,
        node: &str,
        device: &str,
        symbol: &str,
        name: &str,
    ) -> ModelResult<()> {
        let to = self.pin(device, symbol, name)?;
        let ip = self.kit.ip(node, (to.2.x, to.2.y + 12.0), false);
        self.join((ip, "1"), &to);
        Ok(())
    }
}
