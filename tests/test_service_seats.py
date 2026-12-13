"""Commander tables of 3-6 seats in the service (docs/api.md, Multiplayer).

The engine's multiplayer bindings (`Game.commander_seats`) are being built in another lane, so most of these
run the service against `FakeGame`: a tiny N-seat game with the engine's interface (turns in seat order, a
ChooseOpponent attack target each turn, players leaving at 0 life, placements). The tests at the end use the
real engine and skip until it has `commander_seats`.
"""

import copy
import threading
import time

import pytest

be = pytest.importorskip("bolt_engine")
from fastapi.testclient import TestClient  # noqa: E402

import bolt.mp_zero_shot as mz  # noqa: E402
import bolt.service as service  # noqa: E402
from bolt.cards import CardInfo  # noqa: E402
from bolt.service import create_app, load_kit, scaled  # noqa: E402
from bolt.service_view import MP_NOTE, actions, state  # noqa: E402

KEY = {"X-Bolt-Key": "seats-key"}
HIT, BIG_HIT = 10, 20


class FakeGame:
    """N seats at 40 life. Each turn the active player picks whom to attack (ChooseOpponent, only offered
    with more than one opponent left), then passes (10 damage) or casts (20 damage) at that player."""

    def __init__(self, n: int, seed: int = 0, first: int = 0, life: int = 40):
        self.n_players, self.seed = n, seed
        self.life, self.left, self.place = [life] * n, [False] * n, [0] * n
        self.active, self.turn, self.target, self.phase = first, 1, None, "choose"
        self.auto_pass, self.smart_pay, self.end_reason = True, False, None
        self.hands = [[(100 + 10 * p + i, i) for i in range(3)] for p in range(n)]
        self._events, self.conceded = [], []
        self._begin_turn()

    # ---- rules
    def live(self) -> list[int]:
        return [p for p in range(self.n_players) if not self.left[p]]

    def opponents(self) -> list[int]:
        return [q for q in self.live() if q != self.active]

    def _begin_turn(self):
        self._events.append({"kind": "TurnBegan", "turn": self.turn, "player": self.active})
        oid = 500 + self.turn
        self.hands[self.active].append((oid, 7))
        self._events.append({"kind": "Drew", "player": self.active, "id": oid, "card": 7})
        opp = self.opponents()
        self.phase, self.target = ("choose", None) if len(opp) > 1 else ("priority", opp[0])

    def _leave(self, p: int):
        self.place[p] = len(self.live())
        self.left[p] = True
        if len(self.live()) == 1:
            self.place[self.live()[0]] = 1

    def _next_turn(self):
        if self.is_over():
            return
        seat = self.active
        while True:
            seat = (seat + 1) % self.n_players
            if not self.left[seat]:
                break
        self.active, self.turn = seat, self.turn + 1
        self._begin_turn()

    # ---- the engine's interface
    def is_over(self) -> bool:
        return len(self.live()) <= 1

    def to_act(self) -> int:
        return self.active

    def pending(self) -> str:
        return "ChooseOpponent" if self.phase == "choose" else "Priority"

    def legal_actions(self) -> list[tuple]:
        if self.phase == "choose":
            return [("ChoosePlayer", q, -1, -1) for q in self.opponents()]
        return [("PassPriority", -1, -1, -1), ("Cast", self.hands[self.active][0][0], -1, -1)]

    def _legal_cards(self) -> list[list[int]]:
        if self.phase == "choose":
            return [[-1, -1, -1] for _ in self.opponents()]
        return [[-1, -1, -1], [self.hands[self.active][0][1], -1, -1]]

    def step(self, i: int):
        legal = self.legal_actions()
        kind, a = legal[i][0], legal[i][1]
        if kind == "ChoosePlayer":
            self.target, self.phase = a, "priority"
            return
        dmg = BIG_HIT if kind == "Cast" else HIT
        q = self.target
        self.life[q] -= dmg
        self._events.append({"kind": "LifeLost", "player": q, "amount": dmg})
        if self.life[q] <= 0:
            self._leave(q)
        self._next_turn()

    def baseline(self) -> int:
        if self.phase == "choose":
            opp = self.opponents()
            return min(range(len(opp)), key=lambda k: (-self.life[opp[k]], opp[k]))  # the healthiest
        return 0

    def concede(self, p: int):
        self._leave(p)
        if p == self.active:
            self._next_turn()
        elif self.target == p:
            self._begin_turn_target()

    def _begin_turn_target(self):
        opp = self.opponents()
        self.phase, self.target = ("choose", None) if len(opp) > 1 else ("priority", opp[0])

    def clone(self):
        return copy.deepcopy(self)

    def result(self) -> str:
        return f"p{self.live()[0]}" if self.is_over() else "ongoing"

    def placements(self) -> list[int]:
        return list(self.place)

    def poison(self, _p: int) -> int:
        return 0

    def set_manual_mana(self, _p: int, _on: bool):
        pass

    def events(self, since: int = 0) -> list[dict]:
        return self._events[since:]

    def observation(self, p: int) -> dict:
        players = []
        for q in range(self.n_players):
            pl = {"life": self.life[q], "hand_size": len(self.hands[q]), "library": 90, "lands_played": 0, "pool": 0,
                  "pool_colors": None, "hand": list(self.hands[q]) if q == p else None, "graveyard": []}  # fmt: skip
            if self.n_players > 2:
                pl["left"], pl["placement"] = self.left[q], self.place[q] or None
            players.append(pl)
        dec = {"kind": "ChooseOpponent", "purpose": "AttackTarget"} if self.phase == "choose" else None
        return {"players": players, "battlefield": [], "stack": [], "exile": [], "turn": self.turn, "step": "Main1",
                "active": self.active, "pending": (self.pending(), self.active), "decision": dec, "combat": None,
                "legal_actions": self.legal_actions(), "legal_cards": self._legal_cards()}  # fmt: skip


