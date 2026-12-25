//! Texts of the drawing in a second language: free texts, page titles, descriptions and the
//! captions of the title block. The project keeps the translations (the table reports use too) and
//! says whether they stand in place of what was typed or under it. What was typed never changes:
//! switching the language off shows the drawing as it was drawn.

use std::collections::BTreeMap;

use novo_core::{Project, Value};
use serde::Deserialize;

/// Project property: the code of the language the drawings show (`nl`); none shows the texts as
/// they were typed.
pub const DRAWING_LANGUAGE_KEY: &str = "drawing.language";
/// Project property: `true` shows the typed text with the translation under it.
pub const DRAWING_BOTH_KEY: &str = "drawing.language_both";
/// The project's translation table, shared with the reports (`novo_reports::i18n`).
const TABLE_KEY: &str = "i18n.table";

/// The captions of the standard title block and tables: English, Dutch, German, French. A caption
/// column holds 18 letters.
const CAPTIONS: &[[&str; 4]] = &[
    ["Project", "Project", "Projekt", "Projet"],
    ["Page", "Pagina", "Seite", "Page"],
    [
        "Page title",
        "Paginatitel",
        "Seitentitel",
        "Titre de la page",
    ],
    ["Sheet", "Blad", "Blatt", "Feuille"],
    ["Structure", "Structuur", "Struktur", "Structure"],
    ["Revision", "Revisie", "Revision", "Révision"],
    [
        "Drawn / checked",
        "Getek. / gecontr.",
        "Gez. / gepr.",
        "Dessiné / vérifié",
    ],
    ["Drawn", "Getekend", "Gezeichnet", "Dessiné"],
    ["Checked", "Gecontroleerd", "Geprüft", "Vérifié"],
    ["Company", "Bedrijf", "Firma", "Entreprise"],
    ["Customer", "Klant", "Kunde", "Client"],
    ["Order no.", "Ordernummer", "Auftragsnr.", "N° de commande"],
    [
        "Drawing no.",
        "Tekeningnummer",
        "Zeichnungsnr.",
        "N° de plan",
    ],
    ["Rev", "Rev", "Rev", "Rév"],
    ["Date", "Datum", "Datum", "Date"],
    ["By", "Door", "Von", "Par"],
    ["Changed", "Gewijzigd", "Änderung", "Modification"],
    ["Circuits", "Groepen", "Stromkreise", "Circuits"],
    ["{n} of {m}", "{n} van {m}", "{n} von {m}", "{n} sur {m}"],
];

/// One language of the table, as far as a drawing needs it.
#[derive(Deserialize)]
struct Entries {
    code: String,
    #[serde(default)]
    entries: BTreeMap<String, String>,
}

/// The language the drawings of a project show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawingLanguage {
    pub code: String,
    /// The typed text stays, with the translation under it.
    pub both: bool,
    entries: BTreeMap<String, String>,
}

impl DrawingLanguage {
    /// `None` when the drawings show what was typed.
    pub fn of_project(project: &Project) -> Option<Self> {
        let props = &project.info().properties;
        let text = |key: &str| match props.get(key) {
            Some(Value::Text(t)) if !t.trim().is_empty() => Some(t.trim()),
            _ => None,
        };
        let code = text(DRAWING_LANGUAGE_KEY)?.to_owned();
        let entries = text(TABLE_KEY)
            .and_then(|t| serde_json::from_str::<Vec<Entries>>(t).ok())
            .and_then(|list| list.into_iter().find(|l| l.code == code))
            .map(|l| l.entries)
            .unwrap_or_default();
        Some(DrawingLanguage {
            code,
            both: matches!(props.get(DRAWING_BOTH_KEY), Some(Value::Bool(true))),
            entries,
        })
    }

    /// The translation of a typed text, if the project has one that says something else.
    pub fn translation(&self, typed: &str) -> Option<&str> {
        self.entries
            .get(typed)
            .or_else(|| self.entries.get(typed.trim()))
            .map(String::as_str)
            .filter(|t| !t.is_empty() && *t != typed)
    }

    /// What to draw for a typed text; `between` separates the two when both are shown.
    pub fn shown(&self, typed: &str, between: &str) -> String {
        match self.translation(typed) {
            Some(t) if self.both => format!("{typed}{between}{t}"),
            Some(t) => t.to_owned(),
            None => typed.to_owned(),
        }
    }

    /// A caption of the title block. Beside a drawing in two languages it stays as it is: there is
    /// no room for two.
    pub fn caption(&self, english: &str) -> String {
        if self.both {
            return english.to_owned();
        }
        if let Some(own) = self.translation(english) {
            return own.to_owned();
        }
        let column = match self.code.as_str() {
            "nl" => 1,
            "de" => 2,
            "fr" => 3,
            _ => 0,
        };
        CAPTIONS
            .iter()
            .find(|row| row[0] == english)
            .map_or(english, |row| row[column])
            .to_owned()
    }
}

/// [`DrawingLanguage::shown`] with no language chosen.
pub(super) fn shown(language: Option<&DrawingLanguage>, typed: &str, between: &str) -> String {
    language.map_or_else(|| typed.to_owned(), |l| l.shown(typed, between))
}

/// [`DrawingLanguage::caption`] with no language chosen.
pub(super) fn caption(language: Option<&DrawingLanguage>, english: &str) -> String {
    language.map_or_else(|| english.to_owned(), |l| l.caption(english))
}

