# PR 2171 evidence: right-to-left alignment and mark positioning in PDFs

Source at git 64ef4f0c603764cbec795867000a16c1624ce25a (see HEAD.txt). PDF export only, no UI change, so no 1366x768 / 1920x1080 shots.

- `marks-line.jpg`: page title beh+fatha, yeh+shadda, teh from the Arabic test font (test `font_pack_marks`, `KOPERCAD_PDF_OUT`), 1000 dpi. The shadda sits over the yeh and the fatha over the beh, after them in reading order. Approximation (outline centring), not the font's GPOS.
- `pdftotext.txt`: the line reads back with the marks.
- Right alignment: unit test `a_right_to_left_line_sits_against_the_right_edge_of_a_left_anchored_label` (Hebrew line x = box width minus line width; Latin lines at 0).
- Lines without marks and Latin/CJK output byte-identical: golden content-stream test and Latin-before/after byte tests pass unchanged. `cargo test -p novo-pdf` and clippy `-D warnings` pass.
