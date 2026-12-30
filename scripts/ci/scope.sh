#!/usr/bin/env bash
# What a pull request needs from CI (docs/testing/ci-tiers.md). Writes outputs for GitHub Actions:
#   lesson_only  every changed file is a lesson, lesson claims test, QA scenario/fixture, handoff or doc
#   full         run the whole workspace: main, manual and nightly runs, the `full-ci` label, or a change that
#                no crate owns (Cargo.toml, Cargo.lock, toolchain, ci.yml, assets outside the lessons, ...)
#   pkgs         "-p a -p b ...": the changed crates plus every crate that depends on them (novo-cfd left out;
#                its physics runs have their own job)
#   app          the packages include novo-app (the big one: eight test shards instead of one)
#   cfd          novo-cfd itself changed, or full: the slow physics shards run on this pull request
#   addon        add-on parts changed, or full: the add-on jobs run on this pull request
#   single       one test shard is enough (lesson-only, or the packages leave out novo-app)
# Pull requests are scoped, everything else is full. Environment: EVENT (github.event_name), PR (number),
# REPO (owner/name), GH_TOKEN, FULL_LABEL (true when the pull request carries the label full-ci).
# Local use: scripts/ci/scope.sh --files FILE [--full]   (FILE lists changed paths, one per line; prints to stdout).
set -euo pipefail
cd "$(dirname "$0")/../.."
files=""; full=false; local_mode=0
if [ "${1:-}" = --files ]; then local_mode=1; files=$(cat "$2"); [ "${3:-}" = --full ] && full=true
elif [ "${EVENT:-}" = pull_request ]; then
  files=$(gh api --paginate "repos/$REPO/pulls/$PR/files?per_page=100" --jq '.[].filename' || true)
  [ "${FULL_LABEL:-false}" = true ] && full=true
  # No file list (API trouble): the safe answer is everything.
  [ -n "$files" ] || full=true
else
  full=true
fi
lesson_re='^(assets/lessons/|crates/novo-app/src/app/lesson/claims_[^/]*_tests\.rs$|crates/novo-tests/tests/(lessons|golden)/|qa/(scenarios|fixtures)/|handoff/|docs/|[^/]*\.md$)'
lesson_only=false
if [ "$full" = false ] && [ -n "$files" ] && [ -z "$(echo "$files" | grep -Ev "$lesson_re" || true)" ]; then lesson_only=true; fi

pkgs=""; app=false; cfd=false; addon=false
# A lesson-only pull request that touches a Rust file (a claims test) still gets clippy on novo-app.
if [ "$lesson_only" = true ] && echo "$files" | grep -q '\.rs$'; then pkgs="-p novo-app"; fi
if [ "$full" = true ]; then cfd=true; addon=true
elif [ "$lesson_only" = false ]; then
  addon_re='^(addons/|crates/(novo-controller|novo-addons)/|crates/novo-tests/tests/controllers_addon\.rs|scripts/build-(controllers|crane-kit|mcc-kit|building-kit|site-kit)-addon\.sh|scripts/gates/(crane|mcc|building|conveyor)-kit\.sh)'
  echo "$files" | grep -Eq "$addon_re" && addon=true
  echo "$files" | grep -Eq '^crates/novo-cfd/' && cfd=true
  # Files that are not rust tests' input: docs, handoff, QA, scripts, other workflows, tools. Anything else that is
  # not inside crates/ (Cargo.toml, Cargo.lock, toolchain, ci.yml, assets, ...) is run as the whole workspace.
  ignore_re='^(assets/lessons/|examples/|docs/|handoff/|qa/|scripts/|tools/|addons/|\.github/(workflows/(restructure-gate|full-qa|perf|express|full-ci|experimental|package-windows|qa-evidence-guard|set-release-notes|tag-release|publish-release)\.yml|ISSUE_TEMPLATE/|[^/]*\.md)|[^/]*\.md$|LICENSE|\.gitignore$)'
  other=$(echo "$files" | grep -Ev '^crates/[^/]+/' | grep -Ev "$ignore_re" || true)
  if echo "$files" | grep -q '^scripts/ci/' ; then other="scripts/ci"; fi
  if [ -n "$other" ]; then full=true; cfd=true; addon=true; fi
fi
if [ "$full" = false ] && [ "$lesson_only" = false ]; then
  changed=$(echo "$files" | sed -n 's|^crates/\([^/]*\)/.*|\1|p' | sort -u | tr '\n' ' ')
  # Embedded data: the lessons and the shipped examples are read by the app, the CLI and the cross-crate tests.
  if echo "$files" | grep -q '^assets/lessons/'; then changed="$changed novo-app novo-cli novo-tests"; fi
  if echo "$files" | grep -q '^examples/'; then changed="$changed novo-examples novo-app novo-cli novo-tests"; fi
  pkgs=$(cargo metadata --format-version 1 --no-deps | python3 -I -c '
import json, sys, os
m = json.load(sys.stdin)
changed = set(sys.argv[1].split())
byname = {}
for p in m["packages"]:
    byname[p["name"]] = os.path.basename(os.path.dirname(p["manifest_path"]))
dirs = {d: n for n, d in byname.items()}
normal = {n: set() for n in byname}
dev = {n: set() for n in byname}
for p in m["packages"]:
    for d in p["dependencies"]:
        if d.get("path") and d["name"] in normal:
            (dev if d.get("kind") == "dev" else normal)[d["name"]].add(p["name"])
# A change reaches the crates that build on it (normal and build dependencies, transitively). A crate that only
# dev-depends on a member (its tests use it) is affected too, but not its own dependents: its library did not change.
todo = [dirs[c] for c in changed if c in dirs]
seen = set(todo)
while todo:
    n = todo.pop()
    for r in normal.get(n, ()):
        if r not in seen:
            seen.add(r); todo.append(r)
for n in list(seen):
    seen |= dev.get(n, set())
seen.discard("novo-cfd")
print(" ".join("-p " + n for n in sorted(seen)))
' "$changed")
  # novo-learn's tests read the courses of every add-on (tests/repo_courses.rs), so an add-on change runs them.
  # Only that crate: nothing that builds on it sees a change under addons/.
  if echo "$files" | grep -q '^addons/' && [[ " $pkgs " != *" -p novo-learn "* ]]; then pkgs="${pkgs:+$pkgs }-p novo-learn"; fi
  # A crate dir that is not a workspace member (or no crate at all): nothing scoped to run is not "no tests", run everything.
  if [ -z "$pkgs" ] && [ -n "$changed" ]; then full=true; fi
  case " $pkgs " in *" novo-app "*) app=true ;; esac
fi
[ "$full" = false ] || { pkgs=""; app=true; }
# One test shard is enough when the pull request is lesson-only or leaves out novo-app (the other shards end at once).
single=false; { [ "$lesson_only" = true ] || { [ "$full" = false ] && [ "$app" = false ]; }; } && single=true
out() { if [ "$local_mode" = 1 ]; then echo "$1=$2"; else echo "$1=$2" >> "$GITHUB_OUTPUT"; fi; }
out lesson_only "$lesson_only"; out full "$full"; out pkgs "$pkgs"; out app "$app"; out cfd "$cfd"; out addon "$addon"; out single "$single"
summary="scope: full=$full lesson_only=$lesson_only app=$app cfd=$cfd addon=$addon packages: ${pkgs:-(all)}"
if [ "$local_mode" = 1 ]; then echo "$summary"; else echo "$summary" >> "$GITHUB_STEP_SUMMARY"; fi
