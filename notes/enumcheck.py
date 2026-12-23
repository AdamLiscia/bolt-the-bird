"""Finds enum entries, struct fields and match arms that a merge put into the wrong enum, struct or function.

    python3 -I enumcheck.py LANE_OR_COMMIT [...]   (run inside any bolt worktree)

A lane's name means origin/core-w4-NAME; anything else is a commit (HEAD). Reads git only, one file version at a
time, and changes nothing. Exit code 1 if there is a fault. Commit first: it doesn't see uncommitted changes.

It goes through every merge commit since the merged version a3fa55aa, in the files of bolt-core/src that both
sides had changed. What one side had and the other hadn't deleted must still be there after the merge:
 - each enum entry and struct field, in the same enum or struct (all names, not only push 4's);
 - each push 3 or push 4 name (w3.., w4..) in a function, in the same function and the same `match`.
A fault that a later commit or merge repaired isn't reported. For an entry it says where it is now, or "nowhere".
A name lost in a function can be a deliberate rewrite: those are "look", and they don't change the exit code.
Not seen: a line at the wrong place within the right `match` or function, code outside functions, bolt-cards.
"""
import functools
import re
import subprocess
import sys

BASE = "a3fa55aa"
SRC = "engine/bolt-core/src"
OWNER = re.compile(r"(?:pub(?:\([^)]*\))? )?(?:enum|struct) (\w+)[^;{]*\{")
ENTRY = re.compile(r"    (?:pub(?:\([^)]*\))? )?(\w+)")
FN = re.compile(r"\s*(?:pub(?:\([^)]*\))? )?(?:const )?fn (\w+)")
LANE = re.compile(r"\b(?:Lane)?[wW][34]\w*")


def git(*a):
    r = subprocess.run(["git", *a], capture_output=True)
    return r.stdout.decode("utf-8", "replace") if r.returncode == 0 else ""


@functools.lru_cache(None)
def parse(blob):
    """({(enum or struct, entry)}, {(fn, the match around it, name)})"""
    entries, names, owner, fn, matches = set(), set(), None, None, []
    for line in git("cat-file", "blob", blob).splitlines():
        code = line.split("//")[0].rstrip()
        if not code:
            continue
        indent = len(code) - len(code.lstrip())
        if m := OWNER.match(code):
            owner = m[1]
        elif code.startswith("}"):
            owner = fn = None
        elif owner:
            if m := ENTRY.match(code):
                entries.add((owner, m[1]))
        elif m := FN.match(code):
            if fn is None or indent <= fn[1]:
                fn, matches = (m[1], indent), []
        if fn and not owner:
            while matches and indent <= matches[-1][0]:
                matches.pop()
            around = matches[-1][1] if matches else ""
            names.update((fn[0], around, n) for n in LANE.findall(code) if n != fn[0])
            if m := re.search(r"\bmatch (.+) \{$", code):
                matches.append((indent, m[1]))
    return entries, names


def files(commit, only=None):
    rows = git("ls-tree", "-r", commit, "--", SRC).splitlines()
    return {r.split("\t")[1]: r.split()[2] for r in rows if r.endswith(".rs")}


files = functools.lru_cache(None)(files)


@functools.lru_cache(None)
def merge_faults(m):
    """Of merge `m`: [(file, 0 entry or 1 name, the item)]."""
    parents = git("log", "-1", "--format=%P", m).split()
    here, bases = files(m), [files(b) for b in git("merge-base", "--all", *parents[:2]).split()]
    sides, out = [files(p) for p in parents[:2]], []
    for f in sorted(set(sides[0]) & set(sides[1]) & set(here)):
        a, b, c = sides[0][f], sides[1][f], here[f]
        old = [x[f] for x in bases if f in x]
        if a == b or a in old or b in old:
            continue  # one side only: git takes it whole
        for kind in (0, 1):
            pa, pb, pc = parse(a)[kind], parse(b)[kind], parse(c)[kind]
            before = set().union(*(parse(o)[kind] for o in old))
            gone = ((pa | pb) - pc) - (before - (pa & pb))
            out += [(f, kind, x) for x in gone]
    return out


def main():
    args = sys.argv[1:]
    if not args:
        raise SystemExit(__doc__)
    bad = 0
    for arg in args:
        ref = git("rev-parse", "-q", "--verify", f"origin/core-w4-{arg}^{{commit}}") or git(
            "rev-parse", "-q", "--verify", f"{arg}^{{commit}}"
        )
        ref = ref.strip()
        if not ref:
            print(f"FAULT {arg}: no such lane or commit")
            bad += 1
            continue
        merges = git("rev-list", "--merges", "--topo-order", "--reverse", ref, f"^{BASE}").split()
        now, faults, look, lost = files(ref), {}, {}, set()
        for m in merges:
            for f, kind, x in merge_faults(m):
                lost.add((f, x))
                if f not in now or x in parse(now[f])[kind]:
                    continue
                if not kind and any((f, (o, x[1])) in lost for o, e in parse(now[f])[0] if e == x[1]):
                    continue  # a merge put back what an earlier one had moved
                if kind:
                    look.setdefault((f, x), m)
                else:
                    faults.setdefault((f, x), m)
        bad += bool(faults)
        n = f"{len(merges)} merges" + (f", {len(look)} to look at" if look else "")
        print(f"{'FAULT' if faults else 'ok   '} {arg} {ref[:8]} ({n})")
        for (f, (owner, name)), m in sorted(faults.items()):
            at = sorted(o for o, e in parse(now[f])[0] if e == name)
            print(f"      {f[len(SRC) + 1:]}: {owner} lost {name} in merge {m[:8]}; it's in {', '.join(at) or 'nowhere'}")
        for (f, (fn, around, name)), m in sorted(look.items()):
            at = sorted({f"{g} [{a}]" for g, a, e in parse(now[f])[1] if e == name})
            print(f"      look: {f[len(SRC) + 1:]}: fn {fn} [match {around}] lost {name} in {m[:8]}; in {', '.join(at)[:120] or 'nowhere'}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
