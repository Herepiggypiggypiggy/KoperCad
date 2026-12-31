//! Conversions between model and canvas types, symbol artwork and the page style.

use super::*;

/// Model point to canvas vector.
pub fn vec(p: Point) -> Vec2 {
    Vec2::new(p.x as f32, p.y as f32)
}

/// Model placement to canvas placement. Both mirror about the local y axis
/// first and then rotate; the model's rotations are counter-clockwise on the
/// page, canvas angles are clockwise on screen.
pub fn placement(p: &novo_core::Placement) -> Placement {
    let rotation = angle(p.rotation);
    Placement {
        offset: vec(p.origin),
        rotation,
        mirror: p.mirrored,
        scale: 1.0,
    }
}

/// A model rotation (counter-clockwise on the page) as a canvas angle
/// (clockwise on screen).
pub fn angle(r: Rotation) -> f32 {
    match r {
        Rotation::R0 => 0.0,
        Rotation::R90 => -FRAC_PI_2,
        Rotation::R180 => -2.0 * FRAC_PI_2,
        Rotation::R270 => -3.0 * FRAC_PI_2,
    }
}

/// A model text anchor as a canvas anchor.
pub fn anchor(a: TextAnchor) -> Anchor {
    match a {
        TextAnchor::TopLeft => Anchor::TopLeft,
        TextAnchor::TopCenter => Anchor::TopCenter,
        TextAnchor::TopRight => Anchor::TopRight,
        TextAnchor::MiddleLeft => Anchor::CenterLeft,
        TextAnchor::MiddleCenter => Anchor::Center,
        TextAnchor::MiddleRight => Anchor::CenterRight,
        TextAnchor::BottomLeft => Anchor::BottomLeft,
        TextAnchor::BottomCenter => Anchor::BottomCenter,
        TextAnchor::BottomRight => Anchor::BottomRight,
    }
}

/// A canvas anchor as a model text anchor (the inverse of [`anchor`]).
pub fn text_anchor(a: Anchor) -> TextAnchor {
    match a {
        Anchor::TopLeft => TextAnchor::TopLeft,
        Anchor::TopCenter => TextAnchor::TopCenter,
        Anchor::TopRight => TextAnchor::TopRight,
        Anchor::CenterLeft => TextAnchor::MiddleLeft,
        Anchor::Center => TextAnchor::MiddleCenter,
        Anchor::CenterRight => TextAnchor::MiddleRight,
        Anchor::BottomLeft => TextAnchor::BottomLeft,
        Anchor::BottomCenter => TextAnchor::BottomCenter,
        Anchor::BottomRight => TextAnchor::BottomRight,
    }
}

/// Artwork for a symbol in symbol coordinates (mm, y down, unplaced).
pub trait SymbolArt {
    /// Primitives for the symbol, or `None` to fall back to the placeholder.
    fn artwork(&self, symbol: &SymbolInstance) -> Option<Vec<Primitive>>;

    /// What the artwork depends on. Instances with the same key share one
    /// drawing, so the same clamp type always looks exactly the same and is
    /// built once per page. The default is the symbol key plus the pin
    /// offsets; return `None` for art that depends on more (properties),
    /// which is then built per instance.
    fn cache_key(&self, symbol: &SymbolInstance) -> Option<ArtKey> {
        Some(ArtKey::of(symbol))
    }

    /// Fixed text of the artwork (the M in a motor circle, 3~), in symbol
    /// coordinates. The canvas applies the placement and keeps it readable
    /// (mirroring never mirrors glyphs), and draws it in the symbol colour.
    fn labels(&self, _symbol: &SymbolInstance) -> Vec<Label> {
        Vec::new()
    }

    /// The way a wire leaves pin `pin` as the library draws the symbol, in symbol coordinates,
    /// for a placed pin that stores no direction of its own.
    fn lead_direction(&self, _symbol: &SymbolInstance, _pin: u16) -> Option<novo_core::Direction> {
        None
    }

    /// Where the device tag goes, in symbol coordinates, and which point of
    /// the text box sits there. `None` puts it right of the pins.
    fn tag_anchor(&self, _symbol: &SymbolInstance) -> Option<(Vec2, Anchor)> {
        None
    }

    /// Whether the symbol shows its device's part and rating text under the
    /// tag (a transformer: type, voltages, power), see [`part_text_lines`].
    fn shows_part_text(&self, _symbol: &SymbolInstance) -> bool {
        false
    }
}

