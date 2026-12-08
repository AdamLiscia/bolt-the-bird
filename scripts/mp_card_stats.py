"""Card stats from N-seat Commander games (multiplayer phase 3a; merger/mp_phase0_design.md section 7, scoping section 4).

    PYTHONPATH=src python scripts/mp_card_stats.py --name rules4_1k --games 1000 --workers 4
    PYTHONPATH=src python scripts/mp_card_stats.py --name bolt4_smoke --games 20 --pilots bolt,rules,rules,rules

Each game: --seats (default 4) decks drawn without repeats from --decks (the playable deck file), seeded per game
from --seed. Pilots: --pilots is one name for every seat ("rules" or "bolt", the zero-shot network of
bolt.mp_zero_shot) or one per seat; with --rotate (default) the list is turned by the game number, so each pilot
sits in each seat equally often. Reward is win-only (design section 10): a seat's win share counts wins; a draw or
a timeout is no win for anyone. Placements are recorded but never scored.

Writes ~/bolt-handoff/merger/mp_stats/<name>.json (--out-dir):
- per card: games where a seat cast it (once or more), that seat's wins, its win share and the delta against 1/N
  (the share a seat gets by chance); also games in a deck and that seat's share, for context. Commanders count as
  cast when cast from the command zone.
- per board wipe (a cast or an activation of a card tagged "wipe" in assets/CMD_effect_tags.json, bolt.effect_tags):
  the turn, the caster's seat and pilot, how many of the opponents' permanents it removed against the caster's
  own, and which opponents lost any. Removed = permanents on the battlefield when it was cast or activated that are
  gone the next time the stack is empty (so its ETB triggers count, and so would a removal spell cast in response:
  rough). The source itself is never counted.
- per game: seats' decks and pilots, the result, placements, turns, moves, seconds, and any engine error.
Rough until phase 2: about 160 cards still play their 2-player approximation (scoping section 2).

A run of --heavy-at games or more (default 200) takes /tmp/bolt-heavy.lock (mkdir + an owner line; waits while it's
held) and releases it after. The process and its workers run at nice 19.
"""

import argparse
import collections
import contextlib
import json
import multiprocessing as mp
import os
import random
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

from bolt.play_runner import CAST_KINDS  # noqa: E402

ACTIVATE_KINDS = {"Activate", "ActivateWith", "ActivateX", "Loyalty"}
PILOTS = ("rules", "bolt")
LOCK = Path("/tmp/bolt-heavy.lock")
OUT_DIR = Path.home() / "bolt-handoff" / "merger" / "mp_stats"
CHECKPOINT = Path.home() / "bolt-handoff" / "merger" / "mp" / "cmd_play_1_iter_3918.pt"


def _nice() -> None:
    """Nice 19 for this process (and the workers it starts)."""
    with contextlib.suppress(OSError):
        os.nice(19 - os.nice(0))


# ---- one game ---------------------------------------------------------------------------------------


class WipeWatch:
    """Board wipes in one game: opened at the wipe's cast or activation, closed when the stack is next empty."""

    def __init__(self):
        self.open: list[dict] = []
        self.done: list[dict] = []

    @staticmethod
    def board(obs) -> dict[int, int]:
        return {e["id"]: e["controller"] for e in obs["battlefield"]}

    def start(self, obs, seat: int, card: int, source: int | None, turn: int, kind: str, pilot: str):
        self.open.append({"turn": turn, "seat": seat, "pilot": pilot, "card": card, "kind": kind,
                          "source": source, "before": self.board(obs)})  # fmt: skip

    def after(self, obs, n: int):
        """After a move: close every open wipe once the stack is empty."""
        if not self.open or obs["stack"]:
            return
        now = self.board(obs)
        for w in self.open:
            gone = collections.Counter(c for i, c in w.pop("before").items() if i not in now and i != w["source"])
            seat = w["seat"]
            w["removed_own"] = gone.get(seat, 0)
            w["removed_opponents"] = sum(v for p, v in gone.items() if p != seat)
            w["removed_by_seat"] = [gone.get(p, 0) for p in range(n)]
            w["opponents_hit"] = sorted(p for p, v in gone.items() if p != seat and v > 0)
            w.pop("source")
            self.done.append(w)
        self.open = []


