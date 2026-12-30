//! Small drawing kit for the larger example projects (`example_mcc`, ...):
//! places library symbols by key, wires pins by name, and gives devices
//! parts. It goes through the same editor commands a user's clicks do
//! (`novo_editor::edit::place` and `draw_wire`), so the examples carry the
//! same cross references, terminals and potentials as hand-drawn pages.

use std::collections::BTreeMap;

use novo_core::{
    Device, DeviceId, DeviceTag, MountingPlate, Page, PageId, Placement, Point, PotentialId,
    Result as ModelResult, Rotation, SymbolId, SymbolInstance, SymbolRole, Terminal, Tx, Value,
    Wire, WireId,
};
use novo_editor::catalog::Catalog;
use novo_editor::edit::{PlaceOptions, draw_wire, place};
use novo_editor::geometry::Target;
use novo_layout::enclosure::{Door, Enclosure, Hinge};

/// A symbol and one of its pins, by the pin's name in the library.
pub type Pin<'a> = (SymbolId, &'a str);

/// One end of a wire: a pin or a junction.
#[derive(Clone, Copy)]
pub enum End<'a> {
    Pin(Pin<'a>),
    /// A pin by position in the symbol (first, second), for contacts and
    /// coils whose pin names depend on the contact numbers already used.
    Idx(SymbolId, u16),
    Junction(novo_core::JunctionId),
}

pub fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).expect("the example tags are valid")
}

/// Adds a drawn page filed under `structure` (`=MCC+CAB`).
pub fn add_page(tx: &mut Tx<'_>, name: &str, title: &str, structure: &str) -> ModelResult<PageId> {
    let page = tx.add_page(name)?;
    tx.update::<Page>(page, |p| {
        p.title = title.into();
        p.structure = tag(structure);
    })?;
    Ok(page)
}

/// Drawing helper bound to one transaction and one current page.
pub struct Kit<'a, 't> {
    pub tx: &'a mut Tx<'t>,
    pub page: PageId,
    catalog: Catalog,
    /// Try detour routes for pins in line whose straight wire is taken (opt-in).
    pub detours: bool,
    /// Generated pages: no route the kit or the editor picks may leave the sheet.
    pub stay_on_sheet: bool,
    /// Wires no route was found for, stored straight, for [`Kit::square_up`].
    straight: Vec<(PageId, WireId)>,
}

impl<'a, 't> Kit<'a, 't> {
    pub fn new(tx: &'a mut Tx<'t>, page: PageId) -> Self {
        Kit {
            tx,
            page,
            catalog: Catalog::builtin(),
            detours: false,
            stay_on_sheet: false,
            straight: Vec::new(),
        }
    }

