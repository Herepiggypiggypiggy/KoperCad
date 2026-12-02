# PR 2188 evidence: contents page rows link to their pages in the PDF

Source at git d58404ecbb4e29b2c9afde13354571f36d869d1f (see HEAD.txt). PDF export only, no window change.

- `cargo test -p novo-pdf --test generated_pages the_contents_page_rows_are_links_to_their_pages`: ok; the contents page has one Link annotation per listed page (3), each GoTo a page of the file, one to page 1. Without the change the same test fails (no links), so the guard fails on main.
- novo-pdf generated_pages (7), gate1_pdf (13), single_line_pdf (3), lib tests and novo-reports lib (80) pass. Clippy -D warnings clean for novo-pdf and novo-reports. Any other generated page whose rows describe a page of the export gets the same links; the golden content-stream tests are unchanged.
