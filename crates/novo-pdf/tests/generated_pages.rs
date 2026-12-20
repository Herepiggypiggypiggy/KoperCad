//! Generated pages (reports) print as one PDF page per report sheet.

use lopdf::{Document as Pdf, Object};
use novo_core::{DeviceTag, Document, Page, PageId, PageKind, Point, TextContent, TextPlacement};
use novo_pdf::{PageSet, PdfOptions, export_pdf};
use novo_reports::LiveReports;
use novo_tests::motor_starter;

/// The Gate 1 starter plus a device list on page "20" long enough for
/// three A3 sheets, and a page "21" with an unknown generator.
fn project() -> (Document, PageId, PageId) {
    let mut doc = Document::default();
    motor_starter(&mut doc).expect("fixture builds");
    let ((devices, unknown), _) = doc
        .transact("Report pages", |tx| {
            let generated = |generator: &str| PageKind::Generated {
                generator: generator.into(),
            };
            let devices = tx.add_page("20")?;
            tx.update::<Page>(devices, |p| {
                p.title = "Devices".into();
                p.kind = generated("devices");
            })?;
            let unknown = tx.add_page("21")?;
            tx.update::<Page>(unknown, |p| p.kind = generated("no-such-report"))?;
            for i in 1..=80 {
                tx.add_device(DeviceTag::parse(&format!("=A9-K{i}"))?, "Relay")?;
            }
            Ok((devices, unknown))
        })
        .expect("pages");
    (doc, devices, unknown)
}

fn parse(bytes: &[u8]) -> Pdf {
    Pdf::load_mem(bytes).expect("the export parses as a PDF")
}

fn content(pdf: &Pdf, n: usize) -> String {
    let id = pdf.get_pages()[&(n as u32)];
    String::from_utf8_lossy(&pdf.get_page_content(id)).into_owned()
}

fn labels(pdf: &Pdf) -> Vec<String> {
    let catalog = pdf.catalog().unwrap();
    let labels = catalog.get(b"PageLabels").unwrap().as_dict().unwrap();
    let nums = labels.get(b"Nums").unwrap().as_array().unwrap();
    nums.chunks(2)
        .map(|pair| {
            let dict = match &pair[1] {
                Object::Reference(r) => pdf.get_dictionary(*r).unwrap(),
                Object::Dictionary(d) => d,
                other => panic!("label {other:?}"),
            };
            let prefix = dict.get(b"P").unwrap().as_str().unwrap();
            String::from_utf8_lossy(prefix).into_owned()
        })
        .collect()
}

#[test]
fn a_generated_page_prints_one_pdf_page_per_sheet() {
    let (doc, devices, _) = project();
    let expected = LiveReports::standard().sheets_of_page(doc.project(), devices);
    assert_eq!(expected.len(), 3, "the fixture needs three sheets");

    let pdf = parse(&export_pdf(doc.project(), &PdfOptions::default()).unwrap());
    // Two schematic pages, three sheets of 20, the empty frame of 21.
    assert_eq!(pdf.get_pages().len(), 6);
    assert_eq!(labels(&pdf), ["1", "2", "20a", "20b", "20c", "21"]);
    let toc = pdf.get_toc().expect("outline");
    let titles: Vec<&str> = toc.toc.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "1  Main circuit",
            "2  Control circuit",
            "20a  Devices",
            "20b  Devices",
            "20c  Devices",
            "21",
        ]
    );

    // Each sheet holds its own rows and its own "page n / 3".
    for (k, n) in [(1, 3), (2, 4), (3, 5)] {
        let c = content(&pdf, n);
        assert!(c.contains(&format!("(page {k} / 3) Tj")), "sheet {k}");
        assert!(c.contains("(Device list"), "heading on sheet {k}");
        // The title block names the sheet and counts within page 20.
        let name = ["20a", "20b", "20c"][k - 1];
        assert!(
            c.contains(&format!("({name}  Devices) Tj")),
            "name on sheet {k}"
        );
        assert!(c.contains(&format!("({k} of 3) Tj")), "n of m on sheet {k}");
    }
    // Schematic pages count schematic pages only; 21 is a section of one.
    assert!(content(&pdf, 2).contains("(2 of 2) Tj"));
    assert!(content(&pdf, 6).contains("(1 of 1) Tj"));
    assert!(content(&pdf, 3).contains("(=A9-K1) Tj"));
    assert!(content(&pdf, 5).contains("(=A9-K80) Tj"));
    assert!(!content(&pdf, 3).contains("(=A9-K80) Tj"));
    // The unknown report prints an empty frame, no table.
    assert!(!content(&pdf, 6).contains("(Device list"));
}