def play_game(game, pilots: list[str], pick: dict, wipes: set[int], max_turns: int, max_moves: int,
              game_s: float) -> dict:  # fmt: skip
    """Plays `game` to its end. `pick[name](game, seat, move_number) -> index` chooses for each pilot. Returns the
    game's record (without its decks and seed: the caller adds those)."""
    n = game.n_players
    t0 = time.time()
    moves = 0
    cast = [set() for _ in range(n)]
    watch = WipeWatch()
    rec: dict = {"error": None}
    at = None
    try:
        while not game.is_over():
            if game.turn > max_turns or moves >= max_moves or (game_s and time.time() - t0 > game_s):
                rec["timeout"] = "turns" if game.turn > max_turns else "moves" if moves >= max_moves else "seconds"
                break
            who = game.to_act()
            obs = game.observation(who)
            legal = obs["legal_actions"]
            if not legal:
                raise RuntimeError("no legal actions")
            pending = (obs.get("pending") or [None])[0]
            at = {"seat": who, "turn": game.turn, "move": moves, "pending": pending, "action": None}
            i = 0 if len(legal) == 1 else int(pick[pilots[who]](game, who, moves))
            kind = at["action"] = legal[i][0]
            card = next((c for c in obs["legal_cards"][i] if c >= 0), None)
            if card is not None and kind in CAST_KINDS:
                cast[who].add(card)
            if card is not None and card in wipes and (kind in CAST_KINDS or kind in ACTIVATE_KINDS):
                source = legal[i][1] if kind in ACTIVATE_KINDS else None
                watch.start(obs, who, card, source, game.turn, kind, pilots[who])
            game.step(i)
            moves += 1
            if watch.open:
                watch.after(game.observation(who), n)
    except BaseException as e:  # an engine error (a Rust panic is a BaseException) ends the game
        if isinstance(e, (KeyboardInterrupt, SystemExit)):
            raise
        rec["error"] = f"{type(e).__name__}: {str(e)[:300]}"
        rec["error_at"] = at  # the move being chosen or played when it failed (None: before the first)
    result = placements = None
    turns = 0
    try:
        turns = game.turn
        if watch.open and rec["error"] is None:  # the game ended with the wipe's stack still open
            watch.after(dict(game.observation(0), stack=[]), n)
        result = game.result() if game.is_over() else None
        placements = [p or None for p in game.placements()]
    except BaseException as e:
        if isinstance(e, (KeyboardInterrupt, SystemExit)):
            raise
    winner = int(result[1:]) if isinstance(result, str) and result[:1] == "p" and result[1:].isdigit() else None
    if rec["error"] is not None:
        winner = None
    rec.update(result=result if rec["error"] is None else "error", winner=winner, placements=placements,
               turns=turns, moves=moves, seconds=round(time.time() - t0, 3),
               cast=[sorted(c) for c in cast], wipes=watch.done)  # fmt: skip
    return rec


# ---- the jobs ----------------------------------------------------------------------------------------


def make_jobs(n_decks: int, games: int, seats: int, pilots: list[str], seed: int, rotate: bool) -> list[dict]:
    out = []
    for gi in range(games):
        rng = random.Random(seed * 1_000_003 + gi)
        decks = rng.sample(range(n_decks), seats)
        ps = pilots[gi % seats :] + pilots[: gi % seats] if rotate else list(pilots)
        out.append(
            {"game": gi, "decks": decks, "pilots": ps, "seed": rng.randrange(2**63), "first": rng.randrange(seats)}
        )
    return out


_W: dict = {}


def _init(deck_path: str, checkpoint: str | None, need_net: bool, limits: tuple, game_kw: dict | None = None):
    import torch

    from bolt.cmd_decks import read
    from bolt.effect_tags import TAGS
    from bolt.effect_tags import rows as tag_rows

    _nice()
    torch.set_num_threads(1)
    import bolt_engine as be

    names = be.card_names("CMD")
    w = TAGS.index("wipe")
    _W.update(be=be, decks=read(deck_path), limits=limits, game_kw=dict(game_kw or {}),
              wipes={c for c, r in enumerate(tag_rows("CMD", names)) if r[w]})  # fmt: skip
    pick = {"rules": lambda g, seat, m: g.baseline()}
    if need_net:
        from bolt import mp_zero_shot as mz

        net = mz.load_net(checkpoint)

        def bolt(g, seat, m):
            return mz.bolt_pilot(g, seat, m, net=net)

        pick["bolt"] = bolt
    _W["pick"] = pick