/// A cached symbol drawing in symbol coordinates.
#[derive(Clone)]
pub(super) struct LocalArt {
    pub(super) primitives: std::sync::Arc<[Primitive]>,
    pub(super) labels: std::sync::Arc<[Label]>,
}

/// Identity of a symbol drawing: its symbol key and pin offsets.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ArtKey {
    pub symbol: SymbolKey,
    pins: Vec<(u64, u64)>,
    /// Pin names: art that prints them differs between instances of one symbol.
    names: Vec<String>,
}

impl ArtKey {
    pub fn of(symbol: &SymbolInstance) -> Self {
        Self {
            symbol: symbol.symbol.clone(),
            pins: symbol
                .pins
                .iter()
                .map(|p| (p.offset.x.to_bits(), p.offset.y.to_bits()))
                .collect(),
            names: symbol.pins.iter().map(|p| p.name.clone()).collect(),
        }
    }
}

/// A box around the pins with a stub to each pin.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlaceholderArt;

impl PlaceholderArt {
    pub fn draw(symbol: &SymbolInstance, stroke: Stroke) -> Vec<Primitive> {
        let pins: Vec<Vec2> = symbol.pins.iter().map(|p| vec(p.offset)).collect();
        // A body centred on the symbol origin. Each pin sticks out 3 mm along
        // the axis it mainly lies on, and the body covers it on the other.
        let mut half = Vec2::splat(2.5);
        for p in &pins {
            let d = p.abs();
            if d.y >= d.x {
                half.x = half.x.max(d.x + 3.0);
                half.y = half.y.max(d.y - 3.0);
            } else {
                half.x = half.x.max(d.x - 3.0);
                half.y = half.y.max(d.y + 3.0);
            }
        }
        let c = Vec2::ZERO;
        let body = crate::Aabb::from_center(c, half);
        let mut out = vec![Primitive::stroked(Shape::rect(body.min, body.max), stroke)];
        for p in pins {
            if body.contains_point(p) {
                continue;
            }
            // Stub from the pin to the nearest point on the body outline.
            let q = p.clamp(body.min, body.max);
            out.push(Primitive::stroked(Shape::line(p, q), stroke));
        }
        out
    }
}

impl SymbolArt for PlaceholderArt {
    fn artwork(&self, _: &SymbolInstance) -> Option<Vec<Primitive>> {
        None
    }
}

/// Look of model objects on the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelStyle {
    pub symbol: Stroke,
    pub wire: Stroke,
    pub junction_radius: f32,
    /// Accent (copper) colour of junction dots: true junctions only, where
    /// three or more conductors meet.
    pub joint_color: Color,
    /// The cable's tag along its cores.
    /// Neutral: copper means "here", not "this is a cable".
    pub cable_color: Color,
    /// The wide sheath a cable core lies in: fainter than the tag, so the
    /// core wire stays the line the eye follows.
    pub cable_sheath: Color,
    /// Colour of the small dot where a wire lands on a pin (the wire
    /// colour, not the junction accent).
    pub pin_joint_color: Color,
    /// Radius of that dot, in mm (world size for now, not zoom-stable).
    pub pin_joint_radius: f32,
    /// Open ring on a wire ended unconnected ([`wire_end_glyph`]).
    pub wire_end_color: Color,
    /// Flag pole and pennant beside that ring.
    pub unconnected_color: Color,
    /// Whether a click on a wire's line picks the whole wire. Turn it off
    /// once the editor picks wires by corner and segment
    /// ([`PageScene::wire_part_at`]); a box still selects whole wires.
    pub wires_pick_whole: bool,
    /// Half-size (screen points, the same at every zoom) of the square shown
    /// on every wire corner; `0.0` draws none (print).
    pub corner_half: f32,
    /// Colour of a wire's corners.
    pub corner_color: Color,
    /// Colour of the wire part under the pointer or selected, and of the
    /// corners that belong to it.
    pub focus_color: Color,
    /// Radius of the ring, in mm; the flag scales with it (world size for
    /// now, not zoom-stable).
    pub wire_end_radius: f32,
    /// Radius of that ring on screen, in points: it keeps its size at every
    /// zoom ([`Handle::ring`]).
    pub wire_end_cap_px: f32,
    /// Smallest radius on screen, in points, of a junction dot: the dot is
    /// drawn at its size in mm, and at 57 % zoom that is under one pixel, so a
    /// solid copper dot of at least this size is drawn over it ([`Handle::dot`]);
    /// `0.0` draws none (print).
    pub junction_min_px: f32,
    /// The same for the dot where a wire lands on a pin (a connected end).
    pub pin_joint_min_px: f32,
    /// The drawing goes on paper or in a file: a text that is for the screen only stays out.
    pub paper: bool,
    pub tag_height: f32,
    pub tag_color: Color,
    /// Print the pin numbers (13, 14, A1, A2...) of device symbols beside their pins.
    pub pin_numbers: bool,
    /// Height of a pin number, mm.
    pub pin_number_height: f32,
    /// Colour of a pin number: a muted grey, so it is never mistaken for the blue wire number.
    pub pin_number_color: Color,
    /// Height of a wire number, mm.
    pub wire_number_height: f32,
    /// Fill of the sheet inside its outline (`None` leaves the canvas
    /// background showing, as on paper).
    pub sheet_fill: Option<Color>,
    /// Sheet outline, drawing frame and title text.
    pub frame_color: Color,
    /// Title block text and column numbers (stronger than the frame lines).
    pub sheet_text_color: Color,
    /// Cross-reference text next to symbols ([`SymbolNote`]).
    pub note_color: Color,
    /// A [`SymbolNote`] flagged as a warning.
    pub note_warning_color: Color,
    /// A spare contact of a contact table: present on the device, unused.
    pub note_dim_color: Color,
    /// Opacity (0 to 255) of a faded note ([`SymbolNote::fade`]).
    pub note_fade_alpha: u8,
    /// Whether a device with a part writes it next to its tag when it has no
    /// choice of its own (`show_part` on the device); Preferences sets it.
    pub part_numbers_default: bool,
    /// A wire may be drawn in its own colour when the project asks for it; off on black paper.
    pub wire_colors: bool,
    /// Wires coloured by what they are, on screen only.
    pub wire_key: Option<super::WireKey>,
}