# ---- the service, with the fake engine ----------------------------------------------------------


@pytest.fixture(scope="module")
def kit():
    return load_kit()


@pytest.fixture
def client(kit, monkeypatch):
    made = []

    def fake(decks, commanders, seed, first, **kw):
        assert len(decks) == len(commanders) and all(len(c) == 1 for c in commanders)
        made.append(kw)
        return FakeGame(len(decks), seed, first)

    monkeypatch.setattr(service, "seats_game", fake)
    c = TestClient(create_app(kit, key=KEY["X-Bolt-Key"], max_games=6))
    c.made = made
    return c


@pytest.fixture(scope="module")
def decks():
    """Commander decks of FDN cards (the FDN service checks Commander decks against FDN's legends)."""
    info = CardInfo()
    out = []
    for cmd, color, basic in (("Ghalta, Primal Hunger", "G", "Forest"), ("Drakuseth, Maw of Flames", "R", "Mountain")):
        cards = [c["name"] for c in info.info if c["color"] == color and c["rarity"] != "basic" and c["name"] != cmd]
        deck = [{"name": n, "qty": 1} for n in cards[:60]]
        deck.append({"name": basic, "qty": 99 - len(deck)})
        out.append({"commander": cmd, "deck": deck})
    return out


def body(two, n: int, **kw) -> dict:
    """A request for an `n`-seat table (the two test decks in turn); `kw` overrides any field."""
    seats = [{**two[s % 2], "name": f"Deck {s}"} for s in range(n)]
    return {"set": "FDN", "format": "commander", "seats": n, "decks": seats, "seed": 3, "first": 0} | kw


def new(client, decks, n, **kw):
    r = client.post("/v1/game", headers=KEY, json=body(decks, n, **kw))
    assert r.status_code == 200, r.text
    return r.json()


def act(client, gid, s, index):
    r = client.post(f"/v1/game/{gid}/act", headers=KEY,
                    json={"seat": s["seat"], "action_index": index, "version": s["version"]})  # fmt: skip
    assert r.status_code == 200, r.text
    return r.json()


@pytest.mark.parametrize("n", [3, 4])
def test_a_table_of_three_or_four_seats_is_made_and_shown(client, decks, n):
    out = new(client, decks, n)
    assert out["seats"] == n and out["human_seats"] == [0]
    assert out["pilots"] == ["human"] + ["rules"] * (n - 1)
    s = out["state"]
    assert s["seats"] == n and s["mp_note"] == MP_NOTE
    assert s["to_act"] == 0 and s["seat"] == 0 and s["active"] == 0
    players = s["view"]["players"]
    assert [p["seat"] for p in players] == list(range(n))
    assert all(p["left"] is False and p["placement"] is None for p in players)
    assert players[0]["hand"] is not None and all(p["hand"] is None for p in players[1:]), "only your own hand"
    assert all(p["hand_size"] >= 3 for p in players), "the others' hands as counts"
    assert s["pending"] == {
        "kind": "ChooseOpponent",
        "player": 0,
        "choice": "ChooseOpponent",
        "purpose": "AttackTarget",
    }
    labels = [(a["kind"], a["player"], a["label"]) for a in s["legal_actions"]]
    assert labels == [("ChoosePlayer", q, f"Attack player {q + 1}") for q in range(1, n)]
    assert client.made[-1] == {}, "1v1 defaults (40 life, no auto command zone) aren't passed to the engine"


