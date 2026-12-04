# Supply terminals roadmap
1. Motor starter example: incoming strip -X0 and cable -W0 (done, this PR).
2. Starter macro "Three-phase supply": incoming L1 L2 L3 terminals. Not done: the macro's open points are what `supply_feeds` and `starter_macros_clean` expect, so an incoming terminal row needs those two changed together.
3. Phase potentials declared at source (sibling thread), then X0:L (control) can come from L1.
