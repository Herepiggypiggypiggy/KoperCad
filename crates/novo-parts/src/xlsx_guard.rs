//! A bound on what an `.xlsx` may make the program allocate, checked before
//! the workbook is handed to the spreadsheet library.
//!
//! The library builds each sheet as a dense grid covering every cell from
//! the first used one to the last, and sizes it from the sheet's
//! `<dimension>` tag. A file of a few hundred bytes with a cell in `A1` and
//! another in `XFD1048576` therefore asks for billions of cells, and a
//! row-count check made after the range is built comes too late. This
//! module reads the worksheet XML as a stream, never building anything, and
//! refuses the workbook when the used area, the cell count or the unzipped
//! size is beyond the limits. Every spreadsheet reader in the program
//! (parts tables, the PLC list and tag files, the Excel round trip) calls
//! [`check_xlsx`] first.
//!
//! Honest limits: the scan reads the unzipped sheet XML once (at most the
//! unzipped-size limit, 256 MiB), which takes a moment on a huge file but
//! is bounded by the unzipped limit (one huge text node is buffered whole). It looks at `<dimension>`, `<row>` and
//! `<c>` tags, not at what the cells hold, so a workbook within the limits
//! can still be large; the limits are sized so that stays near 300 MiB.

use std::io::{BufRead, Cursor, Read};

use quick_xml::events::{BytesStart, Event};
use thiserror::Error;

/// What a workbook may be.
#[derive(Debug, Clone, Copy)]
pub struct XlsxLimits {
    /// Most the parts of the archive may add up to when unzipped.
    pub max_unzipped_bytes: u64,
    /// Most rows between a sheet's first and last used row.
    pub max_rows: u64,
    /// Most cells in a sheet's used rectangle (and most cell tags).
    pub max_cells: u64,
}

impl XlsxLimits {
    /// Limits for table-like sheets: parts lists, I/O lists, tag exports.
    pub const TABLES: XlsxLimits = XlsxLimits {
        max_unzipped_bytes: 256 * 1024 * 1024,
        max_rows: 200_000,
        max_cells: 8_000_000,
    };
}

/// A workbook that is beyond the limits. The message is for the user.
#[derive(Debug, Clone, PartialEq, Error)]
#[error("{0}")]
pub struct XlsxTooLarge(pub String);

/// Checks `bytes` against [`XlsxLimits::TABLES`]. A file that is not a zip
/// archive passes (the spreadsheet library reports that in its own words).
pub fn check_xlsx(bytes: &[u8]) -> Result<(), XlsxTooLarge> {
    check_xlsx_with(bytes, XlsxLimits::TABLES)
}

/// Like [`check_xlsx`] with other limits.
pub fn check_xlsx_with(bytes: &[u8], limits: XlsxLimits) -> Result<(), XlsxTooLarge> {
    let Ok(mut archive) = zip::ZipArchive::new(Cursor::new(bytes)) else {
        return Ok(());
    };
    // Saturating: zip64 sizes can be anything.
    let unzipped: u64 = (0..archive.len())
        .filter_map(|i| archive.by_index_raw(i).ok().map(|f| f.size()))
        .fold(0, u64::saturating_add);
    if unzipped > limits.max_unzipped_bytes {
        return Err(XlsxTooLarge(
            "the workbook expands to far more data than a table holds; export the sheet as CSV"
                .into(),
        ));
    }
    // The declared sizes are the archive's own claim; what is actually
    // decompressed is counted here and stops at the same limit, so a header
    // that lies about a small size does not get past.
    let read = std::cell::Cell::new(0u64);
    for i in 0..archive.len() {
        // Fail closed: a part that cannot be opened is not passed on.
        let file = archive
            .by_index(i)
            .map_err(|e| XlsxTooLarge(format!("the workbook cannot be read: {e}")))?;
        let name = String::from_utf8_lossy(file.name_raw()).into_owned();
        if name == "[Content_Types].xml" {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if lower.contains("vbaproject") {
            return Err(XlsxTooLarge(
                "the workbook contains macros, which are never run or read; save it as .xlsx without macros or as CSV".into(),
            ));
        }
        if lower.starts_with("xl/externallinks/") {
            return Err(XlsxTooLarge(
                "the workbook links to other files; break the links or save the sheet as CSV"
                    .into(),
            ));
        }
        // The library takes a sheet's path from the workbook relation and
        // opens it by name, ignoring case and with no need for an `.xml`
        // extension, so a part is judged by its content: whatever starts
        // like XML is scanned. Binary parts (images, printer settings) are
        // not sheets and are skipped.
        let mut part = std::io::BufReader::new(Counting {
            inner: file,
            read: &read,
            limit: limits.max_unzipped_bytes,
        });
        let xml = starts_like_xml(&mut part)
            .map_err(|e| XlsxTooLarge(format!("{name} cannot be read: {e}")))?;
        // Every part is scanned, because the library ignores text before the
        // root element, so a part can start with anything and still be read
        // as a sheet. A part that does not start like XML is scanned
        // leniently (a binary file will not parse; that is not a refusal),
        // but every limit still applies to what is found before it stops.
        scan_sheet(part, limits, xml).map_err(|why| {
            XlsxTooLarge(format!(
                "{} is too large to import ({why}); export the table you need as CSV",
                name.trim_start_matches("xl/worksheets/")
                    .trim_end_matches(".xml")
            ))
        })?;
        if read.get() > limits.max_unzipped_bytes {
            return Err(XlsxTooLarge(
                "the workbook expands to far more data than a table holds; export the sheet as CSV"
                    .into(),
            ));
        }
    }
    Ok(())
}

/// Counts what is really read across all parts and fails at the limit.
struct Counting<'a, R> {
    inner: R,
    read: &'a std::cell::Cell<u64>,
    limit: u64,
}

