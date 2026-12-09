# New crane project (template)

A starting point for an overhead crane instead of a blank project: a crane-shaped structure tree (girder,
hoist units, operator station, cabinets, limit switches, collision protection, load cell, motors), drawing
pages filed under it and the cover pages as one generated "Front matter" page that fills itself from the
project. The pages carry circuits from the standard circuit library (`docs/CIRCUIT-LIBRARY.md`), chosen in
the New crane project window by the number of hoist units and the drive of the hoists and travel motions.

Find it in the app: Start centre, "Templates and examples", "Overhead crane" (command `file.new_crane`).

Built by `novo_examples::gallery::template::crane`; the scorecard builds it with the window's defaults and a
fixed issue date. It is a template, not a finished design: ratings are left for the project to enter, so
devices carry no catalogue parts until Assign parts proposes them, the circuits' supply points stay open for
the person to connect (Issues lists them), and wire numbers are given when the project's numbering scheme is
chosen. The scorecard therefore keeps the parts and wiring gates below "done" on purpose.