def test_bad_tables_are_refused(client, decks, monkeypatch):
    monkeypatch.setattr(mz, "net_for", lambda kit=None: None)  # no play network: the "bolt" pilot is refused

    def code(**kw):
        b = body(decks, kw.pop("n", 3), **kw)
        r = client.post("/v1/game", headers=KEY, json=b)
        return r.status_code, r.json().get("error", "")

    assert code(n=7)[0] == 422 and code(n=1)[0] == 422
    assert code(format=None)[1].startswith("a game of 3 or more seats is Commander")
    assert code(decks=body(decks, 2)["decks"])[1] == "decks: one per seat (3)"
    assert code(human_seats=[3])[1].startswith("human_seats must be")
    assert code(human_seats=[])[1].startswith("human_seats must be")
    assert code(human_seats=[1, 1])[1].startswith("human_seats must be")
    st, err = code(pilots=[None, "bolt", "rules"])
    assert st == 422 and "'bolt' isn't available" in err, "no play network (the CMD kit has none)"
    assert code(pilots=[None, "rules"])[1].startswith("pilots: one per seat")
    assert code(pilots=["rules", "rules", "rules"])[1] == "pilots: seat 0 is a person (null or 'human')"
    assert code(auto_command_zone=[True, False])[1] == "auto_command_zone is 3 booleans, one per seat"
    assert code(manual_mana_seats=[2])[1] == "manual_mana_seats: seat 2 isn't a human seat"
    nocmd = body(decks, 3)
    nocmd["decks"][1] = {"deck": nocmd["decks"][1]["deck"]}
    assert client.post("/v1/game", headers=KEY, json=nocmd).json()["seat"] == 1
    bad = body(decks, 3)
    bad["decks"][2]["deck"] = bad["decks"][2]["deck"][:10]
    r = client.post("/v1/game", headers=KEY, json=bad)
    assert r.status_code == 422 and r.json()["error"] == "invalid_deck" and r.json()["seat"] == 2
    assert client.post("/v1/game", headers=KEY, json={"set": "FDN", "human_seat": 0}).status_code == 422


def test_life_and_command_zone_settings_reach_the_engine(client, decks):
    new(client, decks, 4, starting_life=30, auto_command_zone=[False, True, True, False])
    assert client.made[-1] == {"starting_life": 30, "auto_command_zone": (False, True, True, False)}


def test_bots_act_in_turn_until_a_person_decides(client, decks):
    out = new(client, decks, 4, first=1)  # three bots go first
    gid, s = out["game_id"], out["state"]
    assert s["to_act"] == 0 and s["turn"] == 4
    log = client.get(f"/v1/game/{gid}/log", headers=KEY).json()["events"]
    turns = [e["player"] for e in log if e["kind"] == "TurnBegan"]
    assert turns == [1, 2, 3, 0], "turns go round the table in seat order"
    bot_acts = [e["seat"] for e in log if e["kind"] == "Action"]
    assert bot_acts == [1, 1, 2, 2, 3, 3], "each bot chose a target, then attacked"
    assert [e["label"] for e in log if e["kind"] == "Action"][0].startswith("Attack player")
    for e in log:
        if e["kind"] == "Drew":
            assert ("name" in e) == (e["player"] == 0), "the others' draws are hidden from seat 0"
    # the human's move: choose seat 2, then pass; the three bots then play their turns
    s = act(client, gid, s, next(a["index"] for a in s["legal_actions"] if a["player"] == 2))
    assert s["to_act"] == 0 and s["pending"]["kind"] == "Priority"
    s = act(client, gid, s, 0)
    assert s["view"]["players"][2]["life"] < 40 and s["to_act"] == 0 and s["turn"] == 8
    spect = client.get(f"/v1/game/{gid}?seat=3&spectate=true", headers=KEY).json()
    assert spect["view"]["players"][3]["hand"] is not None and spect["view"]["players"][0]["hand"] is None
    assert spect["legal_actions"] == [] and spect["spectate"]
    assert client.get(f"/v1/game/{gid}?seat=4&spectate=true", headers=KEY).json()["error"] == (
        "spectate needs a seat 0-3"
    )
    bot_move = client.post(f"/v1/game/{gid}/act", headers=KEY, json={"seat": 2, "action_index": 0, "version": 0})
    assert bot_move.status_code == 409, "a bot's seat isn't anyone's to play"


def play_out(client, gid, s, target: int, limit: int = 200):
    """The person at seat s['seat'] attacks `target` (else the first offered) with casts until the game ends
    for them or `limit` moves."""
    for _ in range(limit):
        if s["over"] or not s["legal_actions"]:
            return s
        acts = s["legal_actions"]
        pick = next((a for a in acts if a.get("player") == target), None)
        pick = pick or next((a for a in acts if a["kind"] == "Cast"), acts[0])
        s = act(client, gid, s, pick["index"])
    return s


