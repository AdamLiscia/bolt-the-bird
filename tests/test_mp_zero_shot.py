"""Zero-shot Bolt at a 3-6 seat table (bolt.mp_zero_shot): the merge of N players into the 1v1 view, and the pilot.

The fake observations need no engine. The 2-player tests on the real engine skip without CMD."""

import copy
import json
from pathlib import Path

import pytest
import torch

from bolt import mp_zero_shot as mz
from bolt.play_encoding import encode

ROOT = Path(__file__).resolve().parents[1]


def player(life=40, hand=7, library=90, grave=(), command=(), cdmg=(), tax=None, left=None, placement=None):
    pl = {"life": life, "library": library, "hand_size": hand, "hand": None, "graveyard": list(grave),
          "lands_played": 0, "pool": 0, "pool_colors": {"W": 0, "U": 0, "B": 0, "R": 0, "G": 0, "C": 0, "any": 0},
          "command": list(command), "commander_damage": list(cdmg)}  # fmt: skip
    if tax is not None:
        pl["commander_tax"] = list(tax)
    if left is not None:
        pl["left"], pl["placement"] = left, placement
    return pl


def perm(i, card, ctrl, owner=None, creature=True):
    return {"id": i, "card": card, "controller": ctrl, "owner": ctrl if owner is None else owner, "tapped": False,
            "creature": creature, "land": not creature, "power": 2, "toughness": 2, "damage": 0, "counters": 0,
            "loyalty": 0, "battle": False, "defense": 0, "protector": None, "attached_to": None, "entered_turn": 1,
            "transformed": False, "face_down": False}  # fmt: skip


def two_player_obs() -> dict:
    me = player(life=31, hand=3, grave=[(5, 11)], command=[(0, 20, 2)], cdmg=[(100, 21, 1, 6)], tax=[(0, 2)])
    me["hand"] = [(1, 12), (2, 13), (3, 14)]
    opp = player(life=22, hand=5, library=80, grave=[(105, 15)], command=[], cdmg=[(0, 20, 0, 9)], tax=[(100, 4)])
    return {"turn": 6, "step": "Main1", "active": 0, "pending": ("Priority", 0), "bottom_left": 0, "choosing": None,
            "decision": None, "result": None, "players": [me, opp], "commanders": [(0, 0), (100, 1)],
            "starting_life": 40, "monarch": None, "battlefield": [perm(10, 16, 0), perm(110, 17, 1)],
            "exile": [(7, 18)], "stack": [(111, 19, 1)], "combat": {"attackers": [], "blocks": []},
            "legal_actions": [("PassPriority", -1, -1, -1), ("Cast", 1, -1, -1), ("TargetPlayer", 1, -1, -1)],
            "legal_cards": [(-1, -1, -1), (12, -1, -1), (-1, -1, -1)]}  # fmt: skip


