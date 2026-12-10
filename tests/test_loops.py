"""Lane LS: loop shortcuts (CR 732) and "activate N times" in the bindings and the service.

The rules (detection, replay, safety stops, the opponent window) are tested in Rust
(engine/bolt-cards/tests/loops_ls.rs). Here: the option defaults off and changes nothing when on; the
service's loop JSON, routes, loop-found events and GET /loops.
"""

import json

import pytest

be = pytest.importorskip("bolt_engine")
if not hasattr(be.Game, "enable_loops"):
    pytest.skip("engine without loop shortcuts (lane LS)", allow_module_level=True)
from fastapi.testclient import TestClient  # noqa: E402

import bolt.service as service  # noqa: E402
from bolt.service import create_app, load_kit, loop_key  # noqa: E402

KEY = {"X-Bolt-Key": "loops-key"}
DECK = [{"name": "Forest", "qty": 17}, {"name": "Llanowar Elves", "qty": 12}, {"name": "Savannah Lions", "qty": 11}]


def baseline_game(seed: int, loops: bool):
    deck = [be.index_of("Forest")] * 17 + [be.index_of("Llanowar Elves")] * 12 + [be.index_of("Savannah Lions")] * 11
    g = be.Game(deck, deck, seed, 0)
    if loops:
        g.enable_loops([0], [1])
    return g


def test_loops_default_off_in_the_engine():
    g = baseline_game(1, loops=False)
    assert g.loops_enabled is False
    assert g.loop_offers(0) == "[]"
    assert g.loop_activatable(0) == [] and g.loop_found() == [] and g.loop_batch() is None
    with pytest.raises(ValueError):
        g.loop_repeat(0, 1, 3)
    with pytest.raises(ValueError):
        g.loop_record(0, "start")


@pytest.mark.parametrize("seed", [1, 2, 3])
def test_a_tracker_changes_no_move_draw_or_event(seed):
    """The same game with loops on (both seats tracked) and off: identical legal actions, events and
    observations at every move."""
    a, b = baseline_game(seed, loops=False), baseline_game(seed, loops=True)
    assert b.loops_enabled
    for _ in range(3000):
        if a.is_over():
            break
        assert a.legal_actions() == b.legal_actions()
        i = a.baseline()
        assert b.baseline() == i
        a.step(i)
        b.step(i)
    assert b.is_over() == a.is_over() and a.result() == b.result()
    assert a.events() == b.events()
    assert a.observation(0) == b.observation(0) and a.observation(1) == b.observation(1)
    assert b.clone(keep_log=False).loops_enabled is False, "search copies never carry the tracker"


def test_loop_key_is_stable_and_documented():
    k, text = loop_key("Jumbo Cactuar|Raggadragga, Goreguts Boss", "nl-3024")
    assert text == "Jumbo Cactuar|Raggadragga, Goreguts Boss#nl-3024"
    assert len(k) == 16 and k == loop_key("Jumbo Cactuar|Raggadragga, Goreguts Boss", "nl-3024")[0]
    assert loop_key("A|B", None)[1] == "A|B#"


# ---- the service ----


@pytest.fixture(scope="module")
def kit():
    return load_kit()


def client(kit, tmp_path, on: bool):
    return TestClient(create_app(kit, key="loops-key", max_games=5, loops=on, loops_log=str(tmp_path / "loops.jsonl")))


def new_game(c, **kw):
    body = {"set": "FDN", "deck_a": DECK, "deck_b": DECK, "human_seat": 0, "pilot": "rules", "seed": 5, "first": 0,
            "deck_key_a": "nl-1", "deck_name_a": "Adam: Elves"} | kw  # fmt: skip
    r = c.post("/v1/game", headers=KEY, json=body)
    assert r.status_code == 200, r.text
    return r.json()


