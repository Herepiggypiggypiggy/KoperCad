//! The four Learn levels as metals: Lead, Tin, Aluminium, Koper (copper).
//! Each has a symbol, an atomic number and a surface: the Learn space paints
//! itself in the colours of the level you are in, and Koper, the highest, is
//! polished and gives off a glow. The Learn space is a branded surface, so
//! these colours stay as they are in the light theme too.

use egui::Color32;

/// How a level looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metal {
    /// `lead`, `tin`, `aluminium` or `koper` (the programme id).
    pub id: &'static str,
    /// Chemical symbol, shown large.
    pub symbol: &'static str,
    /// Atomic number, shown small.
    pub number: u8,
    /// The level, 1 to 4.
    pub level: u8,
    /// The ground of the whole screen when inside this level.
    pub ground: Color32,
    /// Cards and the detail panel.
    pub panel: Color32,
    /// Outline of cards and the detail panel.
    pub edge: Color32,
    /// The metal: wires, symbol, filled dots.
    pub accent: Color32,
    /// The metal, lighter: text and hairlines on dark.
    pub accent_light: Color32,
    /// The metal, dark: unfinished outlines and quiet text.
    pub dim: Color32,
    /// Text on the metal.
    pub on_accent: Color32,
    /// Quiet body text on the ground.
    pub text: Color32,
    /// Names and titles on the ground.
    pub ink: Color32,
    /// A light tile instead of a dark one (Aluminium).
    pub light_tile: bool,
    /// Polished: the glow and the sheen (Koper).
    pub glows: bool,
}

const LEAD: Metal = Metal {
    id: "lead",
    symbol: "Pb",
    number: 82,
    level: 1,
    ground: Color32::from_rgb(0x0D, 0x0D, 0x11),
    panel: Color32::from_rgb(0x14, 0x14, 0x1A),
    edge: Color32::from_rgb(0x2E, 0x30, 0x40),
    accent: Color32::from_rgb(0x8C, 0x92, 0xBD),
    accent_light: Color32::from_rgb(0xAA, 0xB0, 0xD6),
    dim: Color32::from_rgb(0x45, 0x48, 0x65),
    on_accent: Color32::from_rgb(0x14, 0x15, 0x1C),
    text: Color32::from_rgb(0x9A, 0x9F, 0xC2),
    ink: Color32::from_rgb(0xE8, 0xE9, 0xF2),
    light_tile: false,
    glows: false,
};

const TIN: Metal = Metal {
    id: "tin",
    symbol: "Sn",
    number: 50,
    level: 2,
    ground: Color32::from_rgb(0x0F, 0x0E, 0x0B),
    panel: Color32::from_rgb(0x1A, 0x19, 0x14),
    edge: Color32::from_rgb(0x47, 0x43, 0x3A),
    accent: Color32::from_rgb(0xD6, 0xCD, 0xB3),
    accent_light: Color32::from_rgb(0xF2, 0xEA, 0xD0),
    dim: Color32::from_rgb(0x6E, 0x68, 0x55),
    on_accent: Color32::from_rgb(0x22, 0x1F, 0x16),
    text: Color32::from_rgb(0xC8, 0xBF, 0xA4),
    ink: Color32::from_rgb(0xF4, 0xEE, 0xDC),
    light_tile: false,
    glows: false,
};

const ALUMINIUM: Metal = Metal {
    id: "aluminium",
    symbol: "Al",
    number: 13,
    level: 3,
    ground: Color32::from_rgb(0x0B, 0x0E, 0x11),
    panel: Color32::from_rgb(0x12, 0x17, 0x1C),
    edge: Color32::from_rgb(0x2A, 0x3A, 0x46),
    accent: Color32::from_rgb(0x84, 0xC5, 0xEC),
    accent_light: Color32::from_rgb(0xCF, 0xEC, 0xFA),
    dim: Color32::from_rgb(0x3F, 0x6E, 0x8C),
    on_accent: Color32::from_rgb(0x0D, 0x24, 0x31),
    text: Color32::from_rgb(0x9F, 0xC4, 0xDA),
    ink: Color32::from_rgb(0xEA, 0xF4, 0xFA),
    light_tile: true,
    glows: false,
};