    /// The transaction the kit draws in, for reading.
    pub fn tx(&self) -> &Tx<'t> {
        self.tx
    }

    /// Continues on another page.
    pub fn on(&mut self, page: PageId) {
        self.page = page;
    }

    /// Places `key` with its pin 0 at (`x`, `y`) mm. `device` is the full
    /// tag of the device it belongs to (`=MCC+CAB-K1`); the main function and
    /// the contacts of one device share the tag. An empty tag places a
    /// symbol that makes no device of its own choice (terminals, earth).
    pub fn put(&mut self, key: &str, at: (f64, f64), device: &str) -> SymbolId {
        let mut options = PlaceOptions::new();
        if !device.is_empty() {
            options.parent = Some(tag(device));
        }
        self.place_with(key, at, &options)
    }

    /// A further function of the device `device` (created when missing) with its pins named `names`:
    /// the library's pins and groups, placed without the main-function rule.
    pub fn put_child(
        &mut self,
        key: &str,
        at: (f64, f64),
        device: &str,
        names: &[String],
    ) -> SymbolId {
        let symbol = self
            .catalog
            .get(key)
            .unwrap_or_else(|| panic!("{key} is not in the symbol library"));
        let device = match self.tx.project().devices_by_tag(&tag(device)).first() {
            Some(&d) => d,
            None => self
                .tx
                .add_device(tag(device), "")
                .unwrap_or_else(|e| panic!("device {device}: {e}")),
        };
        let (bridges, pass) = novo_editor::catalog::model_groups(symbol);
        let mut pins = novo_editor::catalog::model_pins(symbol);
        for (pin, name) in pins.iter_mut().zip(names) {
            pin.name.clone_from(name);
        }
        let id = self
            .tx
            .place_symbol(
                self.page,
                key,
                novo_core::Placement::at(Point::new(at.0, at.1)),
                pins,
                novo_core::SymbolRole::Device {
                    device,
                    main: false,
                },
            )
            .unwrap_or_else(|e| panic!("placing {key} at {at:?}: {e}"));
        self.tx
            .update::<novo_core::SymbolInstance>(id, |s| {
                s.bridges = bridges;
                s.pass_through = pass;
            })
            .unwrap_or_else(|e| panic!("{key}: {e}"));
        id
    }

    fn place_with(&mut self, key: &str, at: (f64, f64), options: &PlaceOptions) -> SymbolId {
        let symbol = self
            .catalog
            .get(key)
            .unwrap_or_else(|| panic!("{key} is not in the symbol library"));
        let placement = Placement {
            origin: Point::new(at.0, at.1),
            rotation: Rotation::R0,
            mirrored: false,
        };
        place(self.tx, self.page, symbol, placement, options)
            .unwrap_or_else(|e| panic!("placing {key} at {at:?}: {e}"))
    }

    /// A potential feed (`L1`, `N`, `+24V`) with its pin at (`x`, `y` + 8).
    pub fn feed(&mut self, potential: PotentialId, at: (f64, f64)) -> SymbolId {
        let mut options = PlaceOptions::new();
        options.potential = Some(potential);
        self.place_with("iec/connectivity/potential_feed", at, &options)
    }

    /// A potential feed drawn upside down: its pin is at the top, the wire
    /// leaves upward. For a potential defined at the output of a device above.
    pub fn feed_down(&mut self, potential: PotentialId, pin_at: (f64, f64)) -> SymbolId {
        let mut options = PlaceOptions::new();
        options.potential = Some(potential);
        let symbol = self
            .catalog
            .get("iec/connectivity/potential_feed")
            .expect("feed");
        let placement = Placement {
            origin: Point::new(pin_at.0, pin_at.1 + 8.0),
            rotation: Rotation::R180,
            mirrored: false,
        };
        place(self.tx, self.page, symbol, placement, &options).expect("feed placed")
    }

    /// An interruption point called `name` with its pin at `at`: every point of that name is one
    /// electrical node, and none of them is a source (unlike a potential feed). `leaves_down`
    /// turns it so the wire leaves downward (the start of a rung); otherwise the wire arrives
    /// from above (the end of a rung).
    pub fn ip(&mut self, name: &str, at: (f64, f64), leaves_down: bool) -> SymbolId {
        let mut options = PlaceOptions::new();
        options.interruption = Some(name.to_owned());
        let symbol = self
            .catalog
            .get("iec/connectivity/interruption_point")
            .expect("interruption point");
        let placement = Placement {
            origin: Point::new(at.0, at.1),
            rotation: if leaves_down {
                Rotation::R180
            } else {
                Rotation::R0
            },
            mirrored: false,
        };
        place(self.tx, self.page, symbol, placement, &options).expect("interruption point placed")
    }

    /// A junction at `at`, to wire several pins to one point.
    pub fn junction(&mut self, at: (f64, f64)) -> novo_core::JunctionId {
        self.tx
            .add_junction(self.page, Point::new(at.0, at.1))
            .expect("junction")
    }

    /// A protective earth feed.
    pub fn feed_pe(&mut self, potential: PotentialId, at: (f64, f64)) -> SymbolId {
        let mut options = PlaceOptions::new();
        options.potential = Some(potential);
        self.place_with("iec/connectivity/potential_feed_pe", at, &options)
    }

    /// A terminal of `strip` named `name`. `key` is the terminal symbol
    /// (`iec/terminals/terminal`, `terminal_pe`, `terminal_n`).
    pub fn term(&mut self, strip: DeviceId, name: &str, key: &str, at: (f64, f64)) -> SymbolId {
        self.term_placed(strip, name, key, at, false)
    }

    /// A terminal drawn upside down, pin 2 on top: `at` is the lower pin, pin 1. It is flipped
    /// top to bottom, so its name stays at the left.
    pub fn term_turned(
        &mut self,
        strip: DeviceId,
        name: &str,
        key: &str,
        at: (f64, f64),
    ) -> SymbolId {
        self.term_placed(strip, name, key, at, true)
    }

    fn term_placed(
        &mut self,
        strip: DeviceId,
        name: &str,
        key: &str,
        at: (f64, f64),
        turned: bool,
    ) -> SymbolId {
        let mut options = PlaceOptions::new();
        options.strip = Some(strip);
        let placement = Placement {
            origin: Point::new(at.0, at.1),
            rotation: if turned { Rotation::R180 } else { Rotation::R0 },
            mirrored: turned,
        };
        let definition = self
            .catalog
            .get(key)
            .unwrap_or_else(|| panic!("{key} is not in the symbol library"));
        let symbol = place(self.tx, self.page, definition, placement, &options)
            .unwrap_or_else(|e| panic!("placing {key} at {at:?}: {e}"));
        let terminals = match self.tx.project().get::<SymbolInstance>(symbol) {
            Some(SymbolInstance {
                role: SymbolRole::Terminal { terminals },
                ..
            }) => terminals.clone(),
            _ => Vec::new(),
        };
        if let Some(&t) = terminals.first() {
            self.tx
                .update::<Terminal>(t, |t| t.name = name.into())
                .expect("the terminal was just placed");
        }
        symbol
    }

    fn leaves_the_sheet(&self, wire: WireId) -> bool {
        let project = self.tx.project();
        let Some((w, h)) = project.page(self.page).map(|p| p.format.size_mm()) else {
            return false;
        };
        novo_wiring::geometry::wire_points(project, wire).is_some_and(|pts| {
            pts.iter()
                .any(|q| q.x < 5.0 || q.y < 5.0 || q.x > w - 5.0 || q.y > h - 5.0)
        })
    }

    /// Routes the slanted wires square where a way is still free. Done after all wiring, so
    /// these routes take no lane from a wire that has an ordinary one.
    pub fn square_up(&mut self) {
        let on = self.page;
        for (page, wire) in std::mem::take(&mut self.straight) {
            let slanted =
                novo_wiring::geometry::wire_points(self.tx.project(), wire).is_some_and(|pts| {
                    pts.windows(2)
                        .any(|s| (s[0].x - s[1].x).abs() > 0.01 && (s[0].y - s[1].y).abs() > 0.01)
                });
            // Where detours are on, a straight wire the editor refused is also squared up: a
            // detour drawn after it may be why it now runs along another wire.
            if !slanted && !self.detours {
                continue;
            }
            self.page = page;
            if !self.reroute(wire) {
                self.rip_up_and_reroute(wire);
            }
        }
        self.page = on;
    }

    /// Gives `wire` the square route [`Kit::around`] finds for it, if it finds one.
    fn reroute(&mut self, wire: WireId) -> bool {
        let Some(w) = self.tx.project().wire(wire) else {
            return false;
        };
        let (ea, eb) = (w.from, w.to);
        let at = |e| self.tx.project().endpoint_position(e);
        let (Some(pa), Some(pb)) = (at(ea), at(eb)) else {
            return false;
        };
        let Some(found) = self.around((ea, pa), (eb, pb)) else {
            return false;
        };
        let route = self
            .tx
            .project()
            .wire(found)
            .expect("just drawn")
            .route
            .clone();
        let _ = self.tx.remove(found);
        self.tx
            .update::<Wire>(wire, |w| w.route = route)
            .expect("the wire is there");
        true
    }

    /// When every way for `wire` is taken: lifts one other wire of the page out of the way, routes
    /// `wire`, then routes the lifted one again. Kept only when both come out square.
    fn rip_up_and_reroute(&mut self, wire: WireId) {
        // Only a wire with a corner near one of its pins can be in the way of the stubs out of them.
        let project = self.tx.project();
        let ends: Vec<Point> = project
            .wire(wire)
            .into_iter()
            .flat_map(|w| [w.from, w.to])
            .filter_map(|e| project.endpoint_position(e))
            .collect();
        let near = |id: WireId| {
            novo_wiring::geometry::wire_points(project, id).is_some_and(|pts| {
                pts.windows(2).any(|s| {
                    ends.iter().any(|e| {
                        e.x >= s[0].x.min(s[1].x) - 8.0
                            && e.x <= s[0].x.max(s[1].x) + 8.0
                            && e.y >= s[0].y.min(s[1].y) - 8.0
                            && e.y <= s[0].y.max(s[1].y) + 8.0
                    })
                })
            })
        };
        let others: Vec<(WireId, Vec<Point>)> = project
            .wires()
            .filter(|w| w.page == self.page && w.id != wire && near(w.id))
            .map(|w| (w.id, w.route.clone()))
            .collect();
        let Some(slanted) = self.tx.project().wire(wire).map(|w| w.route.clone()) else {
            return;
        };
        for (other, route) in others {
            let set = |kit: &mut Self, id: WireId, route: Vec<Point>| {
                kit.tx
                    .update::<Wire>(id, |w| w.route = route)
                    .expect("the wire is there");
            };
            set(self, other, Vec::new());
            if self.reroute(wire) {
                if self.reroute(other) {
                    return;
                }
                set(self, wire, slanted.clone());
            }
            set(self, other, route);
        }
    }

    /// Out of each pin a short way, across on a free column; or sideways out of a pin. Only a
    /// route that comes out square is kept.
    fn around(
        &mut self,
        (ea, pa): (novo_core::Endpoint, Point),
        (eb, pb): (novo_core::Endpoint, Point),
    ) -> Option<WireId> {
        let (w, h) = self
            .tx
            .project()
            .page(self.page)
            .map(|p| p.format.size_mm())?;
        const NEAR: [f64; 10] = [4.0, -4.0, 8.0, -8.0, 12.0, -12.0, 16.0, -16.0, 20.0, -20.0];
        let middle = ((pa.x + pb.x) / 8.0).round() * 4.0;
        for k in 1..=30 {
            for x in [middle + 4.0 * f64::from(k), middle - 4.0 * f64::from(k)] {
                for d1 in NEAR {
                    for d2 in NEAR {
                        let (y1, y2) = (pa.y + d1, pb.y + d2);
                        let inside =
                            x >= 8.0 && x <= w - 8.0 && y1.min(y2) >= 8.0 && y1.max(y2) <= h - 8.0;
                        if !inside {
                            continue;
                        }
                        let route = [
                            Point::new(pa.x, y1),
                            Point::new(x, y1),
                            Point::new(x, y2),
                            Point::new(pb.x, y2),
                        ];
                        let Ok(wire) = draw_wire(
                            self.tx,
                            self.page,
                            Target::Endpoint(ea, pa),
                            &route,
                            Target::Endpoint(eb, pb),
                        ) else {
                            continue;
                        };
                        let square = novo_wiring::geometry::wire_points(self.tx.project(), wire)
                            .is_some_and(|pts| {
                                pts.windows(2).all(|s| {
                                    (s[0].x - s[1].x).abs() <= 0.01
                                        || (s[0].y - s[1].y).abs() <= 0.01
                                })
                            });
                        if square {
                            return Some(wire);
                        }
                        let _ = self.tx.remove(wire);
                    }
                }
            }
        }
        // Sideways out of a pin, for a short hop whose own columns are taken.
        for dx in [4.0, -4.0, 8.0, -8.0] {
            for dy in NEAR {
                for (from, to) in [(pa, pb), (pb, pa)] {
                    let (x, y) = (from.x + dx, to.y + dy);
                    if x < 8.0 || x > w - 8.0 || y < 8.0 || y > h - 8.0 {
                        continue;
                    }
                    let mut route = [Point::new(x, from.y), Point::new(x, y), Point::new(to.x, y)];
                    if from != pa {
                        route.reverse();
                    }
                    let Ok(wire) = draw_wire(
                        self.tx,
                        self.page,
                        Target::Endpoint(ea, pa),
                        &route,
                        Target::Endpoint(eb, pb),
                    ) else {
                        continue;
                    };
                    let square = novo_wiring::geometry::wire_points(self.tx.project(), wire)
                        .is_some_and(|pts| {
                            pts.windows(2).all(|s| {
                                (s[0].x - s[1].x).abs() <= 0.01 || (s[0].y - s[1].y).abs() <= 0.01
                            })
                        });
                    if square {
                        return Some(wire);
                    }
                    let _ = self.tx.remove(wire);
                }
            }
        }
        None
    }

    fn pin_index(&self, (symbol, name): Pin<'_>) -> u16 {
        let instance = self
            .tx
            .project()
            .get::<SymbolInstance>(symbol)
            .expect("the symbol was placed");
        // A card channel has one terminal, numbered after its channel, so the wiring can
        // name it by the library's "1".
        if instance.pins.len() == 1 && instance.properties.contains_key(novo_plc::card::CHANNEL) {
            return 0;
        }
        // A channel with two terminals carries them as `3.1` and `3.2`; the wiring names them
        // by the library's "1" and "2".
        let by_library = || {
            instance
                .properties
                .contains_key(novo_plc::card::CHANNEL)
                .then(|| name.parse::<usize>().ok()?.checked_sub(1))
                .flatten()
                .filter(|&i| i < instance.pins.len())
        };
        let index = instance
            .pins
            .iter()
            .position(|p| p.name == name)
            .or_else(by_library)
            .unwrap_or_else(|| {
                let names: Vec<_> = instance.pins.iter().map(|p| p.name.as_str()).collect();
                panic!("{:?} has no pin {name}; it has {names:?}", instance.symbol)
            });
        u16::try_from(index).expect("few pins")
    }

    fn endpoint(&self, end: End<'_>) -> novo_core::Endpoint {
        match end {
            End::Pin(p) => novo_core::Endpoint::pin(p.0, self.pin_index(p)),
            End::Idx(s, i) => novo_core::Endpoint::pin(s, i),
            End::Junction(j) => novo_core::Endpoint::junction(j),
        }
    }

    /// Wires two ends, routed orthogonally through `corners` like a drawn
    /// wire. A route the editor refuses (it would run along another wire) is
    /// still a connection; the straight line is what gets stored then.
    pub fn link(&mut self, a: End<'_>, b: End<'_>, corners: &[(f64, f64)]) -> WireId {
        let (ea, eb) = (self.endpoint(a), self.endpoint(b));
        let corners: Vec<Point> = corners.iter().map(|&(x, y)| Point::new(x, y)).collect();
        let at = |kit: &Self, e| {
            kit.tx
                .project()
                .endpoint_position(e)
                .expect("the end has a position")
        };
        let (pa, pb) = (at(self, ea), at(self, eb));
        // The route asked for first; when the editor refuses it (it would run along another
        // wire) and no corners were given, an L or a Z through a free channel is tried, so the
        // stored wire stays orthogonal.
        let mut routes: Vec<Vec<Point>> = vec![corners.clone()];
        if corners.is_empty() && (pa.x - pb.x).abs() > 1e-6 && (pa.y - pb.y).abs() > 1e-6 {
            routes.push(vec![Point::new(pb.x, pa.y)]);
            routes.push(vec![Point::new(pa.x, pb.y)]);
            for step in 1..=40 {
                let d = 2.0 * f64::from(step);
                for y in [(pa.y + pb.y) / 2.0 + d, (pa.y + pb.y) / 2.0 - d] {
                    routes.push(vec![Point::new(pa.x, y), Point::new(pb.x, y)]);
                }
                for x in [(pa.x + pb.x) / 2.0 + d, (pa.x + pb.x) / 2.0 - d] {
                    routes.push(vec![Point::new(x, pa.y), Point::new(x, pb.y)]);
                }
            }
        }
        let detours_from = routes.len();
        // Two pins in line whose straight wire is taken by another wire: a Z through a free row
        // or column beside the line.
        if self.detours
            && corners.is_empty()
            && ((pa.y - pb.y).abs() < 1e-6) != ((pa.x - pb.x).abs() < 1e-6)
        {
            for step in 1..=20 {
                let d = 4.0 * f64::from(step);
                for sign in [1.0, -1.0] {
                    if (pa.y - pb.y).abs() < 1e-6 {
                        let y = pa.y + sign * d;
                        routes.push(vec![Point::new(pa.x, y), Point::new(pb.x, y)]);
                    } else {
                        let x = pa.x + sign * d;
                        routes.push(vec![Point::new(x, pa.y), Point::new(x, pb.y)]);
                        // Round a body that stands between the pins: out of the pin, along,
                        // down beside it and back in.
                        let (up, down) = (pa.y.min(pb.y) - 4.0, pa.y.max(pb.y) + 4.0);
                        let (first, last) = if pa.y <= pb.y { (up, down) } else { (down, up) };
                        routes.push(vec![
                            Point::new(pa.x, first),
                            Point::new(x, first),
                            Point::new(x, last),
                            Point::new(pb.x, last),
                        ]);
                    }
                }
            }
        }
        let detours_to = routes.len();
        if corners.is_empty() && (pa.x - pb.x).abs() > 1e-6 && (pa.y - pb.y).abs() > 1e-6 {
            // Any free channel of the sheet, nearest to the ends first.
            let mut ys: Vec<f64> = (4..=64).map(|i| f64::from(i) * 4.0).collect();
            ys.sort_by(|a, b| {
                let m = (pa.y + pb.y) / 2.0;
                (a - m).abs().total_cmp(&(b - m).abs())
            });
            for y in ys {
                routes.push(vec![Point::new(pa.x, y), Point::new(pb.x, y)]);
            }
            let mut xs: Vec<f64> = (2..=100).map(|i| f64::from(i) * 4.0).collect();
            xs.sort_by(|a, b| {
                let m = (pa.x + pb.x) / 2.0;
                (a - m).abs().total_cmp(&(b - m).abs())
            });
            for x in xs {
                routes.push(vec![Point::new(x, pa.y), Point::new(x, pb.y)]);
            }
        }
        let detours: Vec<Vec<Point>> = routes[detours_from..detours_to].to_vec();
        // Generated pages: a route with a corner outside the frame is not tried.
        if let Some((w, h)) = self
            .tx
            .project()
            .page(self.page)
            .filter(|_| self.stay_on_sheet)
            .map(|p| p.format.size_mm())
        {
            let inside = |q: &Point| q.x >= 6.0 && q.y >= 6.0 && q.x <= w - 6.0 && q.y <= h - 6.0;
            let first = routes.first().cloned();
            routes.retain(|r| {
                r.iter().all(inside) || Some(r) == first.as_ref() && !corners.is_empty()
            });
        }
        // A route that turns back on itself (a segment and the one two after it antiparallel)
        // is tried only when no other route is accepted.
        let turns_back = |route: &Vec<Point>| {
            let mut pts = vec![pa];
            pts.extend(route.iter().copied());
            pts.push(pb);
            let seg: Vec<Point> = pts.windows(2).map(|w| w[1] - w[0]).collect();
            seg.windows(3).any(|t| {
                let (a, c) = (t[0], t[2]);
                let (la, lc) = (a.x.hypot(a.y), c.x.hypot(c.y));
                la > 1e-6 && lc > 1e-6 && (a.x * c.x + a.y * c.y) < -1e-6 * la * lc
            })
        };
        routes.sort_by_key(|r| turns_back(r));
        for route in &routes {
            if let Ok(wire) = draw_wire(
                self.tx,
                self.page,
                Target::Endpoint(ea, pa),
                route,
                Target::Endpoint(eb, pb),
            ) {
                // A detour must come out square: the editor adds its own stubs at the pins, so a
                // route that suits the corners can still leave a slanted piece.
                let slanted = detours.contains(route)
                    && novo_wiring::geometry::wire_points(self.tx.project(), wire).is_some_and(
                        |pts| {
                            pts.windows(2).any(|s| {
                                (s[0].x - s[1].x).abs() > 0.01 && (s[0].y - s[1].y).abs() > 0.01
                            })
                        },
                    );
                // With no corners given the editor picks the detour itself; on a generated
                // page one that leaves the sheet is not taken either.
                let off_sheet =
                    self.stay_on_sheet && corners.is_empty() && self.leaves_the_sheet(wire);
                if slanted || off_sheet {
                    let _ = self.tx.remove(wire);
                    continue;
                }
                return wire;
            }
        }
        let wire = self.tx.connect(ea, eb).expect("both ends exist");
        if corners.is_empty() {
            self.straight.push((self.page, wire));
        }
        wire
    }

    /// Wires two pins.
    pub fn wire(&mut self, a: Pin<'_>, b: Pin<'_>) -> WireId {
        self.link(End::Pin(a), End::Pin(b), &[])
    }

    /// [`Kit::wire`] through the given corners.
    pub fn wire_via(&mut self, a: Pin<'_>, b: Pin<'_>, corners: &[(f64, f64)]) -> WireId {
        self.link(End::Pin(a), End::Pin(b), corners)
    }

    /// [`Kit::wire`] with the conductor's cross-section in mm².
    pub fn wire_mm2(&mut self, a: Pin<'_>, b: Pin<'_>, mm2: f64) -> WireId {
        let wire = self.wire(a, b);
        self.set_mm2(wire, mm2);
        wire
    }

    /// Sets the cross-section of a drawn wire.
    pub fn set_mm2(&mut self, wire: WireId, mm2: f64) {
        self.tx
            .update::<Wire>(wire, |w| w.cross_section_mm2 = Some(mm2))
            .expect("the wire was just drawn");
    }

    /// Three wires between equal-numbered poles: `a` pins to `b` pins in
    /// order, all `mm2`.
    pub fn wire3(&mut self, a: (SymbolId, [&str; 3]), b: (SymbolId, [&str; 3]), mm2: f64) {
        for i in 0..3 {
            self.wire_mm2((a.0, a.1[i]), (b.0, b.1[i]), mm2);
        }
    }

    /// A cable `text` (`=MCC-W1`) whose cores `names` carry `wires` in order,
    /// all `mm2`, `length_m` long.
    pub fn cable(
        &mut self,
        text: &str,
        names: &[&str],
        wires: &[WireId],
        mm2: f64,
        length_m: f64,
        description: &str,
    ) -> ModelResult<novo_core::CableId> {
        let cores = names
            .iter()
            .map(|n| {
                let mut core = novo_core::CableCore::new(*n);
                core.cross_section_mm2 = Some(mm2);
                core
            })
            .collect();
        let cable = self.tx.add_cable(tag(text), cores)?;
        for (core, wire) in wires.iter().enumerate() {
            self.tx.assign_core(cable, core, Some(*wire))?;
        }
        self.tx.update::<novo_core::Cable>(cable, |c| {
            // A length of 0 is a length nobody has stated: the reports must not print "0 m".
            c.length_m = (length_m > 0.0).then_some(length_m);
            c.description = description.into();
        })?;
        Ok(cable)
    }

    /// A device by tag, which must exist (the symbol that names it has been
    /// placed).
    pub fn device(&self, text: &str) -> DeviceId {
        self.tx
            .project()
            .devices_by_tag(&tag(text))
            .first()
            .copied()
            .unwrap_or_else(|| panic!("no device {text}"))
    }

    /// Sets a description on the device `text`.
    pub fn describe(&mut self, text: &str, description: &str) {
        let device = self.device(text);
        self.tx
            .update::<Device>(device, |d| d.description = description.into())
            .expect("the device exists");
    }

    /// Sets numeric properties (`rated_current_a`, `power_kw`, ...) on the
    /// device `text`.
    pub fn props(&mut self, text: &str, props: &[(&str, f64)]) {
        let device = self.device(text);
        self.tx
            .update::<Device>(device, |d| {
                for (key, value) in props {
                    d.properties.insert((*key).into(), Value::Float(*value));
                }
            })
            .expect("the device exists");
    }
}