def test_a_player_leaving_shows_its_placement_and_the_game_ends_with_all_of_them(client, decks):
    out = new(client, decks, 4, human_seats=[0], first=0)
    gid, s = out["game_id"], out["state"]
    for _ in range(40):
        s = play_out(client, gid, s, target=1, limit=1)
        if s["view"]["players"][1]["left"]:
            break
    p1 = s["view"]["players"][1]
    assert p1["left"] and p1["placement"] == 4, "the first player out is 4th"
    assert all(p["placement"] is None for p in s["view"]["players"] if not p["left"])
    assert not s["over"]
    s = play_out(client, gid, s, target=2, limit=400)
    assert s["over"] and s["to_act"] is None and s["legal_actions"] == []
    places = s["result"]["placements"]
    assert sorted(places) == [1, 2, 3, 4] or s["result"]["outcome"] == "eliminated"
    if s["result"]["outcome"] == "win":
        assert places[s["result"]["winner"]] == 1
    else:  # the person went out first: the bots don't play on
        assert s["result"] == {"winner": None, "outcome": "eliminated", "placements": places}
        assert places[0] is not None and s["view"]["players"][0]["left"]
    arch = client.get(f"/v1/game/{gid}/archive", headers=KEY).json()
    assert arch["seats"] == 4 and arch["pilots"] == ["human", "rules", "rules", "rules"]
    assert arch["placements"] == places and len(arch["poison"]) == 4 and len(arch["decks"]) == 4
    assert arch["decks"][3]["name"] == "Deck 3"


def test_a_person_can_win_a_three_seat_game(client, decks, monkeypatch):
    def at_each_other(g, seat, seed, **_):  # bots: the last opponent offered (not seat 0 while others are in)
        return len(g.legal_actions()) - 1 if g.pending() == "ChooseOpponent" else 0

    monkeypatch.setattr(service, "MP_PILOTS", {"rules": at_each_other})
    out = new(client, decks, 3, human_seats=[0], first=0)
    gid, s = out["game_id"], out["state"]
    s = play_out(client, gid, s, target=1, limit=100)
    s = play_out(client, gid, s, target=2, limit=100)
    assert s["over"] and s["result"]["outcome"] == "win" and s["result"]["winner"] == 0
    assert s["result"]["placements"][0] == 1 and sorted(s["result"]["placements"]) == [1, 2, 3]


def test_conceding_alone_at_a_three_seat_table_ends_it(client, decks):
    out = new(client, decks, 3, first=0)
    gid, s = out["game_id"], out["state"]
    end = client.post(f"/v1/game/{gid}/concede", headers=KEY, json={"seat": 0}).json()
    assert end["over"] and end["to_act"] is None and end["legal_actions"] == []
    assert end["result"] == {"winner": None, "outcome": "concede", "conceded": 0, "placements": [3, None, None]}
    again = client.post(f"/v1/game/{gid}/concede", headers=KEY, json={"seat": 0}).json()
    assert again["version"] == end["version"], "conceding twice changes nothing"
    log = client.get(f"/v1/game/{gid}/log", headers=KEY).json()["events"]
    assert log[-1] == {"n": len(log) - 1, "turn": s["turn"], "kind": "Conceded", "player": 0}
    assert client.get(f"/v1/game/{gid}/archive", headers=KEY).json()["result"]["outcome"] == "concede"
    assert client.post(f"/v1/game/{gid}/concede", headers=KEY, json={"seat": 1}).status_code == 422, "a bot seat"


def test_conceding_with_another_person_still_in_leaves_the_game(client, decks):
    out = new(client, decks, 3, human_seats=[0, 2], first=0)
    gid, s = out["game_id"], out["state"]
    assert out["pilots"] == ["human", "rules", "human"]
    s = client.post(f"/v1/game/{gid}/concede", headers=KEY, json={"seat": 0}).json()
    assert not s["over"] and s["view"]["players"][0]["left"] and s["view"]["players"][0]["placement"] == 3
    # seat 0 was active: the turn passed to seat 1 (a bot, one opponent left: no choice) and then seat 2
    other = client.get(f"/v1/game/{gid}?seat=2", headers=KEY).json()
    assert other["to_act"] == 2 and other["legal_actions"] and other["active"] == 2
    assert other["view"]["players"][2]["life"] < 40, "the bot attacked the one player left"
    assert all(a["kind"] != "ChoosePlayer" for a in other["legal_actions"]), "one opponent: nothing to choose"
    assert client.get(f"/v1/game/{gid}?seat=0", headers=KEY).json()["legal_actions"] == []
    s = play_out(client, gid, other, target=1, limit=100)
    assert s["over"] and s["result"]["outcome"] in ("win", "eliminated")


def test_conceding_needs_the_engine_when_others_play_on(client, decks, monkeypatch):
    class NoConcede(FakeGame):
        concede = property(lambda self: (_ for _ in ()).throw(AttributeError("concede")))

    monkeypatch.setattr(service, "seats_game", lambda d, c, seed, first, **kw: NoConcede(len(d), seed, first))
    out = new(client, decks, 3, human_seats=[0, 1], first=0)
    r = client.post(f"/v1/game/{out['game_id']}/concede", headers=KEY, json={"seat": 0})
    assert r.status_code == 409 and "Game.concede" in r.json()["error"] and not r.json()["state"]["over"]


