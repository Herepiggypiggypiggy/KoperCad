# PR 2182 evidence: CLI export template page cap

Source at git 8e03985d9d56433816fa2125c92502842d6abb82 (see HEAD.txt). Command-line only, no UI change.

Test output (`cargo test -p novo-cli --test cli export_template`):
```
test export_template_refuses_a_plate_that_would_take_hundreds_of_pages ... ok
test export_template_tiles_the_plate_and_checks_the_paper ... ok
test result: ok. 2 passed; 0 failed
```
The guard builds a 20,000 x 20,000 mm plate, expects exit code USAGE, the message "pages (the limit is 300)" and no output file. On main the command has no check and writes the PDF (17,924 pages, 230 MB in the tester's run, REP-264). Clippy `-D warnings` clean for novo-layout and novo-cli. The app already used the same limit; it now reads the shared constant.
