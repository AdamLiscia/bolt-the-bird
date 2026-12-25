"""Lane PA: a Bolt network seat answers Portal Mage's `Decision::LpPaReselectAttack` end to end, in a
2-seat game where the attacker may stay on the player or switch to their planeswalker: encode the
observation, run the play net, and step a legal action. Also the service's bot path. Skipped without
an engine that has the card or without the checkpoint."""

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
if not be.supported_mask("CMD")[IDX["Portal Mage"]]:
    pytest.skip("this engine predates Portal Mage", allow_module_level=True)
CK = Path.home() / "bolt-handoff" / "merger" / "mp" / "cmd_play_1_iter_3918.pt"
if not CK.exists():
    pytest.skip("no play checkpoint", allow_module_level=True)

from bolt.play_encoding import KINDS, PENDING, collate, encode  # noqa: E402
from bolt.play_net import load_checkpoint  # noqa: E402

NET = load_checkpoint(CK, "CMD").eval()
NARSET = "Narset, Parter of Veils"


def game(seed=2):
    deck0 = [IDX["Plains"]] * 60 + [IDX["Serra Angel"]] * 39
    deck1 = [IDX["Island"]] * 55 + [IDX["Portal Mage"]] * 30 + [IDX[NARSET]] * 14
    odric, azami = IDX["Odric, Master Tactician"], IDX["Azami, Lady of Scrolls"]
    return be.Game.commander(deck0, deck1, [odric], [azami], seed, first=0, set="CMD")


def decision(o):
    return o.get("decision") or {}


def card_in_hand(o, oid):
    for p in o["players"]:
        for c in p.get("hand") or []:
            if c[0] == oid:
                return NAMES[c[1]]
    return None


def scripted(g):
    """Baseline, except seat 1 keeps its Portal Mages for seat 0's declare attackers step (once its
    Narset is out), and flashes one in there."""
    who = g.to_act()
    o, legal = g.observation(who), g.legal_actions()
    mages = [i for i, a in enumerate(legal) if a[0] == "Cast" and card_in_hand(o, a[1]) == "Portal Mage"]
    if who != 1 or not mages:
        return g.baseline()
    narset = any(NAMES[c["card"]] == NARSET and c["controller"] == 1 for c in o["battlefield"])
    if (
        o["step"] == "DeclareAttackers"
        and o["pending"][0] == "Priority"
        and o.get("combat")
        and o["active"] == 0
        and narset
    ):
        return mages[0]
    b = g.baseline()
    return legal.index(("PassPriority", -1, -1, -1)) if b in mages else b


def reach(g, steps=6000):
    for _ in range(steps):
        assert not g.is_over()
        who = g.to_act()
        if decision(g.observation(who)).get("kind") == "LpPaReselectAttack":
            return who
        g.step(scripted(g))
    pytest.fail("never reached Portal Mage's question")


def test_net_answers_portal_mage_reselect():
    g = game()
    who = reach(g)
    assert who == 1, "Portal Mage's controller, the defending player"
    legal = g.legal_actions()
    kinds = sorted(a[0] for a in legal)
    assert kinds == ["ChoosePlayer", "No", "Pick"], "the player, Narset, or leave it"
    with torch.no_grad():
        logits, value = NET(collate([encode(g.observation(who), who)]))
    i = int(logits[0].argmax())
    assert 0 <= i < len(legal) and torch.isfinite(logits[0][i]) and torch.isfinite(value).all()
    g.step(i)
    assert decision(g.observation(g.to_act())).get("kind") != "LpPaReselectAttack"


def test_service_bot_path_answers_reselect():
    from bolt.service import bot_move

    g = game()
    reach(g)
    rec = {"game": g, "pilot": "net", "seed": 1, "moves": 0}
    i = bot_move(rec, SimpleNamespace(net=NET), threading.Lock())
    assert 0 <= i < len(g.legal_actions())
    g.step(i)


def test_play_encoding_lists_have_no_lane_pa_names():
    # The encoding is frozen: the new decision reaches the net as the generic Decide pending.
    assert "LpPaReselectAttack" not in KINDS and "LpPaReselectAttack" not in PENDING
    assert "Decide" in PENDING
