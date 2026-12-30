#!/usr/bin/env bash
# Builds the QA evidence folder of a pull request in one command, so folder names, shas, sizes and picture
# counts are right the first time (the usual reasons for NOT READY, see scripts/qa-evidence-check.sh).
#
#   scripts/qa-evidence-build.sh <PR number> [--out-root DIR] [--also FILE.qa]... [--golden] [--base REF] [--force]
#   scripts/qa-evidence-build.sh --repack FOLDER      pack the loose pictures of an existing folder (keeps 20)
#
# Run it on the exact head of the pull request, in a clean checkout. It
#   1. finds the scenarios the pull request adds or changes under qa/scenarios (against the merge base with
#      origin/main), plus any --also file (a guard scenario that fails without the fix, a lesson walk, ...);
#   2. runs exactly those at 1366x768 and 1920x1080 in a scratch folder (outside the repository and the mount);
#   3. with --golden also runs the golden outputs check (only for a pull request that changes outputs);
#   4. writes <out-root>/pr<N>-<sha8>/ (default /mnt/project-files/qa) with HEAD.txt (full sha), BASE.txt (merge
#      base), README.md, gate.md, report.md, summary.md, selected.list, timings.tsv, at most 20 loose key pictures
#      and the rest in shots.tar.gz (the mount has a 50,000 entry limit); never results.json, logs or app.log;
#      With --force the folder is replaced, but the test results in it (local-ci*, rerun-note.md, walks-*) stay;
#      the folder is put together on local disk and copied at the end, README.md last. A run that stops while
#      copying leaves the marker .unfinished, and the next run finishes that folder without --force;
#   5. runs scripts/qa-evidence-check.sh on the folder and exits with its result.
# No clean-main run and no comparison any more: a pull request shows CI plus its own scenarios; the full gate runs
# every night on main (docs/testing/selective-gate.md). A pull request that adds or changes no scenario gets a
# README that says so and needs no run (a behaviour change should still bring a scenario). Bash and git only;
# the run itself needs what scripts/qa.sh needs.
set -euo pipefail
cd "$(dirname "$0")/.."
root=/mnt/project-files/qa; base_ref=origin/main; golden=0; force=0; pr=""; repack=""; also=()
while [ $# -gt 0 ]; do
  case $1 in
    --out-root) root=$2; shift 2 ;;
    --also) also+=("$2"); shift 2 ;;
    --golden) golden=1; shift ;;
    --base) base_ref=$2; shift 2 ;;
    --force) force=1; shift ;;
    --repack) repack=$2; shift 2 ;;
    -h|--help) sed -n '2,24p' "$0"; exit 0 ;;
    -*) echo "qa-evidence-build: unknown option $1" >&2; exit 2 ;;
    *) pr=$1; shift ;;
  esac
done

KEEP=20   # loose pictures per folder; the rest goes into shots.tar.gz

