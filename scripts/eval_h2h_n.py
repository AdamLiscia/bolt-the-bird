"""Head to head at N-seat tables: a candidate network (A) against a reference (B), both plain (argmax, no lookahead).

    # 4 seats, the farm-switch gate: 2A+2B in all 6 seatings, 100 deck blocks = 600 games
    python scripts/eval_h2h_n.py --a A.pt --b B.pt --seats 4 --mode mixed --blocks 100 --workers 4
    # 4 seats, "is it better at a real pod": 1A+3B, A rotated through every seat, 200 blocks = 800 games
    python scripts/eval_h2h_n.py --a A.pt --b B.pt --seats 4 --mode field --blocks 200
    # 1v1: eval_h2h.py's method and numbers (seat-swapped pairs on its six test decks), h2h_split's printout
    python scripts/eval_h2h_n.py --a A.pt --b B.pt --seats 2 --seeds 50

Design (~/bolt-handoff/merger/scoping_multiplayer_4p.md section 4). A block is one table: N distinct decks drawn
from the deck file (seeded), one engine seed and one first player. Every seating of the mode is played on that
same table, so deck strength, seat order and the seed's luck cancel within the block; the block is the
independent unit for the standard error.
- field: 1 A + (N-1) B, A in each of the N seats in turn (N games a block). Fair share 1/N.
- mixed: k = N // 2 copies of A, the rest B, in every distinct seating (4 seats: AABB ABAB ABBA BAAB BABA BBAA, 6
  games a block; adjacency matters). Fair share k/N (0.5 for 2A+2B: exactly as sensitive per game as 1v1).
A's score in a game: 1 if an A seat won, 0 if a B seat did; a draw, timeout or engine error scores A's fair share
(1v1: 0.5, as eval_h2h.py). Reported: A's share with the block-level SE and 95% interval, the naive per-game SE,
the edge over the fair share, per deck A piloted (field) and per seating.

Runs at nice 19. --lock (default on from 200 games) takes /tmp/bolt-heavy.lock (mkdir + an owner line; waits while
someone holds it). Output: <--out>/<name>.json (default results/), never a farm checkpoint directory.
"""

import argparse
import contextlib
import itertools
import json
import math
import os
import random
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LOCK = Path("/tmp/bolt-heavy.lock")
LOCK_FROM = 200  # games: at or above this, take the heavy lock unless --no-lock


def seatings(n: int, mode: str) -> list[tuple[str, ...]]:
    """The seat layouts of one block: "net" = A (the candidate), "opp" = B (the reference)."""
    if n < 2:
        raise ValueError("at least 2 seats")
    if mode == "field":
        return [tuple("net" if s == i else "opp" for s in range(n)) for i in range(n)]
    if mode == "mixed":
        k = n // 2
        return [tuple("net" if s in c else "opp" for s in range(n)) for c in itertools.combinations(range(n), k)]
    raise ValueError(f"mode {mode!r}: field or mixed")


def fair_share(seats: tuple[str, ...]) -> float:
    return seats.count("net") / len(seats)


def game_score(result: str, seats: tuple[str, ...]) -> float:
    """A's score in one game: 1 an A seat won, 0 a B seat won, A's fair share otherwise (draw, timeout, error)."""
    if isinstance(result, str) and len(result) == 2 and result[0] == "p" and result[1].isdigit():
        k = int(result[1])
        if k < len(seats):
            return 1.0 if seats[k] == "net" else 0.0
    return fair_share(seats)


def summarize(blocks: list[list[float]], fair: float) -> dict:
    """A's share over every game of the blocks: mean, the block-level SE and 95% interval (a block's games share
    decks and seed, so the block is the independent unit), the naive per-game SE, and the edge over `fair`."""
    games = [s for b in blocks for s in b]
    g, n = len(games), len(blocks)
    mean = sum(games) / g if g else float("nan")
    bm = [sum(b) / len(b) for b in blocks if b]
    se = math.sqrt(sum((m - mean) ** 2 for m in bm) / (n - 1) / n) if n > 1 else float("nan")
    se_game = math.sqrt(sum((s - mean) ** 2 for s in games) / (g - 1) / g) if g > 1 else float("nan")
    return {"score": round(mean, 4), "fair": round(fair, 4), "edge": round(mean - fair, 4), "se": round(se, 4),
            "ci95": [round(mean - 1.96 * se, 4), round(mean + 1.96 * se, 4)], "se_per_game": round(se_game, 4),
            "blocks": n, "games": g, "a_wins": sum(s == 1.0 for s in games), "b_wins": sum(s == 0.0 for s in games),
            "undecided": sum(s not in (0.0, 1.0) for s in games)}  # fmt: skip


