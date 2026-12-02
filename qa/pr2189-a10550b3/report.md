# PR 2189 evidence

Code head a10550b35f9b804ff601cdb6bd204d2bc8c51e97 (HEAD.txt); source at git a10550b35f. Sizes 1366x768 and 1920x1080, check_layout in every run. The commit that adds this folder also repairs the two scenarios (scenario files only, no app code); the app code is unchanged from a10550b3.

Pictures are on the project mount, not in the repo: `/mnt/project-files/qa/pr2189-a10550b3/<run>/shots/`.

## Guard scenarios (never run before this)

Both scenarios were wrong, not the app, and were repaired:
- 21290: Preferences was left with Escape (never saved), and the Choose... button sat below the fold at 1366. Now scrolls, picks the folder, presses Done, picks "Heater with thermostat" (the fixture's real display name), and asserts Rename, Edit parameters... and Delete are disabled and Copy to my macros is enabled.
- 21291: a hardcoded click at x 1205 hit the Pages filter at 1920, and the Inspector's field took the search text. Now places "Maintenance socket with RCBO" from the visible list, selects it by its exact row text and deletes it.

| Run | Result |
| --- | --- |
| PR head, 21290 and 21291, both sizes | 4 of 4 pass (report-guards-pr.md). Only finding: S4 check_layout overlap, list rows clipped under the Import row of the list's scroll area; same finding on main. |
| Clean main 697473b2, same files | 4 of 4 fail (report-guards-main.md): "Company macro: read-only" absent, Rename, Edit parameters and Delete enabled on a company macro, "is not in your library any more" absent. |

Pictures show "Copy to my macros" fully in view at 1366x768 and the red "Not in your library" row after the delete.

## Regressions (macro scenarios), baselined on clean main 697473b2

20105, 21160, 9941, 9944, 186729: 10 of 10 pass at both sizes on main (report-regress-main.md) and 10 of 10 on the PR head (report-regress-pr.md). Only S4 overlap hints, the same as on main.

## Where the user finds it

Preferences > Macros > Company macro folder, then Ctrl+K "macros" > Company. Placed macros whose file is gone: Ctrl+K "macros", section "Not in your library".
