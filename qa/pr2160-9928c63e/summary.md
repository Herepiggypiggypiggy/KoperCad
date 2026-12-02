# PR 2160 evidence (code 9928c63e)

Font: a tiny Droid Sans Fallback subset kept with the tests (`crates/novo-pdf/tests/fixtures/cjk-test-subset.ttf`, Apache 2.0, NOTICE beside it). No full font is committed. The test `cjk_text_is_embedded_from_the_font_pack_and_latin_only_exports_do_not_change` runs on every machine, including CI.

- `cjk-pack.pdf`: a project whose page title is 电机, exported with the pack. `pdftotext` finds 电机 (see pdftools.txt); the same export without a pack finds none (boxes).
- `report-pack.pdf`: a report whose title, section title, column header and cell are CJK. `pdftotext` shows 电机 / 控制器 / 电机. Pictures: shots/report-with-pack-1.jpg (real glyphs) against shots/report-no-pack-1.jpg (boxes). shots/drawing-with-pack-top-1.jpg is the top of the drawing page.
- `pdfinfo` reads both files without errors; `pdffonts` shows the pack font embedded, subset, with a ToUnicode map (emb/sub/uni all yes). qpdf is not installed here, so qpdf --check was not run.
- Latin-only project: the export with the pack set and the export before it are byte-identical (asserted in the test), and the same project exported by clean main 23794768 is byte-identical to the no-pack export (checked with cmp).
- Fonts whose OS/2 fsType is "restricted license embedding" are refused (unit test `a_font_that_forbids_embedding_is_refused`).
- Known gaps, in follow-up PRs: right-to-left (Hebrew) ordering, emoji, `kopercad-cli` reading the pack. The middle dot in the report title shows as a box here only because the tiny test subset has no "·".
- Tests: novo-pdf lib 51 passed; clippy clean.
