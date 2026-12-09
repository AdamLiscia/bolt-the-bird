"""pool-grow proof: does a grown CMD pool leave everything the farm knew exactly as it was?

    python -I scripts/pool_grow_proof.py --round N --old-py BASE_WHEEL_DIR --old-src BASE_TREE/src --new-py NEW_WHEEL_DIR
        [--checkpoint PT ...] [--out DIR]

Run with a Python that has torch (e.g. ~/bolt-tdm-venv/bin/python). Each engine runs in its own process (two native
modules named bolt_engine can't share one), with its own tree's src/ and assets/: the old wheel with the old tree
(p2-r4), the new wheel with this tree. Checks, written to OUT/proof_round<N>.md:

1. card_names("CMD"): the base wheel's list (its oracle cards, then all its tokens; 4,108 names on p2-r4, more once
   a base adds tokens) is an exact prefix of the new one, whose extension region starts after the base's last token;
   the supported mask over the old cards and the token numbers are unchanged; what was appended.
2. Net proof: the same seeded states (2 and 4 seats, decks only from the old pool: handoff/cmd/playable_decks.txt)
   encoded by each side and run through each checkpoint (`load_checkpoint`, whose card table grows by the new
   cards): logits and values must match exactly (max abs diff 0).
3. Pool tags: every old card's encoder STATIC row (printed facts + effect tags, `card_table("CMD")`) byte-identical,
   the playable-pool cards counted apart.
4. Params delta: the card table's added rows (and anything else whose shape changed), counts and MB.
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_CK = [Path.home() / "bolt-handoff/merger/mp/cmd_play_1_iter_3918.pt"]

# Runs inside one engine's process: prints one JSON document.
WORKER = r"""
import json, sys
sys.path.insert(0, sys.argv[1]); sys.path.insert(1, sys.argv[2])
import torch
import bolt_engine as be
from bolt.play_encoding import card_table, collate, encode
from bolt.play_net import load_checkpoint

cfg = json.loads(sys.argv[3])
names = list(be.card_names("CMD"))
out = {"names": names, "supported": [bool(x) for x in be.supported_mask("CMD")],
       "tokens": [t[0] for t in be.token_info("CMD")],
       "table": [[float(x) for x in r] for r in card_table("CMD")]}

decks = []
for line in open(cfg["decks"]):
    line = line.split("#")[0].strip()
    if line:
        cmd, cards = line.split("|")
        decks.append(([int(x) for x in cmd.split()], [int(x) for x in cards.split()]))

def states(seats, seed):
    pick = [decks[(seed * 7 + k * 13) % len(decks)] for k in range(seats)]
    if seats == 2:
        g = be.Game.commander(pick[0][1], pick[1][1], pick[0][0], pick[1][0], seed, first=0, set="CMD")
    else:
        g = be.Game.commander_seats([d[1] for d in pick], [d[0] for d in pick], seed, first=0, set="CMD",
                                    multi_combat=True)
    got = []
    for step in range(cfg["moves"]):
        if g.is_over():
            break
        who = g.to_act()
        if step % cfg["every"] == 0:
            got.append(encode(g.observation(who), who, "CMD"))
        g.step(g.baseline())
    return got

encs = {s: [e for seed in cfg["seeds"] for e in states(s, seed)] for s in (2, 4)}
out["nets"] = {}
for ck in cfg["checkpoints"]:
    net = load_checkpoint(ck, "CMD").eval()
    res = {"shapes": {k: list(v.shape) for k, v in net.state_dict().items()}, "seats": {}}
    with torch.no_grad():
        for s, es in encs.items():
            rows = []
            for e in es:
                logits, value = net(collate([e]))
                rows.append([logits[0].tolist(), value.flatten().tolist()])
            res["seats"][str(s)] = rows
    out["nets"][ck] = res
