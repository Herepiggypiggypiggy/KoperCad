#!/usr/bin/env bash
# Selective QA gate, step 1: from the files a change touches, print the QA scenarios that must run.
# Plain bash, awk and git. Rules: qa/gates/selective.map, core: qa/gates/core.list, extras per area:
# qa/gates/areas.list, the curated full set: qa/gates/restructure.list. Docs: docs/testing/selective-gate.md.
#
#   scripts/qa-select.sh                       files changed since the merge base with origin/main (working tree included)
#   scripts/qa-select.sh --base REF [--head REF]   files changed between two commits
#   scripts/qa-select.sh --files FILE|-        file names, one per line (a test, or a PR file list)
#   scripts/qa-select.sh --explain             why: each file, the rule that took it, and the areas (on stderr)
#   scripts/qa-select.sh --check               check the map, core and extras (CI); no selection
#   scripts/qa-select.sh --mode                print only `none`, `selective` or `full`
#
# Output: scenario file names, one per line, in a stable order. `none`: nothing runs (docs and tests only).
# `full`: a file that everything can notice changed (theme, data model, canvas, QA runner) or that
# no rule knows: the whole restructure list. Otherwise: the core, the restructure-list scenarios of the
# touched areas, the area extras, and the scenario files the change adds or edits.
set -euo pipefail
cd "$(dirname "$0")/.."
map=qa/gates/selective.map; core=qa/gates/core.list; extras=qa/gates/areas.list; full=qa/gates/restructure.list
base=""; head=""; filesarg=""; explain=0; check=0; modeonly=0
while [ $# -gt 0 ]; do
  case $1 in
    --base) base=$2; shift 2 ;;
    --head) head=$2; shift 2 ;;
    --files) filesarg=$2; shift 2 ;;
    --explain) explain=1; shift ;;
    --check) check=1; shift ;;
    --mode) modeonly=1; shift ;;
    *) echo "qa-select: unknown option $1" >&2; exit 2 ;;
  esac
done
say() { [ "$explain" = 1 ] && echo "qa-select: $*" >&2 || true; }
lines() { sed -e 's/\r$//' "$1" | grep -v -E '^[[:space:]]*(#|$)' || true; }
area_of() { sed -n 's/^@area[[:space:]]*//p' "qa/scenarios/$1" | head -1 | sed 's/[[:space:]]*$//'; }

# Rules: "pattern<TAB>words"; groups: name -> areas.
declare -A group=()
rp=(); rw=()
while IFS= read -r l; do
  l=${l%$'\r'}
  case $l in ''|'#'*) continue ;; esac
  if [[ $l == @group* ]]; then
    n=${l#@group }; g=${n%%=*}; g=${g// /}; group[$g]=${n#*=}; continue
  fi
  read -r p rest <<< "$l"
  rp+=("$p"); rw+=("$rest")
done < "$map"

expand() { # words -> areas, groups expanded
  local w out=""
  for w in $1; do
    if [[ $w == @* ]]; then out="$out ${group[${w#@}]:-}"; else out="$out $w"; fi
  done
  echo $out
}
rule_for() { # file -> index of the first rule, or -1
  local f=$1 i
  for i in "${!rp[@]}"; do
    # shellcheck disable=SC2254
    case $f in ${rp[$i]}) echo "$i"; return ;; esac
  done
  echo -1
}

if [ "$check" = 1 ]; then
  bad=0
  fail() { echo "qa-select --check: $*" >&2; bad=1; }
  declare -A known=()
  for f in qa/scenarios/*.qa; do a=$(area_of "$(basename "$f")"); [ -n "$a" ] && known[$a]=1; done
  declare -A covered=()
  while IFS= read -r s; do [ -f "qa/scenarios/$s" ] || { fail "$full names $s, which does not exist"; continue; }; a=$(area_of "$s"); [ -n "$a" ] && covered[$a]=1; done < <(lines "$full")
  while IFS= read -r s; do [ -f "qa/scenarios/$s" ] || fail "$core names $s, which does not exist"; done < <(lines "$core")
  sect=""
  while IFS= read -r l; do
    if [[ $l == \[*\] ]]; then sect=${l:1:${#l}-2}; [ -n "${known[$sect]:-}" ] || fail "$extras: area $sect has no scenario with that @area"; continue; fi
    [ -f "qa/scenarios/$l" ] || { fail "$extras names $l, which does not exist"; continue; }
    [ -n "$sect" ] || { fail "$extras: $l is before any [Area] line"; continue; }
    [ "$(area_of "$l")" = "$sect" ] || fail "$extras: $l has @area $(area_of "$l"), listed under [$sect]"
    covered[$sect]=1
  done < <(lines "$extras")
  declare -A said=()
  for i in "${!rp[@]}"; do
    for w in $(expand "${rw[$i]}"); do
      case $w in none|full|core|refs) continue ;; esac
      [ -z "${said[$w]:-}" ] || continue
      [ -n "${known[$w]:-}" ] || { fail "rule ${rp[$i]}: area $w has no scenario with that @area"; said[$w]=1; continue; }
      [ -n "${covered[$w]:-}" ] || { fail "area $w (first used by rule ${rp[$i]}) has no scenario in $full or $extras: add one under [$w]"; said[$w]=1; }
    done
    for w in ${rw[$i]}; do [[ $w == @* ]] && [ -z "${group[${w#@}]:-}" ] && fail "rule ${rp[$i]}: group $w is not defined"; done
  done
  # Every tracked source file under crates/novo-app/src must have a rule that is not the unknown-file default.
  while IFS= read -r f; do
    [ "$(rule_for "$f")" = -1 ] && fail "no rule for $f (add a line to $map)"
  done < <(git ls-files 'crates/novo-app/src/*' 'crates/*/Cargo.toml' 'crates/*/src/*.rs' | grep -E '\.(rs|toml)$')
  [ "$bad" = 0 ] && echo "qa-select: map, core and extras are consistent" && exit 0
  exit 1
fi

cost() { # scenario files -> "N runs, about M min" (seconds of the slower size from qa/gates/timings.tsv, 40 s when never timed)
  local n=0 t=0 s z k sec
  for s in "$@"; do
    z=$(sed -n 's/^@sizes[[:space:]]*//p' "qa/scenarios/$s" | head -1 | wc -w); [ "$z" -gt 0 ] || z=2
    sec=$(awk -F'\t' -v k="$s" '$1==k{print $2}' qa/gates/timings.tsv 2>/dev/null); sec=${sec:-40}
    n=$((n + z)); t=$((t + z * sec))
  done
  echo "$n runs, about $((t / 60)) min"
}