#[test]
fn report_headers_print_in_helvetica_bold() {
    let (doc, _, _) = project();
    let pdf = parse(&export_pdf(doc.project(), &PdfOptions::default()).unwrap());
    let fonts = |n: u32| -> Vec<Vec<u8>> {
        let page = pdf.get_dictionary(pdf.get_pages()[&n]).unwrap();
        let resources = match page.get(b"Resources").unwrap() {
            Object::Reference(r) => pdf.get_dictionary(*r).unwrap(),
            Object::Dictionary(d) => d,
            other => panic!("resources {other:?}"),
        };
        let fonts = match resources.get(b"Font").unwrap() {
            Object::Reference(r) => pdf.get_dictionary(*r).unwrap(),
            Object::Dictionary(d) => d,
            other => panic!("fonts {other:?}"),
        };
        fonts.iter().map(|(name, _)| name.clone()).collect()
    };
    // A schematic page has no bold text; a report sheet's header row does.
    assert_eq!(fonts(1), [b"F1".to_vec()]);
    assert_eq!(fonts(3), [b"F1".to_vec(), b"F3".to_vec()]);
    let c = content(&pdf, 3);
    assert!(c.contains("/F3 1 Tf"), "{c}");
    let bold = pdf
        .objects
        .values()
        .filter_map(|o| o.as_dict().ok())
        .filter(|d| d.get(b"BaseFont").and_then(Object::as_name).ok() == Some(b"Helvetica-Bold"))
        .count();
    assert_eq!(bold, 1, "one shared Helvetica-Bold font object");
}

#[test]
fn sheet_bookmarks_name_what_each_sheet_shows() {
    let (mut doc, _, _) = project();
    doc.transact("Terminal page", |tx| {
        let page = tx.add_page("30")?;
        tx.update::<Page>(page, |p| {
            p.title = "Terminals".into();
            p.kind = PageKind::Generated {
                generator: "terminals".into(),
            };
        })
    })
    .expect("page");
    let pdf = parse(&export_pdf(doc.project(), &PdfOptions::default()).unwrap());
    let toc = pdf.get_toc().expect("outline");
    let last = &toc.toc.last().expect("bookmarks").title;
    // The starter's one strip: the sheet is named after it.
    assert_eq!(last, "30  Terminals · =A1+CAB-X1");
}

#[test]
fn a_report_sheet_prints_only_its_frame_and_table() {
    let (mut doc, devices, _) = project();
    // A stray text placed on the generated page.
    doc.transact("Stray", |tx| {
        tx.add_text(
            devices,
            TextContent::Literal {
                text: "stray note".into(),
            },
            TextPlacement {
                offset: Point::new(50.0, 50.0),
                ..TextPlacement::default()
            },
            None,
        )
    })
    .expect("text");
    let pdf = parse(&export_pdf(doc.project(), &PdfOptions::default()).unwrap());
    for n in 3..=5 {
        assert!(!content(&pdf, n).contains("(stray note) Tj"), "sheet {n}");
    }
}

#[test]
fn a_page_set_with_a_generated_page_keeps_all_its_sheets() {
    let (doc, devices, _) = project();
    let options = PdfOptions {
        pages: PageSet::Pages(vec![devices]),
        ..PdfOptions::default()
    };
    let pdf = parse(&export_pdf(doc.project(), &options).unwrap());
    assert_eq!(labels(&pdf), ["20a", "20b", "20c"]);
}

#[test]
fn generated_pages_export_deterministically_and_in_black() {
    let (doc, _, _) = project();
    let a = export_pdf(doc.project(), &PdfOptions::default()).unwrap();
    let b = export_pdf(doc.project(), &PdfOptions::default()).unwrap();
    assert_eq!(a, b);
    let pdf = parse(&a);
    for n in 3..=5 {
        for line in content(&pdf, n)
            .lines()
            .filter(|l| l.ends_with(" RG") || l.ends_with(" rg"))
        {
            assert!(line.starts_with("0 0 0 "), "non-black colour: {line}");
        }
    }
}

