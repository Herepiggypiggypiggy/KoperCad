//! Fonts: Inter for interface text, Phosphor for icons.
//!
//! Inter (SIL Open Font License, see `assets/fonts/Inter-LICENSE.txt`) is
//! bundled in the binary, so text looks the same on every machine and needs
//! nothing installed. The bundled files are Inter 4.1 subset with
//! `pyftsubset --unicodes="U+0000-DFFF,U+F900-FFFF" --layout-features='*'`,
//! which drops Inter's private use glyphs so Phosphor's icons show instead. egui's own fonts stay behind it as fallbacks for symbols
//! and emoji Inter lacks.

use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");

/// Font family for headings and other emphasised text.
pub fn strong_family() -> FontFamily {
    FontFamily::Name("novo-strong".into())
}

/// A font file the person put in their font pack folder, to be tried after the bundled fonts
/// for characters they lack (Chinese, Japanese, Korean).
#[derive(Debug, Clone)]
pub struct PackFont {
    /// The file name, used as the font's name.
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Whether `bytes` is a font egui can draw with (TrueType or OpenType, a collection counts by
/// its first font). A damaged or other file must never reach egui, which would panic on it.
pub fn is_usable_font(bytes: &[u8]) -> bool {
    ttf_parser::Face::parse(bytes, 0).is_ok()
}

/// egui's default fonts with Inter in front and Phosphor icons mixed in.
pub fn definitions() -> FontDefinitions {
    definitions_with(&[])
}

/// [`definitions`] plus the fonts of the optional font pack, tried after the bundled ones (so
/// the look of every character the bundled fonts have does not change) and before nothing else.
pub fn definitions_with(pack: &[PackFont]) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "inter".into(),
        Arc::new(FontData::from_static(INTER_REGULAR)),
    );
    fonts.font_data.insert(
        "inter-semibold".into(),
        Arc::new(FontData::from_static(INTER_SEMIBOLD)),
    );

    let fallbacks = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter".into());
    let mut strong = vec!["inter-semibold".to_owned()];
    strong.extend(fallbacks);
    for (i, font) in pack.iter().filter(|f| is_usable_font(&f.bytes)).enumerate() {
        let key = format!("pack-{i}-{}", font.name);
        fonts.font_data.insert(
            key.clone(),
            Arc::new(FontData::from_owned(font.bytes.clone())),
        );
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(family).or_default().push(key.clone());
        }
        strong.push(key);
    }
    fonts.families.insert(strong_family(), strong);

    // Icons resolve in ordinary text, so `format!("{} Save", icons::FLOPPY_DISK)`
    // just works. The bundled Inter is subset to leave out the private use
    // area, where it would otherwise shadow Phosphor's icons.
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    if let Some(strong) = fonts.families.get_mut(&strong_family()) {
        strong.push("phosphor".into());
    }
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_font_is_added_behind_the_bundled_fonts_and_junk_is_left_out() {
        let inter = INTER_REGULAR.to_vec();
        let pack = [
            PackFont {
                name: "good.ttf".into(),
                bytes: inter,
            },
            PackFont {
                name: "junk.ttf".into(),
                bytes: b"not a font".to_vec(),
            },
        ];
        let fonts = definitions_with(&pack);
        let proportional = &fonts.families[&FontFamily::Proportional];
        assert_eq!(proportional[0], "inter", "the bundled font stays first");
        assert!(proportional.iter().any(|n| n == "pack-0-good.ttf"));
        assert!(!fonts.font_data.keys().any(|k| k.contains("junk")));
        assert!(
            fonts.families[&strong_family()]
                .iter()
                .any(|n| n == "pack-0-good.ttf")
        );
        // Without a pack the result is what it was.
        assert!(
            !definitions()
                .font_data
                .keys()
                .any(|k| k.starts_with("pack-"))
        );
    }
}