# Changed files.
if [ -n "$filesarg" ]; then
  if [ "$filesarg" = - ]; then changed=$(cat); else changed=$(cat "$filesarg"); fi
else
  if [ -z "$base" ]; then
    git rev-parse --verify -q origin/main >/dev/null || git fetch -q origin main 2>/dev/null || true
    base=$(git merge-base origin/main HEAD 2>/dev/null || git rev-parse HEAD~1)
  fi
  if [ -n "$head" ]; then changed=$(git diff --name-only "$base" "$head")
  else changed=$( { git diff --name-only "$base"; git ls-files -o --exclude-standard; } | sort -u ); fi
fi
changed=$(printf '%s\n' "$changed" | sed -e 's/\r$//' | grep -v '^$' || true)

mode=none; areas=" "; scen=()
while IFS= read -r f; do
  [ -n "$f" ] || continue
  case $f in qa/scenarios/*.qa) [ -f "$f" ] && scen+=("$(basename "$f")"); mode=${mode/none/selective}; say "$f: scenario changed, it runs"; continue ;; esac
  i=$(rule_for "$f")
  if [ "$i" = -1 ]; then say "$f: no rule, so the full gate"; mode=full; continue; fi
  w=$(expand "${rw[$i]}")
  case " $w " in *" refs "*) # a fixture or replay file: the scenarios that name it, plus the Hostile ones (a new fixture shifts their seeds)
    while IFS= read -r r; do scen+=("$(basename "$r")"); say "$f: named by $(basename "$r")"; done < <(grep -l -F -- "$f" qa/scenarios/*.qa 2>/dev/null || true)
    w="${w/refs/Hostile}" ;; esac
  say "$f: rule ${rp[$i]} -> $w"
  case " $w " in
    *" full "*) mode=full ;;
    *" none "*) ;;
    *" core "*) [ "$mode" = full ] || mode=selective ;;
    *) [ "$mode" = full ] || mode=selective; areas="$areas$w " ;;
  esac
done <<< "$changed"
[ "$modeonly" = 1 ] && { echo "$mode"; exit 0; }
case $mode in
  none) say "nothing that a scenario can notice changed: no scenarios"; exit 0 ;;
  full) say "full gate: $(lines "$full" | wc -l) scenarios, $(cost $(lines "$full"))"; lines "$full"; exit 0 ;;
esac

# Selective: core, then the restructure list and extras for each touched area, then changed scenarios.
declare -A seen=(); out=()
add() { [ -f "qa/scenarios/$1" ] || return 0; [ -n "${seen[$1]:-}" ] && return 0; seen[$1]=1; out+=("$1"); }
while IFS= read -r s; do add "$s"; done < <(lines "$core")
while IFS= read -r s; do
  a=$(area_of "$s")
  case "$areas" in *" $a "*) add "$s" ;; esac
done < <(lines "$full")
sect=""
while IFS= read -r l; do
  if [[ $l == \[*\] ]]; then sect=${l:1:${#l}-2}; continue; fi
  case "$areas" in *" $sect "*) add "$l" ;; esac
done < <(lines "$extras")
for s in "${scen[@]:-}"; do [ -n "$s" ] && add "$s"; done
say "areas:$(echo "$areas" | tr ' ' '\n' | sort -u | tr '\n' ' ')"
say "selected ${#out[@]} of $(lines "$full" | wc -l) scenarios, $(cost "${out[@]}")"
printf '%s\n' "${out[@]}"
