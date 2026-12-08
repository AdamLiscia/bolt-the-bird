"""Multiplayer phase 3b on hand-made observations and stand-in games (the engine's commander_seats is lane L1's):
N-seat encoding, the network's new inputs, compact arrays, win-only rewards, the runner's N-seat jobs and caps, the
N-seat league and --seat-mix. Real N-seat games are in test_mp_engine.py (skipped until the engine has them)."""

import numpy as np
import pytest
import torch

from bolt import play_runner as pr
from bolt.play_data import batch, concat, n_players, result_z, to_arrays, within
from bolt.play_encoding import (
    ALL_GLOBAL_NAMES,
    GLOBAL_NAMES,
    KINDS,
    MP_GLOBAL_NAMES,
    ZONE,
    collate,
    encode,
)
from bolt.play_net import PlayNet, load_checkpoint, pad_optimizer, pad_optimizer_state, pad_state
from bolt.play_ppo import gae, league_seats, parse_seat_mix, split_games


@pytest.fixture(autouse=True)
def no_card_table(monkeypatch):
    monkeypatch.setattr("bolt.play_encoding.card_table", lambda s: ())


def mp_obs(n=4, me=0, left=(), pending=("Priority", 0), decision=None, actions=None, monarch=None):
    """A Commander table of n seats: a creature and a graveyard card each, a command zone each, my hand card,
    and commander damage between seats 0 and 2."""
    players = []
    for p in range(n):
        pl = {"life": 40 - 5 * p, "library": 80 - p, "hand_size": 3 + p, "hand": [(100, 3)] if p == me else None,
              "graveyard": [] if p in left else [(200 + p, 1)], "lands_played": 0, "pool": 0,
              "command": [] if p in left else [(300 + p, 5, 2 * p)], "commander_damage": [], "poison": p}  # fmt: skip
        if n > 2:
            pl["left"] = p in left
            pl["placement"] = (n - list(left).index(p)) if p in left else None
        players.append(pl)
    if n > 2:
        players[0]["commander_damage"] = [(300 + 2, 5, 2, 9)]  # seat 2's commander hit seat 0 for 9
        players[2]["commander_damage"] = [(300, 5, 0, 4)]  # seat 0's commander hit seat 2 for 4
    o = {"turn": 5, "step": "Main1", "active": me, "pending": pending, "choosing": None, "combat": None,
         "players": players, "exile": [(400, 7)], "stack": [], "monarch": monarch, "decision": decision,
         "commanders": [(300 + p, p) for p in range(n)], "starting_life": 40,
         "battlefield": [{"id": 20 + p, "card": 4, "controller": p, "owner": p, "tapped": False, "creature": True,
                          "land": False, "power": 2, "toughness": 2, "damage": 0, "counters": 0, "loyalty": 0,
                          "attached_to": None, "entered_turn": 1} for p in range(n) if p not in left],
         "legal_actions": actions or [("PassPriority", -1, -1, -1), ("Cast", 100, -1, -1)]}  # fmt: skip
    o["legal_cards"] = [(3, -1, -1) if k == "Cast" else (-1, -1, -1) for k, *_ in o["legal_actions"]]
    return o


def g_of(e):
    return dict(zip(e["global_names"], e["globals"], strict=True))


def test_two_seats_have_no_new_keys_or_numbers():
    e = encode(mp_obs(n=2), 0)
    assert "obj_seat" not in e and e["global_names"] is GLOBAL_NAMES and len(e["globals"]) == len(GLOBAL_NAMES)


def test_four_seats_carry_relative_seats_and_the_appended_numbers():
    e = encode(mp_obs(n=4, me=1), 1)
    assert e["global_names"] == ALL_GLOBAL_NAMES and len(e["globals"]) == len(ALL_GLOBAL_NAMES)
    by_id = dict(zip(e["obj_id"], zip(e["zone"], e["obj_seat"], strict=True), strict=True))
    # my creature is seat 0 (row 1); seat 2 is next after me (relative 1, row 2); seat 0 is relative 3 (row 4)
    assert by_id[21] == (ZONE["my_field"], 1)
    assert by_id[22] == (ZONE["opp_field"], 2) and by_id[20] == (ZONE["opp_field"], 4)
    assert by_id[200] == (ZONE["opp_grave"], 4) and by_id[203] == (ZONE["opp_grave"], 3)
    assert by_id[302] == (ZONE["opp_command"], 2) and by_id[301] == (ZONE["my_command"], 1)
    assert by_id[400] == (ZONE["exile"], 0) and by_id[100] == (ZONE["my_hand"], 1)
    g = g_of(e)
    # the old opp_* numbers are the next opponent (seat 2)
    assert g["opp_life"] == 30 / 40 and g["opp_hand"] == 5 / 10
    assert g["n_players"] == 4 / 6 and g["seats_in_game"] == 4 / 6
    assert g["opp1_present"] == 1 and g["opp1_life"] == 30 / 40 and g["opp3_life"] == 40 / 40
    assert g["opp4_present"] == 0 and g["opp5_life"] == 0
    assert g["my_poison"] == 0.1 and g["opp1_poison"] == 0.2
    assert g["opp1_cmd_tax"] == 4 / 10