const KOPER: Metal = Metal {
    id: "koper",
    symbol: "Cu",
    number: 29,
    level: 4,
    ground: Color32::from_rgb(0x0F, 0x0A, 0x07),
    panel: Color32::from_rgb(0x1A, 0x0F, 0x08),
    edge: Color32::from_rgb(0x8A, 0x4A, 0x22),
    accent: Color32::from_rgb(0xF0, 0x8A, 0x4B),
    accent_light: Color32::from_rgb(0xFF, 0xC7, 0xA0),
    dim: Color32::from_rgb(0x6A, 0x3A, 0x1C),
    on_accent: Color32::from_rgb(0x2A, 0x11, 0x05),
    text: Color32::from_rgb(0xE6, 0xB6, 0x93),
    ink: Color32::from_rgb(0xFF, 0xF1, 0xE2),
    light_tile: false,
    glows: true,
};

/// Not levels: the colours of the courses add-ons bring. Their pictures are in [`crate::addon_art`].
const IRON: Metal = Metal {
    id: "crane-kit",
    symbol: "",
    number: 0,
    level: 0,
    ground: Color32::from_rgb(0x10, 0x0B, 0x0A),
    panel: Color32::from_rgb(0x1D, 0x13, 0x11),
    edge: Color32::from_rgb(0x5A, 0x3A, 0x33),
    accent: Color32::from_rgb(0xD9, 0x73, 0x5F),
    accent_light: Color32::from_rgb(0xF4, 0xB5, 0xA6),
    dim: Color32::from_rgb(0x7A, 0x45, 0x3A),
    on_accent: Color32::from_rgb(0x2A, 0x0E, 0x08),
    text: Color32::from_rgb(0xCF, 0xA2, 0x98),
    ink: Color32::from_rgb(0xFB, 0xEA, 0xE6),
    light_tile: false,
    glows: false,
};

const SILVER: Metal = Metal {
    id: "mcc-kit",
    symbol: "",
    number: 0,
    level: 0,
    ground: Color32::from_rgb(0x0C, 0x0D, 0x0F),
    panel: Color32::from_rgb(0x16, 0x18, 0x1C),
    edge: Color32::from_rgb(0x45, 0x4B, 0x54),
    accent: Color32::from_rgb(0xC3, 0xCB, 0xD6),
    accent_light: Color32::from_rgb(0xEE, 0xF2, 0xF8),
    dim: Color32::from_rgb(0x63, 0x6B, 0x77),
    on_accent: Color32::from_rgb(0x14, 0x17, 0x1C),
    text: Color32::from_rgb(0xAE, 0xB6, 0xC2),
    ink: Color32::from_rgb(0xF4, 0xF6, 0xFA),
    light_tile: false,
    glows: false,
};

const SILICON: Metal = Metal {
    id: "plc-kit",
    symbol: "",
    number: 0,
    level: 0,
    ground: Color32::from_rgb(0x0C, 0x0B, 0x12),
    panel: Color32::from_rgb(0x16, 0x14, 0x2A),
    edge: Color32::from_rgb(0x40, 0x3A, 0x6B),
    accent: Color32::from_rgb(0x9D, 0x8C, 0xF2),
    accent_light: Color32::from_rgb(0xCD, 0xC3, 0xFF),
    dim: Color32::from_rgb(0x56, 0x49, 0x9C),
    on_accent: Color32::from_rgb(0x13, 0x0E, 0x30),
    text: Color32::from_rgb(0xAC, 0xA4, 0xD6),
    ink: Color32::from_rgb(0xEF, 0xEC, 0xFF),
    light_tile: false,
    glows: false,
};

