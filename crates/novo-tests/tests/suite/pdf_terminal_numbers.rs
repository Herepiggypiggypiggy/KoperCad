//! A terminal number the screen shows is in the exports too (PC2-305: Export PDF left out the
//! numbers on breakers and contactor contacts, so the drawing could not be wired from).

use lopdf::Document as Pdf;
use novo_canvas::model::{ModelStyle, PageScene, item_id};
use novo_core::{DeviceTag, Document, PageId, Placement, Point, SymbolId, SymbolRole};
use novo_editor::art::LibraryArt;
use novo_pdf::{PdfOptions, export_pdf_with_art};
use novo_symbols::{Library, Pack};
use std::collections::BTreeMap;

/// One page per symbol of the library, each the main function of its own device.
fn every_symbol(library: &Library) -> (Document, Vec<(PageId, SymbolId, String)>) {
    let mut doc = Document::default();
    let mut placed = Vec::new();
    doc.transact("symbols", |tx| {
        for (i, symbol) in library.iter().enumerate() {
            let page = tx.add_page(format!("{}", i + 1))?;
            let device = tx.add_device(DeviceTag::parse(&format!("-Q{}", i + 1))?, "Device")?;
            let id = tx.place_symbol(
                page,
                symbol.id.as_str(),
                Placement::at(Point::new(200.0, 140.0)),
                novo_wiring::catalog::model_pins(symbol),
                SymbolRole::Device { device, main: true },
            )?;
            placed.push((page, id, symbol.id.clone()));
        }
        Ok(())
    })
    .expect("every library symbol can be placed");
    (doc, placed)
}

fn words(text: &str) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for word in text.split_whitespace() {
        *out.entry(word.to_string()).or_default() += 1;
    }
    out
}

/// The words of each page of the PDF.
fn pdf_words(doc: &Document, art: &LibraryArt, style: ModelStyle) -> Vec<BTreeMap<String, i64>> {
    let options = PdfOptions {
        style,
        ..PdfOptions::default()
    };
    let bytes = export_pdf_with_art(doc.project(), &options, art).expect("export");
    let pdf = Pdf::load_mem(&bytes).expect("a valid PDF");
    pdf.get_pages()
        .keys()
        .map(|page| words(&pdf.extract_text(&[*page]).expect("text")))
        .collect()
}

#[test]
fn every_terminal_number_on_screen_is_in_the_pdf_and_the_dxf() {
    for pack in [Pack::Iec, Pack::Nfpa] {
        let library = Library::shared(pack);
        let (doc, placed) = every_symbol(library);
        let art = LibraryArt::new(library, ModelStyle::default().symbol);
        // The screen as Preferences > Drawing has it by default.
        let screen = ModelStyle {
            pin_numbers: true,
            ..ModelStyle::default()
        };
        let paper = novo_pdf::print_style();
        let with = pdf_words(&doc, &art, paper);
        let without = pdf_words(
            &doc,
            &art,
            ModelStyle {
                pin_numbers: false,
                ..paper
            },
        );
        let mut missing = Vec::new();
        let mut numbered = 0;
        for (index, (page, id, symbol)) in placed.iter().enumerate() {
            let labels = |style: &ModelStyle| {
                let mut scene = PageScene::new(doc.project(), *page, &art);
                scene.set_style(*style, doc.project(), &art);
                let mut texts: Vec<String> = scene
                    .scene()
                    .get(item_id(*id))
                    .map(|i| i.labels.iter().map(|l| l.text.clone()).collect())
                    .unwrap_or_default();
                texts.sort();
                texts
            };
            let off = labels(&ModelStyle {
                pin_numbers: false,
                ..screen
            });
            let mut numbers = words(&labels(&screen).join(" "));
            for (word, count) in words(&off.join(" ")) {
                *numbers.entry(word).or_default() -= count;
            }
            let dxf = novo_interop::bridge::page_dxf(doc.project(), *page, &art, paper)
                .expect("the page exists");
            for (word, count) in numbers.into_iter().filter(|(_, n)| *n > 0) {
                numbered += 1;
                if !dxf.lines().any(|line| line.trim() == word) {
                    missing.push(format!("DXF {symbol}: `{word}`"));
                }
                let printed = with[index].get(&word).copied().unwrap_or(0)
                    - without[index].get(&word).copied().unwrap_or(0);
                if printed < count {
                    missing.push(format!("PDF {symbol}: `{word}` {printed} of {count}"));
                }
            }
        }
        assert!(numbered > 20, "{pack:?}: the check saw {numbered} numbers");
        assert!(missing.is_empty(), "{pack:?}:\n{}", missing.join("\n"));
    }
}
