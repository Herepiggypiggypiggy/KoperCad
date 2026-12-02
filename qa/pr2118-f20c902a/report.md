# QA evidence for PR #2118

source at git f20c902a4fa2d0e50dbe35645328dc6262220926 (branch claude/project-thread-y0u5v1-mcp)
Baseline: clean main at git 0fb03f9268c8fed6053e74f63802672df5e85acf
Linux, Xvfb + openbox + lavapipe, debug builds of novo-app and novo-cli from each commit.

Where to find it: `kopercad-cli qa` (huge window sizes refused) and `kopercad-cli test-user` (MCP tools).

## 1. QA refuses huge sizes, still runs the normal ones (PR head)

```
$ kopercad-cli qa run 01-start-and-example.qa --size 100000x100000
novo: `100000x100000` is not a size (write WIDTHxHEIGHT, like 1366x768, each side 1 to 8192)
exit=2

$ kopercad-cli qa run <scenario with @sizes 100000x100000>
novo: no scenario could be loaded:
  /home/user/ev/scn/9001-huge.qa: line 3: `100000x100000` is not a size (write WIDTHxHEIGHT, like 1366x768, each side 1 to 8192)
exit=2

$ kopercad-cli qa run <folder: huge-@sizes file + 01-start-and-example> --size 1366x768 --size 1920x1080 (tail)
  ok      check_layout

10 run(s), 0 failed, 3 finding(s). Report: /home/user/ev/full/report.md
1 scenario file(s) skipped (not run):
  /home/user/ev/scn/9001-huge.qa: line 3: `100000x100000` is not a size (write WIDTHxHEIGHT, like 1366x768, each side 1 to 8192)
```

Pictures: a normal QA run of scenarios 01-05 at 1366x768 and 1920x1080 (10 runs, 0 failed, 0 blocking
findings; 3 S4 "controls may overlap" notes on the 1920x1080 menus run, docks and menus stacking on
purpose). Gate summary:

**QA gate: PASS** (10 run(s), 0 failed, 0 blocking finding(s))

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 01-start-and-example | pass | pass |
| 02-workspaces | pass | pass |
| 03-menus | pass | pass |
| 04-command-search | pass | pass |
| 05-fixture-motor-starter | pass | pass |

Pictures and the full run report are on the project mount: /mnt/project-files/qa/pr2118-f20c902a/ (shots/, report-run.md).

## 2. test-user MCP (PR head): 23 tools, click with no arguments errors

```
>> {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "qa", "version": "1"}}}
<< {"id": 1, "jsonrpc": "2.0", "result": {"capabilities": {"tools": {}}, "instructions": "You are a first-time KoperCAD user with a screen, a mouse and a keyboard. Call screenshot to see the window. Coordinates are window points (the same units ui_tree reports; a screenshot's pixels are points times it
>> {"jsonrpc": "2.0", "id": 2, "method": "tools/list"}
<< tools/list: 23 tools
screenshot, ui_tree, click_text, click, mouse_down, mouse_up, move, drag, scroll, key, text, wait, resize, scene, answer_dialog, dialogs, info, restart, check_layout, check_text, finding, report, quit
   scene: listed
   answer_dialog: listed
   dialogs: listed
   mouse_down: listed
   mouse_up: listed
>> {"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "click", "arguments": {}}}
<< click {}: {"id": 3, "jsonrpc": "2.0", "result": {"content": [{"text": "click needs x, y", "type": "text"}], "isError": true}}
```

## 3. Baseline on clean main (0fb03f9268c8)

`kopercad-cli qa run 01-start-and-example.qa --size 100000x100000`: no output and no refusal; it was killed by
a 60 s limit (exit=124, "Terminated"): the run hangs on the huge window.

test-user MCP on main (18 tools, the five missing, click with no arguments is accepted as "ok"):

```
>> {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "qa", "version": "1"}}}
<< {"id": 1, "jsonrpc": "2.0", "result": {"capabilities": {"tools": {}}, "instructions": "You are a first-time KoperCAD user with a screen, a mouse and a keyboard. Call screenshot to see the window. Coordinates are window points (the same units ui_tree reports; a screenshot's pixels are points times it
>> {"jsonrpc": "2.0", "id": 2, "method": "tools/list"}
<< tools/list: 18 tools
screenshot, ui_tree, click_text, click, move, drag, scroll, key, text, wait, resize, info, restart, check_layout, check_text, finding, report, quit
   scene: MISSING
   answer_dialog: MISSING
   dialogs: MISSING
   mouse_down: MISSING
   mouse_up: MISSING
>> {"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "click", "arguments": {}}}
<< click {}: {"id": 3, "jsonrpc": "2.0", "result": {"content": [{"text": "ok (window 1366.0x768.0 points, frame 79)", "type": "text"}], "isError": false}}
```