def test_a_bot_thinking_doesnt_hold_its_own_table(client, decks, monkeypatch):
    """Three bots think in turn at a 4-seat table: the game's lock is released while each thinks, so the
    table's views (and /health) answer meanwhile."""
    thinking, go = threading.Event(), threading.Event()

    def slow(g, seat, seed, **_):
        thinking.set()
        go.wait(30)
        return g.baseline()

    out = new(client, decks, 4, first=0)
    gid, s = out["game_id"], out["state"]
    s = act(client, gid, s, 0)  # choose a target
    monkeypatch.setattr(service, "MP_PILOTS", {"rules": slow})
    res = []
    t = threading.Thread(target=lambda: res.append(act(client, gid, s, 0)))
    t.start()
    try:
        assert thinking.wait(30)
        t0 = time.time()
        shown = client.get(f"/v1/game/{gid}?seat=0", headers=KEY)
        ver = client.get(f"/v1/game/{gid}/version", headers=KEY)
        assert shown.status_code == 200 and ver.status_code == 200 and time.time() - t0 < 5
        assert ver.json()["to_act"] == 1 and t.is_alive()
    finally:
        go.set()
        t.join(60)
    assert res and res[0]["to_act"] == 0


def test_a_move_worked_out_on_a_stale_board_is_dropped(client, decks, monkeypatch):
    """If the game moves while a bot thinks (a person concedes), the bot's answer is thrown away and it
    thinks again on the new board."""
    calls = []
    gid_box = []

    def pilot(g, seat, seed, **_):
        calls.append(g.turn)
        if len(calls) == 1:  # the other person concedes while this bot thinks
            r = client.post(f"/v1/game/{gid_box[0]}/concede", headers=KEY, json={"seat": 2})
            assert r.status_code == 200
        return g.baseline()

    out = new(client, decks, 4, human_seats=[0, 2], first=0)
    gid_box.append(out["game_id"])
    s = act(client, out["game_id"], out["state"], 0)
    monkeypatch.setattr(service, "MP_PILOTS", {"rules": pilot})
    s = act(client, out["game_id"], s, 0)
    assert len(calls) >= 2, "it thought again after the concession"
    s = client.get(f"/v1/game/{out['game_id']}?seat=0", headers=KEY).json()
    assert s["view"]["players"][2]["left"]


def test_zero_shot_bolt_seats_play_a_table(client, decks, monkeypatch):
    """With a play network loaded, "bolt" seats play: the network on their turns, the rules player's choice of
    opponent (FakeGame's baseline: the healthiest)."""
    import torch

    from bolt.play_encoding import KINDS

    calls = []

    def net(x):  # always the Cast (20 damage) over a pass
        calls.append(1)
        kinds = x["act_kind"][0]
        return torch.tensor([[1.0 if int(k) == KINDS.index("Cast") else 0.0 for k in kinds]]), torch.zeros(1)

    monkeypatch.setattr(mz, "net_for", lambda kit=None: net)
    out = new(client, decks, 4, pilots=[None, "bolt", "bolt", "rules"], first=1)
    s = out["state"]
    assert s["to_act"] == 0 and calls, "the two Bolt seats played their turns with the network"
    lives = [p["life"] for p in s["view"]["players"]]
    # seat 1 (Bolt) picks the healthiest (seat 0, the lowest seat of the 40s) and casts: 20; seat 2 (Bolt): the
    # healthiest of 0/1/3 is seat 1 (40), cast: 20; seat 3 (rules: pass, 10) at the healthiest, seat 2
    assert lives == [20, 20, 30, 40]
    client.delete(f"/v1/game/{out['game_id']}", headers=KEY)


def test_multi_combat_is_asked_of_the_engine_for_three_or_more_seats(client, decks, monkeypatch):
    monkeypatch.setattr(service, "engine_multi_combat", lambda: True)
    out = new(client, decks, 4, multi_combat=True)
    assert out["multi_combat"] is True and client.made[-1] == {"multi_combat": True}
    client.delete(f"/v1/game/{out['game_id']}", headers=KEY)
    out = new(client, decks, 3)
    assert "multi_combat" not in out and client.made[-1] == {}, "off by default: combat-lite"
    client.delete(f"/v1/game/{out['game_id']}", headers=KEY)
    r = client.post("/v1/game", headers=KEY, json={**body(decks, 2), "human_seat": 0, "multi_combat": True})
    assert r.status_code == 422 and r.json()["error"].startswith("multi_combat is for 3 or more seats")
    monkeypatch.setattr(service, "engine_multi_combat", lambda: False)
    r = client.post("/v1/game", headers=KEY, json=body(decks, 3, multi_combat=True))
    assert r.status_code == 422 and r.json()["error"].startswith("this engine has no multi_combat")
    assert "multi_combat" not in client.get("/v1/health", headers=KEY).json()["features"]
    monkeypatch.setattr(service, "engine_multi_combat", lambda: True)
    assert "multi_combat" in client.get("/v1/health", headers=KEY).json()["features"]


