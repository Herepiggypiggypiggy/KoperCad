# PR 2170 evidence: mixed-script PDF lines

Source at git 4bc345fa1136992bc730ed9df73af0d5b43d191e (see HEAD.txt). PDF export only, no UI change, so no 1366x768 / 1920x1080 shots.

Page title "Motor ⚡ 电机 5 kW" with the symbol and CJK test fonts as the font pack (test `font_pack_mixed`, `KOPERCAD_PDF_OUT`):
- `pdftotext.txt`: the whole line reads "Motor ⚡ 电机 5 kW" (before: the symbol and Chinese were boxes in one face).
- `title-line-1.jpg`: the line at 400 dpi, no boxes.
- `pdffonts.txt`: Inter, PackFont1 (symbols), PackFont2 (CJK), all embedded subsets with ToUnicode.
- Latin-only lines byte-identical: the golden content-stream test and the Latin-before/after byte tests pass unchanged.
- `cargo test -p novo-pdf` and `cargo clippy -p novo-pdf --all-targets -- -D warnings` pass.
