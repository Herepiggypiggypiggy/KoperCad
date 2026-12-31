#!/usr/bin/env python3
"""The Rust tests a pull request adds or changes (docs/testing/ci-tiers.md).

usage: own-tests.py BASE HEAD
Prints two lines, both empty when the change holds no test:
  pkgs=-p novo-a -p novo-b
  filter=(package(novo-a) & test(/(^|::)(name|name)$/)) | (...)
A test is changed when a line between its `#[test]` attribute and its closing brace is added, altered or removed.
"""
import re
import subprocess
import sys

# comments, strings and character literals, whose braces do not count
NOT_CODE = re.compile(r'//[^\n]*|/\*[\s\S]*?\*/|\bb?r(#*)"[\s\S]*?"\1|"(?:\\[\s\S]|[^"\\])*"'
                      r"|'(?:\\[^\n']+|[^\\'\n])'")
TEST_ATTRIBUTE = re.compile(r"#\[\s*(?:\w+\s*::\s*)*test\s*[\](]")


def git(*args):
    return subprocess.check_output(["git", *args], text=True)


def changed_lines(base, head):
    """{path: line numbers of the new file that were added, altered, or had lines removed next to them}."""
    path, out = None, {}
    for line in git("diff", "-U0", "--no-renames", base, head, "--", "crates/*.rs").splitlines():
        if line.startswith("+++ "):
            path = None if line.endswith("/dev/null") else line[6:]
        elif line.startswith("@@") and path:
            start, count = re.search(r"\+(\d+)(?:,(\d+))?", line).groups()
            start, count = int(start), int(count or 1)
            # a pure removal ("+N,0") sits between lines N and N+1
            out.setdefault(path, set()).update(range(start, start + count) if count else [start])
    return out


def tests_in(text):
    """(name, first line, last line) of every test function."""
    code = NOT_CODE.sub(lambda m: re.sub(r"[^\n]", " ", m.group()), text)
    for attribute in TEST_ATTRIBUTE.finditer(code):
        function = re.compile(r"\bfn\s+(\w+)").search(code, attribute.end())
        if not function:
            continue
        end = code.find("{", function.end())
        if end < 0:
            continue
        depth, end = 1, end + 1
        while depth and end < len(code):
            depth += {"{": 1, "}": -1}.get(code[end], 0)
            end += 1
        yield function.group(1), code.count("\n", 0, attribute.start()) + 1, code.count("\n", 0, end - 1) + 1


def main(base, head):
    found = {}
    for path, lines in changed_lines(base, head).items():
        for name, first, last in tests_in(git("show", f"{head}:{path}")):
            if any(first <= n <= last for n in lines):
                found.setdefault(path.split("/")[1], set()).add(name)
    print("pkgs=" + " ".join(f"-p {crate}" for crate in sorted(found)))
    print("filter=" + " | ".join(f"(package({crate}) & test(/(^|::)({'|'.join(sorted(names))})$/))"
                                 for crate, names in sorted(found.items())))


if __name__ == "__main__":
    main(*sys.argv[1:3])
