"""Multiplayer phase 3b on the real engine: 3- and 4-seat Commander games (be.Game.commander_seats, lane L1) encode
at every decision for every seat, the farm's network plays them, and run_games records every seat. Skipped on an
engine without commander_seats."""

import os
from pathlib import Path

import pytest
import torch

be = pytest.importorskip("bolt_engine")
if not hasattr(be.Game, "commander_seats"):
    pytest.skip("this engine has no multiplayer games (bolt_engine.Game.commander_seats)", allow_module_level=True)

from bolt import play_runner as pr  # noqa: E402
from bolt.cmd_decks import read  # noqa: E402
from bolt.play_encoding import ALL_GLOBAL_NAMES, FEATS, MAX_SEATS, collate, encode  # noqa: E402
from bolt.play_net import PlayNet, load_checkpoint  # noqa: E402

DECKS = Path(__file__).resolve().parents[1] / "handoff" / "cmd" / "playable_decks.txt"
CKPT = Path(os.environ.get("BOLT_MP_CKPT", str(Path.home() / "bolt-handoff/merger/mp/cmd_play_1_iter_3918.pt")))


def table(n, seed):
    decks = read(DECKS)
    picked = [decks[(11 * seed + 5 * k) % len(decks)] for k in range(n)]
    return be.Game.commander_seats([d[1] for d in picked], [d[0] for d in picked], seed, first=seed % n, set="CMD")


@pytest.mark.parametrize("n", [3, 4])
def test_real_n_seat_positions_encode_for_every_seat(n):
    g = table(n, 7)
    assert g.n_players == n
    seen, kinds = set(), set()
    encs = []
    for _ in range(3000):
        if g.is_over():
            break
        who = g.to_act()
        o = g.observation(who)
        assert len(o["players"]) == n and all("left" in p and "placement" in p for p in o["players"])
        if len(o["legal_actions"]) > 1:
            e = encode(o, who, "CMD")
            assert len(e["globals"]) == len(ALL_GLOBAL_NAMES) and all(len(f) == len(FEATS) for f in e["feats"])
            assert len(e["obj_seat"]) == len(e["card"]) and all(0 <= s <= MAX_SEATS for s in e["obj_seat"])
            assert all(0 <= p <= MAX_SEATS for p in e["act_player"])
            encs.append(e)
            seen.add(who)
            kinds.add(o["pending"][0])
        g.step(g.baseline())
    assert seen == set(range(n)), "every seat decides"
    with torch.no_grad():
        logits, value = PlayNet(n_cards=len(be.card_names("CMD")), dim=16, layers=1, heads=2)(collate(encs[:64]))
    assert torch.isfinite(value).all()


def test_a_finished_game_has_a_seat_result_and_placements():
    for seed in range(6):
        g = table(4, seed)
        for _ in range(20_000):
            if g.is_over():
                break
            g.step(g.baseline())
        if g.is_over():
            r = g.result()
            assert r == "draw" or r in {f"p{k}" for k in range(4)}
            places = list(g.placements())
            assert len(places) >= 4
            if r != "draw":
                assert places[int(r[1])] == 1
            return
    pytest.skip("no 4-seat rules game finished within the move budget")


@pytest.mark.skipif(not CKPT.exists(), reason=f"no farm checkpoint at {CKPT}")
def test_the_farm_network_plays_four_seat_games_and_every_seat_is_recorded(monkeypatch):
    monkeypatch.setattr(pr, "PLAY_FORMAT", "commander")
    monkeypatch.setattr(pr, "PLAY_SET", "CMD")
    net = load_checkpoint(CKPT, set_name="CMD").eval()
    decks = read(DECKS)
    jobs = [(*(decks[(3 * s + k) % len(decks)] for k in range(4)), 500 + s, s % 4) for s in range(2)]
    out = pr.run_games(net, jobs, seats=("net",) * 4)
    for r in out["results"]:
        assert r["result"] in {"p0", "p1", "p2", "p3", "draw", "timeout"}
        if r["result"].startswith("p"):
            assert r["placements"][int(r["result"][1])] == 1
    assert {s["seat"] for s in out["steps"]} == {0, 1, 2, 3}


def test_a_real_attack_target_choice_encodes_as_relative_seat_moves():
    from bolt.play_encoding import KINDS

    for seed in range(8):
        g = table(4, seed)
        for _ in range(20_000):
            if g.is_over():
                break
            who = g.to_act()
            o = g.observation(who)
            if (o.get("decision") or {}).get("kind") == "ChooseOpponent":
                e = encode(o, who, "CMD")
                gl = dict(zip(e["global_names"], e["globals"], strict=True))
                assert gl["pending_ChooseOpponent"] == 1 and gl["pending_Decide"] == 1
                assert gl["choosing_attack_target"] == float(o["decision"].get("purpose") == "AttackTarget")
                players = [a for _k, a, _b, _c in o["legal_actions"]]
                assert e["act_kind"] == [KINDS.index("TargetPlayer")] * len(players)
                assert e["act_player"] == [1 + (q - who) % 4 for q in players] and 1 not in e["act_player"]
                return
            g.step(g.baseline())
    pytest.skip("no ChooseOpponent decision came up")