impl<R: Read> Read for Counting<'_, R> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(out)?;
        let total = self.read.get().saturating_add(n as u64);
        self.read.set(total);
        if total > self.limit {
            return Err(std::io::Error::other(format!(
                "it expands to more than {} MiB",
                self.limit / (1024 * 1024)
            )));
        }
        Ok(n)
    }
}

/// Streams one worksheet's XML and stops at the first limit it breaks.
///
/// It reads the XML the way the spreadsheet library does (quick-xml,
/// elements matched by local name, so a namespace prefix such as `x:c`
/// counts, and attributes through the attribute iterator, so single quotes
/// and spaces around `=` count), so no spelling the library accepts slips
/// past. An XML error ends the scan: the library fails on it too.
fn scan_sheet(xml: impl BufRead, limits: XlsxLimits, strict: bool) -> Result<(), String> {
    let mut reader = quick_xml::Reader::from_reader(xml);
    // As the library: a lenient file that opens today keeps opening.
    reader.config_mut().check_end_names = false;
    reader.config_mut().check_comments = false;
    reader.config_mut().expand_empty_elements = true;
    let mut bbox = Bbox::default();
    let mut cells = 0u64;
    let (mut row, mut col) = (0u64, 0u64);
    let mut buf = Vec::new();
    loop {
        let event = reader.read_event_into(&mut buf);
        let element = match &event {
            Ok(Event::Start(e) | Event::Empty(e)) => e,
            Ok(Event::Eof) => return Ok(()),
            // Fail closed: a part that cannot be read as XML (or cannot be
            // read at all) is not passed on to the library.
            // A lenient scan (a part that does not start like XML) just stops.
            Err(e) if strict => return Err(format!("cannot be read: {e}")),
            Err(_) => return Ok(()),
            Ok(_) => {
                buf.clear();
                continue;
            }
        };
        let decoder = reader.decoder();
        match element.local_name().as_ref() {
            b"c" => {
                cells += 1;
                if cells > limits.max_cells {
                    return Err(format!("more than {} cells", limits.max_cells));
                }
                col = col.saturating_add(1);
                if let Some((r, c)) = attribute(element, b"r", decoder).and_then(|v| cell_ref(&v)) {
                    (row, col) = (r, c);
                }
                bbox.add(row.max(1), col, limits)?;
            }
            b"row" => {
                row = attribute(element, b"r", decoder)
                    .and_then(|v| std::str::from_utf8(&v).ok()?.trim().parse().ok())
                    .unwrap_or(row.saturating_add(1));
                col = 0;
            }
            b"dimension" => {
                if let Some(reference) = attribute(element, b"ref", decoder) {
                    let mut ends = reference.split(|b| *b == b':').filter_map(cell_ref);
                    if let (Some(first), Some(last)) = (ends.next(), ends.next()) {
                        let mut dim = Bbox::default();
                        dim.add(first.0.max(1), first.1, limits)?;
                        dim.add(last.0.max(1), last.1, limits)?;
                    }
                }
            }
            _ => {}
        }
        buf.clear();
    }
}

