"""Lane PB: a Bolt network seat answers lane PB's choices end to end (`Decision::LpPbAsk`, Mogis's
sacrifice-or-damage; Wheel of Misfortune's secret `ChooseNumber` round): encode the observation, run
the play net, and step a legal action. Also the service's bot path. Skipped without an engine that
has the cards or without the checkpoint."""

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
if "Mogis, God of Slaughter" not in IDX or "Wheel of Misfortune" not in IDX:
    pytest.skip("this engine predates lane PB's mechanics", allow_module_level=True)
CK = Path.home() / "bolt-handoff" / "merger" / "mp" / "cmd_play_1_iter_3918.pt"
if not CK.exists():
    pytest.skip("no play checkpoint", allow_module_level=True)

from bolt.play_encoding import KINDS, PENDING, collate, encode  # noqa: E402
from bolt.play_net import load_checkpoint  # noqa: E402

NET = load_checkpoint(CK, "CMD").eval()


def reach(g, until, steps=4000):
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


def mogis_game(seed=7):
    deck0 = [IDX["Swamp"]] * 50 + [IDX["Mountain"]] * 49
    deck1 = [IDX["Mountain"]] * 99
    mogis, ragavan = IDX["Mogis, God of Slaughter"], IDX["Ragavan, Nimble Pilferer"]
    return be.Game.commander(deck0, deck1, [mogis], [ragavan], seed, first=0, set="CMD")


def wheel_game(seed=7):
    deck = [IDX["Mountain"]] * 69 + [IDX["Wheel of Misfortune"]] * 30
    ragavan = IDX["Ragavan, Nimble Pilferer"]
    return be.Game.commander(deck, [IDX["Mountain"]] * 99, [ragavan], [ragavan], seed, first=0, set="CMD")


try:
    mogis_game(), wheel_game()
except ValueError:
    pytest.skip("this engine doesn't support lane PB's cards yet", allow_module_level=True)


def test_net_answers_mogis_sacrifice_or_damage():
    g = mogis_game()
    who = reach(g, lambda o, w: decision(o).get("kind") == "LpPbAsk")
    d = decision(g.observation(who))
    assert d["why"] == "SacrificeOrDamage" and d["player"] == who
    a = net_step(g, who)
    assert a[0] in ("Pick", "No")
    assert decision(g.observation(g.to_act())).get("kind") != "LpPbAsk"


def test_net_answers_each_secret_number():
    g = wheel_game()
    asked = []
    who = reach(g, lambda o, w: decision(o).get("kind") == "ChooseNumber")
    while decision(g.observation(who)).get("kind") == "ChooseNumber" and len(asked) < 4:
        asked.append(who)
        assert net_step(g, who)[0] == "Amount"
        who = g.to_act()
    assert asked == [0, 1], "each player in APNAP order"


def test_service_bot_path_answers_lppb_ask():
    from bolt.service import bot_move

    g = mogis_game()
    reach(g, lambda o, w: decision(o).get("kind") == "LpPbAsk")
    rec = {"game": g, "pilot": "net", "seed": 1, "moves": 0}
    i = bot_move(rec, SimpleNamespace(net=NET), threading.Lock())
    assert 0 <= i < len(g.legal_actions())
    g.step(i)


def sanctum_game(seed=7):
    lands = [IDX[n] for n in ("Plains", "Island", "Swamp", "Mountain", "Forest")]
    deck = lands * 16 + [IDX["Sanctum of All"]] * 12 + [IDX["Sanctum of Stone Fangs"]] * 7
    dragon = IDX["The Ur-Dragon"]
    return be.Game.commander(deck, deck, [dragon], [dragon], seed, first=0, set="CMD")


def test_net_answers_sanctum_of_all_library_or_graveyard():
    try:
        g = sanctum_game()
    except ValueError:
        pytest.skip("this engine doesn't support Sanctum of All's deck")
    want = lambda o, w: decision(o).get("kind") == "LpPbAsk" and decision(o).get("why") == "SearchLibraryToo"  # noqa: E731
    who = reach(g, want, steps=20000)
    a = net_step(g, who)
    assert a[0] in ("Yes", "No")
    assert not want(g.observation(g.to_act()), g.to_act())


def test_play_encoding_lists_have_no_lane_pb_names():
    # The encoding is frozen: new decisions reach the net as the generic Decide pending.
    assert "LpPbAsk" not in KINDS and "LpPbAsk" not in PENDING
    assert "Decide" in PENDING


# ---- lane PD's votes (CR 701.38), asked as LpPbAsk ----


def _vote_game(card, seed=7):
    if card not in IDX or "Círdan the Shipwright" not in IDX:
        pytest.skip("this engine predates lane PD's votes")
    cirdan = IDX["Círdan the Shipwright"]
    deck = [IDX["Forest"]] * 35 + [IDX["Island"]] * 34 + [IDX[card]] * 30
    return be.Game.commander(deck, [IDX["Forest"]] * 99, [cirdan], [cirdan], seed, first=0, set="CMD")


def _votes(g, why):
    """Reaches `why`'s vote and lets the net answer every vote of it; returns (voter, action) pairs."""
    is_vote = lambda o, w: decision(o).get("kind") == "LpPbAsk" and decision(o).get("why") == why  # noqa: E731
    who = reach(g, is_vote)
    out = []
    while is_vote(g.observation(who), who) and len(out) < 8:
        assert decision(g.observation(who))["player"] == who, "the voter answers"
        out.append((who, net_step(g, who)))
        who = g.to_act()
    return out


def test_net_answers_each_council_dilemma_vote():
    votes = _votes(_vote_game("Travel Through Caradhras"), "VoteRedhornOrMoria")
    assert [w for w, _ in votes] == [0, 1], "starting with the caster"
    assert all(a[0] in ("Yes", "No") for _, a in votes)


def test_net_answers_each_secret_council_vote():
    votes = _votes(_vote_game("Grizzly Bears"), "SecretVotePlayer")
    assert len(votes) == 2 and all(a[0] == "ChoosePlayer" for _, a in votes)


# ---- lane PC's Order of Succession left/right (3+ seats), asked as LpPbAsk ----


def test_net_answers_order_of_succession_left_or_right():
    if "Order of Succession" not in IDX or not hasattr(be.Game, "commander_seats"):
        pytest.skip("this engine predates Order of Succession's LeftOrRight")
    cirdan = IDX["Círdan the Shipwright"]
    deck = [IDX["Island"]] * 69 + [IDX["Order of Succession"]] * 30
    g = be.Game.commander_seats([deck] * 3, [[cirdan]] * 3, 7, first=0, set="CMD")
    want = lambda o, w: decision(o).get("kind") == "LpPbAsk" and decision(o).get("why") == "LeftOrRight"  # noqa: E731
    who = reach(g, want, steps=20000)
    assert [a[0] for a in g.legal_actions()] == ["Yes", "No"]
    a = net_step(g, who)
    assert a[0] in ("Yes", "No")
    assert not want(g.observation(g.to_act()), g.to_act())