def four_player_obs(me=2) -> dict:
    """Seat `me` (default 2) to act; seat 3 has left the game; seats 0, 1 (and 2 or the others) are live."""
    pls = [
        player(life=25, hand=4, library=70, grave=[(1005, 30)], command=[(0, 40, 0)], cdmg=[(200, 42, 2, 7)],
               tax=[(0, 0)], left=False),
        player(life=12, hand=2, library=85, grave=[(1105, 31), (1106, 32)], command=[(100, 41, 2)],
               cdmg=[(200, 42, 2, 11), (0, 40, 0, 3)], tax=[(100, 2)], left=False),
        player(life=33, hand=5, library=88, grave=[(1205, 33)], command=[(200, 42, 0)], cdmg=[(100, 41, 1, 4)],
               tax=[(200, 0)], left=False),
        player(life=0, hand=6, library=5, grave=[(1305, 34)], command=[(300, 43, 6)], cdmg=[(200, 42, 2, 21)],
               tax=[(300, 6)], left=True, placement=4),
    ]  # fmt: skip
    pls[me]["hand"] = [(1201, 50), (1202, 51)]
    return {"turn": 9, "step": "Main1", "active": 1, "pending": ("Priority", me), "bottom_left": 0,
            "choosing": {"id": 1201, "card": 50, "controller": me, "spell": True, "targets_chosen": 0},
            "decision": None, "result": None, "players": pls,
            "commanders": [(0, 0), (100, 1), (200, 2), (300, 3)], "starting_life": 40, "monarch": 1,
            "battlefield": [perm(10, 60, 0), perm(110, 61, 1, owner=0), perm(210, 62, 2), perm(211, 63, 2)],
            "exile": [(1007, 64)], "stack": [(112, 65, 1), (212, 66, 2)],
            "combat": {"attackers": [], "blocks": [], "defender": 2},
            "legal_actions": [("PassPriority", -1, -1, -1), ("TargetPlayer", 0, -1, -1), ("TargetPlayer", 1, -1, -1),
                              ("TargetPlayer", 2, -1, -1), ("Target", 110, -1, -1)],
            "legal_cards": [(-1, -1, -1), (-1, -1, -1), (-1, -1, -1), (-1, -1, -1), (61, -1, -1)]}  # fmt: skip


# ---- the merge --------------------------------------------------------------------------------------


def test_two_players_pass_through_byte_identical():
    obs = two_player_obs()
    before = copy.deepcopy(obs)
    for me in (0, 1):
        merged, m = mz.merged_observation(obs, me)
        assert m == me and merged == obs
        a = json.dumps(encode(obs, me, "CMD"), sort_keys=True).encode()
        assert json.dumps(mz.encode_merged(obs, me), sort_keys=True).encode() == a
    assert obs == before, "the observation isn't changed"


def test_four_players_merge_as_documented():
    obs = four_player_obs(me=2)
    before = copy.deepcopy(obs)
    m, me = mz.merged_observation(obs, 2)
    assert me == 0 and obs == before
    mine, opp = m["players"]
    assert len(m["players"]) == 2 and "left" not in mine and "left" not in opp
    assert mine["life"] == 33 and mine["hand"] == [(1201, 50), (1202, 51)]
    # opponents: live seats 0 and 1 only (seat 3 has left)
    assert opp["life"] == 12, "lowest live opponent's life"
    assert opp["hand_size"] == 4 + 2, "total live opponents' hands"
    assert opp["library"] == 70, "lowest live opponent's library"
    assert opp["hand"] is None and opp["pool"] == 0 and opp["lands_played"] == 0
    assert opp["graveyard"] == [(1005, 30), (1105, 31), (1106, 32)]
    assert opp["command"] == [(0, 40, 0), (100, 41, 2)]
    assert opp["commander_tax"] == [(0, 0), (100, 2)]
    # commander damage: owners mapped me -> 0, others -> 1; the left player's list is gone
    assert opp["commander_damage"] == [(200, 42, 0, 7), (200, 42, 0, 11), (0, 40, 1, 3)]
    assert mine["commander_damage"] == [(100, 41, 1, 4)]
    assert [(e["id"], e["controller"], e["owner"]) for e in m["battlefield"]] == [
        (10, 1, 1), (110, 1, 1), (210, 0, 0), (211, 0, 0)]  # fmt: skip
    assert m["stack"] == [(112, 65, 1), (212, 66, 0)]
    assert m["active"] == 1 and m["pending"] == ("Priority", 0) and m["monarch"] == 1
    assert m["choosing"]["controller"] == 0 and m["combat"]["defender"] == 0
    assert m["commanders"] == [(0, 1), (100, 1), (200, 0), (300, 1)]
    assert [a for a in m["legal_actions"] if a[0] == "TargetPlayer"] == [
        ("TargetPlayer", 1, -1, -1), ("TargetPlayer", 1, -1, -1), ("TargetPlayer", 0, -1, -1)]  # fmt: skip
    assert m["legal_cards"] == obs["legal_cards"] and m["exile"] == obs["exile"]


