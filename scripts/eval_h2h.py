"""Head to head: play network A against play network B, both plain (argmax, no lookahead), paired.

    python scripts/eval_h2h.py --a checkpoints/play/cmd_xi_1/iter_50.pt --b checkpoints/play/cmd_play_1/iter_2000.pt \
        --seeds 50 --workers 4                       # 6 decks x 50 seeds x 2 = 600 games

The success test of training with lookahead (expert iteration): the distilled net against its own pre-pilot
checkpoint. Decks: the six test decks of eval_search.py (Damia, Atraxa, Korvold, Kenrith cEDH, Xenagos, Tifa) from
handoff/cmd/playable_decks.txt, each against the other five in rotation, one opponent per seed. Every (deck, seed)
is a pair of games with the same decks, seats, seed and first player: A pilots the deck in one, B in the other,
so deck strength and the seed's luck cancel within the pair. A game that times out or ends on an engine error
scores 0.5 (a draw).

Reported: A's score (wins + draws / 2, over games) with its standard error and 95% interval, both computed from
the pairs (the two games of a pair are correlated; the pair is the independent unit), the naive per-game SE for
comparison, and per deck. Written to results/<name>.json; --name defaults to h2h_<A stem>_vs_<B stem>.
"""

import argparse
import json
import math
import os
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TEST_DECKS = ["Damia", "Atraxa", "Korvold", "Kenrith cEDH", "Xenagos", "Tifa"]


def game_score(result: str, a_seat: int) -> float:
    """A's score in one game: 1 a win, 0 a loss, 0.5 anything else (draw, timeout, engine error)."""
    if result == f"p{a_seat}":
        return 1.0
    if result in ("p0", "p1"):
        return 0.0
    return 0.5


def summarize(pairs: list[tuple[float, float]]) -> dict:
    """A's score from (score with A on seat 0, score with A on seat 1) per pair: mean over games, the pair-level
    standard error and 95% interval (normal approximation), and the naive per-game SE."""
    n = len(pairs)
    games = [s for p in pairs for s in p]
    mean = sum(games) / len(games) if games else float("nan")
    pm = [(x + y) / 2 for x, y in pairs]
    se = math.sqrt(sum((m - mean) ** 2 for m in pm) / (n - 1) / n) if n > 1 else float("nan")
    g = len(games)
    se_game = math.sqrt(sum((s - mean) ** 2 for s in games) / (g - 1) / g) if g > 1 else float("nan")
    return {"score": round(mean, 4), "se": round(se, 4), "ci95": [round(mean - 1.96 * se, 4), round(mean + 1.96 * se, 4)],
            "se_per_game": round(se_game, 4), "pairs": n, "games": g,
            "a_wins": sum(s == 1.0 for s in games), "b_wins": sum(s == 0.0 for s in games),
            "draws": sum(s == 0.5 for s in games)}  # fmt: skip


def deck_jobs(n_decks: int, seeds: int, seed0: int) -> list[tuple[int, int, int, int]]:
    """(deck, opponent deck, engine seed, first) per game pair: each deck against the others in rotation."""
    out = []
    for j in range(seeds):
        for k in range(n_decks):
            out.append((k, (k + 1 + j % (n_decks - 1)) % n_decks, (seed0 + j) * 16 + k, j % 2))
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--a", required=True, help="network A's checkpoint (the candidate)")
    ap.add_argument("--b", required=True, help="network B's checkpoint (the baseline)")
    ap.add_argument("--decks", default=str(ROOT / "handoff" / "cmd" / "playable_decks.txt"))
    ap.add_argument("--test-decks", nargs="+", default=TEST_DECKS, help="deck names (their commander), in order")
    ap.add_argument("--seeds", type=int, default=50, help="seeds per deck (each a pair of games)")
    ap.add_argument("--seed0", type=int, default=41_000)
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--name", default=None)
    a = ap.parse_args(argv)

    os.environ.setdefault("BOLT_PLAY_FORMAT", "commander")
    os.environ.setdefault("BOLT_PLAY_SET", "CMD")
    sys.path.insert(0, str(ROOT / "src"))
    import torch

    from bolt import cmd_decks
    from bolt.play_net import load_checkpoint
    from bolt.play_runner import run_parallel

    torch.set_num_threads(1)
    set_name = os.environ["BOLT_PLAY_SET"]

    def load(path):
        return load_checkpoint(torch.load(path, map_location="cpu", weights_only=False), set_name=set_name).eval()

    all_decks = cmd_decks.read(a.decks)
    labels = cmd_decks.names(a.decks)
    tails = [n.split(":", 1)[-1].strip().lower() for n in labels]
    picked = []
    for want in a.test_decks:
        hits = [i for i, t in enumerate(tails) if t == want.lower()] or [
            i for i, t in enumerate(tails) if t.startswith(want.lower())
        ]
        if len(hits) != 1:
            raise SystemExit(f"test deck {want!r}: {len(hits)} decks in {a.decks} match")
        picked.append(hits[0])
    net_a, net_b = load(a.a), load(a.b)
    plan = deck_jobs(len(picked), a.seeds, a.seed0)
    jobs = [(all_decks[picked[d]], all_decks[picked[o]], seed, first) for d, o, seed, first in plan]
    t0 = time.time()
    kw = dict(workers=a.workers, sample=False, record=(), opp_net=net_b)
    ra = run_parallel(net_a, jobs, seats=("net", "opp"), **kw)["results"]  # A pilots the deck (seat 0)
    rb = run_parallel(net_a, jobs, seats=("opp", "net"), **kw)["results"]  # B pilots it, A the opponent's
    pairs = [(game_score(x["result"], 0), game_score(y["result"], 1)) for x, y in zip(ra, rb, strict=True)]
    out = {"a": a.a, "b": a.b, "overall": summarize(pairs), "per_deck": {}, "seconds": round(time.time() - t0),
           "errors": sum(r["result"] == "error" for r in ra + rb), "config": vars(a)}  # fmt: skip
    for k, i in enumerate(picked):
        out["per_deck"][labels[i]] = summarize([p for p, (d, *_) in zip(pairs, plan, strict=True) if d == k])
    name = a.name or f"h2h_{Path(a.a).stem}_vs_{Path(a.b).stem}"
    (ROOT / "results" / f"{name}.json").write_text(json.dumps(out, indent=2) + "\n")
    o = out["overall"]
    print(json.dumps(out, indent=2))
    print(f"A {o['score']:.3f} +/- {o['se']:.3f} (95% {o['ci95'][0]:.3f}-{o['ci95'][1]:.3f}) over {o['games']} games",
          flush=True)  # fmt: skip


if __name__ == "__main__":
    main()