def run_job(job: dict) -> dict:
    be, decks = _W["be"], _W["decks"]
    ds = [decks[d] for d in job["decks"]]
    base = {k: job[k] for k in ("game", "decks", "pilots", "seed", "first")}
    try:
        g = be.Game.commander_seats([d[1] for d in ds], [d[0] for d in ds], job["seed"], first=job["first"],
                                    set="CMD", **_W["game_kw"])  # fmt: skip
    except BaseException as e:
        if isinstance(e, (KeyboardInterrupt, SystemExit)):
            raise
        return {**base, "error": f"{type(e).__name__}: {str(e)[:300]}", "result": "error", "winner": None,
                "placements": None, "turns": 0, "moves": 0, "seconds": 0.0, "cast": [[] for _ in ds], "wipes": []}  # fmt: skip
    return {**base, **play_game(g, job["pilots"], _W["pick"], _W["wipes"], *_W["limits"])}


# ---- the numbers ------------------------------------------------------------------------------------


def aggregate(records: list[dict], decks: list, names: list[str], deck_names: list[str], seats: int,
              min_games: int = 1) -> dict:  # fmt: skip
    """Per card, per wipe card, per deck and per pilot, from the game records. Games ending in an engine error
    are left out of every share (their count is reported)."""
    base = 1 / seats
    ok = [r for r in records if r.get("error") is None]

    def name(c):
        return names[c] if 0 <= c < len(names) else f"#{c}"

    cast = collections.defaultdict(lambda: [0, 0])  # card -> [games cast, wins]
    held = collections.defaultdict(lambda: [0, 0])  # card -> [games in deck, wins]
    by_deck = collections.defaultdict(lambda: [0, 0])
    by_pilot = collections.defaultdict(lambda: [0, 0])
    by_seat = [[0, 0] for _ in range(seats)]
    by_position = [[0, 0] for _ in range(seats)]  # turn order: 0 = the player who went first
    for r in ok:
        for s, d in enumerate(r["decks"]):
            won = int(r["winner"] == s)
            for c in r["cast"][s]:
                cast[c][0] += 1
                cast[c][1] += won
            cmd, rest = decks[d]
            for c in set(cmd) | set(rest):
                held[c][0] += 1
                held[c][1] += won
            by_deck[d][0] += 1
            by_deck[d][1] += won
            by_pilot[r["pilots"][s]][0] += 1
            by_pilot[r["pilots"][s]][1] += won
            by_seat[s][0] += 1
            by_seat[s][1] += won
            pos = (s - r.get("first", 0)) % seats
            by_position[pos][0] += 1
            by_position[pos][1] += won

    def share(g, w):
        return round(w / g, 4) if g else None

    cards = []
    for c, (g, w) in cast.items():
        if g < min_games:
            continue
        hg, hw = held.get(c, (0, 0))
        cards.append({"card": c, "name": name(c), "games_cast": g, "wins": w, "win_share": share(g, w),
                      "delta": round(w / g - base, 4), "games_in_deck": hg, "win_share_in_deck": share(hg, hw)})  # fmt: skip
    cards.sort(key=lambda x: (-x["games_cast"], x["name"]))
    wipe_rows = []
    per_wipe = collections.defaultdict(list)
    for r in ok:
        for w in r["wipes"]:
            row = {"game": r["game"], **w, "name": name(w["card"]), "caster_won": r["winner"] == w["seat"]}
            wipe_rows.append(row)
            per_wipe[w["card"]].append(row)
    wipe_cards = []
    for c, rows in per_wipe.items():
        k = len(rows)
        wipe_cards.append({"card": c, "name": name(c), "times": k,
                           "mean_turn": round(sum(x["turn"] for x in rows) / k, 2),
                           "mean_removed_opponents": round(sum(x["removed_opponents"] for x in rows) / k, 2),
                           "mean_removed_own": round(sum(x["removed_own"] for x in rows) / k, 2),
                           "mean_opponents_hit": round(sum(len(x["opponents_hit"]) for x in rows) / k, 2),
                           "caster_win_share": round(sum(x["caster_won"] for x in rows) / k, 4)})  # fmt: skip
    wipe_cards.sort(key=lambda x: (-x["times"], x["name"]))
    turns = [r["turns"] for r in ok]
    secs = [r["seconds"] for r in ok]
    moves = [r["moves"] for r in ok]
    results = collections.Counter(r["result"] if r.get("error") is None else "error" for r in records)
    errors = collections.Counter(r["error"].split("\n")[0][:160] for r in records if r.get("error"))

    def mean(xs):
        return round(sum(xs) / len(xs), 3) if xs else None

    def median(xs):
        return sorted(xs)[len(xs) // 2] if xs else None

    return {
        "seats": seats, "baseline_share": round(base, 4), "games": len(records), "games_ok": len(ok),
        "results": dict(results),
        "timeouts": sum(1 for r in ok if r.get("timeout")),
        "errors": [{"message": m, "games": k} for m, k in errors.most_common()],
        "length": {"turns_mean": mean(turns), "turns_median": median(turns), "moves_mean": mean(moves),
                   "moves_median": median(moves), "seconds_mean": mean(secs), "seconds_median": median(secs),
                   "seconds_total": round(sum(r["seconds"] for r in records), 1)},
        "by_pilot": {p: {"seat_games": g, "wins": w, "win_share": share(g, w)} for p, (g, w) in sorted(by_pilot.items())},
        "by_seat": [{"seat": s, "seat_games": g, "wins": w, "win_share": share(g, w)} for s, (g, w) in enumerate(by_seat)],
        "by_position": [{"position": k, "games": g, "wins": w, "win_share": share(g, w)}
                        for k, (g, w) in enumerate(by_position)],
        "by_deck": sorted(({"deck": d, "name": deck_names[d] if d < len(deck_names) else str(d), "games": g,
                            "wins": w, "win_share": share(g, w), "delta": round(w / g - base, 4) if g else None}
                           for d, (g, w) in by_deck.items()), key=lambda x: -(x["win_share"] or 0)),
        "cards": cards, "wipe_cards": wipe_cards, "wipes": wipe_rows,
    }  # fmt: skip


# ---- the lock ---------------------------------------------------------------------------------------


def take_lock(owner: str, wait_s: float = 20.0) -> None:
    said = False
    while True:
        try:
            LOCK.mkdir()
            (LOCK / "owner").write_text(owner + "\n")
            return
        except FileExistsError:
            if not said:
                try:
                    held = (LOCK / "owner").read_text().strip()
                except OSError:
                    held = "?"
                print(f"waiting for {LOCK} (held by {held})", file=sys.stderr, flush=True)
                said = True
            time.sleep(wait_s)


def release_lock(owner: str) -> None:
    try:
        if (LOCK / "owner").read_text().strip() == owner:
            (LOCK / "owner").unlink()
            LOCK.rmdir()
    except OSError:
        pass


# ---- main -------------------------------------------------------------------------------------------


def parse_pilots(text: str, seats: int) -> list[str]:
    ps = [p.strip() for p in text.split(",") if p.strip()]
    if len(ps) == 1:
        ps = ps * seats
    if len(ps) != seats or any(p not in PILOTS for p in ps):
        raise SystemExit(f"--pilots: one of {PILOTS} for every seat, or one per seat ({seats})")
    return ps


def main(argv=None) -> dict:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--name", required=True)
    ap.add_argument("--games", type=int, default=20)
    ap.add_argument("--seats", type=int, default=4)
    ap.add_argument("--pilots", default="rules")
    ap.add_argument("--no-rotate", dest="rotate", action="store_false")
    ap.add_argument("--decks", default=str(ROOT / "handoff" / "cmd" / "playable_decks.txt"))
    ap.add_argument("--checkpoint", default=str(CHECKPOINT))
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--multi-combat", action="store_true", help="per-attacker combat (else combat-lite)")
    ap.add_argument("--workers", type=int, default=2)
    ap.add_argument("--max-turns", type=int, default=None, help="default 40 per seat")
    ap.add_argument("--max-moves", type=int, default=None, help="default 1,500 per seat")
    ap.add_argument("--game-s", type=float, default=900.0, help="a game's seconds before it's called a timeout")
    ap.add_argument("--min-games", type=int, default=1, help="cards cast in fewer games are left out")
    ap.add_argument("--out-dir", default=str(OUT_DIR))
    ap.add_argument("--heavy-at", type=int, default=200, help="runs of this many games or more take the heavy lock")
    a = ap.parse_args(argv)
    # the encoder's card table (bolt.mp_zero_shot.set_name); set here, not at import, so importing this module
    # (its tests) changes nothing; the spawned workers inherit it
    os.environ.setdefault("BOLT_PLAY_SET", "CMD")
    if not 2 <= a.seats <= 6:
        raise SystemExit("--seats: 2-6")
    pilots = parse_pilots(a.pilots, a.seats)
    need_net = "bolt" in pilots
    if need_net and not Path(a.checkpoint).is_file():
        raise SystemExit(f"--checkpoint {a.checkpoint}: no such file")
    _nice()
    import bolt_engine as be

    from bolt.cmd_decks import names as deck_names
    from bolt.cmd_decks import read

    if not hasattr(be.Game, "commander_seats"):
        raise SystemExit("this engine has no multiplayer (bolt_engine.Game.commander_seats)")
    decks = read(a.decks)
    if a.seats > len(decks):
        raise SystemExit(f"{len(decks)} decks for {a.seats} seats")
    limits = (a.max_turns or 40 * a.seats, a.max_moves or 1500 * a.seats, a.game_s)
    jobs = make_jobs(len(decks), a.games, a.seats, pilots, a.seed, a.rotate)
    owner = f"mp_card_stats-{a.name}-{os.getpid()}"
    heavy = a.games >= a.heavy_at
    if heavy:
        take_lock(owner)
    t0 = time.time()
    records: list[dict] = []
    try:
        init = (a.decks, a.checkpoint, need_net, limits, {"multi_combat": True} if a.multi_combat else {})
        if a.workers <= 1:
            _init(*init)
            it = map(run_job, jobs)
            pool = None
        else:
            pool = mp.get_context("spawn").Pool(a.workers, initializer=_init, initargs=init)
            it = pool.imap_unordered(run_job, jobs)
        for k, r in enumerate(it, 1):
            records.append(r)
            if k % max(1, a.games // 20) == 0 or k == a.games:
                errs = sum(1 for x in records if x.get("error"))
                print(f"{k}/{a.games} games, {errs} errors, {time.time() - t0:.0f}s", file=sys.stderr, flush=True)
        if pool is not None:
            pool.close()
            pool.join()
    finally:
        if heavy:
            release_lock(owner)
    records.sort(key=lambda r: r["game"])
    names = list(be.card_names("CMD"))
    out = {
        "name": a.name, "note": "rough until phase 2 (2-player approximations of ~160 cards); reward is win-only",
        "config": {"games": a.games, "seats": a.seats, "pilots": pilots, "rotate": a.rotate, "decks": a.decks,
                   "checkpoint": a.checkpoint if need_net else None, "seed": a.seed, "workers": a.workers,
                   "max_turns": limits[0], "max_moves": limits[1], "game_s": limits[2],
                   "multi_combat": a.multi_combat, "engine": getattr(be, "__file__", None)},
        "wall_seconds": round(time.time() - t0, 1),
        **aggregate(records, decks, names, deck_names(a.decks), a.seats, a.min_games),
        "game_records": [{k: v for k, v in r.items() if k != "cast"} for r in records],
    }  # fmt: skip
    path = Path(a.out_dir) / f"{a.name}.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(out, indent=1))
    s = out["length"]
    print(f"wrote {path}: {out['games_ok']}/{out['games']} games ok, results {out['results']}, "
          f"{s['seconds_mean']}s/game mean, {s['turns_mean']} turns, {s['moves_mean']} moves", file=sys.stderr)  # fmt: skip
    return out


if __name__ == "__main__":
    main()