def test_four_players_encode_through_the_unchanged_encoder():
    obs = four_player_obs(me=2)
    enc = mz.encode_merged(obs, 2)
    want = encode(mz.merged_observation(obs, 2)[0], 0, "CMD")
    assert enc == want
    g = dict(zip(enc["global_names"], enc["globals"], strict=True))
    assert g["my_life"] == 33 / 40 and g["opp_life"] == 12 / 40 and g["opp_hand"] == 6 / 10
    assert g["my_turn"] == 0.0
    assert g["cmd_damage_dealt"] == 11 / 21, "my commander's most to any one live opponent"
    assert g["opp_cmd_tax"] == 2 / 10, "the live opponents' taxes, summed"
    # the target players: me = 1, any opponent = 2; two opponents encode the same
    assert enc["act_player"] == [0, 2, 2, 1, 0]
    assert mz.same_encoding(enc, 1) == [1, 2]


def test_a_seat_other_than_two_maps_to_zero():
    obs = four_player_obs(me=0)
    m, me = mz.merged_observation(obs, 0)
    assert me == 0 and m["players"][0]["life"] == 25
    assert m["players"][1]["life"] == 12 and m["players"][1]["hand_size"] == 2 + 5
    assert m["active"] == 1 and m["monarch"] == 1  # seat 1 is an opponent
    assert m["commanders"] == [(0, 0), (100, 1), (200, 1), (300, 1)]


def multi_combat_obs() -> dict:
    """Seat 2 declaring attackers under multi_combat: creature 210 at seat 0 or 1, creature 211 at seat 1 only."""
    obs = four_player_obs(me=2)
    obs["step"], obs["pending"], obs["choosing"] = "DeclareAttackers", ("DeclareAttackers", 2), None
    obs["active"] = 2
    obs["combat"] = {"attackers": [211], "blocks": [], "defender": 1, "attacked": [(211, 1)]}
    obs["legal_actions"] = [("AttackPlayer", 210, 0, -1), ("AttackPlayer", 210, 1, -1), ("AttackPlayer", 211, 0, -1),
                            ("FinishAttacks", -1, -1, -1)]  # fmt: skip
    obs["legal_cards"] = [(62, -1, -1), (62, -1, -1), (63, -1, -1), (-1, -1, -1)]
    return obs


def test_attack_player_moves_merge_into_the_1v1_attack():
    obs = multi_combat_obs()
    m, _ = mz.merged_observation(obs, 2)
    assert m["legal_actions"][:3] == [("Attack", 210, -1, -1), ("Attack", 210, -1, -1), ("Attack", 211, -1, -1)]
    assert m["combat"]["attacked"] == [(211, 1)] and m["combat"]["defender"] == 1
    enc = mz.encode_merged(obs, 2)
    from bolt.play_encoding import KINDS

    assert enc["act_kind"][:3] == [KINDS.index("Attack")] * 3 and enc["act_num"][0] == [0.0, 0.0]
    assert mz.same_encoding(enc, 0) == [0, 1] and mz.same_encoding(enc, 2) == [2]


def test_the_pilot_picks_each_attackers_target_with_the_rules_player():
    from bolt.play_encoding import KINDS

    obs = multi_combat_obs()
    atk = {KINDS.index("Attack"): 5}
    # the network attacks with 210 (first of its tied moves): the rules player says at seat 1
    g = Game(obs, 1)
    assert mz.bolt_pilot(g, 2, 0, net=Net(atk)) == 1 and g.baseline_calls == 1
    # the rules player would finish attacking: the lowest-life opponent (seat 1, 12 life against 25)
    g = Game(obs, 3)
    assert mz.bolt_pilot(g, 2, 0, net=Net(atk)) == 1
    obs["players"][1]["left"] = True  # seat 1 gone: seat 0 is the only live one named
    assert mz.bolt_pilot(Game(obs, 3), 2, 0, net=Net(atk)) == 0
    # the network finishes: no rules player
    g = Game(multi_combat_obs(), 0)
    assert mz.bolt_pilot(g, 2, 0, net=Net({KINDS.index("FinishAttacks"): 5})) == 3 and g.baseline_calls == 0


