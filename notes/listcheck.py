"""Finds `*_SCRIPTED` lists of cards that a test which should go through all lists leaves out.

    python3 -I listcheck.py [-v] LANE_OR_COMMIT [...]   (run inside any bolt worktree)

A lane's name means origin/core-w4-NAME; anything else is a commit (HEAD). Reads git only, one version at a time, and
changes nothing. One line per missing list and place. Exit code 1 if there is a fault. Commit first: it doesn't see uncommitted changes.

For each list defined in bolt-cards/src it looks for its name in:
 - text:  the tests in lib.rs that compare every script with its card's text and confirm the card as supported;
 - lanes: `lanes()` in scripts.rs, for the tests that no card is scripted twice or hidden by the core's script;
 - call:  `module::script(name)` in scripts.rs. Without it none of the lane's cards has its script.
Missing from one of these is a fault, and so is a list named in the first two that no file defines. A list missing
from "text" that a test file in bolt-cards/tests names says so: that file usually confirms its cards as supported.
What the merged version a3fa55aa already lacked is no fault and is shown only with -v.
With -v also: lists that no file in bolt-cards/tests names (no fault, "text" covers them).
Not seen: a card missing from its own list, and whether a test does something sensible with a list it names.
"""
import re
import subprocess
import sys

BASE = "a3fa55aa"
CARDS = "engine/bolt-cards"
NAME = re.compile(r"\b\w*SCRIPTED\b")
DEF = re.compile(r"^\s*pub(?:\([^)]*\))? (?:const|static) (\w*SCRIPTED)\s*:", re.M)


def git(*a):
    r = subprocess.run(["git", *a], capture_output=True)
    return r.stdout.decode("utf-8", "replace") if r.returncode == 0 else ""


def code(text):
    """The text without comments that take a whole line or follow code after a space."""
    return re.sub(r"(?m)(^|\s)//.*$", "", text)


def bodies(text, wanted):
    """The bodies of the functions whose name `wanted` accepts (rustfmt's layout: closed at the same indent)."""
    for m in re.finditer(r"(?m)^( *)(?:pub(?:\([^)]*\))? )?fn (\w+)[^\n]*\n", text):
        if wanted(m[2]):
            end = text.find(f"\n{m[1]}}}\n", m.end() - 1)
            yield text[m.end():end if end >= 0 else len(text)]


def faults_of(name):
    """(commit, number of lists, faults, notes), or None if it can't be read"""
    lane = git("rev-parse", "--verify", "-q", f"origin/core-w4-{name}^{{commit}}").strip()
    rev = lane or git("rev-parse", "--verify", "-q", f"{name}^{{commit}}").strip()
    if not rev:
        print(f"????? {name}: no such lane or commit")
        return None
    show = lambda path: git("show", f"{rev}:{path}")
    lists = {}
    for line in git("grep", "-nE", r"(const|static) \w*SCRIPTED *:", rev, "--", f"{CARDS}/src").splitlines():
        path, text = line.split(":", 1)[1].split(":", 2)[::2]
        m = DEF.match(text)
        if m:
            lists[m[1]] = path
    lib, scripts = code(show(f"{CARDS}/src/lib.rs")), code(show(f"{CARDS}/src/scripts.rs"))
    text = set(NAME.findall("\n".join(bodies(lib, lambda f: "matches_its_card_text" in f))))
    lanes = set(NAME.findall("\n".join(bodies(scripts, lambda f: f == "lanes"))))
    if not lists or not text or not lanes:
        print(f"????? {name} {rev[:8]}: can't read it ({len(lists)} lists, {len(text)} in text, {len(lanes)} in lanes)")
        return None
    tested = {}
    for line in git("grep", "-n", "SCRIPTED", rev, "--", f"{CARDS}/tests").splitlines():
        path, src = line.split(":", 1)[1].split(":", 2)[::2]
        for n in NAME.findall(code(src)):
            tested.setdefault(n, path.rsplit("/", 1)[1])
    faults, notes = [], []
    for n, path in sorted(lists.items()):
        core = path.endswith("src/scripts.rs")
        module = path.rsplit("/", 1)[1][:-3]
        where = [] if n in text else ["text (lib.rs)" + (f", but tests/{tested[n]} names it" if n in tested else ", and no test names it")]
        if not core and n not in lanes:
            where.append("lanes (scripts.rs)")
        if not core and not re.search(rf"\b{module}::script\(", scripts):
            where.append("call (scripts.rs)")
        faults += [f"{n} is missing from {w}" for w in where]
        if n in text and n not in tested:
            notes.append(f"{n}: no file in tests names it")
    for n in sorted((text | lanes) - set(lists)):
        faults.append(f"{n} is named in a test, but no file defines it")
    return rev, len(lists), faults, notes


def check(name, old, verbose):
    r = faults_of(name)
    if r is None:
        return False
    rev, n, faults, notes = r
    before = [f for f in faults if f in old]
    faults = [f for f in faults if f not in old]
    print(f"{'FAULT' if faults else 'ok   '} {name} {rev[:8]} ({n} lists)")
    for f in faults:
        print("     ", f)
    if verbose:
        for f in [b + " (in the merged version too)" for b in before] + notes:
            print("      note:", f)
    return not faults


args = [a for a in sys.argv[1:] if a != "-v"]
if not args:
    sys.exit(__doc__)
base = faults_of(BASE)
if base is None:
    sys.exit(2)
results = [check(a, base[2], "-v" in sys.argv) for a in args]
sys.exit(0 if all(results) else 1)
