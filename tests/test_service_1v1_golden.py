"""1v1 responses stay byte-identical (multiplayer lane L2, 2026-12-07).

Three seeded 1v1 games are played through the service end to end: a 40-card game against the rules pilot
(frames on), two people at one game ending in a concession, and a 1v1 Commander game. Every response's
bytes (game id and archive time masked) are hashed in order and compared with `golden/service_1v1.json`,
recorded before the multiplayer change. `BOLT_GOLDEN_WRITE=1` re-records it (only for a deliberate 1v1
change, never to make this pass).
"""

import hashlib
import json
import os
import re
from pathlib import Path

import pytest

pytest.importorskip("bolt_engine")
from fastapi.testclient import TestClient  # noqa: E402

from bolt.cards import CardInfo  # noqa: E402
from bolt.service import create_app, load_kit  # noqa: E402

GOLDEN = Path(__file__).parent / "golden" / "service_1v1.json"
KEY = {"X-Bolt-Key": "golden-key"}
ORDER = ["Keep", "PlayLand", "Cast", "CastX", "CastKicked", "Attack", "Block", "Target", "TargetPlayer", "Yes",
         "Bottom", "Discard", "Pick", "Mode", "Amount", "FinishAttacks", "FinishBlocks", "PassPriority", "No"]  # fmt: skip


def choose(legal):
    for kind in ORDER:
        for a in legal:
            if a["kind"] == kind:
                return a
    skip = ("ResetBlocks", "Activate", "ActivateX", "ActivateWith")
    return next((a for a in legal if a["kind"] not in skip), legal[0])


def mono(info, color: str, n: int, leave_out: str = "") -> list[str]:
    return [c["name"] for c in info.info if c["color"] == color and c["rarity"] != "basic" and c["name"] != leave_out][
        :n
    ]


class Recorder:
    def __init__(self, client):
        self.c, self.out, self.gids = client, [], []

    def call(self, method: str, path: str, **kw):
        r = getattr(self.c, method)(path, headers=KEY, **kw)
        body = r.content.decode()
        for i, g in enumerate(self.gids):
            body = body.replace(g, f"GAME{i}")
        body = re.sub(r'"time": ?"[^"]*"', '"time":"T"', body)
        masked = path
        for i, g in enumerate(self.gids):
            masked = masked.replace(g, f"GAME{i}")
        self.out.append([method.upper(), masked, r.status_code, hashlib.sha256(body.encode()).hexdigest()[:16]])
        return r

    def new(self, body: dict):
        r = self.c.post("/v1/game", headers=KEY, json=body)
        gid = r.json()["game_id"]
        self.gids.append(gid)
        body_txt = r.content.decode().replace(gid, f"GAME{len(self.gids) - 1}")
        self.out.append(["POST", "/v1/game", r.status_code, hashlib.sha256(body_txt.encode()).hexdigest()[:16]])
        return gid, r.json()["state"]

    def play(self, gid: str, s: dict, seat_of_turn, acts: int, frames: bool = False):
        for k in range(acts):
            if s["over"]:
                break
            seat = seat_of_turn(s)
            if s["seat"] != seat:  # two people: the other seat's turn, so read its view
                s = self.call("get", f"/v1/game/{gid}?seat={seat}").json()
            pick = choose(s["legal_actions"])
            r = self.call("post", f"/v1/game/{gid}/act",
                          json={"seat": seat, "action_index": pick["index"], "version": s["version"], "frames": frames})  # fmt: skip
            assert r.status_code == 200, r.text
            s = {k2: v for k2, v in r.json().items() if k2 != "frames"}
            if k % 25 == 0:
                self.call("get", f"/v1/game/{gid}?seat={seat}")
                self.call("get", f"/v1/game/{gid}/log?seat={seat}&since={max(0, k * 3)}")
                self.call("get", f"/v1/game/{gid}/version")
        return s