/// Whether a part starts like XML: skipping white space of any length
/// (across reads, one byte of it never buffered), the first byte is `<` or
/// the start of a byte order mark (a UTF-16 mark counts, so that it is
/// scanned and refused rather than skipped). An empty part is not XML. How
/// much white space is skipped is bounded by the real-size counter.
fn starts_like_xml(part: &mut impl BufRead) -> std::io::Result<bool> {
    loop {
        let buf = part.fill_buf()?;
        if buf.is_empty() {
            return Ok(false);
        }
        match buf.iter().position(|b| !b.is_ascii_whitespace()) {
            Some(at) => return Ok(matches!(buf[at], b'<' | 0xEF | 0xFF | 0xFE)),
            None => {
                let all = buf.len();
                part.consume(all);
            }
        }
    }
}

/// The raw value of attribute `name` (matched by local name).
fn attribute(
    element: &BytesStart<'_>,
    name: &[u8],
    decoder: quick_xml::encoding::Decoder,
) -> Option<Vec<u8>> {
    element
        .attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == name)
        .map(|a| {
            match a.decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, decoder) {
                Ok(text) => text.into_owned().into_bytes(),
                Err(_) => a.value.into_owned(),
            }
        })
}

/// The used rectangle of a sheet so far.
#[derive(Default)]
struct Bbox {
    rows: Option<(u64, u64)>,
    cols: Option<(u64, u64)>,
}

impl Bbox {
    fn add(&mut self, row: u64, col: u64, limits: XlsxLimits) -> Result<(), String> {
        let grow = |range: &mut Option<(u64, u64)>, v: u64| {
            *range = Some(match *range {
                Some((lo, hi)) => (lo.min(v), hi.max(v)),
                None => (v, v),
            });
        };
        grow(&mut self.rows, row);
        grow(&mut self.cols, col);
        let (r, c) = (self.rows.unwrap_or((0, 0)), self.cols.unwrap_or((0, 0)));
        let height = (r.1 - r.0).saturating_add(1);
        let width = (c.1 - c.0).saturating_add(1);
        if height > limits.max_rows {
            return Err(format!(
                "rows {} to {} span more than {} rows",
                r.0, r.1, limits.max_rows
            ));
        }
        if height.saturating_mul(width) > limits.max_cells {
            return Err(format!(
                "its used area is {height} rows by {width} columns, more than {} cells",
                limits.max_cells
            ));
        }
        Ok(())
    }
}

