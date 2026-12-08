"""Replays of finished games for the stream (2026-12-04): GET /v1/replays, /v1/replay/{rid}, its /wait and /log.

A replay is a baked file, `<BOLT_REPLAY_DIR or ~/bolt-replays>/<rid>.json.gz`, written by the baker: both seats' views
after every action (each exactly what GET /v1/game/{gid} returns, without legal actions) and the service-style event log.
It never touches the engine, so it plays the same after any engine or checkpoint change.

Playback runs on one clock per replay, shared by every viewer (it's a broadcast): started by POST /replay/{rid}/start,
or by the first look at it. Frames where nothing visible changed (priority passes, step changes) are skipped; each
shown frame holds FRAME_S, a new turn TURN_S, a frame with something on the stack STACK_S, and the final board stays.
"""

import gzip
import json
import os
import re
import threading
import time
from pathlib import Path

FRAME_S = 1.0
TURN_S = 2.5
STACK_S = 1.6
FIRST_S = 3.0
# Big moments hold longer (Adam, 2026-12-04: fast turns are hard to follow on Bolt TV).
ATTACK_S = 2.5  # attackers declared
LIFE_S = 2.5  # a player lost 5 or more life (combat damage, a burn spell)
CAST_S = 2.0  # a new spell on the stack
COMMANDER_S = 3.5  # a commander cast
LETHAL_S = 3.5  # a player at 0 life or the game over
SPEEDS = (0.5, 2.0)
RID = re.compile(r"^[A-Za-z0-9_-]{1,80}$")
HIDDEN_MOVES = {"Bottom": "Puts a card on the bottom", "Pick": "Chooses a card"}


def replay_dir() -> Path:
    return Path(os.environ.get("BOLT_REPLAY_DIR") or Path.home() / "bolt-replays")


def _lives(v: dict) -> list:
    return [p.get("life") for p in v["view"].get("players") or []]


def hold(prev: dict | None, v: dict, last: bool, turn_changed: bool, commanders: set) -> float:
    """Seconds frame `v` is shown, after the previously shown frame `prev`: the longest of the holds that apply."""
    if prev is None:
        return FIRST_S
    s = [FRAME_S]
    if turn_changed:
        s.append(TURN_S)
    if v["view"]["stack"]:
        s.append(STACK_S)
    old_ids = {x.get("id") for x in prev["view"]["stack"]}
    new = [x for x in v["view"]["stack"] if x.get("id") not in old_ids]
    if new:
        s.append(CAST_S)
        if any(x.get("name") in commanders for x in new):
            s.append(COMMANDER_S)
    combat, before = v["view"].get("combat") or {}, prev["view"].get("combat") or {}
    if combat.get("attackers") and not before.get("attackers"):
        s.append(ATTACK_S)
    a, b = _lives(prev), _lives(v)
    if len(a) == len(b) and any(x is not None and y is not None and x - y >= 5 for x, y in zip(a, b, strict=True)):
        s.append(LIFE_S)
    if last or v.get("over") or any(y is not None and y <= 0 for y in b):
        s.append(LETHAL_S)
    return max(s)


def schedule(frames: list, commanders: set | None = None) -> list[tuple[int, float]]:
    """(frame index, seconds shown) for the frames worth showing, in order."""
    out, prev_key, prev = [], None, None
    for i, f in enumerate(frames):
        v = f["views"][0]
        key = (json.dumps(v["view"], sort_keys=True), v["turn"])
        last = i == len(frames) - 1
        if key == prev_key and not last:
            continue
        turn_changed = prev is not None and v["turn"] != prev["turn"]
        out.append((i, hold(prev, v, last, turn_changed, commanders or set())))
        prev_key, prev = key, v
    return out