/// An article not in the starter catalog. Planning values, marked as such:
/// there is no maker name to make an order number look verified.
#[derive(Clone, Copy)]
pub struct Article {
    pub order: &'static str,
    pub description: &'static str,
    pub size: (f64, f64, f64),
    pub loss_w: f64,
    pub props: &'static [(&'static str, f64)],
}

/// Hands out one part per article and assigns it to devices. Articles in the
/// starter catalog are named by (maker, order number) only and get their data
/// from it when the example is finished (`give_parts_their_data`).
#[derive(Default)]
pub struct Parts {
    made: BTreeMap<(String, String), novo_core::PartId>,
}

impl Parts {
    /// A catalog article.
    pub fn catalog(
        &mut self,
        tx: &mut Tx<'_>,
        device: DeviceId,
        maker: &str,
        order: &str,
    ) -> ModelResult<()> {
        let part = self.part(tx, maker, order)?;
        tx.assign_part(device, part)
    }

    /// A generic article with planning values.
    pub fn generic(
        &mut self,
        tx: &mut Tx<'_>,
        device: DeviceId,
        article: &Article,
    ) -> ModelResult<()> {
        let part = self.generic_part(tx, article)?;
        tx.assign_part(device, part)
    }

    /// The project part of a catalog article.
    pub fn catalog_part(
        &mut self,
        tx: &mut Tx<'_>,
        maker: &str,
        order: &str,
    ) -> ModelResult<novo_core::PartId> {
        self.part(tx, maker, order)
    }