/// `B7` as (row 7, column 2); `None` for anything else.
fn cell_ref(text: &[u8]) -> Option<(u64, u64)> {
    let letters = text.iter().take_while(|b| b.is_ascii_alphabetic()).count();
    let (l, d) = text.split_at(letters);
    if l.is_empty() || l.len() > 3 || d.is_empty() || !d.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let col = l.iter().fold(0u64, |a, b| {
        a * 26 + u64::from(b.to_ascii_uppercase() - b'A' + 1)
    });
    let row: u64 = std::str::from_utf8(d).ok()?.parse().ok()?;
    Some((row, col))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(xml: &str) -> Result<(), String> {
        scan_sheet(xml.as_bytes(), XlsxLimits::TABLES, true)
    }

    #[test]
    fn a_small_sheet_passes() {
        sheet(
            r#"<worksheet><dimension ref="A1:C3"/><sheetData><row r="1"><c r="A1"/><c r="C1"/></row><row r="3"><c r="B3"/></row></sheetData></worksheet>"#,
        )
        .unwrap();
    }

    #[test]
    fn a_huge_dimension_is_refused() {
        assert!(sheet(r#"<worksheet><dimension ref="A1:XFD1048576"/></worksheet>"#).is_err());
    }

    #[test]
    fn two_far_apart_cells_are_refused() {
        assert!(
            sheet(r#"<sheetData><row r="1"><c r="A1"/></row><row r="1048576"><c r="XFD1048576"/></row></sheetData>"#)
                .is_err()
        );
    }

    #[test]
    fn cells_without_references_are_counted() {
        let one_row = format!("<row>{}</row>", "<c/>".repeat(100));
        let rows = one_row.repeat(100_000);
        assert!(sheet(&format!("<sheetData>{rows}</sheetData>")).is_err());
    }

    #[test]
    fn every_spelling_the_library_accepts_is_refused() {
        for xml in [
            r#"<x:worksheet><x:dimension ref="A1:XFD1048576"/></x:worksheet>"#,
            r#"<worksheet><dimension ref='A1:XFD1048576'/></worksheet>"#,
            r#"<worksheet><dimension ref = "A1:XFD1048576"/></worksheet>"#,
            r#"<worksheet><dimension
                 ref="A1:XFD1048576"/></worksheet>"#,
            r#"<x:sheetData><x:row r="1"><x:c r="A1"/></x:row><x:row r="1048576"><x:c r="XFD1048576"/></x:row></x:sheetData>"#,
            r#"<sheetData><row r='1'><c r='A1'/></row><row r = '1048576'><c r = 'XFD1048576'/></row></sheetData>"#,
            r#"<sheetData><row r="1"><c r="A1"></c></row><row r="1048576"><c r="XFD1048576"><v>1</v></c></row></sheetData>"#,
        ] {
            assert!(sheet(xml).is_err(), "{xml}");
        }
    }

    #[test]
    fn huge_row_numbers_do_not_overflow() {
        for xml in [
            r#"<sheetData><row r="18446744073709551615"><c/><c/></row></sheetData>"#,
            r#"<sheetData><row r="18446744073709551615"/><row><c/></row></sheetData>"#,
            r#"<dimension ref="A0:A18446744073709551615"/>"#,
            r#"<sheetData><row r="1"><c r="A1"/></row><row r="18446744073709551615"><c r="A18446744073709551615"/></row></sheetData>"#,
        ] {
            // Refused or passed, never a panic (debug builds trap overflow).
            let _ = sheet(xml);
        }
        assert!(
            sheet(r#"<dimension ref="A0:A18446744073709551615"/>"#).is_err(),
            "the whole range of u64 rows is far too tall"
        );
    }

    #[test]
    fn a_part_that_is_not_xml_is_refused() {
        assert!(sheet("<sheetData><row r=\"1\"><c r=\"A1\" ").is_err());
    }

    #[test]
    fn what_is_really_decompressed_is_counted_not_what_the_header_says() {
        let read = std::cell::Cell::new(0);
        let data = vec![b' '; 10_000];
        let mut counted = Counting {
            inner: data.as_slice(),
            read: &read,
            limit: 4_000,
        };
        let mut sink = Vec::new();
        assert!(counted.read_to_end(&mut sink).is_err());
        assert!(read.get() > 4_000);
    }

    #[test]
    fn macros_and_external_links_are_refused_with_a_sentence() {
        use std::io::Write as _;
        for (name, word) in [
            ("xl/vbaProject.bin", "macros"),
            ("xl/externalLinks/externalLink1.xml", "links"),
        ] {
            let mut bytes = Vec::new();
            {
                let mut zip = zip::ZipWriter::new(Cursor::new(&mut bytes));
                zip.start_file(name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(b"x").unwrap();
                zip.finish().unwrap();
            }
            let err = check_xlsx(&bytes).unwrap_err();
            assert!(err.0.contains(word), "{}", err.0);
        }
    }

    /// A sheet of many megabytes whose headers claim 100 bytes.
    #[test]
    fn an_archive_that_lies_about_its_size_is_refused() {
        use std::io::Write as _;
        let mut bytes = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(Cursor::new(&mut bytes));
            zip.start_file(
                "xl/worksheets/sheet1.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(b"<sheetData>").unwrap();
            zip.write_all(&vec![b' '; 6 * 1024 * 1024]).unwrap();
            zip.write_all(b"</sheetData>").unwrap();
            zip.finish().unwrap();
        }
        // Patch the declared uncompressed size in the local and central headers.
        let patch = |bytes: &mut Vec<u8>, sig: [u8; 4], at: usize| {
            let pos = bytes.windows(4).position(|w| w == sig).unwrap() + at;
            bytes[pos..pos + 4].copy_from_slice(&100u32.to_le_bytes());
        };
        patch(&mut bytes, [0x50, 0x4b, 0x03, 0x04], 22);
        patch(&mut bytes, [0x50, 0x4b, 0x01, 0x02], 24);
        let limits = XlsxLimits {
            max_unzipped_bytes: 1024 * 1024,
            ..XlsxLimits::TABLES
        };
        assert!(
            check_xlsx_with(&bytes, limits).is_err(),
            "six megabytes of data against a one megabyte limit"
        );
    }

    /// The same huge sheet stored under names the library also opens.
    #[test]
    fn a_sheet_is_found_by_its_content_not_its_name() {
        use std::io::Write as _;
        let huge = br#"<worksheet><dimension ref="A1:XFD1048576"/></worksheet>"#;
        for name in [
            "xl/worksheets/sheet1.xml",
            "xl/worksheets/sheet1.XML",
            "xl/worksheets/sheet1.dat",
            "xl/worksheets/sheet1",
            "sheet1.xml ",
        ] {
            let mut bytes = Vec::new();
            {
                let mut zip = zip::ZipWriter::new(Cursor::new(&mut bytes));
                zip.start_file(name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(b"\xEF\xBB\xBF\n").unwrap();
                zip.write_all(huge).unwrap();
                zip.finish().unwrap();
            }
            assert!(check_xlsx(&bytes).is_err(), "{name}");
        }
        // A binary part is not a sheet.
        let mut bytes = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(Cursor::new(&mut bytes));
            zip.start_file(
                "xl/media/image1.png",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(&[0x89, b'P', b'N', b'G', 0, 1, 2, 3])
                .unwrap();
            zip.finish().unwrap();
        }
        assert!(check_xlsx(&bytes).is_ok());
    }

    /// White space may come before the root element, as much as you like.
    #[test]
    fn a_sheet_hidden_behind_padding_is_still_found() {
        use std::io::Write as _;
        let huge = br#"<worksheet><dimension ref="A1:XFD1048576"/></worksheet>"#;
        let pads: [Vec<u8>; 3] = [
            vec![b' '; 20_000],
            [&[0xEF, 0xBB, 0xBF][..], &vec![b'\n'; 50_000][..]].concat(),
            [vec![b' '; 9_000], b"\r\n".repeat(9_000)].concat(),
        ];
        for (n, pad) in pads.iter().enumerate() {
            let mut bytes = Vec::new();
            {
                let mut zip = zip::ZipWriter::new(Cursor::new(&mut bytes));
                zip.start_file(
                    "xl/worksheets/sheet1.xml",
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
                zip.write_all(pad).unwrap();
                zip.write_all(huge).unwrap();
                zip.finish().unwrap();
            }
            assert!(check_xlsx(&bytes).is_err(), "padding case {n}");
        }
        // Nothing but white space is not a sheet.
        assert!(!starts_like_xml(&mut std::io::BufReader::new(&vec![b' '; 100_000][..])).unwrap());
    }

    /// The library ignores text before the root element, so a part may
    /// start with anything. Garbage, a comment-like prefix, binary bytes.
    #[test]
    fn a_sheet_behind_a_garbage_prefix_is_still_found() {
        use std::io::Write as _;
        let huge = br#"<worksheet><dimension ref="A1:XFD1048576"/></worksheet>"#;
        for prefix in [
            &b"not xml at all "[..],
            &[0u8, 1, 2, 3, 0xFF, 0x89, b'P', b'N', b'G'][..],
            &b"\x01\x02 <?xml-nothing?>"[..],
        ] {
            let mut bytes = Vec::new();
            {
                let mut zip = zip::ZipWriter::new(Cursor::new(&mut bytes));
                zip.start_file(
                    "xl/worksheets/sheet1.xml",
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
                zip.write_all(prefix).unwrap();
                zip.write_all(huge).unwrap();
                zip.finish().unwrap();
            }
            assert!(check_xlsx(&bytes).is_err(), "{prefix:?}");
        }
    }

    /// Other ways to write the same thing: a character reference inside the
    /// attribute.
    #[test]
    fn escaped_attributes_are_read_like_the_library_does() {
        assert!(sheet(r#"<worksheet><dimension ref="A1:&#88;FD1048576"/></worksheet>"#).is_err());
        assert!(sheet(r#"<sheetData><row r="1048576"><c r="&#65;1"/><c r="XFD1048576"/></row><row r="1"><c r="A1"/></row></sheetData>"#).is_err());

        // A UTF-16 sheet is not decoded by the library's reader either: its
        // element names never match `c` or `dimension`, so it builds nothing.
    }

    #[test]
    fn a_sheet_with_a_mismatched_end_tag_that_the_library_reads_is_not_refused() {
        sheet(r#"<worksheet><sheetData><row r="1"><c r="A1"></x></row></sheetData></worksheet>"#)
            .unwrap();
    }

    #[test]
    fn a_dribbling_reader_is_still_checked() {
        struct Dribble<'a>(&'a [u8]);
        impl Read for Dribble<'_> {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                let n = self.0.len().min(3).min(out.len());
                out[..n].copy_from_slice(&self.0[..n]);
                self.0 = &self.0[n..];
                Ok(n)
            }
        }
        let xml = br#"<sheetData><row r="1"><c r="A1"/></row><row r="1048576"><c r="XFD1048576"/></row></sheetData>"#;
        assert!(
            scan_sheet(
                std::io::BufReader::new(Dribble(xml)),
                XlsxLimits::TABLES,
                true
            )
            .is_err()
        );
    }
}
