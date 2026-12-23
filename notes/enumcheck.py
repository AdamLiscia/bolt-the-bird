"""Finds push 4's enum entries in bolt-core/src/effect.rs that a merge put into the wrong enum or struct.

    python3 -I enumcheck.py LANE_OR_COMMIT [...]   (run inside any bolt worktree)

A lane's name means origin/core-w4-NAME; anything else is a commit (HEAD). Reads only effect.rs, with
`git show`, one branch at a time, and changes nothing. Exit code 1 if there is a fault.

An entry is a name with "W4c" in it. It should stand in the enum where its own lane has it: the branch with
the longest name that the entry starts with (LaneW4cMass: core-w4-mass, W4cAddcostWebSlung: core-w4-addcost).
"no own lane" lists entries without such a branch; those are compared only among the branches given.
It doesn't look at other files (game.rs, card.rs), nor for entries that a merge lost.
"""
import re
import subprocess
import sys

FILE = "engine/bolt-core/src/effect.rs"


def git(*a):
    r = subprocess.run(["git", *a], capture_output=True, text=True, encoding="utf-8")
    return r.stdout if r.returncode == 0 else None


def entries(ref, cache={}):
    """{entry: the enums and structs it stands in}; None if the branch has no such file."""
    if ref not in cache:
        text, out, owner = git("show", f"{ref}:{FILE}"), {}, None
        for line in (text or "").splitlines():
            if m := re.match(r"(?:pub(?:\([^)]*\))? )?(?:enum|struct) (\w+)[^;{]*\{", line):
                owner = m[1]
            elif line.startswith("}"):
                owner = None
            elif owner and (m := re.match(r"    (?:pub(?:\([^)]*\))? )?(\w+)", line)) and re.search("w4c", m[1], re.I):
                out.setdefault(m[1], set()).add(owner)
        cache[ref] = None if text is None else out
    return cache[ref]


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    refs = git("for-each-ref", "--format=%(refname:short)", "refs/remotes/origin/core-w4-*").split()
    lanes = {r.removeprefix("origin/core-w4-"): r for r in refs}
    bad, seen, orphans = 0, {}, set()
    for arg in sys.argv[1:]:
        ref = lanes.get(arg, arg)
        has = entries(ref)
        if has is None:
            print(f"FAULT {arg}: no {FILE} there")
            bad += 1
            continue
        faults = []
        for name, owners in sorted(has.items()):
            key = re.sub(r"^(lane)?w4c_?", "", name.lower())
            own = [k for k in lanes if key.startswith(re.sub(r"\W", "", k).lower())]
            for k in sorted(own, key=len, reverse=True):
                want = (entries(lanes[k]) or {}).get(name)
                if want:
                    break
            else:
                k, want = seen.setdefault(name, (arg, owners))
                orphans.add(name)
            if owners != want:
                faults.append(f"{name}: in {', '.join(sorted(owners))}; {k} has it in {', '.join(sorted(want))}")
        bad += bool(faults)
        print(f"{'FAULT' if faults else 'ok   '} {arg} ({len(has)} entries)")
        for f in faults:
            print("     ", f)
    if orphans:
        print("no own lane:", ", ".join(sorted(orphans)))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