    /// The project part of a generic article, made on first use.
    pub fn generic_part(
        &mut self,
        tx: &mut Tx<'_>,
        article: &Article,
    ) -> ModelResult<novo_core::PartId> {
        let props: Vec<(String, f64)> = article
            .props
            .iter()
            .map(|(k, v)| ((*k).to_owned(), *v))
            .collect();
        self.generic_part_of(
            tx,
            article.order,
            article.description,
            article.size,
            article.loss_w,
            &props,
        )
    }

    /// [`Parts::generic_part`] for an article given as owned data (a spec file).
    pub fn generic_part_of(
        &mut self,
        tx: &mut Tx<'_>,
        order: &str,
        description: &str,
        size: (f64, f64, f64),
        loss_w: f64,
        props: &[(String, f64)],
    ) -> ModelResult<novo_core::PartId> {
        let fresh = !self
            .made
            .contains_key(&("Generic".to_owned(), order.to_owned()));
        let part = self.part(tx, "Generic", order)?;
        if fresh {
            tx.update::<novo_core::Part>(part, |p| {
                p.description = description.into();
                p.type_number = order.into();
                let (w, h, d) = size;
                if w > 0.0 {
                    for (key, value) in [("width_mm", w), ("height_mm", h), ("depth_mm", d)] {
                        p.properties.insert(key.into(), Value::Float(value));
                    }
                    p.properties
                        .insert("power_loss_w".into(), Value::Float(loss_w));
                    // A planning limit for the heat result: the 60 C most
                    // control gear is rated for in a cabinet.
                    p.properties
                        .insert("max_ambient_c".into(), Value::Float(60.0));
                    p.properties.insert(
                        novo_thermal::bridge::LOSS_SOURCE_PROPERTY.into(),
                        Value::Text("estimated".into()),
                    );
                }
                for (key, value) in props {
                    p.properties.insert(key.clone(), Value::Float(*value));
                }
            })?;
        }
        Ok(part)
    }