impl Default for ModelStyle {
    fn default() -> Self {
        Self {
            symbol: Stroke::world(0.35, Color::rgb(20, 24, 32)),
            wire: Stroke::world(0.35, Color::rgb(30, 70, 200)),
            junction_radius: 0.7,
            joint_color: Color::rgb(176, 104, 56),
            cable_color: Color::rgb(168, 174, 186),
            cable_sheath: Color::rgb(198, 202, 210),
            pin_joint_color: Color::rgb(30, 70, 200),
            pin_joint_radius: 0.6,
            wire_end_color: Color::rgb(176, 104, 56),
            unconnected_color: Color::rgb(190, 120, 20),
            wires_pick_whole: true,
            corner_half: 2.5,
            corner_color: Color::rgb(30, 70, 200),
            focus_color: Color::rgb(255, 150, 30),
            wire_end_radius: 0.9,
            wire_end_cap_px: 4.0,
            junction_min_px: 2.8,
            pin_joint_min_px: 1.8,
            paper: false,
            tag_height: 2.5,
            tag_color: Color::rgb(20, 24, 32),
            pin_numbers: false,
            pin_number_height: 1.8,
            pin_number_color: Color::rgb(120, 126, 138),
            wire_number_height: 2.0,
            sheet_fill: None,
            frame_color: Color::rgb(90, 90, 90),
            sheet_text_color: Color::rgb(170, 170, 170),
            note_color: Color::rgb(60, 90, 140),
            note_warning_color: Color::rgb(190, 120, 20),
            note_dim_color: Color::rgb(150, 160, 175),
            note_fade_alpha: 70,
            part_numbers_default: true,
            wire_colors: true,
            wire_key: None,
        }
    }
}

/// Layers a page scene uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelLayers {
    /// An imported drawing (DXF) under everything else; see
    /// [`PageScene::set_underlay`].
    pub underlay: LayerId,
    pub frame: LayerId,
    pub wires: LayerId,
    pub symbols: LayerId,
    /// Text records (free texts and labels), above the symbols.
    pub texts: LayerId,
}

/// A key for symbols whose artwork is not known, so callers can count them.
pub fn is_placeholder(art: &dyn SymbolArt, sym: &SymbolInstance) -> bool {
    art.artwork(sym).is_none()
}

/// Convenience for tests and demos: a symbol key from a string.
pub fn key(s: &str) -> SymbolKey {
    SymbolKey(s.to_string())
}
