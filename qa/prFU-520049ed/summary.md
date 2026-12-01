# Follow-ups from the #2138 review

Scenario files only, no source change. Source at git 520049ed, 1366x768 and 1920x1080.

- 2234 now also exports the commissioning report on an empty project and expects "Nothing to report" plus "commissioning report" (the title check). Passes at both sizes.
- 2238 (new) exports the assembly checklist of the cabinet lesson and keeps the PDF; `shots/2238-wire-table-*` is the rendered Wire page: the new Cable column fits (=A1-W1 GNYE is whole), nothing cut off, headings whole.
- 2233's "?" count: the harness has no command that counts help marks, so 2233 still proves it by the missing sentence on screen and the picture (the window title bar shows one "?").
- "Truncated report headings": the assembly pack headings in the PDF are whole (picture). If this meant another place, it needs the page named.
