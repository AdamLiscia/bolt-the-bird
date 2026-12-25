"""pool-grow round 1, pb's half: a Bolt network seat answers the new choices end to end (Winter
Moon's `Decision::GrowUntapOneNonbasic`, Ruthless Technomancer's
`Decision::GrowSacrificeArtifactsForCost`, Season of Gathering's `LpPbAsk` artifact-or-enchantment choice): encode
the observation, run the play net, and step a legal action. Skipped without an engine that has the
cards or without the checkpoint."""

from pathlib import Path

import pytest

be = pytest.importorskip("bolt_engine")
torch = pytest.importorskip("torch")
try:
    NAMES = be.card_names("CMD")
except TypeError:
    pytest.skip("this engine has no card sets", allow_module_level=True)
IDX = {n: i for i, n in reversed(list(enumerate(NAMES)))}  # first index wins: a grown token can share a card's name
if "Winter Moon" not in IDX or "Ruthless Technomancer" not in IDX or "Season of Gathering" not in IDX:
    pytest.skip("this engine predates pool-grow round 1", allow_module_level=True)
CK = Path.home() / "bolt-handoff" / "merger" / "mp" / "cmd_play_1_iter_3918.pt"
if not CK.exists():
    pytest.skip("no play checkpoint", allow_module_level=True)

from bolt.play_encoding import KINDS, PENDING, collate, encode  # noqa: E402
from bolt.play_net import load_checkpoint  # noqa: E402

NET = load_checkpoint(CK, "CMD").eval()


def decision(o):
    return o.get("decision") or {}


def reach(g, until, steps=20000):
    """Baseline moves until `until(observation, seat)`; returns the seat to act."""
    for _ in range(steps):
        if g.is_over():
            break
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


def commander(deck0, deck1, cmd, seed=7):
    return be.Game.commander(deck0, deck1, [IDX[cmd]], [IDX[cmd]], seed, first=0, set="CMD")


def test_new_kinds_stay_out_of_the_frozen_encoding():
    for k in ("GrowUntapOneNonbasic", "GrowSacrificeArtifactsForCost"):
        assert k not in KINDS and k not in PENDING
    assert "Decide" in PENDING


def test_net_answers_winter_moon_untap_choice():
    deck = [IDX["Winter Moon"]] * 20 + [IDX["Command Tower"]] * 40 + [IDX["Exotic Orchard"]] * 39
    g = commander(deck, deck, "Ragavan, Nimble Pilferer")
    want = lambda o, w: decision(o).get("kind") == "GrowUntapOneNonbasic"  # noqa: E731
    who = reach(g, want)
    legal = g.legal_actions()
    assert len(legal) >= 2 and all(a[0] == "Pick" for a in legal), "one land, no passing"
    assert net_step(g, who)[0] == "Pick"
    assert not want(g.observation(g.to_act()), g.to_act())


def test_net_answers_technomancer_sacrifice_cost():
    deck = (
        [IDX["Swamp"]] * 30
        + [IDX["Forest"]] * 15
        + [IDX["Mind Stone"]] * 15
        + [IDX["Arcane Signet"]] * 9
        + [IDX["Llanowar Elves"]] * 15
        + [IDX["Ruthless Technomancer"]] * 15
    )
    g = commander(deck, deck, "Ragavan, Nimble Pilferer")
    # The baseline never activates it: play to the first legal activation, then take it.
    for _ in range(20000):
        assert not g.is_over(), "never could activate it"
        legal = g.legal_actions()
        xs = [i for i, a in enumerate(legal) if a[0] == "ActivateX"]
        if xs:
            break
        g.step(g.baseline())
    g.step(xs[0])
    who = g.to_act()
    d = decision(g.observation(who))
    assert d.get("kind") == "GrowSacrificeArtifactsForCost" and d.get("left", 0) >= 1
    assert net_step(g, who)[0] in ("Pick", "No")


def test_net_answers_season_of_gathering_artifact_or_enchantment():
    deck = [IDX["Forest"]] * 50 + [IDX["Grizzly Bears"]] * 25 + [IDX["Season of Gathering"]] * 24
    g = commander(deck, deck, "Ragavan, Nimble Pilferer")
    why = "GrowArtifactOrEnchantment"
    want = lambda o, w: decision(o).get("kind") == "LpPbAsk" and decision(o).get("why") == why  # noqa: E731
    who = reach(g, want)
    assert [a[0] for a in g.legal_actions()] == ["Yes", "No"]
    assert net_step(g, who)[0] in ("Yes", "No")


R5 = "Archangel of Strife" in IDX and "Show and Tell" in IDX


@pytest.mark.skipif(not R5, reason="this engine predates pool-grow round 5")
def test_net_answers_archangel_of_strife_war_or_peace():
    # Round 5's `LpPbAsk` / `G5Pick`: each player chooses war or peace as it enters.
    deck = [IDX["Plains"]] * 60 + [IDX["Archangel of Strife"]] * 39
    g = commander(deck, deck, "Ragavan, Nimble Pilferer")
    want = lambda o, w: decision(o).get("why") == "G5Pick"  # noqa: E731
    who = reach(g, want)
    assert decision(g.observation(who)).get("g5") == "WarOrPeace"
    assert [a[0] for a in g.legal_actions()] == ["Yes", "No"]
    assert net_step(g, who)[0] in ("Yes", "No")


@pytest.mark.skipif(not R5, reason="this engine predates pool-grow round 5")
def test_net_answers_show_and_tell_pick():
    deck = [IDX["Island"]] * 50 + [IDX["Show and Tell"]] * 25 + [IDX["Grizzly Bears"]] * 24
    g = commander(deck, deck, "Ragavan, Nimble Pilferer")
    want = lambda o, w: decision(o).get("why") == "G5Pick"  # noqa: E731
    who = reach(g, want)
    assert decision(g.observation(who)).get("g5") == "ShowAndTell"
    assert net_step(g, who)[0] in ("Pick", "No")


R13 = "Plague of Vermin" in IDX and "Kindred Dominance" in IDX


@pytest.mark.skipif(not R13, reason="this engine predates pool-grow round 13")
def test_net_answers_plague_of_vermin_life_payment():
    # Round 13's `LpPbAsk` / `G13Pick`: each player in turn chooses how much life to pay.
    deck = [IDX["Swamp"]] * 60 + [IDX["Plague of Vermin"]] * 39
    g = commander(deck, deck, "Ragavan, Nimble Pilferer")
    want = lambda o, w: decision(o).get("why") == "G13Pick"  # noqa: E731
    who = reach(g, want)
    d = decision(g.observation(who))
    assert d.get("g13") == "PayLife" and len(d.get("paid", [])) == 2
    assert {a[0] for a in g.legal_actions()} == {"Mode"}
    assert net_step(g, who)[0] == "Mode"


@pytest.mark.skipif(not R13, reason="this engine predates pool-grow round 13")
def test_net_answers_kindred_dominance_type():
    deck = [IDX["Swamp"]] * 50 + [IDX["Kindred Dominance"]] * 25 + [IDX["Grizzly Bears"]] * 24
    g = commander(deck, deck, "Ragavan, Nimble Pilferer")
    want = lambda o, w: decision(o).get("why") == "G13Pick"  # noqa: E731
    who = reach(g, want)
    d = decision(g.observation(who))
    assert d.get("g13") == "ChooseType" and "" in d.get("options", [])
    assert net_step(g, who)[0] == "Mode"