def test_myriad_copy_names_the_player_the_copy_would_attack():
    from bolt.service_view import _pending

    p = _pending("Decide", 1, {"kind": "MyriadCopy", "source": (7, 1), "player": 3})
    assert p["choice"] == "MyriadCopy" and p["target_player"] == 3 and p["player"] == 1
    assert "target_player" not in _pending("Decide", 1, {"kind": "May", "source": (7, 1)})


def test_attack_player_moves_name_the_player():
    obs = {"players": [{}] * 4, "decision": None, "legal_actions": [("AttackPlayer", 12, 2, -1)],
           "legal_cards": [(5, -1, -1)]}  # fmt: skip
    (a,) = actions(obs, 0)
    assert a["kind"] == "AttackPlayer" and a["player"] == 2 and a["objects"] == [12]
    assert a["label"].startswith("Attack player 3 with ")


def test_idle_and_length_budgets_scale_with_seats():
    assert scaled(service.IDLE_SECONDS, 2) == service.IDLE_SECONDS
    assert scaled(service.MAX_TURNS, 2) == service.MAX_TURNS and scaled(service.MAX_MOVES, 2) == service.MAX_MOVES
    assert scaled(service.IDLE_SECONDS, 4) == 2 * service.IDLE_SECONDS
    assert scaled(service.MAX_TURNS, 3) == 300 and scaled(service.MAX_MOVES, 6) == 60_000


def test_a_long_table_times_out_with_placements(client, decks, monkeypatch):
    monkeypatch.setattr(service, "MAX_MOVES", 2)  # 3 seats: scaled to 3 moves
    out = new(client, decks, 3, first=1)
    s = out["state"]
    assert s["over"] and s["result"] == {"winner": None, "outcome": "timeout", "placements": [None, None, None]}


def test_a_two_seat_game_can_be_given_as_decks(client, decks):
    r = client.post("/v1/game", headers=KEY, json={**body(decks, 2), "human_seat": 0, "pilot": "rules"})
    assert r.status_code == 200, r.text
    s = r.json()["state"]
    assert "seats" not in r.json() and "mp_note" not in s and "left" not in s["view"]["players"][0]
    client.delete(f"/v1/game/{r.json()['game_id']}", headers=KEY)


# ---- the view and labels alone --------------------------------------------------------------------


def test_choose_opponent_labels_and_player_moves():
    g = FakeGame(4, first=2)
    labels = [(a["kind"], a["player"], a["label"]) for a in actions(g.observation(2), 2)]
    assert labels == [("ChoosePlayer", 0, "Attack player 1"), ("ChoosePlayer", 1, "Attack player 2"),
                      ("ChoosePlayer", 3, "Attack player 4")]  # fmt: skip
    obs = g.observation(2)
    obs["decision"] = {"kind": "ChooseOpponent", "purpose": "TargetOpponent", "source": (9, 3)}
    acts = actions(obs, 2)
    assert acts[0]["label"].endswith(": choose player 1") and acts[0]["player"] == 0 and "number" not in acts[0]
    obs["decision"] = {"kind": "ChooseOpponent", "purpose": "ChoosePlayer"}
    obs["legal_actions"] = [("ChoosePlayer", 2, -1, -1)]
    obs["legal_cards"] = [[-1, -1, -1]]
    assert actions(obs, 2)[0]["label"] == "Choose yourself"
    obs["legal_actions"] = [("TargetPlayer", 2, -1, -1), ("TargetPlayer", 3, -1, -1)]
    obs["legal_cards"] = [[-1, -1, -1], [-1, -1, -1]]
    assert [a["label"] for a in actions(obs, 2)] == ["Target yourself", "Target player 4"]


def test_the_view_of_a_finished_four_seat_game():
    g = FakeGame(4, first=0)
    for q in (1, 2, 3):
        g.life[q] = 1
    while not g.is_over():
        g.step(g.baseline())
    s = state(g, 0, version=1, game_id="g")
    assert s["over"] and s["result"] == {"winner": 0, "outcome": "win", "placements": [1, 4, 3, 2]}
    assert [p["placement"] for p in s["view"]["players"]] == [1, 4, 3, 2]
    assert [p["left"] for p in s["view"]["players"]] == [False, True, True, True]
    assert s["to_act"] is None and s["legal_actions"] == []


# ---- the real engine (skipped until it has commander_seats) ---------------------------------------

needs_seats = pytest.mark.skipif(
    not hasattr(be.Game, "commander_seats"), reason="the engine has no multiplayer bindings yet (Game.commander_seats)"
)


