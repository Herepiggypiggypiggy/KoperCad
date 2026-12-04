# Grid dots on high-DPI screens
Scope: sheet grid dots and other hairlines keep a visible size at display scale 1.0 to 3.0.
Done: dot width in points rounded to whole device pixels (`novo_canvas::grid::dot_width_pt`), dark theme dots stronger, QA 21501-21503.
Not here: macros landing off grid (separate thread).
