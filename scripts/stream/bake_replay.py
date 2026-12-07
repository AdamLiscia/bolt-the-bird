"""Bake a finished Bolt-vs-Bolt game into a replay file for GET /v1/replay (preview version, 2026-12-04).

1. Re-play the game exactly as the farm's tournament did: play_runner.run_games, both seats "net", greedy, one job
   (decks, seed, first), the given checkpoint; a proxy around the engine game records every chosen action.
2. Check the re-simulation against the record (winner, turns, final life). Stop if it diverges.
3. Replay those actions on a fresh game (the engine is deterministic for a given build) and render, after every
   action, both seats' views with service_view.state (the /v1/game shape) plus the service-style event log.
4. Write <out>/<rid>.json.gz: --out DIR, else $BOLT_REPLAY_DIR, else ~/bolt-replays (the service's bolt.replay.replay_dir).
   The CMD service on the desktop reads ~/bolt-svc/replays-cmd, so bake there with --out ~/bolt-svc/replays-cmd.

    BOLT_SET=CMD BOLT_PLAY_FORMAT=commander BOLT_PLAY_SET=CMD BOLT_GAME_S=150 BOLT_TURN_MOVES=1500 \
      PYTHONPATH=<the engine commit's wheel dir>:src python scripts/stream/bake_replay.py \
      TOURNAMENT.json MATCH_ROUND GAME_NO CKPT.pt RID TITLE [--out DIR] [--allow-divergent]
"""

import gzip
import hashlib
import json
import os
import sys
import time
from pathlib import Path

# The tree whose src/ (put first on sys.path) and handoff/cmd/playable_decks.txt are used: this repo, or BAKE_ROOT, a
# worktree at the commit that played the game. The Python view code must match the wheel's card pool, so baking an
# older game needs a worktree of its era (e.g. BAKE_ROOT=~/bolt-lp-m for the 12-04 farm records).
ROOT = Path(os.environ.get("BAKE_ROOT") or Path(__file__).resolve().parents[2]).expanduser()
sys.path.insert(0, str(ROOT / "src"))
# Commander frames: service_view names cards from BOLT_SET's pool (default FDN), so it must be CMD before the import.
for _k in ("BOLT_SET", "BOLT_PLAY_SET"):
    os.environ.setdefault(_k, "CMD")
os.environ.setdefault("BOLT_PLAY_FORMAT", "commander")
import bolt_engine as be  # noqa: E402
import torch  # noqa: E402

from bolt import cmd_decks  # noqa: E402
from bolt import play_runner as pr  # noqa: E402
from bolt import service_view as sv  # noqa: E402
from bolt.play_net import load_checkpoint  # noqa: E402

OUT = Path(os.environ.get("BOLT_REPLAY_DIR") or Path.home() / "bolt-replays")  # --out overrides
DECKS = Path(os.environ.get("BAKE_DECKS") or ROOT / "handoff" / "cmd" / "playable_decks.txt")
names_all = be.card_names("CMD")
PUBLIC = {"Battlefield", "Graveyard", "Stack", "Exile", "Gone"}


class Recorder:
    """The engine game, with every step's action index kept."""

    def __init__(self, g):
        object.__setattr__(self, "_g", g)
        object.__setattr__(self, "actions", [])

    def step(self, i):
        self.actions.append(int(i))
        return self._g.step(i)

    def __getattr__(self, k):
        return getattr(self._g, k)

    def __setattr__(self, k, v):
        setattr(self._g, k, v)


def simulate(job, net):
    made = []
    orig = pr.new_game

    def new_game(a, b, seed, first):
        r = Recorder(orig(a, b, seed, first))
        made.append(r)
        return r

    pr.new_game = new_game
    try:
        res = pr.run_games(net, [job], seats=("net", "net"), sample=False, record=(), game_s=pr.GAME_S)["results"][0]
    finally:
        pr.new_game = orig
    return res, made[0].actions