def test_commander_damage_blocks_are_per_opponent():
    g = g_of(encode(mp_obs(n=4, me=0), 0))
    # from me (seat 0): seat 2 is relative 2
    assert g["opp2_cmd_damage_taken_from"] == 9 / 21 and g["opp2_cmd_damage_dealt_to"] == 4 / 21
    assert g["opp1_cmd_damage_taken_from"] == 0 and g["opp3_cmd_damage_dealt_to"] == 0
    assert g["cmd_damage_taken"] == 9 / 21  # the old number: the most from any one commander


def test_the_next_live_opponent_fills_the_old_slots_and_departed_seats_are_flagged():
    o = mp_obs(n=4, me=0, left=(1,), monarch=3)
    e = encode(o, 0)
    g = g_of(e)
    assert g["opp_life"] == 30 / 40  # seat 1 left: seat 2 is the next one still in
    assert g["opp1_present"] == 1 and g["opp1_in_game"] == 0 and g["opp2_in_game"] == 1
    assert g["seats_in_game"] == 3 / 6 and g["opp3_monarch"] == 1 and g["my_monarch"] == 0
    assert 21 not in e["obj_id"] and 201 not in e["obj_id"]


def test_choose_opponent_moves_carry_the_targets_relative_seat():
    acts = [("ChoosePlayer", 1, -1, -1), ("ChoosePlayer", 2, -1, -1), ("ChoosePlayer", 3, -1, -1)]
    # as the engine asks it: a "Decide" pending whose decision names it
    o = mp_obs(n=4, me=2, pending=("Decide", 2), decision={"kind": "ChooseOpponent", "purpose": "AttackTarget"},
               actions=acts)  # fmt: skip
    e = encode(o, 2)
    assert e["act_kind"] == [KINDS.index("TargetPlayer")] * 3
    assert e["act_player"] == [4, 1, 2]  # seats 1, 2, 3 from seat 2: relative 3, 0 (me), 1
    assert e["act_num"] == [[0.0, 0.0]] * 3  # the seat is a player, not a number
    g = g_of(e)
    assert g["pending_ChooseOpponent"] == 1 and g["choosing_attack_target"] == 1
    assert g["pending_Decide"] == 1 and g["pending_ChoosePlayer"] == 0
    o["decision"] = {"kind": "ChooseOpponent", "purpose": "Opponent"}
    assert g_of(encode(o, 2))["choosing_attack_target"] == 0


def test_target_player_uses_relative_seats_and_two_players_keep_their_rows():
    acts = [("TargetPlayer", 0, -1, -1), ("TargetPlayer", 1, -1, -1)]
    assert encode(mp_obs(n=2, actions=acts), 0)["act_player"] == [1, 2]
    assert encode(mp_obs(n=2, actions=acts), 1)["act_player"] == [2, 1]
    acts4 = [("TargetPlayer", q, -1, -1) for q in range(4)]
    assert encode(mp_obs(n=4, me=3, actions=acts4), 3)["act_player"] == [2, 3, 4, 1]


def test_collate_mixes_seat_counts():
    two, four = encode(mp_obs(n=2), 0), encode(mp_obs(n=4), 0)
    x = collate([two, four])
    assert x["globals"].shape == (2, len(ALL_GLOBAL_NAMES))
    assert torch.equal(x["globals"][0, : len(GLOBAL_NAMES)], torch.tensor(two["globals"]))
    assert not x["globals"][0, len(GLOBAL_NAMES) :].any()
    assert x["obj_seat"][1, : len(four["obj_seat"])].tolist() == four["obj_seat"]
    assert collate([two])["globals"].shape[1] == len(GLOBAL_NAMES)