@needs_seats
@pytest.mark.parametrize("n", [3, 4])
def test_a_real_engine_table_plays(kit, decks, n):
    c = TestClient(create_app(kit, key=KEY["X-Bolt-Key"], max_games=3))
    r = c.post("/v1/game", headers=KEY, json=body(decks, n, pilots=None))
    assert r.status_code == 200, r.text
    gid, s = r.json()["game_id"], r.json()["state"]
    assert len(s["view"]["players"]) == n and s["mp_note"] == MP_NOTE
    assert all("left" in p and "placement" in p for p in s["view"]["players"])
    for _ in range(300):
        if s["over"]:
            break
        assert s["to_act"] == 0 and s["legal_actions"]
        assert all(p["hand"] is None for p in s["view"]["players"][1:])
        pick = next((a for a in s["legal_actions"] if a["kind"] in ("Keep", "PlayLand", "ChoosePlayer")), None)
        s = act(c, gid, s, (pick or s["legal_actions"][0])["index"])
    end = c.post(f"/v1/game/{gid}/concede", headers=KEY, json={"seat": 0}).json()
    assert end["over"] and end["result"]["outcome"] in ("concede", "win", "eliminated", "timeout")
    assert len(end["result"]["placements"]) == n


@needs_seats
def test_a_real_two_seat_commander_seats_game_is_the_1v1_game():
    ids = list(range(1, 100))
    a = be.Game.commander_seats([ids, ids], [[0], [0]], 5, first=0, set="FDN")
    b = be.Game.commander(ids, ids, [0], [0], 5, first=0, set="FDN")
    for _ in range(200):
        if a.is_over():
            break
        assert a.legal_actions() == b.legal_actions() and a.to_act() == b.to_act()
        i = a.baseline()
        a.step(i)
        b.step(i)
    assert a.observation(0) == b.observation(0)


@pytest.mark.skipif(not service.engine_multi_combat(), reason="the engine has no multi_combat yet")
def test_a_real_multi_combat_table_of_a_person_and_three_bolts_plays_to_the_end(kit, decks):
    """4 seats, per-attacker combat: seat 0 a person (a simple script), seats 1-3 the zero-shot Bolt (the kit's
    play network). It plays until the game is over or the person is out; the view names who each attacker
    attacks, and the log's actions carry their seat."""
    assert mz.net_for(kit) is not None
    c = TestClient(create_app(kit, key=KEY["X-Bolt-Key"], max_games=3))
    r = c.post("/v1/game", headers=KEY, json=body(decks, 4, pilots=[None, "bolt", "bolt", "bolt"], multi_combat=True))
    assert r.status_code == 200, r.text
    gid, s = r.json()["game_id"], r.json()["state"]
    assert r.json()["multi_combat"] is True and r.json()["pilots"] == ["human", "bolt", "bolt", "bolt"]
    attacked, attack_moves = [], []
    for _ in range(3000):
        if s["over"]:
            break
        cb = s["view"]["combat"]
        if cb and cb.get("attacked"):
            attacked.append(cb)
        assert s["to_act"] == 0 and s["legal_actions"]
        acts = s["legal_actions"]
        attack_moves += [a for a in acts if a["kind"] == "AttackPlayer"]
        pick = next((a for a in acts if a["kind"] in ("Keep", "PlayLand", "AttackPlayer", "Cast")), acts[0])
        s = act(c, gid, s, pick["index"])
    assert s["over"], "the table played to its end (a winner, or the person out)"
    res = s["result"]
    assert len(res["placements"]) == 4 and res["outcome"] in ("win", "eliminated", "draw", "timeout")
    assert attacked, "someone attacked"
    for cb in attacked:
        assert set(cb["attackers"]) >= {x for x, _p in cb["attacked"]} and all(0 <= p < 4 for _x, p in cb["attacked"])
    assert all(a["player"] in (1, 2, 3) for a in attack_moves)
    log = c.get(f"/v1/game/{gid}/log?seat=0", headers=KEY).json()
    seats = {e["seat"] for e in log["events"] if e["kind"] == "Action"}
    assert {1, 2, 3} <= seats, "the bots' actions are logged with their seats"


# ---- secret choices (lane MD): hidden from the other seats until revealed together ------------------


def _cmd_names():
    try:
        return be.card_names("CMD")
    except TypeError:
        return None


@needs_seats
@pytest.mark.skipif(_cmd_names() is None, reason="this engine has no card sets")
@pytest.mark.parametrize(("card", "n", "words"), [("Prisoner's Dilemma", 4, ("choose silence", "choose snitch")),
                                                  ("Mob Verdict", 3, ("choose player", "choose yourself"))])  # fmt: skip
