# Evidence: fans inside drawn on the heat map, heat-up includes them

source at git 01291852cab6c7490c42377fa0d0f1570ea45382

- 2066 (new) passes at 1366x768 and 1920x1080 with check_layout: head/report.md (cabinet-map-with-fan pictures show the ring and jet arrow)
- 1860 and 1860b (Fans inside label) pass at both sizes: regress/report.md. 1860-heat-door-seal-filter-mat at 1920x1080 fails on its click_text "G4 coarse mat"; that failure is already recorded in HEAT/A-C-A.md and is not touched by this change.
- Guard: 2066 fails on clean main 98761a7a3db589baacd7cd416ad2494dd2b955e9 (the label does not say the heat-up includes the fans): baseline/report.md
- Engine: novo-thermal test a_fan_inside_cools_the_device_in_a_heat_up_too shows the 2D heat-up already applies the fan; the QA fan sat outside the jet of T1, so T1 did not change.