    fn part(
        &mut self,
        tx: &mut Tx<'_>,
        maker: &str,
        order: &str,
    ) -> ModelResult<novo_core::PartId> {
        let key = (maker.to_owned(), order.to_owned());
        if let Some(&part) = self.made.get(&key) {
            return Ok(part);
        }
        let part = tx.add_part(maker, order)?;
        self.made.insert(key, part);
        Ok(part)
    }
}

/// The footprint of a terminal strip: no single part, so its own size.
/// `blocks` of `pitch` mm plus two end covers; 0.3 W a block at rated
/// current and 60 °C ambient, the starter catalog's estimates for the UT 2,5 block it is made of
/// (a strip with a loss and no limit would never fail the heat result).
pub fn size_strip(tx: &mut Tx<'_>, strip: DeviceId, blocks: usize, pitch: f64) -> ModelResult<()> {
    let n = blocks as f64;
    tx.update::<Device>(strip, |d| {
        for (key, value) in [
            ("width_mm", n * pitch + 2.0 * 2.2),
            ("height_mm", 47.5),
            ("depth_mm", 42.5),
            ("power_loss_w", 0.3 * n),
            ("max_ambient_c", 60.0),
        ] {
            d.properties.insert(key.into(), Value::Float(value));
        }
        d.properties.insert(
            novo_thermal::bridge::LOSS_SOURCE_PROPERTY.into(),
            Value::Text("estimated".into()),
        );
    })
}

