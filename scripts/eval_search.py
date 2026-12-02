"""Expert+ step 3: a checkpoint with lookahead search against the same checkpoint without it (argmax).

    python scripts/eval_search.py --ckpt checkpoints/play/cmd_play_1/iter_780.pt --sims 128 --worlds 4

Decks: the six test decks (Damia, Atraxa, Korvold, Kenrith, Xenagos, Tifa) from handoff/cmd/playable_decks.txt.
Each deck plays the other five in rotation, one opponent per seed. Every (deck, seed) is a pair of games with
the same decks, seats and seed: the search player pilots the deck in one, the plain network in the other,
against the other pilot. So a deck's 24 seeds give 48 games, 288 in all, and deck strength cancels in the
pair. A game that times out or ends on an engine error counts as a draw.

Progress goes to results/<test>.json after every round (one seed for every deck), and with --post to the
Nerd Leagues Expert+ endpoint (status "running", then "done"). Without --post nothing is sent: the body
that would go is printed instead. The posting config is read when sending, never copied:
- ~/.config/bolt/stats.json: "url" (the training /ingest endpoint; Expert+ is its /ingest-expertplus),
  "send" (false: a dry run even with --post), "exclude_deck_ids" (decks left out of the body).
- the token: ~/.config/bolt/stats_token, sent as X-Stats-Token and never printed.
- ~/.config/bolt/nl_decks.json: commander name -> NL deck_id.
--url, --token-file and --deck-map override them.
"""

import argparse
import datetime as dt
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CONFIG = Path.home() / ".config" / "bolt"
TEST_DECKS = ["Damia", "Atraxa", "Korvold", "Kenrith cEDH", "Xenagos", "Tifa"]


# ---- the NL side: deck ids, the body, the POST (no engine or torch needed) ----


def _front(name: str) -> str:
    return name.split(" // ")[0].strip().lower()


def _partners(name: str) -> frozenset:
    return frozenset(_front(x) for x in name.split(" + "))


def match_deck_id(commanders: list[str], deck_map: dict, label: str | None = None) -> int | None:
    """The NL deck_id for a deck whose commanders' names are `commanders` (partners: two names), from
    nl_decks.json's {commander name: deck_id}, partners there joined with " + " and double-faced cards named
    "Front // Back". Tried in order: the deck file's line label ("Adam: Kenrith casual"; two decks can share a
    commander), the exact name, the front face, the partner set in any order."""
    if label and label in deck_map:
        return int(deck_map[label])
    joined = " + ".join(commanders)
    if joined in deck_map:
        return int(deck_map[joined])
    if len(commanders) == 1:
        want = _front(commanders[0])
        hits = [v for k, v in deck_map.items() if " + " not in k and _front(k) == want]
        if len(hits) == 1:
            return int(hits[0])
    want_set = frozenset(_front(c) for c in commanders)
    hits = [v for k, v in deck_map.items() if _partners(k) == want_set]
    return int(hits[0]) if len(hits) == 1 else None


def read_stats_config(path: Path) -> dict:
    """stats.json, or {} when it isn't there (the Mac)."""
    try:
        return json.loads(path.read_text())
    except FileNotFoundError:
        return {}


def expertplus_url(stats: dict, override: str | None) -> str | None:
    if override:
        return override
    url = stats.get("url")
    if not url:
        return None
    url = url.rstrip("/")
    if not url.endswith("/ingest"):
        raise SystemExit(f"stats.json url doesn't end in /ingest; pass --url (it ends in {url[-20:]!r})")
    return url + "-expertplus"


def deck_entry(d: dict) -> dict:
    """One deck's row in the body, from its tally."""
    ms = sorted(d["ms"])
    p95 = ms[min(len(ms) - 1, int(0.95 * len(ms)))] if ms else 0.0
    return {
        "deck_id": d["deck_id"],
        "commander": d["commander"],
        "owner": d["owner"],
        "games": d["games"],
        "wins_search": d["wins_search"],
        "wins_base": d["wins_base"],
        "draws": d["draws"],
        "ms_per_move_avg": round(sum(ms) / len(ms), 1) if ms else 0.0,
        "ms_per_move_p95": round(p95, 1),
    }