def old_state(net):
    """A state dict as saved before multiplayer: no seat / glob_mp, a 3-row player table."""
    s = {k: v.clone() for k, v in net.state_dict().items() if k not in ("seat.weight", "glob_mp.weight")}
    s["player.weight"] = s["player.weight"][:3]
    return s


def test_an_old_state_grows_and_plays_two_players_bit_for_bit():
    torch.manual_seed(3)
    net = PlayNet(n_cards=8, dim=16, layers=1, heads=2)
    old = old_state(net)
    grown = pad_state(old)
    assert grown["seat.weight"].shape == (7, 16) and not grown["seat.weight"].any()
    assert grown["glob_mp.weight"].shape == (16, len(MP_GLOBAL_NAMES)) and not grown["glob_mp.weight"].any()
    assert torch.equal(grown["player.weight"][:3], old["player.weight"])
    assert all(torch.equal(grown["player.weight"][r], old["player.weight"][2]) for r in range(3, 7))
    loaded = load_checkpoint({"config": net.config, "model": old}).eval()
    x = collate([encode(mp_obs(n=2), 0), encode(mp_obs(n=2), 1)])
    with torch.no_grad():
        la, va = net.eval()(x)
        lb, vb = loaded(x)
        assert torch.equal(la, lb) and torch.equal(va, vb)
        lf, vf = loaded(collate([encode(mp_obs(n=4), 0), encode(mp_obs(n=2), 1)]))
    assert torch.isfinite(lf).any() and torch.isfinite(vf).all()


def test_new_inputs_learn(monkeypatch):
    torch.manual_seed(0)
    net = PlayNet(n_cards=8, dim=16, layers=1, heads=2)
    x = collate([encode(mp_obs(n=4), 0)])
    logits, value = net(x)
    (logits[0, 0] + value.sum()).backward()
    assert net.seat.weight.grad.abs().sum() > 0 and net.glob_mp.weight.grad.abs().sum() > 0


def test_an_optimizer_saved_before_multiplayer_resumes():
    torch.manual_seed(1)
    old_net = PlayNet(n_cards=8, dim=16, layers=1, heads=2)
    # the old network's parameters: everything but the two registered last
    old_params = [p for n, p in old_net.named_parameters() if n not in ("seat.weight", "glob_mp.weight")]
    old_net.player.weight.data = old_net.player.weight.data[:3].clone()
    opt = torch.optim.AdamW(old_params, lr=1e-4)
    for p in old_params:
        p.grad = torch.ones_like(p)
    opt.step()
    saved = opt.state_dict()
    net = PlayNet(n_cards=8, dim=16, layers=1, heads=2)
    rows = None
    opt2 = torch.optim.AdamW(net.parameters(), lr=1e-4)
    opt2.load_state_dict(pad_optimizer_state(saved, net))
    pad_optimizer(opt2, net, rows)
    m = opt2.state[net.player.weight]["exp_avg"]
    assert m.shape == net.player.weight.shape and not m[3:].any()
    assert torch.equal(opt2.state[net.value.weight]["exp_avg"], opt.state[old_net.value.weight]["exp_avg"])
    for p in net.parameters():
        p.grad = torch.ones_like(p)
    opt2.step()  # the new parameters start fresh moments
    assert opt2.state[net.seat.weight]["step"] == 1


def steps_for(n, results):
    steps = []
    for g in range(len(results)):
        for seat in range(n):
            for v in (0.1, 0.2):
                steps.append({"game": g, "seat": seat, "enc": encode(mp_obs(n=n, me=seat), seat), "action": 1,
                              "logp": -0.7, "value": v})  # fmt: skip
    return steps


def test_rewards_are_win_only_per_seat():
    assert [result_z("p2", s) for s in range(4)] == [-1, -1, 1, -1]
    assert [result_z(r, 0) for r in ("draw", "timeout", "error")] == [0, 0, 0]
    assert result_z("p0", 0) == 1 and result_z("p1", 0) == -1  # 2 players: as before
    arr = to_arrays(steps_for(4, [{"result": "p3"}]), [{"result": "p3"}])
    assert arr["z"].tolist() == [-1, -1, -1, -1, -1, -1, 1, 1]
    adv, ret = gae(arr, lam=1.0)
    # each seat its own trajectory, nothing negated: the winner's last move's advantage is 1 - 0.2
    assert np.isclose(adv[7], 0.8) and np.isclose(adv[1], -1.2)


