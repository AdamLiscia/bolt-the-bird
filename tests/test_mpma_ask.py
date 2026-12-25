"""Lane MA (multiplayer): a Bolt network seat answers Notion Thief's choice end to end
(`Decision::MaNotionThief`: Thieves under two different opponents, the drawing player picks whose
replacement applies): encode the observation, run the play net, and step a legal action. Also the
service's bot path. A 4-seat game; skipped without an engine that has the decision or without the
checkpoint."""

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
if not hasattr(be.Game, "commander_seats"):
    pytest.skip("this engine has no multiplayer seats", allow_module_level=True)
CK = Path.home() / "bolt-handoff" / "merger" / "mp" / "cmd_play_1_iter_3918.pt"
if not CK.exists():
    pytest.skip("no play checkpoint", allow_module_level=True)

from bolt.play_encoding import KINDS, PENDING, collate, encode  # noqa: E402
from bolt.play_net import load_checkpoint  # noqa: E402

NET = load_checkpoint(CK, "CMD").eval()
KIND = "MaNotionThief"


def decision(o):
    return o.get("decision") or {}


def thief_game(seed=7):
    drawer = [IDX["Island"]] * 50 + [IDX["Divination"]] * 49
    thieves = [IDX["Island"]] * 40 + [IDX["Swamp"]] * 20 + [IDX["Notion Thief"]] * 39
    plain = [IDX["Island"]] * 99
    ragavan = IDX["Ragavan, Nimble Pilferer"]
    return be.Game.commander_seats([drawer, thieves, thieves, plain], [[ragavan]] * 4, seed, first=0, set="CMD")


def reach(g, steps=8000):
    """Baseline moves until the decision; skips if the installed engine never asks it."""
    for _ in range(steps):
        if g.is_over():
            break
        who = g.to_act()
        if decision(g.observation(who)).get("kind") == KIND:
            return who
        g.step(g.baseline())
    pytest.skip("Notion Thief's choice never came up (an engine before lane MA?)")


def test_net_answers_notion_thief_choice():
    g = thief_game()
    who = reach(g)
    d = decision(g.observation(who))
    assert d["player"] == who
    legal = g.legal_actions()
    assert legal and all(a[0] == "ChoosePlayer" and a[1] != who for a in legal)
    with torch.no_grad():
        logits, value = NET(collate([encode(g.observation(who), who)]))
    i = int(logits[0].argmax())
    assert 0 <= i < len(legal) and torch.isfinite(logits[0][i]) and torch.isfinite(value).all()
    g.step(i)


def test_service_bot_path_answers_notion_thief_choice():
    from bolt.service import bot_move

    g = thief_game()
    reach(g)
    rec = {"game": g, "pilot": "net", "seed": 1, "moves": 0}
    i = bot_move(rec, SimpleNamespace(net=NET), threading.Lock())
    assert 0 <= i < len(g.legal_actions())
    g.step(i)


def test_play_encoding_lists_have_no_lane_ma_names():
    # The encoding is frozen: new decisions reach the net as the generic Decide pending.
    assert KIND not in KINDS and KIND not in PENDING
    assert "Decide" in PENDING