def tables(n_decks: int, n: int, blocks: int, seed0: int) -> list[tuple[list[int], int, int]]:
    """(deck indices by seat, engine seed, first player) per block: N distinct decks, seeded."""
    rng = random.Random(seed0)
    return [(rng.sample(range(n_decks), n), (seed0 + b) * 16 + n, rng.randrange(n)) for b in range(blocks)]


def games_for(n: int, mode: str, edge: float, p: float | None = None) -> int:
    """Independent games so the 95% half-width equals `edge` (1.96^2 p(1-p) / edge^2); p = the fair share."""
    p = (n // 2 / n if mode == "mixed" else 1 / n) if p is None else p
    return math.ceil(1.96**2 * p * (1 - p) / edge**2)


class HeavyLock:
    """/tmp/bolt-heavy.lock: mkdir plus an owner line; waits while someone else holds it."""

    def __init__(self, owner: str, path: Path = LOCK, poll: float = 30.0):
        self.owner, self.path, self.poll = owner, path, poll

    def __enter__(self):
        said = False
        while True:
            try:
                self.path.mkdir()
                break
            except FileExistsError:
                if not said:
                    held = (self.path / "owner").read_text().strip() if (self.path / "owner").exists() else "?"
                    print(f"waiting for {self.path} (held by {held})", flush=True)
                    said = True
                time.sleep(self.poll)
        (self.path / "owner").write_text(self.owner + "\n")
        return self

    def __exit__(self, *exc):
        try:
            if (self.path / "owner").read_text().strip() == self.owner:
                (self.path / "owner").unlink()
                self.path.rmdir()
        except OSError:
            pass


def run_n(a, net_a, net_b, all_decks, labels, run_parallel, mode=None) -> dict:
    """The N-seat match (a.seats >= 3) in one mode (field or mixed)."""
    mode = mode or a.mode
    lay = seatings(a.seats, mode)
    plan = tables(len(all_decks), a.seats, a.blocks, a.seed0)
    jobs = [(*(all_decks[d] for d in ds), seed, first) for ds, seed, first in plan]
    zero = a.b_pilot == "zero"
    kw = dict(workers=a.workers, sample=False, record=())
    kw["zero_net" if zero else "opp_net"] = net_b
    if a.multi_combat:
        kw["multi_combat"] = True
    t0 = time.time()
    by_seating = {}
    for seats in lay:  # B's seats as "opp" (its network as is) or "zero" (bolt.mp_zero_shot's merged-opponent pilot)
        played = tuple("zero" if zero and x == "opp" else x for x in seats)
        by_seating[seats] = run_parallel(net_a, jobs, seats=played, **kw)["results"]
    blocks = [[game_score(by_seating[s][b]["result"], s) for s in lay] for b in range(len(plan))]
    fair = fair_share(lay[0])
    res = [r for rs in by_seating.values() for r in rs]
    out = {"a": a.a, "b": a.b, "b_pilot": a.b_pilot, "multi_combat": a.multi_combat, "seats": a.seats, "mode": mode,
           "seatings": ["".join("A" if x == "net" else "B"
           for x in s) for s in lay], "overall": summarize(blocks, fair), "per_seating": {}, "per_deck": {},
           "seconds": round(time.time() - t0), "errors": sum(r["result"] == "error" for r in res),
           "not_decided": sum(not str(r["result"]).startswith("p") for r in res), "config": vars(a)}  # fmt: skip
    for j, _s in enumerate(lay):
        out["per_seating"][out["seatings"][j]] = summarize([[b[j]] for b in blocks], fair)
    if mode == "field":  # per deck A piloted: seating j puts A in seat j
        per: dict = {}
        for b, (ds, *_) in enumerate(plan):
            for j in range(a.seats):
                per.setdefault(ds[j], []).append([blocks[b][j]])
        for d, bl in sorted(per.items()):
            out["per_deck"][labels[d] if d < len(labels) else str(d)] = summarize(bl, fair)
    out["block_log"] = [[[labels[d] if d < len(labels) else d for d in ds], seed, first, blocks[b]]
                        for b, (ds, seed, first) in enumerate(plan)]  # fmt: skip
    return out


def run_1v1(a, net_a, net_b, all_decks, labels, run_parallel) -> dict:
    """1v1: eval_h2h.py's pairs (its six test decks, or --test-decks, in rotation), its summary, h2h_split's keys."""
    import importlib.util

    spec = importlib.util.spec_from_file_location("eval_h2h", ROOT / "scripts" / "eval_h2h.py")
    E = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(E)
    tails = [n.split(":", 1)[-1].strip().lower() for n in labels]
    picked = []
    for want in a.test_decks or E.TEST_DECKS:
        hits = [i for i, t in enumerate(tails) if t == want.lower()] or [
            i for i, t in enumerate(tails) if t.startswith(want.lower())
        ]
        if len(hits) != 1:
            raise SystemExit(f"test deck {want!r}: {len(hits)} decks match")
        picked.append(hits[0])
    plan = E.deck_jobs(len(picked), a.seeds, a.seed0)
    jobs = [(all_decks[picked[d]], all_decks[picked[o]], seed, first) for d, o, seed, first in plan]
    kw = dict(workers=a.workers, sample=False, record=(), opp_net=net_b)
    t0 = time.time()
    ra = run_parallel(net_a, jobs, seats=("net", "opp"), **kw)["results"]
    rb = run_parallel(net_a, jobs, seats=("opp", "net"), **kw)["results"]
    pairs = [(E.game_score(x["result"], 0), E.game_score(y["result"], 1)) for x, y in zip(ra, rb, strict=True)]
    out = {"a": a.a, "b": a.b, "seats": 2, "overall": E.summarize(pairs), "per_deck": {},
           "seconds": round(time.time() - t0), "errors": sum(r["result"] == "error" for r in ra + rb),
           "not_decided": sum(r["result"] not in ("p0", "p1", "error") for r in ra + rb),
           "pair_log": [[labels[picked[d]], labels[picked[o]], s, f, x, y]
                        for (d, o, s, f), (x, y) in zip(plan, pairs, strict=True)], "config": vars(a)}  # fmt: skip
    for k, i in enumerate(picked):
        out["per_deck"][labels[i]] = E.summarize([p for p, (d, *_) in zip(pairs, plan, strict=True) if d == k])
    return out


def parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--a", required=True, help="the candidate's checkpoint")
    ap.add_argument("--b", required=True, help="the reference's checkpoint")
    ap.add_argument("--seats", type=int, default=4, help="2-6 (2: eval_h2h.py's 1v1 pairs)")
    ap.add_argument("--mode", choices=("mixed", "field", "both"), default="mixed",
                    help="3+ seats: see the docstring; both = field then mixed on the same tables")  # fmt: skip
    ap.add_argument("--b-pilot", choices=("net", "zero"), default="net",
                    help="3+ seats: how B plays: its network as is (net), or the zero-shot 1v1 pilot (bolt.mp_zero_shot: "
                         "opponents merged into one, which-opponent choices by the rules player)")  # fmt: skip
    ap.add_argument("--blocks", type=int, default=100, help="3+ seats: tables (each plays every seating)")
    ap.add_argument("--seeds", type=int, default=50, help="1v1: seeds per test deck (each a pair of games)")
    ap.add_argument("--test-decks", nargs="+", default=None, help="1v1: deck names (default eval_h2h's six)")
    ap.add_argument("--seed0", type=int, default=41_000)
    ap.add_argument("--decks", default=str(ROOT / "handoff" / "cmd" / "playable_decks.txt"))
    ap.add_argument("--n-decks", type=int, default=68, help="lines the deck file must have (0: any)")
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--multi-combat", action="store_true", help="3+ seats: per-attacker combat (phase 1c)")
    ap.add_argument("--name", default=None)
    ap.add_argument("--out", default=str(ROOT / "results"), help="directory for <name>.json")
    lk = ap.add_mutually_exclusive_group()
    lk.add_argument("--lock", action="store_true", help="take the heavy lock whatever the size")
    lk.add_argument("--no-lock", action="store_true", help=f"never take it (default: take it from {LOCK_FROM} games)")
    return ap


def n_games(a) -> int:
    if a.seats == 2:
        return 2 * a.seeds * len(a.test_decks or [0] * 6)
    modes = ("field", "mixed") if a.mode == "both" else (a.mode,)
    return a.blocks * sum(len(seatings(a.seats, m)) for m in modes)


def main(argv=None, run_parallel=None, load=None):
    a = parser().parse_args(argv)
    if not 2 <= a.seats <= 6:
        raise SystemExit("--seats: 2-6")
    with contextlib.suppress(OSError):
        os.nice(19)
    os.environ.setdefault("BOLT_PLAY_FORMAT", "commander")
    os.environ.setdefault("BOLT_PLAY_SET", "CMD")
    sys.path.insert(0, str(ROOT / "src"))
    import torch

    from bolt import cmd_decks

    if run_parallel is None:
        from bolt.play_runner import run_parallel
    if load is None:
        from bolt.play_net import load_checkpoint

        def load(path):
            return load_checkpoint(torch.load(path, map_location="cpu", weights_only=False),
                                   set_name=os.environ["BOLT_PLAY_SET"]).eval()  # fmt: skip

    torch.set_num_threads(1)
    all_decks, labels = cmd_decks.read(a.decks), cmd_decks.names(a.decks)
    if a.n_decks and len(all_decks) != a.n_decks:
        raise SystemExit(f"{a.decks}: {len(all_decks)} decks, expected {a.n_decks} (--n-decks 0 for any)")
    total = n_games(a)
    use_lock = a.lock or (not a.no_lock and total >= LOCK_FROM)
    tag = "" if a.seats == 2 else f"_{a.mode}" + ("_zero" if a.b_pilot == "zero" else "")
    name = a.name or f"h2h{a.seats}{tag}_{Path(a.a).stem}_vs_{Path(a.b).stem}"
    owner = f"eval_h2h_n {name} {os.getpid()}"
    with HeavyLock(owner) if use_lock else _Null():
        net_a, net_b = load(a.a), load(a.b)
        if a.seats == 2:
            out = run_1v1(a, net_a, net_b, all_decks, labels, run_parallel)
        elif a.mode == "both":
            parts = {m: run_n(a, net_a, net_b, all_decks, labels, run_parallel, m) for m in ("field", "mixed")}
            out = {"a": a.a, "b": a.b, "b_pilot": a.b_pilot, "multi_combat": a.multi_combat, "seats": a.seats,
                   "mode": "both", **parts, "seconds": sum(x["seconds"] for x in parts.values()),
                   "errors": sum(x["errors"] for x in parts.values()),
                   "not_decided": sum(x["not_decided"] for x in parts.values())}  # fmt: skip
        else:
            out = run_n(a, net_a, net_b, all_decks, labels, run_parallel)
    dst = Path(a.out) / f"{name}.json"
    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_text(json.dumps(out, indent=1) + "\n")
    if a.seats == 2:  # h2h_split.py's lines
        o = out["overall"]
        print(
            f"overall: A {o['score']:.3f} +/- {o['se']:.3f} (95% {o['ci95'][0]:.3f}-{o['ci95'][1]:.3f}) {o['games']} games"
        )
    else:
        for m, part in (
            ((out["mode"], out),) if out["mode"] != "both" else (("field", out["field"]), ("mixed", out["mixed"]))
        ):
            o = part["overall"]
            print(f"overall ({a.seats} seats, {m}, B {a.b_pilot}, fair {o['fair']:.3f}): A {o['score']:.3f} +/- "
                  f"{o['se']:.3f} (95% {o['ci95'][0]:.3f}-{o['ci95'][1]:.3f}) edge {o['edge']:+.3f} {o['games']} games")  # fmt: skip
    print("errors", out["errors"], "not decided (draw or cap)", out["not_decided"], "seconds", out["seconds"])
    print(f"written {dst}", flush=True)
    return out


class _Null:
    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False


if __name__ == "__main__":
    main()