def test_arrays_mix_seat_counts_and_batch_back():
    two = to_arrays(steps_for(2, [{"result": "p0"}]), [{"result": "p0"}])
    four = to_arrays(steps_for(4, [{"result": "p1"}]), [{"result": "p1"}])
    assert two["globals"].shape[1] == len(GLOBAL_NAMES) and four["globals"].shape[1] == len(ALL_GLOBAL_NAMES)
    arr = concat([two, four])
    assert arr["globals"].shape == (12, len(ALL_GLOBAL_NAMES)) and not arr["globals"][:4, len(GLOBAL_NAMES) :].any()
    assert n_players(arr).tolist() == [2] * 4 + [4] * 8
    assert n_players(two).tolist() == [2] * 4
    x, action, z = batch(arr, np.arange(12))
    assert x["globals"].shape[1] == len(ALL_GLOBAL_NAMES) and x["obj_seat"].max() == 4
    # the 2-player rows' seats come from their zones
    e = encode(mp_obs(n=2), 0)
    assert x["obj_seat"][0, : len(e["zone"])].tolist() == [1 if z in (0, 1, 3, 6, 8) else 0 if z == 5 else 2
                                                          for z in e["zone"]]  # fmt: skip
    net = PlayNet(n_cards=8, dim=16, layers=1, heads=2)
    logits, value = net(x)
    assert value.shape == (12,)


def test_object_caps_differ_by_seat_count():
    two = to_arrays(steps_for(2, [{"result": "p0"}]), [{"result": "p0"}])
    four = to_arrays(steps_for(4, [{"result": "p1"}]), [{"result": "p1"}])
    arr = concat([two, four])
    n2, n4 = np.diff(two["obj_off"])[0], np.diff(four["obj_off"])[0]
    assert n4 > n2
    assert within(arr, n2, n4).tolist() == list(range(12))
    assert within(arr, n2, n2).tolist() == list(range(4))
    assert within(arr, n2 - 1, n4).tolist() == list(range(4, 12))
    assert within(arr, n2).tolist() == list(range(4)), "without the multiplayer cap: one cap for all, as before"


def test_league_seats_rotates_the_network_through_every_seat():
    parts = dict(league_seats(64, ["iter_10.pt"], 4, self_only=True))
    assert sum(parts.values()) == 64
    mixed = [s for s in parts if s.count("net") == 1]
    assert sorted(s.index("net") for s in mixed) == [0, 1, 2, 3] and all(set(s) == {"net", "opp"} for s in mixed)
    assert parts[("net",) * 4] == 64 - 4 * 4
    assert dict(league_seats(20, [], 4, self_only=True)) == {("net",) * 4: 20}
    full = dict(league_seats(96, ["a"], 3))
    assert {k for s in full for k in s} == {"net", "rules", "smart", "opp"} and sum(full.values()) == 96
    with pytest.raises(ValueError):
        league_seats(8, [], 2)


def test_seat_mix_parses_and_splits():
    mix = parse_seat_mix("2:0.4,3:0.2,4:0.4")
    assert mix == {2: 0.4, 3: 0.2, 4: 0.4}
    assert split_games(256, mix) == {2: 103, 3: 51, 4: 102}
    assert sum(split_games(20, mix).values()) == 20
    assert parse_seat_mix("4:1") == {4: 1.0}
    for bad in ("7:1", "2:-1", "2:0", "2:1,2:1"):
        with pytest.raises(ValueError):
            parse_seat_mix(bad)


def test_caps_scale_with_seats_and_two_players_keep_theirs():
    assert pr.seat_caps(2) == (pr.CMD_MAX_TURNS, pr.CMD_MAX_MOVES) == (80, 6000)
    assert pr.seat_caps(3) == (120, 6000) and pr.seat_caps(4) == (160, 6000) and pr.seat_caps(6) == (240, 9000)
    assert pr.seat_scale(2) == 1 and pr.game_time_scale(2) == 1 and pr.game_time_scale(4) == 4


