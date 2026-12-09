"""Multiplayer bindings (phase 1b): Game.commander_seats, n_players, placements, concede, poison and the
observation for 3 to 6 seats. A two-seat game from commander_seats is exactly Game.commander's game, and a
two-player observation has no new keys. Skipped on an engine without the CMD set."""

from pathlib import Path

import pytest

be = pytest.importorskip("bolt_engine")
try:
    be.card_names("CMD")
except TypeError:
    pytest.skip("this engine has no card sets", allow_module_level=True)
if not hasattr(be.Game, "commander_seats"):
    pytest.skip("this engine has no multiplayer bindings", allow_module_level=True)

from bolt.cmd_decks import read  # noqa: E402

DECKS = Path(__file__).resolve().parents[1] / "handoff" / "cmd" / "playable_decks.txt"


def decks(n):
    if not DECKS.exists():
        pytest.skip("no Commander deck file")
    d = read(DECKS)
    return [d[(5 * i + 1) % len(d)] for i in range(n)]


def seats(n, seed=11, first=0, **kw):
    d = decks(n)
    return be.Game.commander_seats([x[1] for x in d], [x[0] for x in d], seed, first=first, **kw)


def test_two_seats_are_exactly_the_commander_game():
    (ca, da), (cb, db) = decks(2)
    old = be.Game.commander(da, db, ca, cb, 5, first=1)
    new = be.Game.commander_seats([da, db], [ca, cb], 5, first=1)
    for _ in range(400):
        if old.is_over():
            break
        who = old.to_act()
        assert new.to_act() == who
        assert new.observation(who) == old.observation(who)
        i = old.baseline()
        assert new.baseline() == i
        old.step(i)
        new.step(i)
    assert new.result() == old.result() and new.n_players == 2


def test_a_two_player_observation_has_no_seat_keys():
    g = seats(2)
    o = g.observation(0)
    assert all("left" not in p and "placement" not in p and "poison" not in p for p in o["players"])
    assert "initiative" not in o


def test_four_seats_observation_lists_every_player():
    g = seats(4, first=2)
    assert g.n_players == 4 and g.to_act() == 2
    for p in range(4):
        o = g.observation(p)
        assert len(o["players"]) == 4
        assert all(x["left"] is False and x["placement"] is None and x["poison"] == 0 for x in o["players"])
        assert o["initiative"] is None
        assert [x["hand"] is not None for x in o["players"]] == [q == p for q in range(4)]
        assert g.poison(p) == 0
    assert g.placements() == [None] * 4
    with pytest.raises(ValueError):
        g.observation(4)
    with pytest.raises(ValueError):
        g.poison(4)


def test_conceding_leaves_the_game_and_the_last_player_wins():
    g = seats(4)
    assert g.concede(2) is False
    assert g.placements() == [None, None, 4, None]
    o = g.observation(2)  # a player who left can still look
    assert o["players"][2]["left"] is True and o["players"][2]["placement"] == 4
    assert g.concede(2) is False  # again: nothing changes
    g.concede(0)
    assert g.placements() == [3, None, 4, None] and not g.is_over()
    assert g.concede(3) is True
    assert g.result() == "p1" and g.placements() == [3, 1, 4, 2]
    assert [e["player"] for e in g.events() if e["kind"] == "Lost"] == [2, 0, 3]


def test_a_two_player_concession_ends_the_game():
    g = seats(2)
    assert g.concede(0) is True
    assert g.result() == "p1" and g.placements() == [2, 1]


def test_seat_checks():
    d = decks(3)
    with pytest.raises(ValueError):
        be.Game.commander_seats([x[1] for x in d], [x[0] for x in d][:2], 1)
    with pytest.raises(ValueError):
        be.Game.commander_seats([x[1] for x in d], [x[0] for x in d], 1, first=3)
    with pytest.raises(ValueError):
        be.Game.commander_seats([x[1] for x in d], [x[0] for x in d], 1, auto_command_zone=[True])
    g = be.Game.commander_seats(
        [x[1] for x in d], [x[0] for x in d], 1, starting_life=30, auto_command_zone=[True, False, True]
    )
    assert [p["life"] for p in g.observation(0)["players"]] == [30, 30, 30]


def _to_combat(g, limit=20000):
    for _ in range(limit):
        o = g.observation(g.to_act())
        if o["combat"] and o["combat"]["attackers"]:
            return o
        g.step(g.baseline())
    pytest.fail("no attack in the game")


def test_four_seat_combat_names_the_defending_players():
    for multi in (False, True):
        g = seats(4, multi_combat=multi)
        assert g.multi_combat is multi
        c = _to_combat(g)["combat"]
        active = g.observation(0)["active"]
        assert c["defender"] != active and 0 <= c["defender"] < 4
        if multi:
            assert {a for a, _ in c["attacked"]} == set(c["attackers"])
            assert all(q != active for _, q in c["attacked"])
        else:
            assert c["attacked"] == []


def test_two_seat_combat_has_no_seat_keys():
    c = _to_combat(seats(2))["combat"]
    assert "defender" not in c and "attacked" not in c
