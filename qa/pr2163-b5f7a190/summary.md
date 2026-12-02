# PR 2163 evidence (code b5f7a190)

The real `kopercad-cli export pdf` binary, run by the test `the_cli_sets_cjk_in_the_font_pack_and_not_without_one`, on a project named 电机 with a page titled 电机 and a device tagged -电机. The font is a tiny CJK test subset kept with the tests (NOTICE beside it); no full font is committed.

- `cli-no-pack.pdf`: no pack folder. The text is set in Inter, so CJK is empty boxes; `pdftotext` finds no CJK (pdftools.txt). `pdffonts`: Inter embedded.
- `cli-with-pack.pdf`: with the pack in `<profile>/roaming/KoperCAD/fonts`. `pdftotext` finds 电机; `pdffonts` shows PackFont1 embedded, subset, with a ToUnicode map. Picture: shots/cli-with-pack-1.jpg shows project name, page title and the tag in real glyphs (compare shots/cli-no-pack-1.jpg). The few boxes are the "-" of the tag and the "·" of the page line, which the tiny test subset lacks (the test font has CJK only).
- `pdfinfo` reads both files without errors. qpdf is not installed here.
- Latin-only behaviour is unchanged: the pack is read only if the folder has font files, and the PDF writer is the one merged in #2160 (byte-identical for Latin text).
- novo-cli font_pack test and unit test pass; clippy clean. Full workspace tests run in CI.
