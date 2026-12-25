"""Lane PD, round 6: a Bolt network seat answers Verdant Mastery's placing (`Decision::LpPdVerdantPlace`)
and Scuttlemutt's colors (`Decision::LpPdColorsOfChoice`) end to end: encode the observation, run the play
net, and step a legal action, until the decision is done. Also the service's bot path. Skipped without an
engine that has the cards or without the checkpoint."""

import threading
from pathlib import Path
from types import SimpleNamespace

import pytest

be = pytest.importorskip("bolt_engine")
torch = pytest.importorskip("torch")
try:
    NAMES = be.card_names("CMD")
except TypeError:
    pytest.skip("this engine has no card sets", allow_module_level=True)
IDX = {n: i for i, n in reversed(list(enumerate(NAMES)))}  # first index wins: a grown token can share a card's name
if "Verdant Mastery" not in IDX or "Scuttlemutt" not in IDX:
    pytest.skip("this engine predates lane PD's round 6", allow_module_level=True)
CK = Path.home() / "bolt-handoff" / "merger" / "mp" / "cmd_play_1_iter_3918.pt"
if not CK.exists():
    pytest.skip("no play checkpoint", allow_module_level=True)

from bolt.play_encoding import KINDS, PENDING, collate, encode  # noqa: E402
from bolt.play_net import load_checkpoint  # noqa: E402

NET = load_checkpoint(CK, "CMD").eval()
VERDANT = "LpPdVerdantPlace"
COLORS = "LpPdColorsOfChoice"


def decision(o):
    return o.get("decision") or {}


def asked(kind):
    return lambda o, w: decision(o).get("kind") == kind


def reach(g, until, steps=6000):
    """Baseline moves until `until(observation, seat)`; returns the seat to act."""
    for _ in range(steps):
        assert not g.is_over()
        who = g.to_act()
        if until(g.observation(who), who):
            return who
        g.step(g.baseline())
    pytest.fail("never reached the decision")


def net_step(g, who):
    legal = g.legal_actions()
    with torch.no_grad():
        logits, value = NET(collate([encode(g.observation(who), who)]))
    i = int(logits[0].argmax())
    assert 0 <= i < len(legal) and torch.isfinite(logits[0][i]) and torch.isfinite(value).all()
    g.step(i)
    return legal[i]


def game(deck0, seed=7):
    deck1 = [IDX["Forest"]] * 60 + [IDX["Grizzly Bears"]] * 39
    ragavan = IDX["Ragavan, Nimble Pilferer"]
    return be.Game.commander(deck0, deck1, [ragavan], [ragavan], seed, first=0, set="CMD")


def verdant_game():
    return game([IDX["Forest"]] * 60 + [IDX["Verdant Mastery"]] * 39)


def scuttle_game():
    return game([IDX["Forest"]] * 60 + [IDX["Scuttlemutt"]] * 39)


try:
    verdant_game()
except ValueError:
    pytest.skip("this engine doesn't support lane PD's round 6 yet", allow_module_level=True)


def answer_all(g, kind, who):
    moves = []
    while asked(kind)(g.observation(g.to_act()), g.to_act()) and len(moves) < 40:
        assert g.to_act() == who, "the caster makes every choice"
        moves.append(net_step(g, who))
    assert not asked(kind)(g.observation(g.to_act()), g.to_act())
    return moves


def test_net_places_verdant_masterys_lands():
    g = verdant_game()
    who = reach(g, asked(VERDANT))
    moves = answer_all(g, VERDANT, who)
    assert moves and all(m[0] in ("Pick", "ChoosePlayer") for m in moves)


def scuttle_activation(o, who):
    """Scuttlemutt's color ability (its activated ability 0; the mana ability is separate) is legal."""
    for (k, _a, b, _c), cards in zip(o["legal_actions"], o["legal_cards"], strict=True):
        if k == "Activate" and cards[0] == IDX["Scuttlemutt"] and b == 0:
            return True
    return False


def test_net_chooses_scuttlemutts_colors():
    g = scuttle_game()
    who = reach(g, scuttle_activation)
    o = g.observation(who)
    i = next(
        i
        for i, ((k, _a, b, _c), cards) in enumerate(zip(o["legal_actions"], o["legal_cards"], strict=True))
        if k == "Activate" and cards[0] == IDX["Scuttlemutt"] and b == 0
    )
    g.step(i)
    who = reach(g, asked(COLORS), steps=200)
    moves = answer_all(g, COLORS, who)
    assert len(moves) == 5 and all(m[0] in ("Yes", "No") for m in moves)


def test_service_bot_path_answers_verdant_mastery():
    from bolt.service import bot_move

    g = verdant_game()
    reach(g, asked(VERDANT))
    rec = {"game": g, "pilot": "net", "seed": 1, "moves": 0}
    i = bot_move(rec, SimpleNamespace(net=NET), threading.Lock())
    assert 0 <= i < len(g.legal_actions())
    g.step(i)


def test_play_encoding_lists_have_no_round_6_names():
    # The encoding is frozen: new decisions reach the net as the generic Decide pending.
    for kind in (VERDANT, COLORS):
        assert kind not in KINDS and kind not in PENDING
    assert "Decide" in PENDING