def test_a_secret_vote_stays_secret_until_revealed(kit, decks, monkeypatch, card, n, words):
    """A real CMD engine table of `n` people whose decks are `card`: while the vote is open every seat's view has
    `view.vote` (who voted, who waits, never what); another seat's vote is "Votes/Chooses secretly" in /log and
    nowhere in /frames; after the last vote the log has one SecretChoiceRevealed per voter, with the choice."""
    import json

    import bolt.service_view as sv

    names = _cmd_names()
    ix = names.index
    made = []

    def real(_decks, _cmds, seed, first, **kw):
        deck = [ix("Mountain")] * 30 + [ix("Plains")] * 30 + [ix(card)] * 39
        g = be.Game.commander_seats([deck] * len(_decks), [[ix("Kaalia of the Vast")]] * len(_decks), seed,
                                    first=first, set="CMD")  # fmt: skip
        made.append(g)
        return g

    monkeypatch.setattr(service, "seats_game", real)
    monkeypatch.setattr(service, "SET", "CMD")  # the log's card names
    monkeypatch.setattr(sv, "_NAMES", names)
    c = TestClient(create_app(kit, key=KEY["X-Bolt-Key"], max_games=3))
    r = c.post("/v1/game", headers=KEY, json=body(decks, n, human_seats=list(range(n)), pilots=None))
    assert r.status_code == 200, r.text
    gid, g = r.json()["game_id"], made[0]

    def get(path):
        return c.get(f"/v1/game/{gid}{path}", headers=KEY).json()

    def other_entries(log, q):
        return [e for e in log["events"] if e["kind"] == "Action" and e["seat"] != q]

    checked, revealed = False, None
    for _ in range(20_000):
        v = g.observation(0).get("vote")
        if v and v["voted"] and len(v["waiting"]) == 1:  # the last voter is to vote: every earlier vote is cast
            waiting, voted = v["waiting"], v["voted"]
            for q in range(n):
                s = get(f"?seat={q}")
                assert s["view"]["vote"] == {"card": card, "kind": "secret", "voted": voted, "waiting": waiting}
                log = get(f"/log?seat={q}")
                assert not [e for e in log["events"] if e["kind"] == "SecretChoiceRevealed"]
                secret = [e for e in other_entries(log, q) if e["label"] in ("Votes secretly", "Chooses secretly")]
                assert len(secret) == len([p for p in voted if p != q]), "each other voter's vote, masked"
                assert all("player" not in e and e["objects"] == [] for e in secret)
                assert all(e["move"] == "Secret" for e in secret), "the raw answer is masked too"
                text = json.dumps(other_entries(log, q)).lower()
                assert not any(w in text for w in words), f"seat {q} sees no earlier vote in /log"
                frames = json.dumps(get(f"/frames?seat={q}&since=0")).lower()
                assert not any(w in frames for w in words) and "secretchoicerevealed" not in frames
                if q in voted:  # your own vote stays yours
                    own = [e for e in log["events"] if e["kind"] == "Action" and e["seat"] == q]
                    assert own[-1]["label"] not in ("Votes secretly", "Chooses secretly")
            checked = True
        if checked and not v:
            revealed = voted + waiting
            break
        who = g.to_act()
        s = get(f"?seat={who}")
        assert not s["over"], "the game ended before a vote"
        s = act(c, gid, s, g.baseline())
    assert checked and revealed, "a vote was cast and revealed"
    for q in range(n):
        log = get(f"/log?seat={q}")
        shown = [e for e in log["events"] if e["kind"] == "SecretChoiceRevealed"]
        assert [e["player"] for e in shown][-len(revealed) :] == revealed, "every vote, in voting order"
        assert all(e["name"] == card and ("choice" in e or "chosen_player" in e) for e in shown)
        assert "vote" not in get(f"?seat={q}")["view"]


def test_net_seats_are_offered_only_while_the_multiplayer_network_loads(client, decks, monkeypatch):
    """ "net" (the native multiplayer network, BOLT_MP_PLAY_NET): listed in /v1/health's mp_pilots and accepted
    only while its checkpoint loads; it then plays its seats' turns."""
    import torch

    from bolt.play_encoding import KINDS

    monkeypatch.setattr(mz, "play_net", lambda: None)
    assert "net" not in client.get("/v1/health", headers=KEY).json()["mp_pilots"]
    r = client.post("/v1/game", headers=KEY, json=body(decks, 3, pilots=[None, "net", "rules"]))
    assert r.status_code == 422 and "'net' isn't available" in r.json()["error"]
    assert "net" not in r.json()["available"]

    calls = []

    def net(x):  # always the Cast over a pass
        calls.append(1)
        kinds = x["act_kind"][0]
        return torch.tensor([[1.0 if int(k) == KINDS.index("Cast") else 0.0 for k in kinds]]), torch.zeros(1)

    monkeypatch.setattr(mz, "play_net", lambda: net)
    assert "net" in client.get("/v1/health", headers=KEY).json()["mp_pilots"]
    out = new(client, decks, 4, pilots=[None, "net", "net", "net"], first=1)
    assert out["pilots"] == ["human", "net", "net", "net"] and calls, "the net seats played their turns"
    client.delete(f"/v1/game/{out['game_id']}", headers=KEY)