def test_loops_off_changes_nothing_and_routes_say_off(kit, tmp_path):
    c = client(kit, tmp_path, on=False)
    assert "loops" not in c.get("/v1/health", headers=KEY).json()["features"]
    g = new_game(c)
    s = g["state"]
    assert "loops" not in s and "loops_found" not in s
    gid = g["game_id"]
    for path, body in [("repeat", {"loop_id": "L1", "n": 3}), ("record", {"op": "start"}),
                       ("activate", {"action_index": 0, "n": 3})]:  # fmt: skip
        r = c.post(f"/v1/game/{gid}/loop/{path}", headers=KEY, json={"seat": 0, "version": s["version"], **body})
        assert (r.status_code, r.json()) == (404, {"loops": "off"})
    r = c.get("/v1/loops", headers=KEY)
    assert (r.status_code, r.json()) == (404, {"loops": "off"})


def to_anchor(c, gid, s):
    """Plays seat 0 (keep, lands, passes) until a record can start: its own priority, the stack empty."""
    for _ in range(200):
        r = c.post(f"/v1/game/{gid}/loop/record", headers=KEY, json={"seat": 0, "version": s["version"], "op": "start"})
        if r.status_code == 200 and r.json()["loop_result"]["ok"]:
            return r.json()
        s = r.json()["state"] if r.status_code == 409 else r.json()
        if s["over"]:
            pytest.skip("the game ended first")
        moves = s["legal_actions"]
        pick = next((m for m in moves if m["kind"] in ("Keep", "PlayLand")), None)
        pick = pick or next((m for m in moves if m["kind"] == "PassPriority"), moves[0])
        s = c.post(f"/v1/game/{gid}/act", headers=KEY,
                   json={"seat": 0, "action_index": pick["index"], "version": s["version"]}).json()  # fmt: skip
    raise AssertionError("never at an anchor")


def test_loops_on_view_record_and_errors(kit, tmp_path):
    c = client(kit, tmp_path, on=True)
    assert "loops" in c.get("/v1/health", headers=KEY).json()["features"]
    g = new_game(c)
    gid, s = g["game_id"], g["state"]
    lv = s["loops"]
    assert set(lv) == {"offers", "activate_n", "recording", "batch", "proposal", "last_result"}
    assert lv["offers"] == [] and lv["batch"] is None and s["loops_found"] == []
    s = to_anchor(c, gid, s)
    assert s["loops"]["recording"] == {"since_version": s["version"] - 1, "steps": 0}
    # Done right away: nothing was done, so no loop.
    r = c.post(f"/v1/game/{gid}/loop/record", headers=KEY, json={"seat": 0, "version": s["version"], "op": "done"})
    res = r.json()["loop_result"]
    assert res["ok"] is False and res["stopped"]["reason"] == "empty"
    s = r.json()
    assert s["loops"]["recording"] is None
    # Unknown loops and bad requests.
    r = c.post(
        f"/v1/game/{gid}/loop/repeat", headers=KEY, json={"seat": 0, "version": s["version"], "loop_id": "L9", "n": 3}
    )
    assert r.status_code == 422
    r = c.post(
        f"/v1/game/{gid}/loop/repeat",
        headers=KEY,
        json={"seat": 0, "version": s["version"], "loop_id": "L1", "n": "lots"},
    )
    assert r.status_code == 422
    r = c.post(
        f"/v1/game/{gid}/loop/repeat",
        headers=KEY,
        json={"seat": 0, "version": s["version"] - 1, "loop_id": "L1", "n": 3},
    )
    assert r.status_code == 409
    r = c.post(
        f"/v1/game/{gid}/loop/activate",
        headers=KEY,
        json={"seat": 0, "version": s["version"], "action_index": 999, "n": 3},
    )
    assert r.status_code == 422
    assert c.get("/v1/loops", headers=KEY).json() == {"events": [], "next": 0}