const CHROMIUM: Metal = Metal {
    id: "conveyor-kit",
    symbol: "",
    number: 0,
    level: 0,
    ground: Color32::from_rgb(0x09, 0x0F, 0x0B),
    panel: Color32::from_rgb(0x10, 0x1C, 0x14),
    edge: Color32::from_rgb(0x2F, 0x5A, 0x3D),
    accent: Color32::from_rgb(0x6F, 0xCB, 0x8C),
    accent_light: Color32::from_rgb(0xB4, 0xEB, 0xC4),
    dim: Color32::from_rgb(0x3B, 0x73, 0x50),
    on_accent: Color32::from_rgb(0x06, 0x20, 0x0F),
    text: Color32::from_rgb(0x9C, 0xC6, 0xA9),
    ink: Color32::from_rgb(0xE8, 0xF7, 0xED),
    light_tile: false,
    glows: false,
};

const TITANIUM: Metal = Metal {
    id: "process-pumping",
    symbol: "",
    number: 0,
    level: 0,
    ground: Color32::from_rgb(0x08, 0x0E, 0x12),
    panel: Color32::from_rgb(0x0F, 0x1C, 0x23),
    edge: Color32::from_rgb(0x2B, 0x56, 0x6B),
    accent: Color32::from_rgb(0x5F, 0xBF, 0xE3),
    accent_light: Color32::from_rgb(0xB0, 0xE4, 0xF7),
    dim: Color32::from_rgb(0x33, 0x6F, 0x87),
    on_accent: Color32::from_rgb(0x05, 0x20, 0x2C),
    text: Color32::from_rgb(0x98, 0xC0, 0xD0),
    ink: Color32::from_rgb(0xE6, 0xF5, 0xFB),
    light_tile: false,
    glows: false,
};

const ZINC: Metal = Metal {
    id: "building-kit",
    symbol: "",
    number: 0,
    level: 0,
    ground: Color32::from_rgb(0x0F, 0x0E, 0x09),
    panel: Color32::from_rgb(0x1D, 0x1B, 0x10),
    edge: Color32::from_rgb(0x5C, 0x54, 0x30),
    accent: Color32::from_rgb(0xD5, 0xC4, 0x6A),
    accent_light: Color32::from_rgb(0xF1, 0xE6, 0xA8),
    dim: Color32::from_rgb(0x7C, 0x71, 0x38),
    on_accent: Color32::from_rgb(0x24, 0x1F, 0x05),
    text: Color32::from_rgb(0xC6, 0xBD, 0x8E),
    ink: Color32::from_rgb(0xF8, 0xF4, 0xDC),
    light_tile: false,
    glows: false,
};

const LITHIUM: Metal = Metal {
    id: "controllers",
    symbol: "",
    number: 0,
    level: 0,
    ground: Color32::from_rgb(0x11, 0x09, 0x0F),
    panel: Color32::from_rgb(0x20, 0x10, 0x1A),
    edge: Color32::from_rgb(0x62, 0x33, 0x52),
    accent: Color32::from_rgb(0xE5, 0x7B, 0xB7),
    accent_light: Color32::from_rgb(0xF7, 0xBB, 0xDB),
    dim: Color32::from_rgb(0x8A, 0x46, 0x6E),
    on_accent: Color32::from_rgb(0x2C, 0x09, 0x20),
    text: Color32::from_rgb(0xD0, 0xA0, 0xBB),
    ink: Color32::from_rgb(0xFB, 0xE9, 0xF3),
    light_tile: false,
    glows: false,
};

const OTHER: Metal = Metal {
    id: "addon",
    symbol: "",
    number: 0,
    level: 0,
    ground: Color32::from_rgb(0x09, 0x0E, 0x0D),
    panel: Color32::from_rgb(0x11, 0x1A, 0x18),
    edge: Color32::from_rgb(0x28, 0x45, 0x40),
    accent: Color32::from_rgb(0x6F, 0xC3, 0xAE),
    accent_light: Color32::from_rgb(0xB5, 0xE6, 0xD9),
    dim: Color32::from_rgb(0x3A, 0x6B, 0x60),
    on_accent: Color32::from_rgb(0x07, 0x1F, 0x1A),
    text: Color32::from_rgb(0x9C, 0xC4, 0xBB),
    ink: Color32::from_rgb(0xE8, 0xF6, 0xF2),
    light_tile: false,
    glows: false,
};

