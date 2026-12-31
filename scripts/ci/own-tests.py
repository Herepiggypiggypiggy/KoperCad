#!/usr/bin/env python3
"""The Rust tests a pull request adds or changes (docs/testing/ci-tiers.md).

usage: own-tests.py BASE HEAD
       own-tests.py --check NEXTEST_LOG WANTED    (fails when a wanted test did not run)
The first form prints, each empty when there is nothing:
  pkgs=-p novo-a -p novo-b
  filter=(package(novo-a) & test(/(^|::)(name|name)$/)) | (...)
  wanted=novo-a:name novo-b:name    (the tests that must run: not ignored, not for another system)
  lessons=true                      (a file under assets/lessons changed: run the lesson lint)
A test is changed when a line of its attributes, signature or body is added, altered or removed. Not seen: tests
made by a macro (`fn $name()`) and tests outside crates/.
"""
import re
import subprocess
import sys

# comments, strings and character literals, whose braces do not count
NOT_CODE = re.compile(r'//[^\n]*|/\*[\s\S]*?\*/|\bb?r(#*)"[\s\S]*?"\1|"(?:\\[\s\S]|[^"\\])*"'
                      r"|'(?:\\[^\n']+|[^\\'\n])'")
TEST_ATTRIBUTE = re.compile(r"#\[\s*(?:\w+\s*::\s*)*test\s*[\](]")
# the next function, over further attributes and qualifiers
FUNCTION = re.compile(r"(?:\s|#\[(?:[^\[\]]|\[[^\[\]]*\])*\])*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+(\w+)")
# compiled for another system than the Linux runner
ELSEWHERE = re.compile(r'(?<!not\()\b(?:windows\b|target_os\s*=\s*"(?:windows|macos)")|not\(\s*(?:unix|target_os\s*=\s*"linux")')


def git(*args):
    return subprocess.check_output(["git", *args], text=True)


def changed_lines(base, head):
    """{path: line numbers of the new file that were added or altered; N + 0.5 for lines removed after line N}."""
    path, out = None, {}
    for line in git("diff", "-U0", "--no-renames", base, head, "--", "crates/*.rs").splitlines():
        if line.startswith("+++ "):
            path = None if line.endswith("/dev/null") else line[6:]
        elif line.startswith("@@") and path:
            start, count = re.search(r"\+(\d+)(?:,(\d+))?", line).groups()
            start, count = int(start), int(1 if count is None else count)
            out.setdefault(path, set()).update(range(start, start + count) if count else [start + 0.5])
    return out


def tests_in(text):
    """(name, first line, last line, must run) of every test function."""
    code = NOT_CODE.sub(lambda m: re.sub(r"[^\n]", " ", m.group()), text)
    lines, source = code.split("\n"), text.split("\n")
    whole_file = " ".join(line for line in source if line.startswith("#![cfg"))
    for attribute in TEST_ATTRIBUTE.finditer(code):
        # the function right after the attribute (and any further attributes); `fn $name` is a macro's
        function = FUNCTION.match(code, code.find("]", attribute.start()) + 1)
        if not function:
            continue
        end = code.find("{", function.end())
        if end < 0:
            continue
        depth, end = 1, end + 1
        while depth and end < len(code):
            depth += {"{": 1, "}": -1}.get(code[end], 0)
            end += 1
        first = code.count("\n", 0, attribute.start()) + 1
        while first > 1 and lines[first - 2].strip().startswith("#["):
            first -= 1
        signature = code.count("\n", 0, function.start(1)) + 1
        attributes = whole_file + " ".join(source[first - 1:signature])
        must_run = not (re.search(r"\bignore\b", attributes) or ELSEWHERE.search(attributes))
        yield function.group(1), first, code.count("\n", 0, end - 1) + 1, must_run


def check(log, wanted):
    """Every wanted test has a result line of nextest, "... novo-a[::binary] [module::]name"."""
    text = re.sub(r"\x1b\[[0-9;]*m", "", open(log, encoding="utf-8", errors="replace").read())
    missing = []
    for item in wanted.split():
        crate, name = item.split(":")
        ran = re.search(rf"^\s*(?:PASS|FAIL|LEAK|FLAKY|SLOW|TIMEOUT).*\s{crate}(?:::\S+)?\s+(?:\S+::)?{name}\s*$",
                        text, re.M)
        print(f"{'ran' if ran else 'DID NOT RUN'}: {item}")
        if not ran:
            missing.append(item)
    if missing:
        sys.exit(f"{len(missing)} of the pull request's tests did not run (renamed, filtered or compiled out?)")


def main(base, head):
    raise RuntimeError("planted crash")
    found, wanted = {}, []
    for path, numbers in changed_lines(base, head).items():
        for name, first, last, must_run in tests_in(git("show", f"{head}:{path}")):
            if any(first - 0.5 <= n <= last for n in numbers):
                crate = path.split("/")[1]
                found.setdefault(crate, set()).add(name)
                if must_run:
                    wanted.append(f"{crate}:{name}")
    print("pkgs=" + " ".join(f"-p {crate}" for crate in sorted(found)))
    print("filter=" + " | ".join(f"(package({crate}) & test(/(^|::)({'|'.join(sorted(names))})$/))"
                                 for crate, names in sorted(found.items())))
    print("wanted=" + " ".join(sorted(set(wanted))))
    print("lessons=" + ("true" if git("diff", "--name-only", base, head, "--", "assets/lessons") else ""))


if __name__ == "__main__":
    if sys.argv[1] == "--check":
        check(sys.argv[2], sys.argv[3])
    else:
        main(*sys.argv[1:3])
