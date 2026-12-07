"""Pick ~10 varied "Bolt TV highlights" from a farm records file (games_<run>.<day>.jsonl.gz, replay-record lines).

Signals (all from the record): close finish (the winner fell to <= 5 life), comeback (the winner trailed by >= 10 life
while at <= 10), lead changes (life_by_turn), commander-damage kill, long shot (underdog by >= 75 Bolt Elo wins; Elo is a
Bradley-Terry fit over every game in the file, centred on 1000). Exclusions: draws, caps, timeouts, errors, > MAX_MOVES
moves (playback ~1.3 s per move, so 360 moves ~ 8 min). Variety: each deck at most once, playgroup decks preferred,
greedy over score with a cap per highlight kind.

    python scripts/stream/pick_highlights.py RECORDS.jsonl.gz DECK_FILE [N] > picks.json   (DECK_FILE: the records' deck file, for labels)
"""

import collections
import gzip
import json
import math
import sys
from pathlib import Path

PLAYGROUP = ("Adam", "DonSpider", "Grande", "RuricMo", "Spr3adsh33t", "Time")
MAX_MOVES, MIN_TURNS = 360, 9


def bt_elo(games):
    """Bradley-Terry strengths per deck key (MM iterations), as Elo centred on 1000."""
    wins, pair = collections.Counter(), collections.Counter()
    keys = set()
    for a, b, w in games:
        keys |= {a, b}
        wins[w] += 1
        pair[frozenset((a, b))] += 1
    p = dict.fromkeys(keys, 1.0)
    for _ in range(200):
        new = {}
        for k in keys:
            den = sum(n / (p[k] + p[next(iter(s - {k}))]) for s, n in pair.items() if k in s and len(s) == 2)
            new[k] = max(wins[k], 0.5) / den if den else p[k]
        g = math.exp(sum(math.log(v) for v in new.values()) / len(new))
        p = {k: v / g for k, v in new.items()}
    return {k: 1000 + 400 * math.log10(v) for k, v in p.items()}


def tail(label):
    return label.split(":", 1)[-1].strip()


def owner(label):
    return label.split(":", 1)[0].strip() if ":" in label else ""


def score(r, elo):
    w = 0 if r["result"] == "p0" else 1
    lbt = [(t, a, b) for t, a, b in r["life_by_turn"]] + [(r["turn"], *r["life"])]
    mine = [x[1 + w] for x in lbt]
    theirs = [x[2 - w] for x in lbt]
    low = min(mine)
    deficit = max(t - m for m, t in zip(mine, theirs, strict=True))
    signs = [1 if m > t else -1 for m, t in zip(mine, theirs, strict=True) if m != t]
    leads = sum(1 for a, b in zip(signs, signs[1:], strict=False) if a != b)
    da, db = (r["deck_a"], r["deck_b"]) if w == 0 else (r["deck_b"], r["deck_a"])
    gap = elo[db["key"]] - elo[da["key"]]
    tags, s = [], 0.0
    if deficit >= 10 and low <= 10:
        tags.append(("comeback", f"comeback from {low} life"))
        s += 3 + min(deficit, 40) / 20
    if low <= 5 and not tags:
        tags.append(("close", f"won at {low} life"))
        s += 3
    if r["end_reason"] == "commander_damage":
        tags.append(("commander", "commander-damage kill"))
        s += 1.5
    if gap >= 75:
        tags.append(("longshot", f"long shot ({round(gap)} Elo underdog)"))
        s += 1.5 + gap / 100
    s += min(leads, 4) * 0.5
    if leads >= 3 and not any(k in ("comeback", "close") for k, _ in tags):
        tags.append(("swings", f"{leads} lead changes"))
    s += 0.75 * sum(owner(d["label"]) in PLAYGROUP for d in (da, db))
    s -= abs(r["turn"] - 16) / 10
    return s, tags, da, db, {"low": low, "deficit": deficit, "leads": leads, "gap": round(gap)}


def main():
    path, n = sys.argv[1], int(sys.argv[3]) if len(sys.argv) > 3 else 10
    labels = [ln.split("#", 1)[1].strip() for ln in Path(sys.argv[2]).read_text().splitlines() if ln.strip()]
    games, recs = [], []
    with gzip.open(path, "rt") as f:
        lines = list(f)
    for i, line in enumerate(lines):
        r = json.loads(line)
        if r["result"] in ("p0", "p1"):
            games.append((r["deck_a"]["key"], r["deck_b"]["key"], r[("deck_a", "deck_b")[r["result"] == "p1"]]["key"]))
        if "actions" in r:
            for d in (r["deck_a"], r["deck_b"]):
                d["label"] = labels[d["key"]]
            r["_line"] = i
            recs.append(r)
    elo = bt_elo(games)
    cands = []
    for r in recs:
        if r["result"] not in ("p0", "p1") or r["timeout"] or r["error"] or r["loop_capped"] or r["board_too_large"]:
            continue
        if r["moves"] > MAX_MOVES or r["turn"] < MIN_TURNS:
            continue
        s, tags, win, lose, why = score(r, elo)
        if tags:
            cands.append((s, r, tags, win, lose, why))
    cands.sort(key=lambda c: -c[0])
    used, kinds, picks = set(), collections.Counter(), []
    for s, r, tags, win, lose, why in cands:
        if win["key"] in used or lose["key"] in used or kinds[tags[0][0]] >= max(3, n // 3):
            continue
        used |= {win["key"], lose["key"]}
        kinds[tags[0][0]] += 1
        picks.append({"line": r["_line"], "score": round(s, 2), "iter": r["iter"], "phase": r["phase"], "seed": r["seed"],
                      "winner": win["label"], "loser": lose["label"], "elo": [round(elo[win["key"]]), round(elo[lose["key"]])],
                      "turns": r["turn"], "moves": r["moves"], "end_reason": r["end_reason"], "life": r["life"],
                      "tags": [t for _, t in tags], **why,
                      "title": f"Farm highlight: {tail(win['label'])} vs {tail(lose['label'])}, {tags[0][1]}"})  # fmt: skip
        if len(picks) == n:
            break
    print(json.dumps({"file": path, "records": len(recs), "candidates": len(cands), "picks": picks}, indent=1))


if __name__ == "__main__":
    main()