# Keep $KEEP key pictures loose (the last picture of each scenario and size, spread over both sizes) and tar the rest.
# The archive is built on local disk from local copies and only then copied into the folder: tar reading a network
# mount fails with "file changed as we read it". No loose picture is removed before the copy is proven the same.
repack_shots() {
  local d=$1 w s
  [ -d "$d/shots" ] || return 0
  w=$(mktemp -d "${TMPDIR:-/tmp}/qa-pack.XXXXXX")
  mkdir -p "$w/pics"
  # An archive from an earlier run is opened too, so the result holds every picture; a loose one wins.
  [ ! -f "$d/shots.tar.gz" ] || tar -xzf "$d/shots.tar.gz" -C "$w/pics" || { rm -rf "$w"; return 1; }
  find "$d/shots" -maxdepth 1 -type f -name '*.png' -exec cp {} "$w/pics/" \; || { rm -rf "$w"; return 1; }
  ( cd "$w/pics" && find . -maxdepth 1 -type f -name '*.png' | sed 's|^\./||' | sort ) > "$w/all.list"
  # The last picture of every scenario+size is the key one: names are <scenario>-<size>-<nn>-<label>.png.
  local keys; keys=$(awk '{ n=$0; sub(/-[0-9][0-9]*-[^-]*\.png$/, "", n); last[n]=$0 } END { for (k in last) print last[k] }' "$w/all.list" | sort)
  : > "$w/loose.list"
  for size in 1366x768 1920x1080; do echo "$keys" | grep -- "-$size-" | head -n $((KEEP / 2)) >> "$w/loose.list" || true; done
  grep -vxFf "$w/loose.list" "$w/all.list" > "$w/packed.list" || true
  if [ -s "$w/packed.list" ]; then
    # tar gets its own copy of the list, so the check below compares with what should be in the archive.
    cp "$w/packed.list" "$w/tar.list"
    tar -czf "$w/shots.tar.gz" -C "$w/pics" -T "$w/tar.list" || { echo "qa-evidence-build: tar failed; no picture removed" >&2; rm -rf "$w"; return 1; }
    tar -tzf "$w/shots.tar.gz" | sort > "$w/in.list" || { rm -rf "$w"; return 1; }
    if ! cmp -s "$w/packed.list" "$w/in.list"; then
      echo "qa-evidence-build: the archive holds $(wc -l < "$w/in.list") of $(wc -l < "$w/packed.list") pictures; no picture removed" >&2
      rm -rf "$w"; return 1
    fi
    cp "$w/shots.tar.gz" "$d/shots.tar.gz.part" && cmp -s "$w/shots.tar.gz" "$d/shots.tar.gz.part" \
      || { echo "qa-evidence-build: the archive did not copy intact into $d" >&2; rm -rf "$w"; return 1; }
    mv -f "$d/shots.tar.gz.part" "$d/shots.tar.gz"
  else
    rm -f "$d/shots.tar.gz"
  fi
  # The kept pictures go back first (some may have been in the old archive), then the packed ones go.
  while IFS= read -r s; do [ -f "$d/shots/$s" ] || cp "$w/pics/$s" "$d/shots/$s"; done < "$w/loose.list"
  while IFS= read -r s; do rm -f -- "$d/shots/$s"; done < "$w/packed.list"
  rm -rf "$w"
  s=$(find "$d/shots" -type f -name '*.png' | wc -l)
  echo "qa-evidence-build: $s loose pictures kept, the rest in shots.tar.gz"
}

if [ -n "$repack" ]; then
  [ -d "$repack" ] || { echo "qa-evidence-build: no folder $repack" >&2; exit 2; }
  # Pictures lying loose next to a shots/ folder (old layouts) move into it first.
  mkdir -p "$repack/shots"
  find "$repack" -maxdepth 1 -name '*.png' -exec mv {} "$repack/shots/" \;
  repack_shots "$repack"
  scripts/qa-evidence-check.sh "$repack"
  exit $?
fi

[[ $pr =~ ^[0-9]+$ ]] || { echo "usage: $0 <PR number> [--out-root DIR] [--also FILE.qa]... [--golden] [--base REF] [--force]" >&2; exit 2; }
if [ -n "$(git status --porcelain --untracked-files=no)" ]; then echo "qa-evidence-build: the working tree has uncommitted changes; evidence must come from the exact pushed head" >&2; exit 2; fi
head=$(git rev-parse HEAD); sha8=${head:0:8}
base=$(git merge-base "$base_ref" HEAD) || { echo "qa-evidence-build: no merge base with $base_ref (git fetch origin main)" >&2; exit 2; }
dest="$root/pr$pr-$sha8"
if [ -e "$dest" ] && [ "$force" = 0 ] && [ ! -e "$dest/.unfinished" ]; then echo "qa-evidence-build: $dest exists (use --force to replace it)" >&2; exit 2; fi

