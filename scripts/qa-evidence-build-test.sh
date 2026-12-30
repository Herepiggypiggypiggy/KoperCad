#!/usr/bin/env bash
# Tests of scripts/qa-evidence-build.sh: packing the pictures, a failing or incomplete tar, and finishing a
# folder that an earlier run left half written. Runs in a throwaway repository with a stand-in for qa-gate.sh,
# so it needs no build and no screen. Bash, git and tar only.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
t=$(mktemp -d "${TMPDIR:-/tmp}/qa-evidence-test.XXXXXX"); trap 'rm -rf "$t"' EXIT
repo=$t/repo; out=$t/out; real_tar=$(command -v tar)
failed=0
ok() { echo "ok   $1"; }
no() { echo "FAIL $1"; failed=1; }
check() { local what=$1; shift; if "$@" >/dev/null 2>&1; then ok "$what"; else no "$what"; fi; }

mkdir -p "$repo/scripts" "$repo/qa/scenarios" "$out"
cp "$here/qa-evidence-build.sh" "$here/qa-evidence-check.sh" "$repo/scripts/"
cat > "$repo/scripts/qa-gate.sh" <<'EOF'
#!/usr/bin/env bash
# Stand-in: 15 scenarios' worth of pictures (two each) at both sizes.
while [ $# -gt 0 ]; do case $1 in --out) o=$2; shift 2 ;; *) shift ;; esac; done
mkdir -p "$o/shots"
for i in $(seq 10 24); do for s in 1366x768 1920x1080; do for n in 01 02; do echo "$i $s $n" > "$o/shots/$i-x-$s-$n-shot.png"; done; done; done
echo "- scenarios: 1, exit code 0, 1366x768 1920x1080" > "$o/gate.md"
echo "1366x768 1920x1080" > "$o/report.md"; cp "$o/report.md" "$o/summary.md"
echo "a.qa" > "$o/selected.list"; echo "a.qa 1" > "$o/timings.tsv"
EOF
chmod +x "$repo"/scripts/*.sh
cd "$repo"
git init -q -b main . && git config user.name t && git config user.email t@example.invalid
git add -A && git commit -qm base
git checkout -qb work && echo "@title a" > qa/scenarios/a.qa && git add -A && git commit -qm scenario
head=$(git rev-parse HEAD); dest=$out/pr1-${head:0:8}
build() { scripts/qa-evidence-build.sh 1 --out-root "$out" --base main "$@"; }
# Every picture exactly once, loose or in the archive.
pictures() { { ls "$1/shots"; [ ! -f "$1/shots.tar.gz" ] || "$real_tar" -tzf "$1/shots.tar.gz"; } | sed 's|^\./||' | grep '\.png$' | sort; }
complete() { [ "$(pictures "$1" | wc -l)" = 60 ] && [ "$(pictures "$1" | uniq | wc -l)" = 60 ] && [ -f "$1/README.md" ]; }

check "a build writes a folder that passes the check" build
check "every picture is there once" complete "$dest"
if build >/dev/null 2>&1; then no "a finished folder is not replaced without --force"; else ok "a finished folder is not replaced without --force"; fi

# A stand-in tar that fails the way tar does on a network mount, and one that leaves a picture out.
mkdir -p "$t/bad-tar" "$t/short-tar"
printf '#!/bin/sh\ncase "$1" in *c*) "%s" "$@"; echo "tar: file changed as we read it" >&2; exit 1 ;; esac\nexec "%s" "$@"\n' "$real_tar" "$real_tar" > "$t/bad-tar/tar"
cat > "$t/short-tar/tar" <<EOF
#!/usr/bin/env bash
if [[ \$1 == *c* ]]; then list=\${@: -1}; sed -i '1d' "\$list"; fi
exec "$real_tar" "\$@"
EOF
chmod +x "$t"/*-tar/tar
for kind in bad-tar short-tar; do
  rm -rf "$dest"
  if PATH="$t/$kind:$PATH" build >/dev/null 2>&1; then no "$kind: the build fails"; else ok "$kind: the build fails"; fi
  if [ -f "$dest/README.md" ]; then no "$kind: no README for a folder that is not complete"; else ok "$kind: no README for a folder that is not complete"; fi
done

# A run that stopped while copying to the output folder: the marker, part of the files, a test result.
rm -rf "$dest"; mkdir -p "$dest/shots"; : > "$dest/.unfinished"; echo partial > "$dest/shots.tar.gz"; echo "PASS" > "$dest/local-ci.txt"
check "a second run finishes a half-written folder without --force" build
check "the finished folder is complete" complete "$dest"
check "the test result in it is kept" grep -q PASS "$dest/local-ci.txt"
check "no marker is left" test ! -e "$dest/.unfinished"
check "--force replaces a finished folder" build --force
check "and it is still complete" complete "$dest"

# --repack of a folder with loose pictures.
loose=$t/pr2-${head:0:8}; rm -rf "$loose"; cp -r "$dest" "$loose"
"$real_tar" -xzf "$loose/shots.tar.gz" -C "$loose/shots" && rm "$loose/shots.tar.gz"
if PATH="$t/bad-tar:$PATH" scripts/qa-evidence-build.sh --repack "$loose" >/dev/null 2>&1; then no "--repack fails with tar"; else ok "--repack fails with tar"; fi
check "a failed --repack loses no picture" complete "$loose"
check "--repack packs the folder" scripts/qa-evidence-build.sh --repack "$loose"
check "and keeps every picture" complete "$loose"
check "--repack twice is safe" scripts/qa-evidence-build.sh --repack "$loose"
check "and still keeps every picture" complete "$loose"

exit $failed