def test_myriad_copy_goes_to_the_network():
    from bolt.play_encoding import KINDS

    obs = four_player_obs(me=2)
    obs["pending"] = ("Decide", 2)
    obs["decision"] = {"kind": "MyriadCopy", "source": [210, 62], "player": 0}
    obs["legal_actions"] = [("Yes", -1, -1, -1), ("No", -1, -1, -1)]
    obs["legal_cards"] = [(-1, -1, -1), (-1, -1, -1)]
    net, g = Net({KINDS.index("No"): 2}), Game(obs, 0)
    assert mz.bolt_pilot(g, 2, 0, net=net) == 1 and net.calls == 1 and g.baseline_calls == 0


# ---- the pilot -------------------------------------------------------------------------------------


class Net:
    """A stand-in network: fixed scores per move kind (higher wins), and a count of calls."""

    def __init__(self, scores=None):
        self.calls, self.scores = 0, scores or {}

    def __call__(self, x):
        self.calls += 1
        kinds = x["act_kind"][0]
        lg = torch.tensor([[float(self.scores.get(int(k), 0)) for k in kinds]])
        return lg, torch.zeros(1)


class Game:
    def __init__(self, obs, base):
        self.obs, self.base, self.baseline_calls = obs, base, 0

    def observation(self, _p):
        return self.obs

    def baseline(self):
        self.baseline_calls += 1
        return self.base


def test_the_pilot_asks_the_rules_player_which_opponent():
    obs = four_player_obs(me=2)
    obs["pending"] = ("ChooseOpponent", 2)
    obs["decision"] = {"kind": "ChooseOpponent", "purpose": "AttackTarget"}
    obs["legal_actions"] = [("ChoosePlayer", 0, -1, -1), ("ChoosePlayer", 1, -1, -1)]
    obs["legal_cards"] = [(-1, -1, -1), (-1, -1, -1)]
    net = Net()
    g = Game(obs, 1)
    assert mz.bolt_pilot(g, 2, 0, net=net) == 1
    assert net.calls == 0 and g.baseline_calls == 1


def test_the_pilot_plays_the_network_and_breaks_merged_ties_with_the_rules_player():
    from bolt.play_encoding import KINDS

    obs = four_player_obs(me=2)
    tp = KINDS.index("TargetPlayer")
    # the network wants to target a player; the opponents' two moves encode the same: the rules player's pick
    g = Game(obs, 2)
    assert mz.bolt_pilot(g, 2, 0, net=Net({tp: 5})) == 2 and g.baseline_calls == 1
    # the rules player's pick isn't in the tied group: the opponent with the lowest life (seat 1, 12 life)
    g = Game(obs, 4)
    assert mz.bolt_pilot(g, 2, 0, net=Net({tp: 5})) == 2
    # an unambiguous move: the network alone
    g = Game(obs, 0)
    assert mz.bolt_pilot(g, 2, 0, net=Net({KINDS.index("Target"): 5})) == 4 and g.baseline_calls == 0
    # one legal move: no network
    obs1 = dict(obs, legal_actions=obs["legal_actions"][:1], legal_cards=obs["legal_cards"][:1])
    net = Net()
    assert mz.bolt_pilot(Game(obs1, 0), 2, 0, net=net) == 0 and net.calls == 0


def test_two_players_never_use_the_rules_player():
    obs = two_player_obs()
    g = Game(obs, 0)
    from bolt.play_encoding import KINDS

    assert mz.bolt_pilot(g, 0, 0, net=Net({KINDS.index("TargetPlayer"): 3})) == 2 and g.baseline_calls == 0


