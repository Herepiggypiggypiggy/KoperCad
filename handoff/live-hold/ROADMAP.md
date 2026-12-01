# Live Operate hold: roadmap

Scope: a held Operate button on the Simulate Live card must stay held (drive keeps running, brake stays open) while the text above it changes and while the pointer drifts.

Done
- Text above the Operate buttons keeps the tallest height seen since Live went on (`LiveView::head_height`).
- A press stays down until the mouse button comes up (`primary_down`), wherever the pointer is.
- Headless tests `live_hold_tests.rs`, guard scenarios 2925 / 2925b, 611 and 1790 pairs expect `push button · pressed`.

Next
- A session with a display runs scripts/qa.sh for 2925, 2925b, 611, 611b, 1790, 1790b and produces qa/pr<N>-<sha8>/ evidence.
