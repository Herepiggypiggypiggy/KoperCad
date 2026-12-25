//! How a project draws: the sizes of the tags and numbers and the weight of its lines. The project
//! decides, so the screen, the PDF and every reader show the same.

use novo_core::{Project, Value};

use super::ModelStyle;

/// The choices of a project. The default is the look every project has had.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawingLook {
    /// Height of a device tag, mm.
    pub tag: f32,
    /// Height of a wire number, mm.
    pub wire_number: f32,
    /// Height of a pin number, mm.
    pub pin_number: f32,
    /// How many times as wide as usual the lines of a symbol are.
    pub symbol_lines: f32,
    /// The same for a wire.
    pub wire_lines: f32,
    /// Radius of the bow with which a wire hops over one it crosses, mm; 0 draws them crossing.
    pub hop: f32,
}

/// The smallest and the largest height of a text, mm.
pub const LOOK_HEIGHTS: (f32, f32) = (1.5, 5.0);
/// The finest and the boldest line.
pub const LOOK_LINES: (f32, f32) = (0.5, 3.0);
/// No bow, and the largest.
pub const LOOK_HOP: (f32, f32) = (0.0, 2.0);

impl Default for DrawingLook {
    fn default() -> Self {
        let style = ModelStyle::default();
        DrawingLook {
            tag: style.tag_height,
            wire_number: style.wire_number_height,
            pin_number: style.pin_number_height,
            symbol_lines: 1.0,
            wire_lines: 1.0,
            hop: 0.0,
        }
    }
}

impl DrawingLook {
    fn fields(&mut self) -> [(&'static str, &mut f32, (f32, f32)); 6] {
        [
            ("drawing.tag_mm", &mut self.tag, LOOK_HEIGHTS),
            (
                "drawing.wire_number_mm",
                &mut self.wire_number,
                LOOK_HEIGHTS,
            ),
            ("drawing.pin_number_mm", &mut self.pin_number, LOOK_HEIGHTS),
            ("drawing.symbol_lines", &mut self.symbol_lines, LOOK_LINES),
            ("drawing.wire_lines", &mut self.wire_lines, LOOK_LINES),
            ("drawing.crossing_hop", &mut self.hop, LOOK_HOP),
        ]
    }

    pub fn of_project(project: &Project) -> Self {
        let mut look = DrawingLook::default();
        for (key, field, (low, high)) in look.fields() {
            #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
            let stored = match project.info().properties.get(key) {
                Some(Value::Float(n)) => *n as f32,
                Some(Value::Int(n)) => *n as f32,
                _ => continue,
            };
            if stored.is_finite() {
                *field = stored.clamp(low, high);
            }
        }
        look
    }

    /// The choices by property, to store them; `None` for what is as usual.
    pub fn properties(mut self) -> [(&'static str, Option<f64>); 6] {
        let mut usual = DrawingLook::default();
        let usual = usual.fields().map(|(_, value, _)| *value);
        let mut n = 0;
        self.fields().map(|(key, value, _)| {
            let same = (*value - usual[n]).abs() < 0.001;
            n += 1;
            // Two decimals: a height of 2.7 is stored as 2.7.
            let tidy = (f64::from(*value) * 100.0).round() / 100.0;
            (key, (!same).then_some(tidy))
        })
    }

    /// `style` with the sizes of this project. The lines of a symbol come with its artwork, so
    /// they are scaled where that is drawn.
    pub(super) fn on(self, style: &ModelStyle) -> ModelStyle {
        let usual = DrawingLook::default();
        let mut out = *style;
        // A picture can have sizes of its own (a thumbnail): only what the project chose changes.
        let set = |own: f32, was: f32, field: &mut f32| {
            if (own - was).abs() > 0.001 {
                *field = own;
            }
        };
        set(self.tag, usual.tag, &mut out.tag_height);
        set(
            self.wire_number,
            usual.wire_number,
            &mut out.wire_number_height,
        );
        set(
            self.pin_number,
            usual.pin_number,
            &mut out.pin_number_height,
        );
        out.wire.width *= self.wire_lines;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use novo_core::{DeviceTag, Document, Pin, Placement, Point};

    #[test]
    fn the_project_sets_the_sizes_of_its_drawings_and_undo_gives_them_back() {
        let mut doc = Document::default();
        let ((page, symbol), _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let device = tx.add_device(DeviceTag::parse("-K1")?, "")?;
                let pins = vec![Pin::new("A1", 0.0, 0.0), Pin::new("A2", 0.0, 16.0)];
                let at = Placement::at(Point::new(60.0, 60.0));
                let role = SymbolRole::Device { device, main: true };
                Ok((page, tx.place_symbol(page, "coil", at, pins, role)?))
            })
            .unwrap();
        let mut scene = PageScene::new(doc.project(), page, &PlaceholderArt);
        let seen = |scene: &PageScene| {
            let item = scene.scene().get(item_id(symbol)).unwrap();
            let tag = item.labels.iter().find(|l| l.text.contains("K1")).unwrap();
            let line = item.primitives.iter().find_map(|p| p.stroke).unwrap();
            (tag.height, line.width)
        };
        let usual = seen(&scene);
        let look = DrawingLook {
            tag: 3.5,
            symbol_lines: 2.0,
            ..DrawingLook::default()
        };
        let stored = look.properties();
        assert_eq!(stored.iter().filter(|(_, v)| v.is_some()).count(), 2);
        let (_, changes) = doc
            .transact("look", |tx| {
                tx.set_info(|info| {
                    for (key, value) in stored {
                        if let Some(value) = value {
                            info.properties.insert(key.into(), Value::Float(value));
                        }
                    }
                })
            })
            .unwrap();
        assert_eq!(DrawingLook::of_project(doc.project()), look);
        scene.apply(doc.project(), &changes, &PlaceholderArt);
        let now = seen(&scene);
        assert!(
            (now.0 - 3.5).abs() < 0.01 && (now.1 - 2.0 * usual.1).abs() < 0.001,
            "{now:?}"
        );
        let changes = doc.undo().unwrap().unwrap();
        scene.apply(doc.project(), &changes, &PlaceholderArt);
        assert_eq!(seen(&scene), usual);
    }
}