def run_games() -> list:
    info = CardInfo()
    c = TestClient(create_app(load_kit(), key=KEY["X-Bolt-Key"], max_games=5))
    rec = Recorder(c)
    green = [{"name": n, "qty": 1} for n in mono(info, "G", 23)] + [{"name": "Forest", "qty": 17}]
    red = [{"name": n, "qty": 1} for n in mono(info, "R", 23)] + [{"name": "Mountain", "qty": 17}]

    # 1. one person against the rules pilot, frames on, to the end
    gid, s = rec.new({"set": "FDN", "deck_a": green, "deck_b": red, "human_seat": 0, "pilot": "rules", "seed": 5,
                      "first": 0, "frames": True, "deck_name_a": "Green", "deck_name_b": "Red"})  # fmt: skip
    s = rec.play(gid, s, lambda _s: 0, 1500, frames=True)
    for path in (f"/v1/game/{gid}?seat=0", f"/v1/game/{gid}?seat=1&spectate=true", f"/v1/game/{gid}/log",
                 f"/v1/game/{gid}/frames?seat=0&since=0", f"/v1/game/{gid}/version", f"/v1/game/{gid}/archive"):  # fmt: skip
        rec.call("get", path)

    # 2. two people, a few moves each, then seat 1 concedes
    gid, s = rec.new({"set": "FDN", "deck_a": red, "deck_b": green, "human_seats": [0, 1], "seed": 31, "first": 1})
    s = rec.play(gid, s, lambda st: st["to_act"], 60)
    rec.call("post", f"/v1/game/{gid}/concede", json={"seat": 1})
    for path in (f"/v1/game/{gid}?seat=0", f"/v1/game/{gid}?seat=1", f"/v1/game/{gid}/log?seat=0",
                 f"/v1/game/{gid}/log?seat=1", f"/v1/game/{gid}/archive"):  # fmt: skip
        rec.call("get", path)

    # 3. a 1v1 Commander game (FDN legends) against the rules pilot
    ghalta, drak = "Ghalta, Primal Hunger", "Drakuseth, Maw of Flames"
    g99 = [{"name": n, "qty": 1} for n in mono(info, "G", 60, ghalta)]
    r99 = [{"name": n, "qty": 1} for n in mono(info, "R", 60, drak)]
    g99.append({"name": "Forest", "qty": 99 - len(g99)})
    r99.append({"name": "Mountain", "qty": 99 - len(r99)})
    gid, s = rec.new({"set": "FDN", "format": "commander", "commander_a": ghalta, "commander_b": drak,
                      "deck_a": g99, "deck_b": r99, "human_seat": 0, "pilot": "rules", "seed": 9, "first": 0,
                      "auto_command_zone": [False, True], "deck_name_a": "Ghalta"})  # fmt: skip
    s = rec.play(gid, s, lambda _s: 0, 400)
    for path in (f"/v1/game/{gid}?seat=0", f"/v1/game/{gid}?seat=1&spectate=true", f"/v1/game/{gid}/log"):
        rec.call("get", path)
    rec.call("post", f"/v1/game/{gid}/concede", json={"seat": 0})
    rec.call("get", f"/v1/game/{gid}/archive")
    rec.call("get", "/v1/game/no_such/archive")
    # bad requests keep their errors
    rec.call("post", "/v1/game", json={"set": "FDN", "deck_a": green, "deck_b": red, "human_seats": [0, 2]})
    rec.call("post", "/v1/game", json={"set": "FDN", "deck_a": green, "deck_b": red, "human_seat": 0, "pilot": "x"})
    rec.call("get", f"/v1/game/{gid}?seat=2&spectate=true")
    return rec.out


def test_1v1_responses_are_byte_identical():
    got = run_games()
    if os.environ.get("BOLT_GOLDEN_WRITE") == "1":
        GOLDEN.parent.mkdir(exist_ok=True)
        GOLDEN.write_text(json.dumps(got, indent=0) + "\n")
        pytest.skip(f"recorded {len(got)} responses")
    want = json.loads(GOLDEN.read_text())
    for i, (a, b) in enumerate(zip(got, want, strict=False)):
        assert a == b, f"response {i} differs: {a} vs recorded {b}"
    assert len(got) == len(want)