print(json.dumps(out))
"""


def run(py_dir: str, src: str, cfg: dict) -> dict:
    p = subprocess.run([sys.executable, "-I", "-c", WORKER, py_dir, src, json.dumps(cfg)],
                       capture_output=True, text=True)  # fmt: skip
    if p.returncode:
        raise SystemExit(f"worker for {py_dir} failed:\n{p.stderr[-4000:]}")
    return json.loads(p.stdout)


def max_diff(a, b) -> float:
    if len(a) != len(b):
        return float("inf")
    worst = 0.0
    for x, y in zip(a, b, strict=True):
        worst = max(worst, max_diff(x, y) if isinstance(x, list) else abs(x - y))
    return worst


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--round", type=int, required=True)
    ap.add_argument("--old-py", required=True)
    ap.add_argument("--old-src", required=True)
    ap.add_argument("--new-py", required=True)
    ap.add_argument("--new-src", default=str(ROOT / "src"))
    ap.add_argument("--checkpoint", action="append")
    ap.add_argument("--seeds", type=int, default=6)
    ap.add_argument("--moves", type=int, default=400)
    ap.add_argument("--every", type=int, default=7)
    ap.add_argument("--out", default=str(Path.home() / "bolt-handoff/merger/pool_grow"))
    a = ap.parse_args()
    cks = [str(c) for c in (a.checkpoint or DEFAULT_CK)]
    cfg = {"decks": str(ROOT / "handoff/cmd/playable_decks.txt"), "seeds": list(range(1, a.seeds + 1)),
           "moves": a.moves, "every": a.every, "checkpoints": cks}  # fmt: skip
    old = run(a.old_py, a.old_src, cfg)
    new = run(a.new_py, a.new_src, cfg)
    n_old = len(old["names"])
    lines, ok = [f"# pool-grow proof, round {a.round}", ""], True

    def check(cond: bool, text: str):
        nonlocal ok
        ok &= cond
        lines.append(f"- {'PASS' if cond else 'FAIL'}: {text}")

    # 1. names, mask, tokens
    lines += ["## 1. Card numbers", ""]
    check(new["names"][:n_old] == old["names"], f"the old {n_old:,} names are an unchanged prefix of the new "
          f"{len(new['names']):,}")  # fmt: skip
    n_mask = len(old["supported"])
    check(new["supported"][:n_mask] == old["supported"], f"supported mask over the old {n_mask:,} cards unchanged")
    check(new["tokens"][: len(old["tokens"])] == old["tokens"], f"the {len(old['tokens'])} old token numbers unchanged")
    grown = list(enumerate(new["names"]))[n_old:]
    grown_tokens = set(new["tokens"]) - set(old["tokens"])
    lines.append(
        f"- appended {len(grown)} ({len(grown_tokens)} tokens): "
        + (", ".join(f"{i} {n}{' (token)' if i in grown_tokens else ''}" for i, n in grown) or "none")
    )
    lines.append("")

    # 2. net proof
    lines += ["## 2. Net proof (logits and values, same seeded states)", ""]
    for ck in cks:
        o, n = old["nets"][ck], new["nets"][ck]
        for s in ("2", "4"):
            d = max_diff(o["seats"][s], n["seats"][s])
            check(d == 0.0, f"{Path(ck).name}, {s} seats: {len(o['seats'][s])} states, max abs diff {d}")
    lines.append("")

    # 3. pool tags (STATIC rows)
    lines += ["## 3. Pool tags (encoder STATIC rows)", ""]
    ot, nt = old["table"], new["table"]
    changed = [i for i in range(min(n_old, len(nt))) if i >= len(ot) or ot[i] != nt[i]]
    pool = set()
    for line in Path(cfg["decks"]).read_text().splitlines():
        line = line.split("#")[0].strip()  # "<commanders> | <cards>  # owner: name"
        if line:
            pool.update(int(t) for t in line.replace("|", " ").split())
    check(not changed, f"all {n_old:,} old rows byte-identical (changed: {[old['names'][i] for i in changed[:20]]})")
    check(not (set(changed) & pool), f"the {len(pool):,} playable-pool cards' rows byte-identical")
    lines.append("")

    # 4. params delta
    lines += ["## 4. Params delta", ""]
    for ck in cks:
        so, sn = old["nets"][ck]["shapes"], new["nets"][ck]["shapes"]
        total = 0
        for k in sorted(set(so) | set(sn)):
            if so.get(k) != sn.get(k):

                def count(shape):
                    c = 1
                    for x in shape or [0]:
                        c *= x
                    return c

                added = count(sn.get(k)) - count(so.get(k))
                total += added
                lines.append(f"- {Path(ck).name} `{k}`: {so.get(k)} -> {sn.get(k)} (+{added:,} params)")
        lines.append(f"- {Path(ck).name}: +{total:,} params, {total * 4 / 2**20:.3f} MB (float32)")
    lines += ["", f"**Overall: {'PASS' if ok else 'FAIL'}**", ""]
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    path = out / f"proof_round{a.round}.md"
    path.write_text("\n".join(lines))
    print("\n".join(lines))
    print(f"written to {path}")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
