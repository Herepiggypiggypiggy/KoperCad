# PDF 3D picture roadmap
Scope: an optional page in the PDF export with a rendered picture of the cabinet (split out of the 3D fix thread, group-5 sizing).
Done: PR 2059 (merged).
- novo-view3d `render::picture::render`: offscreen still at any size, settled quality, no selection marks, camera reframed to the picture's aspect; uses the app's wgpu device (set by `widget::install`) or a headless adapter.
- novo-pdf `CabinetPicture`, `PdfOptions::cabinet_picture`: A4 landscape page after the drawing and before the checks, Flate RGB image, bookmark, caption and the fixed line "Rendered picture of the 3D view, not to scale."
- App: Export PDF with options > "3D picture of the cabinet" (`PdfChoice::cabinet_picture`, off by default, greyed without a cabinet), `app/pdf_3d.rs`.
Next, in order (not started):
1. DONE (follow-up PR B): choose the view (as in 3D, iso, front, back, left, right, top) and a second page with the door open.
2. DONE (follow-up PR A): print preview shows the picture page as a real image (checkbox in the preview, plot sets keep it).
3. One-click "Export PDF" with the picture when the 3D workspace is the current workspace.
4. DONE (PR C): Heat-map render of the same page when a heat result exists (the scene tint code is in `heat_3d.rs`).
Open: maker models are in the picture only when the 3D workspace has built the scene for the current revision (a fresh scene is built without them).