# 1. The scenarios of this pull request.
scratch=$(mktemp -d "${TMPDIR:-/tmp}/qa-evidence.XXXXXX"); trap 'rm -rf "$scratch"' EXIT
{ git diff --name-only --diff-filter=AMR "$base" HEAD -- 'qa/scenarios/*.qa' | sed 's|^qa/scenarios/||'
  for f in "${also[@]+"${also[@]}"}"; do f=${f#qa/scenarios/}; echo "$f"; done
} | sort -u > "$scratch/list"
while IFS= read -r l; do [ -f "qa/scenarios/$l" ] || { echo "qa-evidence-build: qa/scenarios/$l does not exist" >&2; exit 2; }; done < "$scratch/list"
n=$(grep -c . "$scratch/list" || true)
echo "qa-evidence-build: pr$pr head $sha8, base ${base:0:8}, $n scenario(s)"

mkdir -p "$scratch/out"
code=0
if [ "$n" -gt 0 ]; then
  scripts/qa-gate.sh --list-file "$scratch/list" --out "$scratch/out/head" || code=$?
  if [ "$code" -ne 0 ]; then
    echo "qa-evidence-build: the run FAILED (exit $code); nothing was written to the mount. Report: $scratch/out/head/report.md" >&2
    trap - EXIT; exit 1
  fi
fi
if [ "$golden" = 1 ]; then
  scripts/gate.sh g5 2>&1 | tee "$scratch/out/golden.txt" || { echo "qa-evidence-build: golden outputs check failed; nothing written" >&2; trap - EXIT; exit 1; }
fi

# 2. The folder, put together on local disk.
stage=$scratch/folder; mkdir -p "$stage"
echo "$head" > "$stage/HEAD.txt"; echo "$base" > "$stage/BASE.txt"
if [ "$n" -gt 0 ]; then
  for f in gate.md report.md summary.md selected.list timings.tsv; do [ -f "$scratch/out/head/$f" ] && cp "$scratch/out/head/$f" "$stage/$f"; done
  if [ -d "$scratch/out/head/shots" ]; then mkdir -p "$stage/shots"; cp "$scratch/out/head/shots/"*.png "$stage/shots/" 2>/dev/null || true; repack_shots "$stage"; fi
fi
[ ! -f "$scratch/out/golden.txt" ] || cp "$scratch/out/golden.txt" "$stage/golden.txt"
{
  echo "# Evidence for pull request $pr"
  echo
  echo "- head: \`$head\` (HEAD.txt)"
  echo "- merge base with main: \`$base\` (BASE.txt)"
  if [ "$n" -gt 0 ]; then
    echo "- scenarios of this pull request ($n), each at 1366x768 and 1920x1080, all passed (gate.md, report.md):"
    sed 's/^/  - /' "$scratch/list"
  else
    echo "- no scenario added or changed: CI is the evidence (a behaviour change should bring a scenario)"
  fi
  [ ! -f "$stage/golden.txt" ] || echo "- golden outputs checked against the base: golden.txt"
  echo "- no run on clean main: the nightly gate on main is the safety net (docs/testing/selective-gate.md)"
  echo "- built by scripts/qa-evidence-build.sh"
} > "$stage/README.md"

# 3. Into the output folder. The marker stands as long as the folder is half written, and README.md goes last.
# Only the files this script writes are replaced: test results of this same head (local-ci*, rerun-note.md,
# walks-*) stay, also when a run stops here.
mkdir -p "$dest"; : > "$dest/.unfinished"
( cd "$dest" && rm -rf HEAD.txt BASE.txt README.md gate.md report.md summary.md selected.list timings.tsv golden.txt shots shots.tar.gz shots.tar.gz.part )
for f in "$stage"/*; do [ "${f##*/}" = README.md ] || cp -r "$f" "$dest/"; done
[ ! -f "$stage/shots.tar.gz" ] || cmp -s "$stage/shots.tar.gz" "$dest/shots.tar.gz" || { echo "qa-evidence-build: the archive did not copy intact into $dest; run again" >&2; exit 1; }
cp "$stage/README.md" "$dest/README.md"
rm -f "$dest/.unfinished"
echo "qa-evidence-build: wrote $dest"
scripts/qa-evidence-check.sh "$dest"
