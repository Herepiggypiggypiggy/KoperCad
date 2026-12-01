# PR #2124 evidence, source at git a2fb9fd98fd4312e964bd197bc6d2e785d6bcf0c

Head: 9 runs, 0 failed, check_layout in each. 20914 (1366x768) and 20915 (1920x1080) dock the Parts window to the right,
click into the search box and type, click New part (form must open), click More (menu must open).
Clean main rebuilt at 8dd0da501e (report-main-8dd0da50.md, "source at git 8dd0da501e"): both fail, the typed text does not reach the
search box because Add CAD files / Import catalog files sit on top of it (S3 "zq7 not on screen", also at 1920x1080), plus S4 overlap findings.
Pictures: shots-head/*docked-right, *search-typed, *new-part-form, *more-menu; shots-main/ for the same steps on main.
Change since 1c6da910: button order restored (New part, Import catalog files, Add CAD files, Import table, More; More was leftmost) so New part
no longer drops alone to row two. The toolbar now left-aligns (it was right-aligned in a wide floating window); 20915 shows 1920x1080.
Remaining S4 overlap notes in 186724 at 1920x1080 are the stacked window, same as before this PR.
