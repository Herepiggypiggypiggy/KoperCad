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
    fn lead_and_aluminium_are_not_alike() {
        let (l, a) = (metal("lead"), metal("aluminium"));
        assert_ne!(l.accent, a.accent);
        assert!(a.light_tile && !l.light_tile);
    }
}