class FoundProxy:
    """A real engine game whose loop_found reports one loop after `after` calls (the service's view of it)."""

    EVENT = {"loop_id": "L1", "seat": 0, "key_names": "Jumbo Cactuar|Temur Sabertooth", "source": "detected",
             "cards": ["Temur Sabertooth", "Jumbo Cactuar"], "steps": 9, "delta": {"power": []},
             "delta_text": "+7 power on Viridian Joiner", "unbounded": True, "choices": [1, "max_safe"],
             "custom": True, "turn": 3}  # fmt: skip

    def __init__(self, g):
        object.__setattr__(self, "_g", g)
        object.__setattr__(self, "_calls", 0)

    def __getattr__(self, k):
        return getattr(self._g, k)

    def __setattr__(self, k, v):
        setattr(self._g, k, v)

    def loop_found(self, since=0):
        object.__setattr__(self, "_calls", self._calls + 1)
        found = [(0, json.dumps(self.EVENT))] if self._calls >= 3 else []
        return found[since:]


def test_loop_found_events_reach_the_view_the_jsonl_and_get_loops(kit, tmp_path, monkeypatch):
    real = service.engine_game
    monkeypatch.setattr(service, "engine_game", lambda *a, **kw: FoundProxy(real(*a, **kw)))
    c = client(kit, tmp_path, on=True)
    g = new_game(c)
    gid, s = g["game_id"], g["state"]
    for _ in range(5):
        if s["loops_found"]:
            break
        moves = s["legal_actions"]
        pick = next((m for m in moves if m["kind"] in ("Keep", "PassPriority")), moves[0])
        s = c.post(f"/v1/game/{gid}/act", headers=KEY,
                   json={"seat": 0, "action_index": pick["index"], "version": s["version"]}).json()  # fmt: skip
    found = s["loops_found"]
    assert len(found) == 1, "once per game, seat and key"
    e = found[0]
    k, text = loop_key("Jumbo Cactuar|Temur Sabertooth", "nl-1")
    assert e["seq"] == 1 and e["key"] == k and e["key_text"] == text
    assert (e["game_id"], e["seat"], e["pilot"], e["deck_key"], e["deck_label"]) == (
        gid,
        0,
        "human",
        "nl-1",
        "Adam: Elves",
    )
    assert e["cards"] == ["Temur Sabertooth", "Jumbo Cactuar"] and e["unbounded"] is True and e["turn"] == 3
    assert e["time"].endswith("Z")
    lines = (tmp_path / "loops.jsonl").read_text().splitlines()
    assert [json.loads(x) for x in lines] == [e]
    assert c.get("/v1/loops?since=0", headers=KEY).json() == {"events": [e], "next": 1}
    assert c.get("/v1/loops?since=1", headers=KEY).json() == {"events": [], "next": 1}
    v = c.get(f"/v1/game/{gid}?seat=0&since_seq=1", headers=KEY).json()
    assert v["loops_found"] == []
    # A restarted service continues the sequence from the file.
    c2 = client(kit, tmp_path, on=True)
    assert c2.get("/v1/loops?since=0", headers=KEY).json()["next"] == 1


def test_play_runner_loop_sink_is_a_no_op_hook():
    """Training hook (lane LS): default None changes nothing; a sink gets each game's loop-found list."""
    from bolt.play_runner import run_games

    deck = [be.index_of("Forest")] * 17 + [be.index_of("Llanowar Elves")] * 12 + [be.index_of("Savannah Lions")] * 11
    jobs = [(deck, deck, 3, 0), (deck, deck, 4, 1)]
    got = []
    a = run_games(None, jobs, seats=("rules", "rules"), seed=1)
    b = run_games(None, jobs, seats=("rules", "rules"), seed=1, loop_sink=lambda gi, ev: got.append((gi, ev)))
    assert [r["result"] for r in a["results"]] == [r["result"] for r in b["results"]]
    assert [r["moves"] for r in a["results"]] == [r["moves"] for r in b["results"]]
    assert [gi for gi, _ in got] == [0, 1] and all(isinstance(ev, list) for _, ev in got)