/// A cabinet with a mounting plate and a right-hinged door: the template of the door and the
/// room in front; the sizes are replaced by [`novo_layout::fit::size_and_place`].
pub fn enclosure(plate: (f64, f64), outside: (f64, f64, f64)) -> (MountingPlate, Enclosure) {
    (
        MountingPlate {
            width: plate.0,
            height: plate.1,
            margin: 10.0,
        },
        Enclosure {
            width: outside.0,
            height: outside.1,
            depth: outside.2,
            plate_setback: 20.0,
            door: Some(Door {
                hinge: Hinge::Right,
                max_angle: 110.0,
                inner_depth: 0.0,
            }),
            front_clearance: Some(1000.0),
            hinge_side_clearance: None,
        },
    )
}

/// What the finishing step of an example needs to know.
pub struct Finish<'a> {
    pub name: &'a str,
    pub description: &'a str,
    /// The cabinet's location tag (`+CAB`).
    pub cabinet: &'a str,
    pub supply_v: f64,
    pub short_circuit_ka: f64,
}

/// What every example does after its pages are drawn, in the order the
/// motor starter does it: files the pages by their tags, numbers the wires,
/// copies catalog data into the parts, plans the cabinet (rails, ducts and
/// places, the same as Place all) and states the supply.
pub fn finish(tx: &mut Tx<'_>, finish: &Finish<'_>) -> ModelResult<()> {
    crate::filing::auto_file(tx)?;
    // Sources the examples did not draw as feeds: PLC output channels carry their card's supply.
    let catalog = novo_editor::Catalog::builtin();
    novo_editor::sources::declare_all(tx, &catalog)?;
    // A supply gives way to the +24V and 0V feeds the example drew on its outputs.
    novo_editor::sources::refresh(tx, &catalog)?;
    novo_numbering::number_new_wires(tx)?;
    super::give_parts_their_data(tx)?;
    let (plate, template) = enclosure((600.0, 800.0), (640.0, 840.0, 260.0));
    let cab = super::prepare_cabinet(tx, finish.cabinet, plate, &template)?;
    super::plan_cabinet(tx, cab)?;
    tx.set_info(|info| {
        info.name = finish.name.into();
        info.description = finish.description.into();
        info.properties.insert(
            novo_checks::calc_view::inputs::SUPPLY_VOLTAGE_V.into(),
            finish.supply_v.into(),
        );
        info.properties.insert(
            novo_checks::standards::keys::SUPPLY_SHORT_CIRCUIT_KA.into(),
            finish.short_circuit_ka.into(),
        );
    })
}

