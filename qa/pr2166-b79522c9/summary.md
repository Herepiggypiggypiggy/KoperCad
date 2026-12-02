# PR 2166 evidence (code b79522c9)

Font: a tiny renamed DejaVu Sans subset with two symbols (⚡ and 😀) and the space, kept with the tests with its licence notice; nothing else committed. The test `emoji_print_from_the_font_pack_without_sequence_marks_and_latin_exports_do_not_change` runs on every machine.

- `report-pack.pdf`: a report whose title, section title, header and cell are "⚡ + FE0F, space, 😀 + skin tone + joiner". Picture shots/report-with-symbol-font-1.jpg: ⚡ and 😀 print; the variation selector, skin-tone modifier and joiner draw nothing (no boxes). shots/report-no-font-1.jpg is the same export with no pack (boxes). The one box in the title is the " · " separator, which the tiny subset lacks.
- `pdftotext` finds ⚡😀 (pdftools.txt). `pdfinfo` reads both PDFs without errors; `pdffonts` shows the pack font embedded, subset, with a ToUnicode map. qpdf is not installed here.
- The title with sequence marks gives the same page drawing as the title without them (asserted in the test; without the mark handling the marks would draw boxes). A Latin-only export is byte-identical before and after the pack is set (asserted).
- Not tried here: Noto Emoji as the pack font and its download address (github.com is blocked from this machine). Colour emoji are not supported and the docs say so.
- novo-pdf suite passes; clippy clean.
