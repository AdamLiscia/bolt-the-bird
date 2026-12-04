"""Replays for the stream: a baked file plays on one shared clock, frames where nothing visible changed are skipped,
and the routes answer in the /game shapes (bolt.replay; GET /v1/replay/{rid})."""

import gzip
import json

import pytest

from bolt import replay as rp


def view(turn, stack=(), field=(), over=False, to_act=0):
    return {
        "turn": turn,
        "step": "Main1",
        "to_act": None if over else to_act,
        "over": over,
        "pending": {},
        "view": {"players": [], "battlefield": list(field), "stack": list(stack), "exile": [], "combat": None},
    }


def baked(tmp_path, rid="t1"):
    frames = [
        {"views": [view(1), view(1)], "event_n": 0},
        {"views": [view(1), view(1)], "event_n": 1},  # nothing visible changed: skipped
        {"views": [view(1, field=[{"id": 1}])] * 2, "event_n": 2},
        {"views": [view(1, stack=[{"id": 5}], field=[{"id": 1}])] * 2, "event_n": 3},
        {"views": [view(2, field=[{"id": 1}])] * 2, "event_n": 4},
        {"views": [view(2, field=[{"id": 1}], over=True)] * 2, "event_n": 5},
    ]
    events = [
        {"n": 0, "kind": "Drew", "player": 0, "id": 3, "name": "Island", "_hide": [1]},
        {"n": 1, "kind": "Action", "seat": 1, "move": "Bottom", "label": "Bottom: Swamp", "objects": [9], "cards": [9]},
        {"n": 2, "kind": "Action", "seat": 0, "move": "PlayLand", "label": "Play Island", "objects": [3], "cards": [3]},
        {"n": 3, "kind": "Cast"},
        {"n": 4, "kind": "TurnBegan"},
    ]
    r = {"rid": rid, "title": "T", "decks": ["A", "B"], "result": "p1", "turns": 2, "frames": frames, "events": events}
    (tmp_path / f"{rid}.json.gz").write_bytes(gzip.compress(json.dumps(r).encode()))
    return r


class Clock:
    def __init__(self):
        self.t = 1000.0

    def __call__(self):
        return self.t


def test_schedule_skips_unchanged_frames_and_holds_turns_and_the_stack(tmp_path):
    r = baked(tmp_path)
    assert rp.schedule(r["frames"]) == [(0, rp.FIRST_S), (2, rp.FRAME_S), (3, rp.CAST_S), (4, rp.TURN_S),
                                         (5, rp.LETHAL_S)]  # fmt: skip


def test_big_moments_hold_longer():
    def v(life=(40, 40), stack=(), attackers=(), turn=3):
        x = view(turn, stack=stack)
        x["view"]["players"] = [{"life": life[0]}, {"life": life[1]}]
        x["view"]["combat"] = {"attackers": list(attackers), "blocks": []} if attackers else None
        return x

    base = v()
    assert rp.hold(base, v(attackers=[7]), False, False, set()) == rp.ATTACK_S
    assert rp.hold(base, v(life=(40, 35)), False, False, set()) == rp.LIFE_S
    assert rp.hold(base, v(life=(40, 36)), False, False, set()) == rp.FRAME_S  # 4 life isn't a big moment
    assert rp.hold(base, v(stack=[{"id": 1, "name": "Shock"}]), False, False, set()) == rp.CAST_S
    assert rp.hold(base, v(stack=[{"id": 1, "name": "Kokusho"}]), False, False, {"Kokusho"}) == rp.COMMANDER_S
    assert rp.hold(base, v(life=(0, 40)), False, False, set()) == rp.LETHAL_S


def test_speed_scales_the_clock(tmp_path):
    baked(tmp_path)
    c = Clock()
    R = rp.Replays(tmp_path, clock=c)
    full = R.frame("t1", 0)["replay"]["duration_s"]
    R.start("t1", 0.5)
    f = R.frame("t1", 0)["replay"]
    assert f["speed"] == 0.5 and f["duration_s"] == round(full * 2, 1)
    c.t += rp.FIRST_S + 0.1  # at half speed the first frame is still up
    assert R.frame("t1", 0)["version"] == 1
    R.start("t1", 9)  # clamped
    assert R.frame("t1", 0)["replay"]["speed"] == 2.0


def test_the_shared_clock_walks_the_frames_and_stays_on_the_end(tmp_path):
    baked(tmp_path)
    c = Clock()
    R = rp.Replays(tmp_path, clock=c)
    f = R.frame("t1", None)
    assert (f["version"], f["seat"], f["game_id"], f["spectate"], f["legal_actions"]) == (1, 1, "t1", True, [])
    assert f["replay"]["frames"] == 5 and not f["replay"]["ended"]
    c.t += rp.FIRST_S + 0.1
    assert R.frame("t1", 0)["version"] == 2
    c.t += 100
    f = R.frame("t1", 0)
    assert f["version"] == 5 and f["over"] and f["replay"]["ended"]
    assert R.version("t1") == {"version": 5, "to_act": None, "over": True, "ended": True}
    R.start("t1")
    assert R.frame("t1", 0)["version"] == 1  # restarted


def test_the_log_stops_at_the_current_frame_and_is_masked_per_seat(tmp_path):
    baked(tmp_path)
    c = Clock()
    R = rp.Replays(tmp_path, clock=c)
    assert R.log("t1", 0, 0) == {"events": [], "next": 0}
    c.t += rp.FIRST_S + 0.1  # frame 2: two events
    seat1 = R.log("t1", 0, 1)["events"]
    assert "name" not in seat1[0] and seat1[0]["kind"] == "Drew"  # seat 1 doesn't see seat 0's draw
    seat0 = R.log("t1", 0, 0)["events"]
    assert seat0[0]["name"] == "Island"
    assert seat0[1]["label"] == "Puts a card on the bottom" and seat0[1]["cards"] == []
    assert R.log("t1", 1, 0)["next"] == 2


def test_unknown_or_unsafe_ids_are_none(tmp_path):
    R = rp.Replays(tmp_path)
    assert R.frame("nope", 0) is None and R.frame("../etc", 0) is None and R.list() == []


def test_the_routes(tmp_path, monkeypatch):
    pytest.importorskip("fastapi")
    from fastapi.testclient import TestClient

    from bolt.service import create_app, load_kit

    baked(tmp_path, "t2")
    monkeypatch.setenv("BOLT_REPLAY_DIR", str(tmp_path))
    c = TestClient(create_app(load_kit(), key="k"))
    h = {"X-Bolt-Key": "k"}
    assert c.get("/v1/replays").status_code == 401
    ls = c.get("/v1/replays", headers=h).json()["replays"]
    assert [x["rid"] for x in ls] == ["t2"] and ls[0]["frames"] == 5
    assert c.post("/v1/replay/t2/start?speed=0.5", headers=h).json()["speed"] == 0.5
    f = c.get("/v1/replay/t2?seat=0", headers=h).json()
    assert f["version"] == 1 and f["replay"]["title"] == "T"
    w = c.get("/v1/replay/t2/wait?version=1&timeout=0", headers=h).json()
    assert w["version"] == 1 and w["changed"] is False
    assert c.get("/v1/replay/t2/log?seat=0", headers=h).json()["next"] == 0
    assert c.get("/v1/replay/missing", headers=h).status_code == 404