class Replays:
    def __init__(self, folder: Path | None = None, clock=time.time):
        self.folder = folder
        self.clock = clock
        self.lock = threading.Lock()
        self.cache: dict[str, tuple[float, dict, list]] = {}  # rid: (file mtime, replay, schedule)
        self.started: dict[str, float] = {}
        self.speed: dict[str, float] = {}  # rid: playback speed (2: twice as fast), set by POST /start

    def dir(self) -> Path:
        return self.folder or replay_dir()

    def path(self, rid: str) -> Path | None:
        if not RID.match(rid):
            return None
        p = self.dir() / f"{rid}.json.gz"
        return p if p.is_file() else None

    def load(self, rid: str) -> tuple[dict, list] | None:
        p = self.path(rid)
        if p is None:
            return None
        m = p.stat().st_mtime
        with self.lock:
            hit = self.cache.get(rid)
            if hit and hit[0] == m:
                return hit[1], hit[2]
        r = json.loads(gzip.decompress(p.read_bytes()))
        sch = schedule(
            r["frames"],
            {c for cs in r.get("commanders") or [] for c in cs}
            | {c.split(" // ")[0] for cs in r.get("commanders") or [] for c in cs},
        )
        with self.lock:
            self.cache[rid] = (m, r, sch)
        return r, sch

    def meta(self, r: dict, sch: list) -> dict:
        keys = ("rid", "title", "event", "round", "game", "decks", "commanders", "first", "winner", "result",
                "end_reason", "turns", "life", "engine", "exact")  # fmt: skip
        out = {k: r.get(k) for k in keys}
        sp = self.speed.get(r.get("rid"), 1.0)
        out["frames"] = len(sch)
        out["speed"] = sp
        out["duration_s"] = round(sum(s for _, s in sch) / sp, 1)
        return out

    def list(self) -> list[dict]:
        out = []
        for p in sorted(self.dir().glob("*.json.gz")):
            got = self.load(p.name[: -len(".json.gz")])
            if got:
                out.append(self.meta(*got))
        return out

    def start(self, rid: str, speed: float = 1.0) -> float:
        """Start (or restart) rid's clock now, at `speed` (clamped to 0.5-2; 0.5 is half speed)."""
        with self.lock:
            self.speed[rid] = min(max(float(speed), SPEEDS[0]), SPEEDS[1])
            self.started[rid] = self.clock()
            return self.started[rid]

    def position(self, rid: str, sch: list) -> tuple[int, float, float]:
        """(index into the schedule, seconds since the start, seconds until the end) on rid's clock."""
        with self.lock:
            t0 = self.started.setdefault(rid, self.clock())
            sp = self.speed.get(rid, 1.0)
        el = max(0.0, self.clock() - t0)
        total = sum(x for _, x in sch) / sp
        acc = 0.0
        for k, (_, s) in enumerate(sch):
            acc += s / sp
            if el < acc:
                return k, el, max(0.0, total - el)
        return len(sch) - 1, el, 0.0

    def frame(self, rid: str, seat: int | None) -> dict | None:
        got = self.load(rid)
        if got is None:
            return None
        r, sch = got
        k, el, left = self.position(rid, sch)
        fi = sch[k][0]
        seat = seat if seat in (0, 1) else winner_seat(r)
        f = r["frames"][fi]
        s = dict(f["views"][seat])
        s.update(game_id=rid, version=k + 1, seat=seat, legal_actions=[], spectate=True)
        s["replay"] = self.meta(r, sch) | {
            "position": k + 1, "elapsed_s": round(el, 1), "remaining_s": round(left, 1), "ended": left <= 0,
            "event_n": f["event_n"],
        }  # fmt: skip
        return s

    def version(self, rid: str) -> dict | None:
        got = self.load(rid)
        if got is None:
            return None
        r, sch = got
        k, _, left = self.position(rid, sch)
        v = r["frames"][sch[k][0]]["views"][0]
        return {"version": k + 1, "to_act": v.get("to_act"), "over": bool(v.get("over")), "ended": left <= 0}

    def log(self, rid: str, since: int, seat: int | None) -> dict | None:
        got = self.load(rid)
        if got is None:
            return None
        r, sch = got
        k, _, _ = self.position(rid, sch)
        n = r["frames"][sch[k][0]]["event_n"]
        seat = seat if seat in (0, 1) else winner_seat(r)
        return {"events": [seat_event(e, seat) for e in r["events"][max(0, since) : n]], "next": n}


def winner_seat(r: dict) -> int:
    return 1 if r.get("result") == "p1" else 0


def seat_event(e: dict, seat: int) -> dict:
    """One log entry as `seat` may see it (the service's own masking)."""
    out = {k: v for k, v in e.items() if not k.startswith("_")}
    if seat in e.get("_hide", []):
        out.pop("id", None)
        out.pop("name", None)
    if e["kind"] == "Action" and e.get("seat") != seat and e.get("move") in HIDDEN_MOVES:
        out["label"] = HIDDEN_MOVES[e["move"]]
        out["objects"], out["cards"] = [], []
    if e.get("_secret") and seat not in (e.get("seat"), e.get("by")):  # a secret choice (service_view.secret_masked)
        out["label"], out["move"] = e["_secret"], "Secret"  # the raw answer (Yes/No, a seat) stays off the wire
        out["objects"], out["cards"] = [], []
        for k in ("player", "number", "mode_text", "color"):
            out.pop(k, None)
    return out
