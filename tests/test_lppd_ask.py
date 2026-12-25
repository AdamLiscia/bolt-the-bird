"""Lane PD: a Bolt network seat answers Cultural Exchange's choice end to end
(`Decision::ExchangeCreaturesPick`): encode the observation, run the play net, and step a legal
action, until the exchange is done. Also the service's bot path. Skipped without an engine that
has the card or without the checkpoint."""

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
if "Cultural Exchange" not in IDX:
    pytest.skip("this engine predates lane PD's cards", allow_module_level=True)
CK = Path.home() / "bolt-handoff" / "merger" / "mp" / "cmd_play_1_iter_3918.pt"
if not CK.exists():
    pytest.skip("no play checkpoint", allow_module_level=True)

from bolt.play_encoding import KINDS, PENDING, collate, encode  # noqa: E402
from bolt.play_net import load_checkpoint  # noqa: E402

NET = load_checkpoint(CK, "CMD").eval()
KIND = "ExchangeCreaturesPick"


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


def decision(o):
    return o.get("decision") or {}


def exchange_game(seed=7):
    deck0 = [IDX["Island"]] * 45 + [IDX["Forest"]] * 20 + [IDX["Grizzly Bears"]] * 14 + [IDX["Cultural Exchange"]] * 20
    deck1 = [IDX["Forest"]] * 60 + [IDX["Grizzly Bears"]] * 39
    ragavan = IDX["Ragavan, Nimble Pilferer"]
    return be.Game.commander(deck0, deck1, [ragavan], [ragavan], seed, first=0, set="CMD")


try:
    exchange_game()
except ValueError:
    pytest.skip("this engine doesn't support lane PD's cards yet", allow_module_level=True)


def asked(o, w):
    return decision(o).get("kind") == KIND


def test_net_answers_cultural_exchange_until_done():
    g = exchange_game()
    who = reach(g, asked)
    moves = []
    while asked(g.observation(g.to_act()), g.to_act()) and len(moves) < 40:
        assert g.to_act() == who, "the caster makes every choice"
        moves.append(net_step(g, who))
    assert moves and all(m[0] in ("Pick", "No") for m in moves)
    assert not asked(g.observation(g.to_act()), g.to_act())


def test_service_bot_path_answers_the_exchange():
    from bolt.service import bot_move

    g = exchange_game()
    reach(g, asked)
    rec = {"game": g, "pilot": "net", "seed": 1, "moves": 0}
    i = bot_move(rec, SimpleNamespace(net=NET), threading.Lock())
    assert 0 <= i < len(g.legal_actions())
    g.step(i)


def test_play_encoding_lists_have_no_lane_pd_names():
    # The encoding is frozen: new decisions reach the net as the generic Decide pending.
    assert KIND not in KINDS and KIND not in PENDING
    assert "Decide" in PENDING
