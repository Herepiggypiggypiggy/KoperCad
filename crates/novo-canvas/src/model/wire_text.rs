//! What a drawing writes on its wires besides the number (the cross-section, the colour code), and
//! whether a wire is drawn in its own colour. The project decides, so every reader sees the same.

use novo_core::{Project, Value, Wire};

use crate::Color;

/// Project property: `true` writes the cross-section on the wires.
pub const WIRE_SECTION_KEY: &str = "drawing.wire_section";
/// Project property: `true` writes the colour code on the wires.
pub const WIRE_COLOR_KEY: &str = "drawing.wire_color";
/// Project property: `true` draws a wire in the colour it has.
pub const WIRE_INK_KEY: &str = "drawing.wire_ink";

/// The choices of a project; all off draws the number alone, as ever.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WireTexts {
    pub section: bool,
    pub color: bool,
    pub ink: bool,
}

impl WireTexts {
    pub fn of_project(project: &Project) -> Self {
        let on = |key: &str| matches!(project.info().properties.get(key), Some(Value::Bool(true)));
        WireTexts {
            section: on(WIRE_SECTION_KEY),
            color: on(WIRE_COLOR_KEY),
            ink: on(WIRE_INK_KEY),
        }
    }

    /// The choices by property, to store them.
    pub fn properties(self) -> [(&'static str, bool); 3] {
        [
            (WIRE_SECTION_KEY, self.section),
            (WIRE_COLOR_KEY, self.color),
            (WIRE_INK_KEY, self.ink),
        ]
    }

    /// The text on `wire`: its number, then what the project adds (`12  1.5 BK`). Beside a run of
    /// `room` mm the whole text has no place on, the number stands alone. A wire that is a core
    /// of a cable takes what it has not said itself from the core.
    pub fn text(self, project: &Project, wire: &Wire, room: f32, height: f32) -> Option<String> {
        let number = wire.number.as_deref().filter(|n| !n.is_empty());
        let core = project
            .core_of_wire(wire.id)
            .and_then(|(cable, core)| project.cable(cable)?.cores.get(core));
        let mut details: Vec<String> = Vec::new();
        if self.section
            && let Some(mm2) = wire
                .cross_section_mm2
                .or(core.and_then(|c| c.cross_section_mm2))
        {
            details.push(mm2.to_string());
        }
        if self.color
            && let Some(code) = wire.color.as_deref().filter(|c| !c.is_empty())
        {
            details.push(code.to_owned());
        }
        if details.is_empty() {
            return number.map(str::to_owned);
        }
        let details = details.join(" ");
        let whole = match number {
            Some(n) => format!("{n}  {details}"),
            None => details,
        };
        let long = whole.chars().count() as f32 * height * crate::text::ADVANCE;
        if long > room {
            return number.map(str::to_owned);
        }
        Some(whole)
    }

    /// The colour to draw a wire in; `None` keeps the ink of the drawing (black, or no colour).
    pub fn ink(self, wire: &Wire) -> Option<Color> {
        self.ink
            .then(|| wire.color.as_deref().and_then(color_of))
            .flatten()
    }
}

/// The colour behind an IEC 60757 code, in a shade that reads on a white sheet and on a dark one.
/// Black is the ink itself, so it has none. Of a pair (`BUWH`) the first is drawn.
pub(super) fn color_of(code: &str) -> Option<Color> {
    let code: String = code
        .chars()
        .filter(char::is_ascii_alphabetic)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if matches!(code.as_str(), "GNYE" | "YEGN" | "PE") {
        return Some(Color::rgb(120, 165, 20));
    }
    Some(match code.get(..2)? {
        "BN" => Color::rgb(150, 90, 45),
        "RD" => Color::rgb(215, 45, 45),
        "OG" => Color::rgb(230, 125, 25),
        "YE" => Color::rgb(200, 165, 0),
        "GN" => Color::rgb(35, 150, 65),
        "BU" => Color::rgb(45, 115, 225),
        "VT" => Color::rgb(145, 80, 195),
        "GY" => Color::rgb(130, 130, 130),
        "WH" => Color::rgb(165, 165, 160),
        "PK" => Color::rgb(230, 110, 165),
        "TQ" => Color::rgb(20, 160, 165),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{Document, Endpoint, Point};

    fn wire(number: Option<&str>, color: Option<&str>, mm2: Option<f64>) -> (Document, Wire) {
        let mut doc = Document::new(Project::new("T"));
        let (id, _) = doc
            .transact("wire", |tx| {
                let page = tx.add_page("1")?;
                let a = tx.add_junction(page, Point::new(20.0, 40.0))?;
                let b = tx.add_junction(page, Point::new(120.0, 40.0))?;
                let id = tx.connect_on(page, Endpoint::junction(a), Endpoint::junction(b))?;
                tx.update::<Wire>(id, |w| {
                    w.number = number.map(Into::into);
                    w.color = color.map(Into::into);
                    w.cross_section_mm2 = mm2;
                })?;
                Ok(id)
            })
            .unwrap();
        let wire = doc.project().wire(id).unwrap().clone();
        (doc, wire)
    }

    #[test]
    fn a_wire_says_what_the_project_asks_for_and_what_there_is_room_for() {
        let all = WireTexts {
            section: true,
            color: true,
            ink: true,
        };
        let (doc, w) = wire(Some("12"), Some("BK"), Some(1.5));
        let text = |t: WireTexts, room| t.text(doc.project(), &w, room, 2.0);
        assert_eq!(text(WireTexts::default(), 80.0).as_deref(), Some("12"));
        assert_eq!(text(all, 80.0).as_deref(), Some("12  1.5 BK"));
        assert_eq!(text(all, 8.0).as_deref(), Some("12"), "a short run");
        assert_eq!(all.ink(&w), None, "black is the ink of the drawing");
        let (doc, w) = wire(None, Some("bu/wh"), None);
        assert_eq!(
            all.text(doc.project(), &w, 80.0, 2.0).as_deref(),
            Some("bu/wh")
        );
        assert!(all.ink(&w).is_some());
        assert_eq!(WireTexts::default().ink(&w), None);
        let (doc, w) = wire(None, None, None);
        assert_eq!(all.text(doc.project(), &w, 80.0, 2.0), None);
    }

    #[test]
    fn the_scene_follows_the_choice_and_paper_in_black_stays_black() {
        use crate::model::{ModelStyle, PageScene, PlaceholderArt};
        let (mut doc, w) = wire(Some("7"), Some("RD"), Some(2.5));
        let page = w.page;
        let look = |scene: &PageScene| {
            let item = scene.scene().get(crate::model::item_id(w.id)).unwrap();
            let color = item.primitives[0].stroke.unwrap().color;
            (item.labels[0].text.clone(), color)
        };
        let mut scene = PageScene::new(doc.project(), page, &PlaceholderArt);
        let ink = ModelStyle::default().wire.color;
        assert_eq!(look(&scene), ("7".to_owned(), ink));
        let (_, changes) = doc
            .transact("choice", |tx| {
                tx.set_info(|i| {
                    for key in [WIRE_SECTION_KEY, WIRE_INK_KEY] {
                        i.properties.insert(key.into(), Value::Bool(true));
                    }
                })
            })
            .unwrap();
        scene.apply(doc.project(), &changes, &PlaceholderArt);
        let (text, color) = look(&scene);
        assert_eq!(text, "7  2.5");
        assert_ne!(color, ink);
        let black = ModelStyle {
            wire_colors: false,
            ..ModelStyle::default()
        };
        scene.set_style(black, doc.project(), &PlaceholderArt);
        assert_eq!(look(&scene).1, ink);
    }
}
