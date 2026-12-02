# Test B evidence

Head code 7083611f962ef93c12bc3d5b9e23f7f5fad300a0 (HEAD.txt), source at git 7083611f, 1366x768 and 1920x1080.

- Head runs on this exact head: `--only reports` 44 of 44 pass, bench 32 of 32, labels 16 of 16, new scenarios 2235, 2236, 2237: 6 of 6 pass. Only S4 hints (floating windows over the workspace).
- Clean main effc7916: 2236 (filter with no match) 2 of 2 fail, 2237 (empty project export) 2 of 2 fail. 2235 (bench docked at 1366x768) passes on main because check_layout only sees an S4 overlap, so it is shown by pictures: `main-2235-1366x768-bench-docked.jpg` has the report title and filter under the list, the head picture has them in view with a sideways scroll bar.
- Unit tests: empty project exports no report file; CLI labels refuse a .xlsx name; the export tests now use the example project.
- Where to find: Reports (any report) filter box; Export on a report of an empty project; Reports > Bench output... docked at 1366x768; Bench > Labels "Copies of each" (99 is the most); `kopercad-cli export labels -o x.xlsx`.
- Not in this PR: Hebrew/CJK/emoji in PDFs (font pack PR), production workbook as one sheet, Dutch gaps, G-I issue 7.
