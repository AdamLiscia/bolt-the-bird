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
    assert s["legal_actions"] == sv.actions(own, d, viewer=k)
    assert not any(" your " in f" {a['label']} " or a["label"].startswith("Your") for a in s["legal_actions"])
    assert s["pending"]["player"] == d
    # The controlled seat neither answers nor sees the controller's hand.
    mine = sv.state(g, d, version=1, game_id="t")
    assert mine["legal_actions"] == [] and mine["to_act"] == k and "controlling" not in mine["view"]
    assert mine["view"]["players"][k]["hand"] is None
    assert mine["view"]["controlled_by"] == {"seat": k, "until": "end of turn"}
    # A spectator watching the controller's seat (Bolt TV) never sees the controlled human's hand.
    watch = sv.state(g, k, version=1, game_id="t", spectate=True)
    assert "controlling" not in watch["view"] and watch["view"]["players"][d]["hand"] is None
    watched = sv.state(g, d, version=1, game_id="t", spectate=True)  # the controlled seat, watched
    assert watched["view"]["controlled_by"] == {"seat": k, "until": "end of turn"}
    assert watched["view"]["players"][k]["hand"] is None
    finish_turn(g, lambda g: g.baseline())
    after = sv.state(g, k, version=2, game_id="t")
    assert "controlling" not in after["view"] and after["view"]["players"][d]["hand"] is None
    # At two seats the next turn is k's, controlled by d; d's turn is over and no longer controlled.
    assert after["view"]["controlled_by"] == {"seat": d, "until": "end of turn"}
    assert "controlled_by" not in sv.state(g, d, version=2, game_id="t")["view"]


def test_labels_are_written_for_the_controller_while_it_answers():
    """Seat 1's moves, answered by seat 0 (CR 722.2): players named from seat 0's side, "your" is theirs."""
    v = sv._viewer_side
    assert v("Target yourself", "TargetPlayer", 1, 1, 0) == "Target player 2"
    assert v("Target opponent", "TargetPlayer", 0, 1, 0) == "Target yourself"
    assert v("Choose yourself", "ChoosePlayer", 1, 1, 0) == "Choose player 2"
    assert v("Choose player 1", "ChoosePlayer", 0, 1, 0) == "Choose yourself"
    assert v("Choose player 3", "ChoosePlayer", 2, 1, 0) == "Choose player 3"
    assert v("Return Bear to your hand", "Pick", -1, 1, 0) == "Return Bear to their hand"
    assert v("Change the target of Shock to your opponent", "TargetPlayer", 0, 1, 0) == (
        "Change the target of Shock to yourself"
    )


def test_bolt_controlling_a_human_turn_plays_the_minimal_line(monkeypatch):
    """Bolt as the controller (ae's option c): `bot_move` never asks the network; it plays the rules
    player's minimal line for the controlled seat (pass, no attacks or blocks, decline), legal moves only.
    Known simplification: revisit a learned adversarial policy if Bolt trains on Chaos."""
    import bolt.play_encoding as pe
    from bolt.service import bot_move

    real = ("Cast", "Activate", "PlayLand", "Attack", "DeclareAttacker")
    kit = SimpleNamespace(net=None)  # it must not be called
    encoded = []
    monkeypatch.setattr(pe, "encode", lambda *a, **kw: encoded.append(a))
    lock, tested = threading.Lock(), 0
    for seed in range(5, 15):  # games where the controlled seat had something it could have played
        g, human, bolt = controlled_game(seed)
        rec = {"game": g, "pilot": "network", "seed": 3, "moves": 0, "humans": {human}}
        turn, kinds, offered = g.turn, [], False
        while g.turn == turn and not g.is_over():
            if g.to_act() == human:
                assert g.chooser() == bolt
                legal = g.legal_actions()
                offered |= any(a[0].startswith(real) for a in legal)
                i = bot_move(rec, kit, lock)
                assert 0 <= i < len(legal)
                kinds.append(legal[i][0])
            else:
                i = g.baseline()
            g.step(i)
            rec["moves"] += 1
        assert not encoded
        played = [k for k in kinds if k.startswith(real)]
        assert played == [], played
        tested += offered
    assert tested >= 2, "no controlled turn with a spell, land or attack on offer"