class SeatGame:
    """A stand-in n-seat game: every seat passes in turn; after `moves` moves seat `winner` has won."""

    def __init__(self, n, winner=1, moves=8):
        self.n, self.k, self.turn, self.winner, self.moves = n, 0, 1, winner, moves
        self.n_players = n

    def is_over(self):
        return self.k >= self.moves

    def result(self):
        return f"p{self.winner}"

    def placements(self):
        return [2 if p != self.winner else 1 for p in range(self.n)]

    def to_act(self):
        return self.k % self.n

    def observation(self, who):
        return mp_obs(n=self.n, me=who)

    def legal_actions(self):
        return self.observation(self.to_act())["legal_actions"]

    def baseline(self):
        return 0

    def pending(self):
        return "Priority"

    def events(self, since=0):
        return []

    def step(self, i):
        self.k += 1
        if self.k % self.n == 0:
            self.turn += 1


def test_run_games_plays_n_seat_jobs_with_per_seat_records(monkeypatch):
    monkeypatch.setattr(pr, "PLAY_FORMAT", "commander")
    monkeypatch.setattr(pr, "new_game_seats", lambda decks, s, f: SeatGame(len(decks), winner=s % len(decks)))
    torch.manual_seed(0)
    net = PlayNet(n_cards=8, dim=16, layers=1, heads=2).eval()
    jobs = [("d0", "d1", "d2", "d3", 5, 0), ("d0", "d1", "d2", "d3", 6, 1)]
    out = pr.run_games(net, jobs, seats=("net", "rules", "net", "net"), game_s=0)
    assert [r["result"] for r in out["results"]] == ["p1", "p2"]
    assert out["results"][0]["placements"] == [2, 1, 2, 2]
    assert {(s["game"], s["seat"]) for s in out["steps"]} == {(g, s) for g in (0, 1) for s in (0, 2, 3)}
    assert all(len(s["enc"]["globals"]) == len(ALL_GLOBAL_NAMES) for s in out["steps"])
    summ = out["results"][0]["summary"]
    assert summ["end_reason"] == "last_standing" and len(summ["max_permanents"]) == 4
    arr = to_arrays(out["steps"], out["results"])
    won = arr["z"][arr["game"] == 0]
    assert set(won.tolist()) == {-1}  # game 0 went to seat 1, the rules player


def test_n_seat_caps_apply(monkeypatch):
    monkeypatch.setattr(pr, "PLAY_FORMAT", "commander")
    monkeypatch.setattr(pr, "new_game_seats", lambda decks, s, f: SeatGame(len(decks), moves=10**9))
    out = pr.run_games(None, [("a", "b", "c", "d", 1, 0)], seats=("rules",) * 4, game_s=0)
    r = out["results"][0]
    assert r["result"] == "timeout" and r["turn"] == pr.seat_caps(4)[0] + 1 and r["moves"] == 4 * 160


def test_search_is_refused_with_more_than_two_seats(monkeypatch):
    monkeypatch.setattr(pr, "PLAY_FORMAT", "commander")
    with pytest.raises(ValueError, match="2-player only"):
        pr.run_games(None, [("a", "b", "c", 1, 0)], seats=("search", "rules", "rules"))
    with pytest.raises(ValueError, match="2-player only"):
        pr.run_games(None, [("a", "b", "c", 1, 0)], seats=("net", "rules", "rules"), search_train=object())
    from bolt import search

    with pytest.raises(ValueError, match="2-player only"):
        search.choose(None, SeatGame(3), 0)


def test_jobs_must_agree_with_the_seats(monkeypatch):
    with pytest.raises(ValueError):
        pr.run_games(None, [("a", "b", 1, 0), ("a", "b", "c", 1, 0)], seats=("net", "net"))
    with pytest.raises(ValueError):
        pr.run_games(None, [("a", "b", "c", 1, 0)], seats=("net", "net"))


def test_n_seat_games_are_commander_only(monkeypatch):
    monkeypatch.setattr(pr, "PLAY_FORMAT", "limited")
    with pytest.raises(ValueError, match="Commander only"):
        pr.new_game_seats([[1], [2], [3]], 1, 0)


from test_train_stop import trainer  # noqa: E402, F401 - the fixture