def build_body(test, engine, checkpoint, sims, worlds, status, tallies, exclude=()) -> dict:
    decks = [deck_entry(d) for d in tallies if d["deck_id"] is not None and d["deck_id"] not in set(exclude)]
    for e in decks:
        assert e["wins_search"] + e["wins_base"] + e["draws"] <= e["games"], e
    return {
        "test": test,
        "at": dt.datetime.now(dt.UTC).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "engine": engine,
        "checkpoint": checkpoint,
        "budget": {"sims": sims, "determinizations": worlds},
        "status": status,
        "decks": decks,
    }


def post(body: dict, url: str, token_file: Path) -> int:
    """POSTs the body; the HTTP status. The token is read here and goes only into the header."""
    token = token_file.read_text().strip()
    req = urllib.request.Request(
        url,
        data=json.dumps(body).encode(),
        headers={"Content-Type": "application/json", "X-Stats-Token": token},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status
    except urllib.error.HTTPError as e:
        return e.code


# ---- the games ----


def tally_round(tallies, results_a, results_b) -> None:
    """Adds one round: results_a has the search player on seat 0 (the deck), results_b on seat 1, both in
    tallies' order."""
    for d, ra, rb in zip(tallies, results_a, results_b, strict=True):
        for r, search_seat in ((ra, 0), (rb, 1)):
            d["games"] += 1
            res = r["result"]
            if res == f"p{search_seat}":
                d["wins_search"] += 1
            elif res in ("p0", "p1"):
                d["wins_base"] += 1
            else:
                d["draws"] += 1
                if res == "error":
                    d["errors"] += 1
            d["ms"] += r.get("search_ms", [])


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--ckpt", required=True)
    ap.add_argument("--checkpoint", help="its name in the body (default: the file's stem, e.g. iter_780)")
    ap.add_argument("--decks", default=str(ROOT / "handoff" / "cmd" / "playable_decks.txt"))
    ap.add_argument("--test-decks", nargs="+", default=TEST_DECKS, help="deck names (their commander), in order")
    ap.add_argument("--seeds", type=int, default=24, help="seeds per deck (each a pair of games)")
    ap.add_argument("--seed0", type=int, default=31_000)
    ap.add_argument("--sims", type=int, default=128)
    ap.add_argument("--worlds", type=int, default=4)
    ap.add_argument("--c-puct", type=float, default=2.0)
    ap.add_argument("--batch", type=int, default=16)
    ap.add_argument("--depth", type=int, default=40)
    ap.add_argument("--opp", choices=["net", "rules"], default="net", help="the opponent inside the search")
    ap.add_argument(
        "--budget",
        type=float,
        default=None,
        help="seconds per decision on top of --sims (default: none, so a run is deterministic)",
    )
    ap.add_argument("--workers", type=int, default=2)
    ap.add_argument("--engine", help="the engine's hash (default: this checkout's HEAD)")
    ap.add_argument("--test", help="the body's test key (default expertplus_<ckpt>_s<sims>k<K>_<date>)")
    ap.add_argument("--post", action="store_true", help="send progress to NL (default: print the body only)")
    ap.add_argument("--stats-config", default=str(CONFIG / "stats.json"))
    ap.add_argument("--url", help="the Expert+ endpoint (default: stats.json's url, /ingest -> /ingest-expertplus)")
    ap.add_argument("--token-file", default=str(CONFIG / "stats_token"))
    ap.add_argument("--deck-map", default=str(CONFIG / "nl_decks.json"))
    a = ap.parse_args(argv)

    os.environ.setdefault("BOLT_PLAY_FORMAT", "commander")
    os.environ.setdefault("BOLT_PLAY_SET", "CMD")
    sys.path.insert(0, str(ROOT / "src"))
    import bolt_engine as be
    import torch

    from bolt import cmd_decks
    from bolt.play_net import load_checkpoint
    from bolt.play_runner import run_parallel
    from bolt.search import SearchConfig

    torch.set_num_threads(1)
    checkpoint = a.checkpoint or Path(a.ckpt).stem
    engine = (
        a.engine
        or subprocess.run(
            ["git", "-C", str(ROOT), "rev-parse", "--short", "HEAD"], capture_output=True, text=True, check=True
        ).stdout.strip()
    )
    test = a.test or f"expertplus_{checkpoint.replace('_', '')}_s{a.sims}k{a.worlds}_{dt.date.today():%Y%m%d}"
    stats = read_stats_config(Path(a.stats_config))
    send = a.post and stats.get("send", True) is not False
    if a.post and not send:
        print("stats.json has send: false: a dry run", flush=True)
    url = expertplus_url(stats, a.url) if send else None
    if send and not url:
        raise SystemExit("--post: no url (stats.json missing or without url); pass --url")
    deck_map = {}
    if Path(a.deck_map).exists():
        deck_map = json.loads(Path(a.deck_map).read_text())
    elif send:
        raise SystemExit(f"--post: no deck map at {a.deck_map}")

    all_decks = cmd_decks.read(a.decks)
    names = cmd_decks.names(a.decks)
    card_names = be.card_names(os.environ["BOLT_PLAY_SET"])
    tallies = []
    for want in a.test_decks:
        tails = [n.split(":", 1)[-1].strip().lower() for n in names]
        hits = [i for i, t in enumerate(tails) if t == want.lower()]  # exact first: "Kenrith cEDH" vs "Kenrith casual"
        hits = hits or [i for i, t in enumerate(tails) if t.startswith(want.lower())]
        if len(hits) != 1:
            raise SystemExit(f"test deck {want!r}: {len(hits)} decks in {a.decks} match")
        i = hits[0]
        commanders = [card_names[c] for c in all_decks[i][0]]
        tallies.append({
            "deck": all_decks[i], "name": names[i], "owner": names[i].split(":", 1)[0].strip(),
            "commander": " + ".join(commanders), "deck_id": match_deck_id(commanders, deck_map, names[i]),
            "games": 0, "wins_search": 0, "wins_base": 0, "draws": 0, "errors": 0, "ms": [],
        })  # fmt: skip
        if deck_map and tallies[-1]["deck_id"] is None:
            print(f"no NL deck_id for {tallies[-1]['commander']!r}: left out of the body", flush=True)

    net = load_checkpoint(
        torch.load(a.ckpt, map_location="cpu", weights_only=False), set_name=os.environ["BOLT_PLAY_SET"]
    ).eval()
    cfg = SearchConfig(
        sims=a.sims,
        worlds=a.worlds,
        c_puct=a.c_puct,
        batch=a.batch,
        depth=a.depth,
        opp=a.opp,
        budget_s=a.budget,
    )
    exclude = stats.get("exclude_deck_ids", [])

    def push(status):
        body = build_body(test, engine, checkpoint, a.sims, a.worlds, status, tallies, exclude)
        out = {**body, "local": [{k: d[k] for k in ("name", "games", "errors")} for d in tallies], "config": vars(a)}
        (ROOT / "results" / f"{test}.json").write_text(json.dumps(out, indent=2) + "\n")
        if send:
            code = post(body, url, Path(a.token_file))
            print(f"POST {status}: HTTP {code}", flush=True)
        else:
            print(json.dumps(body), flush=True)

    t0 = time.time()
    n = len(tallies)
    for j in range(a.seeds):
        seed = a.seed0 + j
        jobs = []
        for k, d in enumerate(tallies):
            opp = tallies[(k + 1 + j % (n - 1)) % n]["deck"]
            jobs.append((d["deck"], opp, seed * 16 + k, j % 2))
        kw = dict(workers=a.workers, sample=False, record=(), search=cfg)
        ra = run_parallel(net, jobs, seats=("search", "net"), **kw)["results"]
        rb = run_parallel(net, jobs, seats=("net", "search"), **kw)["results"]
        tally_round(tallies, ra, rb)
        print(f"round {j + 1}/{a.seeds}: {time.time() - t0:.0f}s", flush=True)
        push("running" if j + 1 < a.seeds else "done")
    s = sum(d["wins_search"] for d in tallies)
    b = sum(d["wins_base"] for d in tallies)
    g = sum(d["games"] for d in tallies)
    print(f"search {s} / base {b} / draws {g - s - b} of {g} games, {time.time() - t0:.0f}s", flush=True)


if __name__ == "__main__":
    main()
