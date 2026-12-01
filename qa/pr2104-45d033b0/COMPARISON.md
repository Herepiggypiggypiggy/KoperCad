# Evidence for head 45d033b0 (PR #2104)

Code source: git 45d033b08f (HEAD.txt). This folder's commit adds only the 91041 popover step and this evidence.

- Scenarios 91040, 91041, 91042 pass at 1366x768 and 1920x1080 on 45d033b0 (shots/ from that run; report.md is the 91041 rerun with the popover step).
- 91041 no longer expects a red sentence: it expects "bad.csv", "line 2:" (the text beside the triangle), and now clicks the triangle (`click_text "Error: "`) and expects the popover text "The file was not loaded".
- shots/91041-calculations-load-tables-1366x768-03-refusal-popover.png shows the triangle, the line named in the refusal, and the popover.
- Safety census: `problem_census_safety_stays_under_its_ceiling` passes, ceiling file untouched (66).
- Remaining S4 layout advisories at 1920x1080 (stacked dialog and dock) are the same as at 62f75045.