def test_the_trainer_plays_a_seat_mix(trainer, monkeypatch):  # noqa: F811
    import json
    import sys

    t, made, s3, tmp_path = trainer
    monkeypatch.setattr(pr, "PLAY_FORMAT", "commander")
    monkeypatch.setattr(t, "COMMANDER", True)
    monkeypatch.setattr(t, "deck_sets", lambda: ([([0], [1])] * 5, [([0], [1])] * 5))
    monkeypatch.setattr(pr, "new_game", lambda a, b, s, f: SeatGame(2, winner=s % 2))
    monkeypatch.setattr(pr, "new_game_seats", lambda decks, s, f: SeatGame(len(decks), winner=s % len(decks)))
    layouts = []

    def in_process(net, jobs, stop=None, workers=1, chunk=None, **kw):
        layouts.append(tuple(kw["seats"]))
        return pr._worker((pr._state(net), jobs, {**kw, "opp_net": pr._state(kw.get("opp_net")), "game_s": 0}))

    monkeypatch.setattr(t, "run_parallel", in_process)
    argv = [*sys.argv[:7], "2", *sys.argv[8:], "--past-every", "1", "--seat-mix", "2:0.5,4:0.5", "--games", "64"]
    monkeypatch.setattr(sys, "argv", argv)
    t.main()
    assert ("net",) * 4 in layouts and ("net", "net") in layouts
    # iteration 2 (a past checkpoint by then): the network in each seat against three past checkpoints
    assert {s.index("net") for s in layouts if len(s) == 4 and s.count("opp") == 3} == {0, 1, 2, 3}
    rows = json.loads((tmp_path / "results" / "ppo_play_stoptest.json").read_text())["history"]
    assert len(rows) == 2 and all(r["decisions"] > 0 for r in rows)
    assert "won_self4" in rows[0] and "won_self" in rows[0] and "won_by_seat" in rows[0]
    assert len(rows[0]["won_by_seat"]["4"]) == 4
    assert "won_opp4" in rows[1]
    games = [json.loads(x) for x in (tmp_path / "results" / "games_stoptest.jsonl").read_text().splitlines()]
    four = [g for g in games if len(g["seats"]) == 4]
    assert four and all(len(g["decks"]) == 4 and len(g["placements"]) == 4 for g in four)
    assert {g["result"] for g in four} <= {"p0", "p1", "p2", "p3"}


def test_the_trainer_refuses_lookahead_with_more_seats(trainer, monkeypatch):  # noqa: F811
    import sys

    t, *_ = trainer
    monkeypatch.setattr(t, "COMMANDER", True)
    monkeypatch.setattr(sys, "argv", [*sys.argv, "--seat-mix", "2:1,3:1", "--search-frac", "0.1"])
    with pytest.raises(SystemExit, match="2-player only"):
        t.main()


def test_pending_kinds_name_the_multiplayer_decisions():
    from bolt.play_ppo import pending_kinds

    acts = [("ChoosePlayer", 1, -1, -1), ("ChoosePlayer", 2, -1, -1)]
    dec = {"kind": "ChooseOpponent", "purpose": "AttackTarget"}
    rows = [encode(mp_obs(n=4, pending=("Decide", 0), decision=dec, actions=acts), 0)["globals"],
            encode(mp_obs(n=4), 0)["globals"], encode(mp_obs(n=2), 0)["globals"] + [0.0] * len(MP_GLOBAL_NAMES)]  # fmt: skip
    assert pending_kinds(rows) == ["ChooseOpponent", "Priority", "Priority"]
    assert pending_kinds(encode(mp_obs(n=2), 0)["globals"]) == ["Priority"]


def test_attack_player_encodes_as_attack_plus_the_defenders_relative_seat():
    acts = [("AttackPlayer", 20, 1, -1), ("AttackPlayer", 20, 3, -1), ("FinishAttacks", -1, -1, -1)]
    o = mp_obs(n=4, me=0, pending=("DeclareAttackers", 0), actions=acts)
    o["legal_cards"] = [(4, -1, -1), (4, -1, -1), (-1, -1, -1)]
    e = encode(o, 0)
    assert e["act_kind"][:2] == [KINDS.index("Attack")] * 2 and e["act_kind"][2] == KINDS.index("FinishAttacks")
    assert e["act_player"] == [2, 4, 0]
    assert e["act_num"][:2] == [[0.0, 0.0]] * 2  # the seat is a player, not a number
    me_field = e["obj_id"].index(20)
    assert e["act_ptr"][:2] == [[me_field, -1, -1]] * 2 and e["act_card"][0] == [5, 0, 0]
    # exactly a 1v1 Attack's encoding but for act_player
    two = mp_obs(n=2, pending=("DeclareAttackers", 0), actions=[("Attack", 20, -1, -1)])
    two["legal_cards"] = [(4, -1, -1)]
    e2 = encode(two, 0)
    assert (e2["act_kind"][0], e2["act_num"][0], e2["act_card"][0], e2["act_player"][0]) == (
        e["act_kind"][0], e["act_num"][0], e["act_card"][0], 0)  # fmt: skip
    assert len(KINDS) == 34, "no kind was added: the unknown-kind index (len(KINDS)) doesn't move"


