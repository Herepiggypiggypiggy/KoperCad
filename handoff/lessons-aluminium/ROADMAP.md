# ALU-301 Machine safety II: calculation (Aluminium lead thread)

Owner: Aluminium lead thread. Courses split over ten threads, see MAIN threads list. My course: ALU-301.
QA walk block 4300-4319. Lesson ids alu301-*. Path id `alu-301`.

| Lesson | Teaches | Worked numbers (engine, 220 d x 16 h, 600 s cycle = 21120 ops/y) |
| --- | --- | --- |
| alu301-pl-calc | B10d -> MTTFd -> category/DC/CCF -> PFHd -> PL, achieved vs required | cat 1 B10d 100k: MTTFd 47.3 y, PL c; cat 3 DC 90 %: PL d (1.10e-7); DC 99 % and B10d 1M: PL e (2.42e-8) |
| alu301-parts-data | B10d from device property, wear-out T10d (4.7 y at 100k), cat 2 test interval | replace after 4.7 y |
| alu301-sil-route | IEC 62061: architectures A-D, SFF, HFT, beta, PFH | A 1e-7 SIL1 limit none; D (DC 90 %) SIL 3 |
| alu301-two-routes | one function on both routes, compare | PL d vs SIL 2 |
| alu301-estimate-honesty | what is exact, what is a model; caps; closed form vs table | MTTFd cap 100 y |

Depends on the safety lessons thread (prefix safety-): anchors for the Safety window, stored-function check, safety example.
Prerequisite lessons named in `needs`: safety-risk-to-required-level (theirs).
Gaps (app features missing): Safety-window anchors, check on stored function rating, solve ops to edit a function. Owned by safety thread.