/// A vertical chain of two-pin elements (a control circuit rung): where the
/// next element goes and the end it hangs from.
pub struct Col<'a> {
    pub x: f64,
    pub y: f64,
    pub last: End<'a>,
}

impl<'a, 't> Kit<'a, 't> {
    /// Starts a rung at `x` with a `potential` feed at the top.
    pub fn rung(&mut self, potential: PotentialId, x: f64) -> Col<'static> {
        let feed = self.feed(potential, (x, 24.0));
        Col {
            x,
            y: 40.0,
            last: End::Pin((feed, "1")),
        }
    }

    /// Starts a rung at `x` that hangs from the interruption point `name` (a net named by what
    /// it carries, not a source).
    pub fn rung_from_interruption(&mut self, name: &str, x: f64) -> Col<'static> {
        let ip = self.ip(name, (x, 24.0), true);
        Col {
            x,
            y: 40.0,
            last: End::Idx(ip, 0),
        }
    }

    /// Hangs the two-pin element `key` of device `device` under the rung and
    /// continues from its second pin.
    pub fn series(&mut self, col: &mut Col<'_>, key: &str, device: &str) -> SymbolId {
        let s = self.put(key, (col.x, col.y), device);
        self.link(col.last, End::Idx(s, 0), &[]);
        col.last = End::Idx(s, 1);
        col.y += 24.0;
        s
    }

    /// A start button in parallel with the holding contact of `contactor`
    /// (the self-holding branch of a start/stop rung).
    pub fn hold(&mut self, col: &mut Col<'_>, button: &str, start: &str, contactor: &str) {
        self.either(col, button, start, "iec/contacts/no", contactor);
    }

    /// Two elements in parallel (an OR): `key_a` of device `dev_a` and
    /// `key_b` of device `dev_b`, side by side under the rung.
    pub fn either(
        &mut self,
        col: &mut Col<'_>,
        key_a: &str,
        dev_a: &str,
        key_b: &str,
        dev_b: &str,
    ) {
        let y = col.y;
        let top = self.junction((col.x, y));
        self.link(col.last, End::Junction(top), &[]);
        let a = self.put(key_a, (col.x, y + 8.0), dev_a);
        let b = self.put(key_b, (col.x + 16.0, y + 8.0), dev_b);
        self.link(End::Junction(top), End::Idx(a, 0), &[]);
        self.link(End::Junction(top), End::Idx(b, 0), &[]);
        let bottom = self.junction((col.x, y + 32.0));
        self.link(End::Idx(a, 1), End::Junction(bottom), &[]);
        self.link(End::Idx(b, 1), End::Junction(bottom), &[]);
        col.last = End::Junction(bottom);
        col.y = y + 40.0;
    }

    /// A terminal of `strip` named `name` in the rung.
    pub fn series_term(&mut self, col: &mut Col<'_>, strip: DeviceId, name: &str) -> SymbolId {
        let s = self.term(strip, name, "iec/terminals/terminal", (col.x, col.y));
        self.link(col.last, End::Idx(s, 0), &[]);
        col.last = End::Idx(s, 1);
        col.y += 24.0;
        s
    }

    /// Ends a rung on `potential` (a feed under the last element).
    pub fn close(&mut self, col: &Col<'_>, potential: PotentialId) {
        // Hangs from its pin (arrow below) so the wire drops straight in; a feed drawn the other way
        // up made the wire go round it (learner walk H2).
        let feed = self.feed_down(potential, (col.x, col.y + 8.0));
        self.link(col.last, End::Pin((feed, "1")), &[]);
    }
}