def test_without_a_network_the_pilot_says_so(monkeypatch):
    monkeypatch.delenv(mz.NET_ENV, raising=False)
    assert mz.net_for(None) is None
    with pytest.raises(RuntimeError, match="no play network"):
        mz.bolt_pilot(Game(two_player_obs(), 0), 0, 0)


# ---- the real engine (2 players): exactly the 1v1 network seat --------------------------------------


def _cmd_engine():
    be = pytest.importorskip("bolt_engine")
    try:
        be.card_names("CMD")
    except TypeError:
        pytest.skip("this engine has no card sets")
    return be


def test_two_player_games_choose_what_the_network_seat_would(monkeypatch):
    be = _cmd_engine()
    monkeypatch.setenv("BOLT_PLAY_SET", "CMD")
    from bolt.cmd_decks import read
    from bolt.play_net import PlayNet
    from bolt.play_runner import _forward

    torch.manual_seed(0)
    net = PlayNet(len(be.card_names("CMD")), dim=32, layers=2, heads=4).eval()
    decks = read(ROOT / "handoff" / "cmd" / "playable_decks.txt")
    a, b = decks[0], decks[1]
    g = be.Game.commander(a[1], b[1], a[0], b[0], 5, first=0, set="CMD")
    checked = 0
    while not g.is_over() and checked < 60 and g.turn < 12:
        who = g.to_act()
        obs = g.observation(who)
        if len(obs["legal_actions"]) == 1:
            want = 0
        else:  # play_runner.run_games' "net" seat with sample=False
            enc = encode(obs, who, "CMD")
            (lg,), _ = _forward(net, [enc])
            want = int(torch.log_softmax(lg[: len(enc["act_kind"])], 0).argmax())
            checked += 1
        got = mz.bolt_pilot(g, who, 0, net=net)
        assert got == want
        g.step(got)
    assert checked >= 20


def test_the_native_pilot_chooses_what_the_h2h_net_seat_would_at_four_seats(monkeypatch):
    """ "net" (BOLT_MP_PLAY_NET) plays a 3+ seat table as eval_h2h_n.py judged the league network: the native
    encoding of the seat's own view, greedy, with no merged opponents and no rules-player fallback."""
    be = _cmd_engine()
    if not hasattr(be.Game, "commander_seats"):
        pytest.skip("this engine has no 3+ seat games")
    monkeypatch.setenv("BOLT_PLAY_SET", "CMD")
    from bolt.cmd_decks import read
    from bolt.play_net import PlayNet
    from bolt.play_runner import _forward

    torch.manual_seed(1)
    net = PlayNet(len(be.card_names("CMD")), dim=32, layers=2, heads=4).eval()
    decks = read(ROOT / "handoff" / "cmd" / "playable_decks.txt")[:4]
    g = be.Game.commander_seats([d[1] for d in decks], [d[0] for d in decks], 7, first=0, set="CMD")
    checked = 0
    while not g.is_over() and checked < 60 and g.turn < 12:
        who = g.to_act()
        obs = g.observation(who)
        if len(obs["legal_actions"]) == 1:
            want = 0
        else:
            enc = encode(obs, who, "CMD")
            (lg,), _ = _forward(net, [enc])
            want = int(torch.log_softmax(lg[: len(enc["act_kind"])], 0).argmax())
            checked += 1
        got = mz.net_pilot(g, who, 0, net=net)
        assert got == want
        g.step(got)
    assert checked >= 20


def test_the_native_pilot_needs_its_checkpoint(monkeypatch, tmp_path):
    monkeypatch.delenv(mz.PLAY_NET_ENV, raising=False)
    assert mz.play_net() is None
    monkeypatch.setenv(mz.PLAY_NET_ENV, str(tmp_path / "missing.pt"))
    assert mz.play_net() is None
    with pytest.raises(RuntimeError, match="BOLT_MP_PLAY_NET"):
        mz.net_pilot(Game(two_player_obs(), 0), 0, 0)
