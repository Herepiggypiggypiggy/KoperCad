**QA gate: FAIL** (28 run(s), 1 failed, 1 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 20103-macro-placed-line-stays-with-parts-card | pass | pass |
| 20106-place-macro-shows-what-to-connect | pass | pass |
| 20107-undo-takes-the-parts-card-away | pass | pass |
| 20108-rails-cell-takes-decimal-comma-1920 | - | pass |
| 20108-rails-cell-takes-decimal-comma | pass | - |
| 20109-cut-list-scrap-reads-zero-1920 | - | pass |
| 20109-cut-list-scrap-reads-zero | pass | - |
| 223-macro-on-generated-page-goes-to-drawing | pass | - |
| 224-macro-on-generated-page-1920 | - | pass |
| 310-supply-macro-feeds-live | pass | pass |
| 792-circuit-lands-in-view | pass | pass |
| 797-circuit-lands-at-the-pointer | pass | - |
| 797b-circuit-lands-at-the-pointer-1920 | - | pass |
| 99-plc-macro-points-to-card | pass | - |
| 99b-plc-macro-points-to-card-1920 | - | pass |
| 1612-live-why-open-coil-return-1920 | - | FAIL F-003 |
| 1612-rails-list-refuses-duct-overlap-1920 | - | pass |
| 1612-rails-list-refuses-duct-overlap | pass | - |
| 1590-about-names-graphics-tried-last | pass | pass |
| 1590-controller-gamepad | pass | - |
| 1590-duct-ends-trim-1920 | - | pass |
| 1590-duct-ends-trim | pass | - |

Blocking findings:

- F-003 S3 (Schematic, 1920x1080): `to the other side of the supply` not on screen