const ABSENT: Metal = Metal {
    id: "absent",
    symbol: "",
    number: 0,
    level: 0,
    ground: Color32::from_rgb(0x0F, 0x0F, 0x10),
    panel: Color32::from_rgb(0x17, 0x18, 0x1A),
    edge: Color32::from_rgb(0x3C, 0x3F, 0x42),
    accent: Color32::from_rgb(0x8D, 0x92, 0x96),
    accent_light: Color32::from_rgb(0xC9, 0xCD, 0xD0),
    dim: Color32::from_rgb(0x5A, 0x5F, 0x63),
    on_accent: Color32::from_rgb(0x10, 0x12, 0x13),
    text: Color32::from_rgb(0xA9, 0xAD, 0xB1),
    ink: Color32::from_rgb(0xD6, 0xD9, 0xDB),
    light_tile: false,
    glows: false,
};

/// The look of one add-on's course, by add-on id.
pub fn addon(id: &str) -> Metal {
    [IRON, SILVER, SILICON, CHROMIUM, TITANIUM, ZINC, LITHIUM]
        .into_iter()
        .find(|m| m.id == id)
        .unwrap_or(OTHER)
}

/// The same card grayed, for an add-on that is not there.
pub fn absent() -> Metal {
    ABSENT
}

/// The four, lowest first.
pub const METALS: [Metal; 4] = [LEAD, TIN, ALUMINIUM, KOPER];

/// The look of a programme by id; Koper's copper for one that is not a level.
pub fn metal(id: &str) -> Metal {
    METALS.into_iter().find(|m| m.id == id).unwrap_or(KOPER)
}

/// Whether `id` is one of the four levels.
pub fn is_level(id: &str) -> bool {
    METALS.iter().any(|m| m.id == id)
}

/// Pale face of the Aluminium tile.
pub const ALUMINIUM_FACE: egui::Color32 = egui::Color32::from_rgb(0xE4, 0xEC, 0xF1);
/// Brighter top of the Aluminium tile's sheen.
pub const ALUMINIUM_SHEEN: egui::Color32 = egui::Color32::from_rgb(0xEA, 0xF6, 0xFD);
/// Soft shadow under a tile.
pub const TILE_SHADOW: egui::Color32 = egui::Color32::from_black_alpha(110);
/// Faint sheen across the Koper tile.
pub const KOPER_SHEEN: egui::Color32 = egui::Color32::from_rgba_premultiplied(7, 7, 7, 7);
/// Bright glint at the top of a polished tile.
pub const GLINT: egui::Color32 = egui::Color32::WHITE;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_levels_in_order_and_only_koper_glows() {
        assert_eq!(METALS.map(|m| m.level), [1, 2, 3, 4]);
        assert_eq!(METALS.iter().filter(|m| m.glows).count(), 1);
        assert!(metal("koper").glows);
        assert_eq!(metal("lead").symbol, "Pb");
        assert!(is_level("tin") && !is_level("gold"));
    }

    #[test]
    fn every_add_on_course_has_its_own_colour_and_a_gray_twin() {
        let ids = [
            "crane-kit",
            "mcc-kit",
            "plc-kit",
            "conveyor-kit",
            "process-pumping",
            "building-kit",
            "controllers",
        ];
        let colours: std::collections::HashSet<Color32> =
            ids.iter().map(|i| addon(i).accent).collect();
        assert_eq!(colours.len(), ids.len());
        assert!(ids.iter().all(|i| addon(i).accent != absent().accent));
    }

    #[test]
    fn lead_and_aluminium_are_not_alike() {
        let (l, a) = (metal("lead"), metal("aluminium"));
        assert_ne!(l.accent, a.accent);
        assert!(a.light_tile && !l.light_tile);
    }
}
