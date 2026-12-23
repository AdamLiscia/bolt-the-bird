"""NOBODY HAS RUN THIS FILE YET (written 12-23 by lane bugs, for f3 to run). Needs the engine built from this branch.

Cards exiled face down (CR 406.3) and the legal moves, seat by seat: observation(), events(), encode()."""

import pytest

be = pytest.importorskip("bolt_engine")

from bolt.play_encoding import encode  # noqa: E402

NAMES = be.card_names("CMD")


def exiled_by_broodlord(n: int, seed: int = 1):
    """An `n`-seat game just after seat 0's Hoarding Broodlord exiled a card face down."""
    swamp, lord, kaalia = (NAMES.index(x) for x in ("Swamp", "Hoarding Broodlord", "Kaalia of the Vast"))
    mine, theirs = [swamp] * 60 + [lord] * 39, [swamp] * 99
    decks = [mine] + [theirs] * (n - 1)
    g = be.Game.commander_seats(decks, [[kaalia]] * n, seed, set="CMD")
    for _ in range(50_000):
        assert not g.is_over(), "no card was exiled"
        found = g.observation(0)["exile"]
        if found:
            return g, found[0]
        g.step(g.baseline())
    raise AssertionError("no card was exiled")


@pytest.mark.parametrize("n", [2, 4])
def test_only_the_player_who_may_look_sees_a_card_exiled_face_down(n):
    g, (card_id, card) = exiled_by_broodlord(n)
    assert card >= 0, "its controller found it"
    for q in range(1, n):
        assert g.observation(q)["exile"] == [(card_id, -2)]
        assert encode(g.observation(q), q, "CMD")["card"].count(-1) == 1
    assert g.observation(None)["exile"] == [(card_id, -2)]
    moved = [e for e in g.events() if e["kind"] == "Moved" and e["id"] == card_id and e["to"] == "Exile"]
    assert [e["card"] for e in moved] == [-2], "the log has no seat: it names the card for nobody"


@pytest.mark.parametrize("n", [2, 4])
def test_only_the_seat_that_decides_gets_the_legal_moves(n):
    g, _ = exiled_by_broodlord(n)
    for _ in range(200):
        if g.is_over():
            break
        who = g.to_act()
        for q in [*range(n), None]:
            o = g.observation(q)
            assert len(o["legal_actions"]) == len(o["legal_cards"])
            assert o["legal_actions"] == (g.legal_actions() if q in (who, g.chooser()) else [])
        g.step(g.baseline())
