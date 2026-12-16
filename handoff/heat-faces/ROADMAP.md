# Heat faces: roadmap
Goal (the owner, 2026-12-02): heat on the plate rear and on every enclosure face, accurate and visible.
Done in PR 1: per-face switches (Faces menu), inside/outside wall maps (new solver field `wall_outer_field_c`), walls' own fitted colour scale with its own key, hover temperature per surface, Look at rear / front.
Next (PR 2, separate branch): see inside without losing the walls: peel-away or section plane that clips the scene enclosure and the overlays; rear wall behind the plate at its true plane (needs the plate path: plate_to_outside_or); plate front vs rear difference from the setback gap model; wall conduction between faces; door window part.
Open: validation stays "model" (ENCLOSURE_VALIDATED false); no measurement exists.
