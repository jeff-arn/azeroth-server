#!/usr/bin/env python3
"""Balanced-block smoke check for RigPilot Lua (JEF-272, Part D).

No luac exists on nautilus and the slice forbids installs, so this
stdlib-only checker guards the failure modes that silently kill a
whole addon in the 1.12.1 client: a missing/extra `end`, an
unclosed string or long bracket, and unbalanced parens/braces.
It tokenizes strings and comments first, so keywords inside them
never count.

It is NOT a Lua parser: wrong arity, nil globals, and bad
expressions still need eyes on the run's FrameXML/client log,
which stays the backstop (see the rig README). Exit 0 prints
`ok <file>`; failures print `file:line: message` and exit 1.
"""

import re
import sys

OPENERS = ("function", "then", "do", "repeat")
CLOSERS = ("end", "until")
KEYWORDS = OPENERS + CLOSERS + ("elseif", "else", "if", "while", "for")

TOKEN_RE = re.compile(
    r"--\[(=*)\["  # long comment opener (group 1: level)
    r"|\[(=*)\["  # long string opener (group 2: level)
    r"|--[^\n]*"  # short comment
    r"|\"(?:\\.|[^\"\\\n])*\"?"  # short double-quoted string (maybe unterminated)
    r"|'(?:\\.|[^'\\\n])*\'?"  # short single-quoted string (maybe unterminated)
    r"|[A-Za-z_][A-Za-z0-9_]*"  # word (maybe a keyword)
    r"|[()\[\]{}]"  # brackets
    r"|\n"  # newlines (line tracking)
    r"|.",
    re.DOTALL,
)


def check(path: str) -> list[str]:
    """Return a list of `path:line: message` errors (empty when clean)."""
    try:
        text = open(path, encoding="utf-8").read()
    except (OSError, UnicodeError) as exc:
        return [f"{path}:1: cannot read file: {exc}"]
    errors: list[str] = []
    stack: list[tuple[str, int]] = []  # (opener, line)
    brackets: list[tuple[str, int]] = []  # (char, line)
    pairs = {")": "(", "]": "[", "}": "{"}
    line = 1
    prev_kw: str | None = None
    pos = 0
    end = len(text)

    def fail_at(ln: int, msg: str) -> None:
        errors.append(f"{path}:{ln}: {msg}")

    while pos < end:
        match = TOKEN_RE.match(text, pos)
        token = match.group(0)
        pos = match.end()
        if token == "\n":
            line += 1
            continue
        if token.startswith("--["):
            level = match.group(1)
            closer = "]" + level + "]"
            found = text.find(closer, pos)
            if found == -1:
                fail_at(line, "unterminated long comment")
                line += text.count("\n", pos)
                pos = end
                continue
            line += text.count("\n", pos, found + len(closer))
            pos = found + len(closer)
            continue
        if token.startswith("--"):
            continue
        if token.startswith("[") and match.group(2) is not None:
            level = match.group(2)
            closer = "]" + level + "]"
            found = text.find(closer, pos)
            if found == -1:
                fail_at(line, "unterminated long string")
                line += text.count("\n", pos)
                pos = end
                continue
            line += text.count("\n", pos, found + len(closer))
            pos = found + len(closer)
            continue
        if token[:1] in ("'", '"'):
            quote = token[:1]
            inner = token[1:-1] if token.endswith(quote) else token[1:]
            trailing_bs = len(inner) - len(inner.rstrip("\\"))
            if len(token) < 2 or not token.endswith(quote) or trailing_bs % 2 == 1:
                fail_at(line, f"unterminated string starting {token[:24]!r}")
            continue
        if re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", token):
            if token in KEYWORDS:
                if token in ("function", "do", "repeat"):
                    stack.append((token, line))
                elif token == "then":
                    # `elseif <cond> then` closes nothing and opens
                    # nothing; only an `if`/`else <cond> then` opens.
                    if prev_kw != "elseif":
                        stack.append((token, line))
                elif token == "end":
                    if not stack or stack[-1][0] == "repeat":
                        fail_at(line, "stray `end` (nothing to close)")
                    else:
                        stack.pop()
                elif token == "until":
                    if not stack or stack[-1][0] != "repeat":
                        fail_at(line, "stray `until` (no open `repeat`)")
                    else:
                        stack.pop()
                prev_kw = token
            continue
        if token in "()[]{}":
            if token in "([{":
                brackets.append((token, line))
            elif not brackets or brackets[-1][0] != pairs[token]:
                fail_at(line, f"unbalanced `{token}`")
                brackets.clear()
            else:
                brackets.pop()
            continue
    for opener, opened_at in reversed(stack):
        fail_at(opened_at, f"unclosed `{opener}` (missing `end`/`until`)")
    for char, opened_at in reversed(brackets):
        fail_at(opened_at, f"unclosed `{char}`")
    return errors


def main(argv: list[str]) -> int:
    if not argv:
        print("usage: check_rig_lua.py <file.lua> [...]", file=sys.stderr)
        return 2
    failed = False
    for path in argv:
        errors = check(path)
        if errors:
            failed = True
            for error in errors:
                print(error)
        else:
            print(f"ok {path}")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
