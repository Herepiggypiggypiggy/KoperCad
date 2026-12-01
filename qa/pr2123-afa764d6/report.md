# PR 2123 evidence (source at git afa764d6615e27422f9ce3f13d1bd5c79a73e506)

Program built from code afa764d6 (`scripts/qa.sh run` of the six scenario files, 1366x768 and 1920x1080, check_layout in each, Linux, Xvfb with software Vulkan). Full run report: report-run.md. Pictures: /mnt/project-files/qa/pr2123-afa764d6/shots/.

## PR head afa764d6
6 runs, 6 passed, 0 findings: 2925 (1366x768), 2925b (1920x1080), 611 (1366x768), 611-1920 (1920x1080), 1790 (1366x768), 1790b (1920x1080).

## Clean main 4b46dee7 with the same six scenario files
6 runs, 6 passed, 0 findings (summary: /mnt/project-files/qa/pr2123-afa764d6/main-baseline-summary.md).

## Guard result: NOT shown on this box
The guard scenarios 2925/2925b do not fail on main here, so they do not prove the fix on this machine (the layout shift that slid the button away did not occur in this software-rendered run, or the hold was kept by the pointer). The fix is proven only by the unit tests in crates/novo-app/src/app/live_hold_tests.rs, which were not run by this evidence. The reviewer should decide whether that satisfies "guard must fail on main".

Earlier heads (9a6b5096, 7736703c, ef7d2723) failed for scenario reasons (stray backslashes, 1920 click coordinates, wait in frames running past the 20 s gust); fixed in afa764d6.
No results.json, logs or pictures committed.
