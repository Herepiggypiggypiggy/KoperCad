# Evidence: fan drawn over the hot-spot cards

source at git 2a40d6ccf7bb2e5c8deb0e7b9d0aa46ffd386038

- 2066 (from #2224) passes at 1366x768 and 1920x1080 with check_layout: head/report.md.
- The change is drawing order and colour only, so it is shown by pictures, not by an assertion; there is no guard that fails on main. In head/*cabinet-map-with-fan*.jpg at 1366x768 the ring and the jet arrow now lie over the "Plate by T1" card (before: under it).
