# New pump station project (template)

A starting point for a pump station instead of a blank project: a plant-shaped structure tree (control
cabinet, one section per pump, field devices for level, pressure and flow), drawing pages filed under it with
circuits from the standard circuit library (`docs/CIRCUIT-LIBRARY.md`), and the cover pages as one generated
"Front matter" page. The New project window picks the number of pumps (1 to 4), whether each pump gets a
thermistor relay and whether each pump runs on a frequency drive.

Find it in the app: Start centre, "Templates and examples", "Pump station" (command `file.new_pump`).

Built by `novo_examples::gallery::template::plants`; the scorecard builds it with two pumps and a fixed issue
date. It is a template, not a finished design: ratings are left for the project, so devices carry no catalogue
parts until Assign parts proposes them. The mains supply, the 24 V control supply and the connections between
the circuits are drawn, so a new project runs in the live view as it is; wire numbers are given when the numbering
scheme is chosen. The scorecard keeps the parts gates below "done" on purpose.
