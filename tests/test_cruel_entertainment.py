"""Cruel Entertainment (CR 722, controlling another player's turn) through the bindings, the service view and
the bot pilot. The engine keeps each choice on the seat it belongs to (`to_act()`, whose observation it's
decided from); `chooser()` is who answers it: the controller, during the controlled player's turn (CR 722.2).
Skipped on an engine without the CMD set or without `chooser()`."""

import threading
from types import SimpleNamespace

import pytest

be = pytest.importorskip("bolt_engine")
try:
    be.card_names("CMD")
except TypeError:
    pytest.skip("this engine has no card sets", allow_module_level=True)
if not hasattr(be.Game, "chooser"):
    pytest.skip("this engine has no chooser()", allow_module_level=True)

import bolt.service_view as sv  # noqa: E402

NAMES = be.card_names("CMD")


def controlled_game(seed=5):
    """Two seats, Swamps and Cruel Entertainments, played by the rules player until one controls the
    other's turn. Returns (game, controlled seat, controller)."""
    ce, swamp, kaalia = (NAMES.index(n) for n in ("Cruel Entertainment", "Swamp", "Kaalia of the Vast"))
    deck = [swamp] * 60 + [ce] * 39
    g = be.Game.commander(deck, deck, [kaalia], [kaalia], seed, first=0, set="CMD")
    for _ in range(20_000):
        assert not g.is_over(), "nobody cast Cruel Entertainment"
        for q in range(2):
            k = g.controlled_by(q)
            if k is not None:
                return g, q, k
        g.step(g.baseline())
    raise AssertionError("no controlled turn")


def finish_turn(g, step):
    """Plays the rest of the turn under way with `step(g)` choosing; returns every (to_act, chooser) seen."""
    seen, turn = [], g.turn
    while g.turn == turn and not g.is_over():
        seen.append((g.to_act(), g.chooser()))
        g.step(step(g))
    return seen


@pytest.fixture
def cmd_names(monkeypatch):
    monkeypatch.setattr(sv, "_NAMES", NAMES)


def test_every_choice_of_the_controlled_seat_goes_to_the_controller():
    g, d, k = controlled_game()
    assert d != k and g.observation(d)["active"] == d
    seen = finish_turn(g, lambda g: g.baseline())
    assert any(t == d for t, _ in seen)
    for t, c in seen:
        assert c == (k if t == d else t)  # the controller's own choices stay its own
    assert g.controlled_by(d) is None, "only for that turn"
    assert g.to_act() == g.chooser() or g.controlled_by(g.to_act()) is not None


def test_the_controller_sees_that_hand_and_those_moves_that_turn_only(cmd_names):
    g, d, k = controlled_game()
    while g.to_act() != d:
        g.step(g.baseline())
    s = sv.state(g, k, version=1, game_id="t")
    assert s["to_act"] == k
    assert s["view"]["controlling"] == {"seat": d, "until": "end of turn", "acting": True}
    own = g.observation(d)
    assert [c["id"] for c in s["view"]["players"][d]["hand"]] == [x[0] for x in own["players"][d]["hand"]]
    assert s["legal_actions"] == sv.actions(own, d)
    assert s["pending"]["player"] == d
    # The controlled seat neither answers nor sees the controller's hand.
    mine = sv.state(g, d, version=1, game_id="t")
    assert mine["legal_actions"] == [] and mine["to_act"] == k and "controlling" not in mine["view"]
    assert mine["view"]["players"][k]["hand"] is None
    # A spectator watching the controller's seat (Bolt TV) never sees the controlled human's hand.
    watch = sv.state(g, k, version=1, game_id="t", spectate=True)
    assert "controlling" not in watch["view"] and watch["view"]["players"][d]["hand"] is None
    finish_turn(g, lambda g: g.baseline())
    after = sv.state(g, k, version=2, game_id="t")
    assert "controlling" not in after["view"] and after["view"]["players"][d]["hand"] is None


def test_bolt_controlling_a_human_turn_picks_legal_moves_as_that_seat(monkeypatch):
    """The net-proof: Bolt (the controller) answers through `bot_move` from the controlled seat's own
    observation, encoded as that seat; nothing in the encoder or the network changes."""
    from pathlib import Path

    import bolt.play_encoding as pe
    from bolt.play_net import load_checkpoint
    from bolt.service import bot_move

    ckpt = Path(__file__).resolve().parents[1] / "checkpoints" / "play" / "cmd_play_1" / "iter_1500.pt"
    if not ckpt.exists():
        pytest.skip("no Commander play checkpoint")
    monkeypatch.setenv("BOLT_PLAY_SET", "CMD")
    g, human, bolt = controlled_game()
    kit = SimpleNamespace(net=load_checkpoint(str(ckpt), set_name="CMD"))
    rec = {"game": g, "pilot": "network", "seed": 3, "moves": 0, "humans": {human}}
    encoded_as = []
    real = pe.encode
    monkeypatch.setattr(pe, "encode", lambda obs, me, *a, **kw: (encoded_as.append(me), real(obs, me, *a, **kw))[1])
    lock, turn, picked = threading.Lock(), g.turn, 0
    while g.turn == turn and not g.is_over():
        assert g.chooser() == bolt or g.to_act() != human
        if g.to_act() == human and len(g.legal_actions()) > 1 and g.pending() != "ChooseTarget":
            i = bot_move(rec, kit, lock)
            assert 0 <= i < len(g.legal_actions())
            picked += 1
        else:
            i = g.baseline()
        g.step(i)
        rec["moves"] += 1
    assert picked > 0 and set(encoded_as) == {human}