/// The numbers of a line such as `3 0 0 -3 14.0 5.7 Tm`.
fn numbers(line: &str) -> Vec<f32> {
    line.split_whitespace()
        .filter_map(|w| w.parse().ok())
        .collect()
}

/// Each row of the contents page is a link to the PDF page it lists, and the link's rectangle
/// sits on that row: it holds the baseline of the row's page-name text, lies inside the page,
/// and rows and links run in the same order from the top.
///
/// Note: this test reads the page's content stream directly (the `cm`, `Tm` and `Tj`
/// operators). A change to how the PDF writer emits text or transforms must update the
/// parsing here (the `numbers` helper and the baseline lookup), not the assertions.
#[test]
fn the_contents_page_rows_are_links_to_their_pages() {
    let mut doc = Document::default();
    motor_starter(&mut doc).expect("fixture builds");
    doc.transact("Contents", |tx| {
        let toc = tx.add_page("0")?;
        tx.update::<Page>(toc, |p| {
            p.title = "Contents".into();
            p.kind = PageKind::Generated {
                generator: "toc".into(),
            };
        })
    })
    .expect("contents page");
    let bytes = export_pdf(doc.project(), &PdfOptions::default()).unwrap();
    if let Some(dir) = std::env::var_os("KOPERCAD_PDF_OUT") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            std::path::Path::new(&dir).join("contents-links.pdf"),
            &bytes,
        )
        .unwrap();
    }
    let pdf = parse(&bytes);
    let pages = pdf.get_pages();
    let names: Vec<String> = doc
        .project()
        .pages_in_order()
        .iter()
        .map(|p| p.name.to_string())
        .collect();
    let mut checked = false;
    for (&number, &id) in &pages {
        let links: Vec<_> = pdf
            .get_page_annotations(id)
            .unwrap_or_default()
            .into_iter()
            .filter(|a| a.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Link"))
            .collect();
        // The contents page lists every page of the file: one link each.
        if links.len() != names.len() {
            continue;
        }
        checked = true;
        let media = pdf.get_dictionary(id).unwrap().get(b"MediaBox").unwrap();
        let media: Vec<f32> = media
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o.as_float().unwrap())
            .collect();
        // The text of the page, placed in points (y up) from the millimetre transform.
        let text = content(&pdf, number as usize);
        let scale = text
            .lines()
            .find(|l| l.ends_with(" cm"))
            .map(|l| numbers(l)[0])
            .expect("the page transform");
        let mut at = (0.0, 0.0);
        let mut placed: Vec<(f32, f32, String)> = Vec::new();
        for line in text.lines() {
            if line.ends_with(" Tm") {
                let n = numbers(line);
                at = (n[4] * scale, media[3] - n[5] * scale);
            } else if line.ends_with(" Tj")
                && let (Some(open), Some(close)) = (line.find('('), line.rfind(')'))
            {
                placed.push((at.0, at.1, line[open + 1..close].to_owned()));
            }
        }
        // Rows from the top: each link's rectangle holds the page-name text of the page it
        // leads to, and its rectangle is inside the sheet.
        let mut rows: Vec<(f32, [f32; 4], String)> = Vec::new();
        for link in &links {
            let rect: Vec<f32> = link
                .get(b"Rect")
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .map(|o| o.as_float().unwrap())
                .collect();
            let rect = [rect[0], rect[1], rect[2], rect[3]];
            assert!(
                rect[0] >= media[0]
                    && rect[1] >= media[1]
                    && rect[2] <= media[2]
                    && rect[3] <= media[3],
                "{rect:?} is outside {media:?}"
            );
            let action = link.get(b"A").unwrap().as_dict().unwrap();
            let dest = action.get(b"D").unwrap().as_array().unwrap();
            let target = dest[0].as_reference().unwrap();
            let n = pages
                .iter()
                .find(|(_, p)| **p == target)
                .map(|(n, _)| *n as usize)
                .expect("a page of the file");
            let want = &names[n - 1];
            let inside = placed.iter().any(|(x, y, t)| {
                t == want && *x >= rect[0] && *x <= rect[2] && *y >= rect[1] && *y <= rect[3]
            });
            assert!(
                inside,
                "the row of page {want} is not under its link {rect:?}: {placed:?}"
            );
            rows.push((rect[3], rect, want.clone()));
        }
        // The same order from the top as the pages are listed.
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        let listed: Vec<&String> = rows.iter().map(|r| &r.2).collect();
        let expected: Vec<&String> = names.iter().collect();
        assert_eq!(listed, expected, "links run in row order");
    }
    assert!(checked, "the contents page has one link per listed page");
}