/// Every typed text the drawings of a project show, once each, in the order of the pages: page
/// titles, device descriptions written on the drawing, free texts and the texts that show a property
/// (a function text). Numbers and tags are not texts to translate.
pub fn drawing_texts(project: &Project) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut add = |text: &str| {
        let words = text.chars().filter(|c| c.is_alphabetic()).count() >= 2;
        if words && !text.starts_with(['-', '=', '+']) && seen.insert(text.to_owned()) {
            out.push(text.to_owned());
        }
    };
    for page in project.pages_in_order() {
        add(page.title.trim());
        if super::function_row_on(page) {
            for (_, device) in super::function_circuits(project, page.id) {
                add((project.device(device)).map_or("", |d| d.description.trim()));
            }
        }
        for id in project.page_contents(page.id).symbols {
            let device = project.symbol(id).and_then(|s| s.device());
            if let Some(device) = device.filter(|&d| super::description_wanted(project, d))
                && let Some(device) = project.device(device)
            {
                add(device.description.trim());
            }
        }
        for id in project.page_contents(page.id).texts {
            let Some(text) = project.text(id) else {
                continue;
            };
            // An address in a code is nothing to translate.
            if super::page_shape(text)
                .is_some_and(|s| s.kind == novo_symbols::page_shape::ShapeKind::Qr)
            {
                continue;
            }
            if matches!(
                text.content,
                novo_core::TextContent::Literal { .. } | novo_core::TextContent::Property { .. }
            ) {
                let words = project.text_string(id).unwrap_or_default();
                let table = super::page_shape(text)
                    .is_some_and(|s| s.kind == novo_symbols::page_shape::ShapeKind::Table);
                if table {
                    let cells = novo_symbols::page_table::Cells::parse(&words);
                    cells.rows.iter().flatten().for_each(|cell| add(cell));
                } else {
                    add(&words);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{PageScene, PlaceholderArt, item_id};
    use novo_core::{Document, PageId, Point, TextContent, TextId, TextPlacement};

    const TABLE: &str = r#"[{"code":"nl","name":"","entries":{"Main supply":"Hoofdvoeding","Pump":"Pomp"}},
        {"code":"de","entries":{}}]"#;

    fn drawn() -> (Document, PageId, TextId) {
        let mut doc = Document::new(Project::new("P"));
        let (ids, _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                tx.update::<novo_core::Page>(page, |p| p.title = "Main supply".into())?;
                let text = tx.add_text(
                    page,
                    TextContent::Literal {
                        text: "Pump".into(),
                    },
                    TextPlacement {
                        offset: Point::new(50.0, 50.0),
                        ..Default::default()
                    },
                    None,
                )?;
                Ok((page, text))
            })
            .unwrap();
        (doc, ids.0, ids.1)
    }

    fn set(doc: &mut Document, code: &str, both: bool) -> novo_core::ChangeSet {
        doc.transact("language", |tx| {
            tx.set_info(|i| {
                let p = &mut i.properties;
                p.insert(TABLE_KEY.into(), Value::Text(TABLE.into()));
                p.insert(DRAWING_LANGUAGE_KEY.into(), Value::Text(code.into()));
                p.insert(DRAWING_BOTH_KEY.into(), Value::Bool(both));
            })
        })
        .unwrap()
        .1
    }

    #[test]
    fn a_drawing_follows_the_language_and_comes_back() {
        let (mut doc, page, text) = drawn();
        let mut scene = PageScene::new(doc.project(), page, &PlaceholderArt);
        let free = |s: &PageScene| s.scene().get(item_id(text)).unwrap().labels[0].text.clone();
        let frame = |s: &PageScene, what: &str| {
            let item = s.scene().get(item_id(page)).unwrap();
            item.labels.iter().any(|l| l.text.contains(what))
        };
        assert_eq!(free(&scene), "Pump");
        let changes = set(&mut doc, "nl", false);
        assert!(scene.apply(doc.project(), &changes, &PlaceholderArt));
        assert_eq!(free(&scene), "Pomp");
        assert!(frame(&scene, "Hoofdvoeding") && !frame(&scene, "Main supply"));
        assert!(frame(&scene, "Pagina") && frame(&scene, "1 van 1"));
        let changes = set(&mut doc, "nl", true);
        scene.apply(doc.project(), &changes, &PlaceholderArt);
        assert_eq!(free(&scene), "Pump\nPomp");
        assert!(frame(&scene, "Main supply / Hoofdvoeding"));
        // What was typed is what the project keeps.
        assert_eq!(doc.project().text_string(text).as_deref(), Some("Pump"));
        let changes = set(&mut doc, "", false);
        scene.apply(doc.project(), &changes, &PlaceholderArt);
        assert_eq!(free(&scene), "Pump");
    }

    #[test]
    fn a_text_without_a_translation_shows_as_typed() {
        let (mut doc, page, text) = drawn();
        set(&mut doc, "de", true);
        let scene = PageScene::new(doc.project(), page, &PlaceholderArt);
        assert_eq!(
            scene.scene().get(item_id(text)).unwrap().labels[0].text,
            "Pump"
        );
    }

    #[test]
    fn the_texts_to_translate_are_words_and_each_is_there_once() {
        let (mut doc, page, _) = drawn();
        doc.transact("more", |tx| {
            for words in ["Pump", "24 V", "-K1", "Reset"] {
                tx.add_text(
                    page,
                    TextContent::Literal { text: words.into() },
                    TextPlacement::default(),
                    None,
                )?;
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(
            drawing_texts(doc.project()),
            ["Main supply", "Pump", "Reset"]
        );
    }

    #[test]
    fn captions_fit_their_column() {
        for row in CAPTIONS.iter().filter(|r| !r[0].contains('{')) {
            for text in row {
                assert!(text.chars().count() <= 18, "{text}");
            }
        }
    }
}