def test_myriad_copy_goes_through_decide_with_its_player_on_yes():
    dec = {"kind": "MyriadCopy", "source": [7, 1], "player": 2}
    o = mp_obs(n=4, me=3, pending=("Decide", 3), decision=dec, actions=[("Yes", -1, -1, -1), ("No", -1, -1, -1)])
    e = encode(o, 3)
    g = g_of(e)
    assert g["pending_Decide"] == 1 and g["pending_MyriadCopy"] == 1 and g["pending_ChooseOpponent"] == 0
    assert e["act_kind"] == [KINDS.index("Yes"), KINDS.index("No")] and e["act_player"] == [4, 0]
    from bolt.play_ppo import pending_kinds

    assert pending_kinds(e["globals"]) == ["MyriadCopy"]
    assert MP_GLOBAL_NAMES[-1] == "pending_MyriadCopy", "appended last: earlier multiplayer checkpoints line up"


def test_a_checkpoint_from_the_first_multiplayer_layout_loads_and_plays_identically():
    """mp-3b e185088e (the desktop's cmd_mp_1) saved glob_mp with one column fewer (no pending_MyriadCopy)."""
    torch.manual_seed(5)
    net = PlayNet(n_cards=8, dim=16, layers=1, heads=2)
    with torch.no_grad():
        net.glob_mp.weight.normal_()
        net.seat.weight.normal_()
    old = {k: v.clone() for k, v in net.state_dict().items()}
    old["glob_mp.weight"] = old["glob_mp.weight"][:, :-1]
    with torch.no_grad():
        net.glob_mp.weight[:, -1] = 0
    loaded = load_checkpoint({"config": net.config, "model": old}).eval()
    x = collate([encode(mp_obs(n=4), 0), encode(mp_obs(n=3, me=1), 1), encode(mp_obs(n=2), 0)])
    with torch.no_grad():
        (la, va), (lb, vb) = net.eval()(x), loaded(x)
    assert torch.equal(la, lb) and torch.equal(va, vb)


def test_multi_combat_reaches_three_plus_seat_games_only(monkeypatch):
    monkeypatch.setattr(pr, "PLAY_FORMAT", "commander")
    made = []

    def seats_game(decks, s, f, multi_combat=False):
        made.append(("seats", len(decks), multi_combat))
        return SeatGame(len(decks), moves=4)

    def two_game(a, b, s, f):
        made.append(("two", 2, None))
        return SeatGame(2, moves=4)

    monkeypatch.setattr(pr, "new_game_seats", seats_game)
    monkeypatch.setattr(pr, "new_game", two_game)
    pr.run_games(None, [("a", "b", "c", "d", 1, 0)], seats=("rules",) * 4, game_s=0, multi_combat=True)
    pr.run_games(None, [("a", "b", "c", "d", 1, 0)], seats=("rules",) * 4, game_s=0)
    pr.run_games(None, [("a", "b", 1, 0)], seats=("rules",) * 2, game_s=0, multi_combat=True)
    assert made == [("seats", 4, True), ("seats", 4, False), ("two", 2, None)]


def test_the_multi_combat_job_parses_and_keeps_cmd_mp_1s_settings():
    import json
    from pathlib import Path

    jobs = Path(__file__).resolve().parents[1] / "jobs"

    def job(name):  # the farm moves superseded jobs to jobs/retired/ before it starts
        path = jobs / name if (jobs / name).exists() else jobs / "retired" / name
        return json.loads(path.read_text())["cmd"]

    one, two = job("cmd_mp_1.json"), job("cmd_mp_2.json")
    assert "--multi-combat" in two and "--multi-combat" not in one
    strip = {"--name", "--init-state"}

    def flags(cmd):
        return [x for i, x in enumerate(cmd) if x not in strip and (i == 0 or cmd[i - 1] not in strip)]

    assert [x for x in flags(two) if x != "--multi-combat"] == flags(one)
