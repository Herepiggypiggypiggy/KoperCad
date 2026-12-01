# PDF 3D picture handoff
State: PR 2059, 2070 and 2072 merged. PR C (heat picture page: `PdfChoice::picture_heat`, `ColourKey` in novo-pdf, `cabinet_pictures_for_pdf(view, door, heat)`) open. Roadmap items 1-4 done; ideas left: more views per export, picture on the cover page.
Code: `crates/novo-view3d/src/render/picture.rs`, `crates/novo-pdf/src/picture.rs` (+ `draw.rs::image`, `lib.rs` writer), `crates/novo-app/src/app/pdf_3d.rs`, option in `pdf_options.rs`, field in `settings.rs`, `pdf.rs::pdf_options_for`.
Tests: `cargo test -p novo-pdf --test cabinet_picture`; `cargo test -p novo-view3d --test gpu a_picture`; `cargo test -p novo-app --lib pdf_3d`. The GPU ones need an adapter (lavapipe: `apt-get install mesa-vulkan-drivers`); without one they pass with a note. `NOVO_PDF3D_OUT=<file>` keeps the PDF from the app test, for a look with `pdftoppm`.
Scenario: `qa/scenarios/186853-pdf-3d-cabinet-picture.qa`.
Traps: the picture is cached on the 3D mode (`pdf_picture`, keyed by revision, camera and scene revision) so the print preview does not render again on every rebuild. `PdfChoice` is built by literal in places: add new fields to `Default` and use `..` elsewhere. The rendered picture is a render (shaded, perspective), never exact: the page says so and carries no dimensions.
Decisions: A4 landscape fixed page; RGB 8 bit, zlib level 6 so output is deterministic; a missing adapter exports without the page and shows a warning (exports are never blocked).
Reviewers and leads: see coordination/threads.md; PR parity picks lead and reviewer.
