# PR 2188 evidence: contents page rows link to their pages in the PDF

Source at git d898bb77494434b97de27796eca3720831293784 (see HEAD.txt). PDF export only, no window change.

- `contents-links-rects.jpg`: the rendered contents page (A3, top part) with the three link rectangles from the PDF's Link annotations drawn in red. Each rectangle covers exactly one table row (Page 0, 1, 2).
- `the_contents_page_rows_are_links_to_their_pages` (review fix): each link's /Rect holds the baseline of the page-name text of the page the link leads to (read from the content stream through the millimetre transform), lies inside the MediaBox, and the links run in the same top-to-bottom order as the pages are listed. Without the change the test fails (no links).
- `pdfinfo.txt`: the PDF opens (3 pages, A3, pdfinfo reads it).
- novo-pdf generated_pages, gate1_pdf, single_line_pdf, lib tests and novo-reports lib pass; clippy -D warnings clean.