def render(job, acts):
    """Every visible moment of the game, both seats, plus the event log, from its action list."""
    (ca, a), (cb, b), seed, first = job
    g = be.Game.commander(a, b, ca, cb, seed, first=first, set="CMD")
    events, engine_n, turn = [], 0, 0
    frames = []

    def engine_events():
        nonlocal engine_n, turn
        for e in g.events(engine_n):
            engine_n += 1
            kind = e["kind"]
            if kind == "TurnBegan":
                turn = e["turn"]
            out = {"n": len(events), "turn": turn, "kind": kind}
            for k in ("player", "amount", "from", "to", "owner", "target_player"):
                if k in e:
                    out[k] = e[k]
            hide = []
            if kind == "Drew":
                hide = [s for s in (0, 1) if s != e["player"]]
            elif kind == "Moved" and not ({e["from"], e["to"]} & PUBLIC):
                hide = [s for s in (0, 1) if s != e["owner"]]
            if "id" in e:
                out["id"], out["name"], out["_hide"] = e["id"], names_all[e["card"]], hide
            if "target" in e:
                out["target"], out["target_name"] = e["target"], names_all[e["target_card"]]
            events.append(out)

    def snap():
        views = []
        for seat in (0, 1):
            s = sv.state(g, seat, version=len(frames) + 1, game_id="")
            s["legal_actions"] = []
            views.append(s)
        key = [(v["view"], v["turn"], v["step"], v["pending"]) for v in views]
        if frames and frames[-1]["_key"] == key and not g.is_over():
            frames[-1]["event_n"] = len(events)
            return
        frames.append({"_key": key, "views": views, "event_n": len(events), "turn": views[0]["turn"]})

    engine_events()
    snap()
    for i in acts:
        who = g.to_act()
        obs = g.observation(who)
        act = sv.actions(obs, who)[i] if len(obs["legal_actions"]) > 1 else None
        g.step(i)
        if act is not None:  # a forced move (one legal action) isn't a log line, as in the service
            entry = {"n": len(events), "turn": obs["turn"], "kind": "Action", "seat": who, "move": act["kind"],
                     "label": act["label"], "objects": act["objects"], "cards": act["cards"]}  # fmt: skip
            if "player" in act:
                entry["player"] = act["player"]
            events.append(entry)
        engine_events()
        snap()
    for f in frames:
        del f["_key"]
    return g, frames, events


def take_out(argv: list[str]) -> list[str]:
    """argv without "--out DIR" (or "--out=DIR"), setting OUT from it."""
    global OUT
    rest, i = [], 0
    while i < len(argv):
        if argv[i] == "--out":
            OUT, i = Path(argv[i + 1]).expanduser(), i + 2
        elif argv[i].startswith("--out="):
            OUT, i = Path(argv[i].split("=", 1)[1]).expanduser(), i + 1
        else:
            rest.append(argv[i])
            i += 1
    return rest


def main():
    argv = take_out(sys.argv[1:])
    tfile, rnd, gno, ckpt, rid, title = argv[:6]
    t = json.loads(Path(tfile).read_text())
    rnd, _, match = rnd.partition(":")  # "Semifinals:1": the round's match 1 (rounds with one match need none)
    rec = next(
        x for x in t["games"] if x["round"] == rnd and x["game"] == int(gno) and (not match or x["match"] == int(match))
    )
    labels = cmd_decks.names(DECKS)
    decks = cmd_decks.read(DECKS)
    sha = hashlib.sha256(DECKS.read_bytes()).hexdigest()
    assert sha == t["deck_file_sha256"], "deck file differs from the tournament's"
    ka, kb = labels.index(rec["deck_a"]), labels.index(rec["deck_b"])
    first = 0 if rec["first"] == rec["deck_a"] else 1
    job = (decks[ka], decks[kb], rec["seed"], first)
    torch.set_num_threads(2)
    net = load_checkpoint(torch.load(ckpt, map_location="cpu", weights_only=False), set_name="CMD").eval()
    t0 = time.time()
    res, acts = simulate(job, net)
    g, frames, events = render(job, acts)
    obs = g.observation(0)
    got = {"result": g.result(), "turns": g.turn, "life": [p["life"] for p in obs["players"]],
           "end_reason": res.get("summary", {}).get("end_reason")}  # fmt: skip
    want = {k: rec[k] for k in ("result", "turns", "life", "end_reason")}
    ok = got == want and res["result"] == rec["result"]
    print(json.dumps({"rid": rid, "ok": ok, "want": want, "got": got, "runner": res.get("result"),
                      "actions": len(acts), "frames": len(frames), "seconds": round(time.time() - t0, 1)}))  # fmt: skip
    if not ok and "--allow-divergent" not in argv:
        sys.exit(2)
    OUT.mkdir(parents=True, exist_ok=True)
    out = {
        "rid": rid, "title": title, "event": t["event"], "round": rnd, "game": int(gno),
        "decks": [rec["deck_a"], rec["deck_b"]],
        "commanders": [[names_all[c] for c in decks[k][0]] for k in (ka, kb)],
        "first": first, "seed": rec["seed"], "result": rec["result"], "winner": rec["winner"],
        "end_reason": rec["end_reason"], "turns": rec["turns"], "life": rec["life"],
        "engine": t["engine_upstream"], "checkpoint_sha256": t["checkpoint_sha256"], "deck_file_sha256": sha,
        "exact": ok, "resimulated": got,
        "actions": acts, "events": events, "frames": frames, "baked": time.strftime("%Y-%m-%dT%H:%M:%S"),
    }  # fmt: skip
    p = OUT / f"{rid}.json.gz"
    p.write_bytes(gzip.compress(json.dumps(out, separators=(",", ":")).encode(), 6))
    print(p, p.stat().st_size)


if __name__ == "__main__":
    main()
