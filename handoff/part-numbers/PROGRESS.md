2026-12-17 10:00 UTC part numbers on the drawing built, PR 3027, QA 3027* pass at 1366 and 1920

## 2026-12-17/18 follow-up (PR after 3027)
- -K2/-K3 of the safety machine example: the part numbers are placed (K2 on one line, K3 wrapped to two); on a small screen at "fit" zoom the text-floor rule (declutter) hides secondary text that would overlap, so they show from about 1920 wide or when zoomed in. The "left off" gap reported on 3027 was this display rule, not placement.
- Scene dump token `parts left off N end` (PageScene::parts_left_off) counts part numbers the placement dropped for lack of room; 3027h expects 0 on six shipped examples, 3027i checks the safety machine coil row at 1920.
- Test novo-editor/tests/part_number_key.rs keeps the editor's "show_part" literal equal to novo_canvas::model::SHOW_PART_KEY.