/// Gives every wire that has no cross-section `mm2` (the control wiring).
pub fn fill_sections(tx: &mut Tx<'_>, mm2: f64) -> ModelResult<()> {
    let bare: Vec<WireId> = tx
        .project()
        .wires()
        .filter(|w| w.cross_section_mm2.is_none())
        .map(|w| w.id)
        .collect();
    for id in bare {
        tx.update::<Wire>(id, |w| w.cross_section_mm2 = Some(mm2))?;
    }
    Ok(())
}

/// Gives a terminal strip its footprint (`blocks` terminal blocks) and the
/// catalog blocks its feed-through, neutral and protective earth terminals
/// are made of.
pub fn style_strip(
    tx: &mut Tx<'_>,
    parts: &mut Parts,
    strip: DeviceId,
    blocks: usize,
    conductor_mm2: Option<f64>,
    with_blocks: bool,
) -> ModelResult<()> {
    let size = conductor_mm2
        .filter(|mm2| *mm2 > 2.5)
        .and_then(|mm2| novo_parts::pick_terminal(mm2, None));
    size_strip(tx, strip, blocks, size.map_or(5.2, |s| s.width_mm))?;
    if !with_blocks {
        tx.set_property(
            strip,
            novo_terminals::DIRECT_CONNECTION,
            Some(Value::Bool(true)),
        )?;
        return Ok(());
    }
    // Phoenix Contact UT 2,5 (3044076): operating range up to +110 C (maker data, as listed by
    // RS Components and the maker's certificate); the strip is judged against it in the heat gate.
    tx.set_property(strip, "max_ambient_c", Some(Value::Float(110.0)))?;
    for (kind, order) in [
        (novo_core::TerminalKind::Feedthrough, "3044076"),
        (novo_core::TerminalKind::Neutral, "3044089"),
        (novo_core::TerminalKind::ProtectiveEarth, "3044092"),
    ] {
        let order = size.and_then(|s| s.order_number(kind)).unwrap_or(order);
        let part = parts.catalog_part(tx, "Phoenix Contact", order)?;
        tx.update::<Device>(strip, |d| {
            d.properties.insert(
                novo_terminals::strip_part_key(kind),
                Value::Int(i64::try_from(part.0).expect("small id")),
            );
        })?;
    }
    Ok(())
}
