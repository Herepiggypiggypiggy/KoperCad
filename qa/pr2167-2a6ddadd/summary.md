# PR evidence (code 2a6ddadd)

Font: a tiny renamed DejaVu Sans subset with ten Arabic letters, their presentation forms, two marks and digits, kept with the tests with its licence notice; no full font committed. The test `arabic_is_joined_from_the_font_pack_and_latin_only_exports_do_not_change` runs on every machine.

- `report-pack.pdf`: report with the word "بيت 12" (beh, yeh, teh and a number) as title, header... and the lam-alef word "بلا". Picture shots/report-with-arabic-font-1.jpg: the letters of each word are joined into one connected word, read right to left, "12" kept in order at the left, and lam-alef is the single ligature; shots/report-no-font-1.jpg is the same export without a pack (boxes). The box in the title is the " · " separator, which the tiny subset lacks.
- `pdftotext` returns the joined presentation forms (pdftools.txt). `pdfinfo` reads both PDFs without errors; `pdffonts` shows the pack font embedded, subset, with a ToUnicode map. qpdf is not installed here.
- A Latin-only export is byte-identical before and after the pack is set (asserted). Shaping unit tests cover initial/medial/final, right-joining letters, lam-alef, transparent marks and a font missing a form.
- Not tried: Noto Sans Arabic and its download (github.com blocked here). niqqud/tashkeel positioning and right-aligned RTL paragraphs are separate PRs.
- novo-pdf suite passes; clippy clean.
