# PR 2164 evidence (code fb54b032)

Font: a tiny renamed subset of DejaVu Sans (Hebrew letters, digits, a few Latin letters), kept with the tests with its licence notice; no full font committed. The test `hebrew_text_is_embedded_in_display_order_and_latin_only_exports_do_not_change` runs on every machine.

- `report-pack.pdf`: report whose title, section title, header and cell are "שלום 123" / "אבג". Picture shots/report-with-hebrew-font-1.jpg: the Hebrew reads right to left with 123 kept in order at the left of the word, as Hebrew text is written; shots/report-no-font-1.jpg is the same export with no pack (boxes). The box in the title is the " · " separator, which the tiny subset lacks.
- `hebrew-pack.pdf`: a project drawing with a Hebrew page title; pdftotext finds it (pdftools.txt shows the logical text back, with bidi marks).
- `pdfinfo` reads both files without errors; `pdffonts` shows the pack font embedded, subset, with a ToUnicode map. qpdf is not installed here.
- Latin-only export with the pack set is byte-identical to the export before the pack was set (asserted in the test). Unit tests: numbers kept in order, brackets mirrored, a line with no Hebrew is returned untouched.
- Arabic (needs joining forms), niqqud positioning and emoji are not in this PR.
- novo-pdf suite passes; clippy clean.