/// A wire list on an A4 portrait page keeps its column headers whole: no header is cut
/// with an ellipsis (WIR B25).
#[test]
fn a_wire_list_on_a_narrow_page_does_not_cut_its_headers() {
    let (mut doc, ..) = project();
    let page = doc
        .transact("Wire list page", |tx| {
            let page = tx.add_page("30")?;
            tx.update::<Page>(page, |p| {
                p.title = "Wires".into();
                p.kind = PageKind::Generated {
                    generator: "wires".into(),
                };
                p.format.size = novo_core::PaperSize::A4;
                p.format.landscape = false;
            })?;
            Ok(page)
        })
        .expect("wire list page")
        .0;
    let bytes = export_pdf(
        doc.project(),
        &PdfOptions {
            pages: PageSet::Pages(vec![page]),
            ..PdfOptions::default()
        },
    )
    .unwrap();
    if let Some(dir) = std::env::var_os("KOPERCAD_PDF_OUT") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            std::path::Path::new(&dir).join("wires-a4-portrait.pdf"),
            &bytes,
        )
        .unwrap();
    }
    let pdf = parse(&bytes);
    let text = content(&pdf, 1);
    // Every header is on the page in full: whole words, or the two halves of a long one.
    for header in [
        "(Wire)",
        "(no.)",
        "(Potential)",
        "(Colour)",
        "(Location)",
        "(Torque)",
        "(Route)",
        "(length mm)",
        "(Length)",
        "(basis)",
    ] {
        assert!(text.contains(header), "{header} is cut or missing:\n{text}");
    }
    // The heading is wrapped onto two lines, not cut with an ellipsis.
    assert!(!text.contains("..."), "an ellipsis cuts some text:\n{text}");
    assert!(!text.contains('…'), "an ellipsis cuts some text:\n{text}");
    assert!(
        text.contains("(supply and PE leads"),
        "heading's second line:\n{text}"
    );
}

/// A long net name has no space to break at: on a narrow printed page it is set smaller so it
/// reads in full, never cut with an ellipsis (source pins name nets after the whole device tag,
/// `=MCC+CTL-T1:L+`).
#[test]
fn a_long_net_name_in_the_printed_wire_list_is_not_cut() {
    const LONG: &str = "=PLANTSITE+CONTROLCABINET-T1:L+";
    let mut doc = Document::default();
    novo_tests::hoist::hoist(&mut doc).expect("fixture builds");
    let page = doc
        .transact("Wire list page", |tx| {
            let nets: Vec<_> = tx.project().potentials().map(|p| p.id).collect();
            assert!(!nets.is_empty(), "the fixture has feeds");
            for net in nets {
                tx.update::<novo_core::Potential>(net, |p| p.name = LONG.into())?;
            }
            let page = tx.add_page("30")?;
            tx.update::<Page>(page, |p| {
                p.title = "Wires".into();
                p.kind = PageKind::Generated {
                    generator: "wires".into(),
                };
                p.format.size = novo_core::PaperSize::A4;
                p.format.landscape = false;
            })?;
            Ok(page)
        })
        .expect("wire list page")
        .0;
    let bytes = export_pdf(
        doc.project(),
        &PdfOptions {
            pages: PageSet::Pages(vec![page]),
            ..PdfOptions::default()
        },
    )
    .unwrap();
    let text = content(&parse(&bytes), 1);
    assert!(
        text.contains(LONG),
        "the long net name is cut or missing:\n{text}"
    );
    assert!(!text.contains("..."), "an ellipsis cuts some text:\n{text}");
}
