#!/usr/bin/env python3
"""Moves what a lesson PR added to the old shared lesson lists into the lesson folders.

Since PR 3029 every file a lesson owns lives in its own folder (docs/learning/PIPELINE.md, section 4a).
A lesson PR written before that edits claims.toml, baseline.txt, paths.toml, programmes.toml and
lesson/mod.rs, which no longer exist on main. Run this in your branch right after `git merge origin/main`
(the merge stops with conflicts on those files):

    git merge origin/main
    python3 scripts/migrate-lesson-lists.py
    git commit

It reads the old lists as your branch has them and as the merge base had them, and writes only what
your branch added or changed: <id>/claims.toml, <id>/baseline.txt, `paths = [...]` and `programme = ".."`
in <id>/lesson.toml, paths/<id>.toml for a new path, programmes/<programme>/<code>.toml for a new course.
Then it removes the old lists and takes main's lesson/mod.rs (build.rs finds your *_tests.rs files).
Quality findings (quality-baseline.txt) are not carried over: a new lesson has none allowed. Re-run
`kopercad-cli lesson baseline --update` afterwards if a row needs refreshing. Needs python3 3.11+ and git.
"""
import json, os, re, subprocess, sys, tomllib

ROOT = subprocess.check_output(["git", "rev-parse", "--show-toplevel"], text=True).strip()
os.chdir(ROOT)
L = "assets/lessons"


def git(*a, check=True):
    return subprocess.run(["git", *a], text=True, capture_output=True, check=check).stdout


def show(rev, path):
    r = subprocess.run(["git", "show", f"{rev}:{path}"], text=True, capture_output=True)
    return r.stdout if r.returncode == 0 else None


def q(s):
    return json.dumps(s, ensure_ascii=False)


other = git("rev-parse", "-q", "--verify", "MERGE_HEAD", check=False).strip()
if not other:
    sys.exit("no merge in progress: run `git merge origin/main` first")
tip = "HEAD"
base = git("merge-base", tip, other).strip()


def load(rev, name):
    text = show(rev, f"{L}/{name}")
    return tomllib.loads(text) if text else {}


# 1. claims: every lesson whose list your branch changed
b, t = load(base, "claims.toml").get("claims", {}), load(tip, "claims.toml").get("claims", {})
for id, tests in t.items():
    if b.get(id) != tests and os.path.isdir(f"{L}/{id}"):
        body = "tests = [\n" + "".join(f"  {q(x)},\n" for x in tests) + "]\n"
        open(f"{L}/{id}/claims.toml", "w").write(body)
        print("claims", id)

# 2. baseline rows your branch added or changed
def rows(text):
    out = {}
    for line in (text or "").splitlines():
        if line.strip() and not line.startswith("#"):
            out[line.split()[0]] = line
    return out


cols = next((l.strip() for l in (show(tip, f"{L}/baseline.txt") or "").splitlines() if l.startswith("# Columns")), "")
rb, rt = rows(show(base, f"{L}/baseline.txt")), rows(show(tip, f"{L}/baseline.txt"))
for id, line in rt.items():
    if rb.get(id) != line and os.path.isdir(f"{L}/{id}"):
        open(f"{L}/{id}/baseline.txt", "w").write(
            "# Lesson scorecard baseline (kopercad-cli lesson baseline --update).\n" + (cols + "\n" if cols else "") + line + "\n")
        print("baseline", id)

# 3. paths: lessons your branch added to a path, with their place in it; new paths
pb, pt = load(base, "paths.toml").get("path", []), load(tip, "paths.toml").get("path", [])
had = {p["id"]: p for p in pb}
slots = {}
for p in pt:
    old = had.get(p["id"], {}).get("lessons", [])
    if p["id"] not in had:
        os.makedirs(f"{L}/paths", exist_ok=True)
        lines = [f'id = {q(p["id"])}', "order = 900", f'title = {q(p["title"])}']
        for k in ("title_nl", "summary", "summary_nl"):
            if p.get(k):
                lines.append(f"{k} = {q(p[k])}")
        open(f"{L}/paths/{p['id']}.toml", "w").write("\n".join(lines) + "\n")
        print("new path", p["id"])
    for i, id in enumerate(p["lessons"]):
        if id not in old:
            # the same number the migration gave the lesson at this place of the list, plus one (ties go by id)
            slots.setdefault(id, []).append((p["id"], (i + 1) * 10 + 1))

# 4. programmes: new courses, capstone and self-checks
gb = {g["id"]: g for g in load(base, "programmes.toml").get("programme", [])}
closer = {}
for g in load(tip, "programmes.toml").get("programme", []):
    old = gb.get(g["id"], {})
    have = {c["code"]: c for c in old.get("course", [])}
    for c in g.get("course", []):
        if have.get(c["code"]) != c:  # a new course, or one whose title or path your branch changed
            os.makedirs(f"{L}/programmes/{g['id']}", exist_ok=True)
            lines = [f'code = {q(c["code"])}', f'title = {q(c["title"])}']
            if c.get("title_nl"):
                lines.append(f'title_nl = {q(c["title_nl"])}')
            if c.get("path"):
                lines.append(f'path = {q(c["path"])}')
            if c.get("lane"):
                lines.append(f'lane = {c["lane"]}')
            open(f"{L}/programmes/{g['id']}/{c['code']}.toml", "w").write("\n".join(lines) + "\n")
            print("course", c["code"])
    for id in ([g["capstone"]] if g.get("capstone") else []) + g.get("selfcheck", []):
        if id not in ([old.get("capstone")] + old.get("selfcheck", [])):
            closer[id] = g["id"]

# 5. write path slots and programme into each lesson.toml
for id in sorted(set(slots) | set(closer)):
    f = f"{L}/{id}/lesson.toml"
    if not os.path.isfile(f):
        continue
    text = open(f).read()
    add = []
    if id in slots and not re.search(r"^paths\s*=", text, re.M):
        add.append("paths = [" + ", ".join(f"{{ id = {q(a)}, order = {b} }}" for a, b in slots[id]) + "]")
    if id in closer and not re.search(r"^programme\s*=", text, re.M):
        add.append(f"programme = {q(closer[id])}")
    if add:
        new = re.sub(r"^(track = .*\n)", lambda m: m.group(1) + "\n".join(add) + "\n", text, count=1, flags=re.M)
        open(f, "w").write(new)
        print("lesson.toml", id, "|", "; ".join(add))

# 6. drop the old lists, take main's lesson/mod.rs
for name in ("claims.toml", "baseline.txt", "quality-baseline.txt", "paths.toml", "programmes.toml"):
    if os.path.exists(f"{L}/{name}"):
        git("rm", "-q", "-f", f"{L}/{name}", check=False)
        if os.path.exists(f"{L}/{name}"):
            os.remove(f"{L}/{name}")
git("checkout", other, "--", "crates/novo-app/src/app/lesson/mod.rs", check=False)
git("add", "-A", L, "crates/novo-app/src/app/lesson/mod.rs")
print("done: check `git status`, run `cargo test -p novo-learn`, then `git commit`")
