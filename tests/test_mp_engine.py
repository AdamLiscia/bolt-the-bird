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
from bolt.play_encoding import (  # noqa: E402
    ALL_GLOBAL_NAMES,
    FEATS,
    KINDS,  # noqa: E402
    MAX_SEATS,
    collate,
    encode,
)
from bolt.play_net import PlayNet, load_checkpoint  # noqa: E402

KINDS_ATTACK = KINDS.index("Attack")

DECKS = Path(__file__).resolve().parents[1] / "handoff" / "cmd" / "playable_decks.txt"
CKPT = Path(os.environ.get("BOLT_MP_CKPT", str(Path.home() / "bolt-handoff/merger/mp/cmd_play_1_iter_3918.pt")))


def table(n, seed, **kw):
    decks = read(DECKS)
    picked = [decks[(11 * seed + 5 * k) % len(decks)] for k in range(n)]
    return be.Game.commander_seats([d[1] for d in picked], [d[0] for d in picked], seed, first=seed % n, set="CMD",
                                   **kw)  # fmt: skip


def multi_combat_supported() -> bool:
    try:
        table(3, 0, multi_combat=True)
    except TypeError:
        return False
    return True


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


needs_multi_combat = pytest.mark.skipif(not multi_combat_supported(), reason="engine without multi_combat (phase 1c)")


@needs_multi_combat
def test_multi_combat_positions_encode_for_every_seat():
    from bolt.play_encoding import KINDS

    attack, seen = 0, set()
    for seed in range(3):
        g = table(4, seed, multi_combat=True)
        for _ in range(20_000):
            if g.is_over():
                break
            who = g.to_act()
            o = g.observation(who)
            if len(o["legal_actions"]) > 1:
                e = encode(o, who, "CMD")
                seen.add(who)
                assert len(e["globals"]) == len(ALL_GLOBAL_NAMES)
                assert len(KINDS) not in e["act_kind"] or any(a[0] == "TapForMana" for a in o["legal_actions"])
                for (k, _a, b, _c), kind, pl, num in zip(o["legal_actions"], e["act_kind"], e["act_player"],
                                                         e["act_num"], strict=True):  # fmt: skip
                    if k == "AttackPlayer":
                        attack += 1
                        assert kind == KINDS.index("Attack") and pl == 1 + (b - who) % 4 and pl != 1
                        assert num == [0.0, 0.0]
            g.step(g.baseline())
    assert seen == {0, 1, 2, 3} and attack > 0


@needs_multi_combat
@pytest.mark.skipif(not CKPT.exists(), reason=f"no farm checkpoint at {CKPT}")
def test_the_farm_network_plays_multi_combat_four_seat_games_without_errors(monkeypatch):
    monkeypatch.setattr(pr, "PLAY_FORMAT", "commander")
    monkeypatch.setattr(pr, "PLAY_SET", "CMD")
    real = pr.new_game_seats

    def multi(decks, seed, first):
        return be.Game.commander_seats([d[1] for d in decks], [d[0] for d in decks], seed, first=first, set="CMD",
                                       multi_combat=True)  # fmt: skip

    monkeypatch.setattr(pr, "new_game_seats", multi)
    net = load_checkpoint(CKPT, set_name="CMD").eval()
    decks = read(DECKS)
    jobs = [(*(decks[(7 * s + 3 * k) % len(decks)] for k in range(4)), 900 + s, s % 4) for s in range(3)]
    out = pr.run_games(net, jobs, seats=("net",) * 4)
    assert real is not multi
    assert [r["result"] for r in out["results"] if r["result"] in ("error", "timeout")] == []
    assert {s["seat"] for s in out["steps"]} == {0, 1, 2, 3}
    assert any(KINDS_ATTACK in s["enc"]["act_kind"] for s in out["steps"])


@needs_multi_combat
def test_a_multi_combat_job_offers_attack_player_moves(monkeypatch):
    monkeypatch.setattr(pr, "PLAY_FORMAT", "commander")
    monkeypatch.setattr(pr, "PLAY_SET", "CMD")
    decks = read(DECKS)
    seen = {True: 0, False: 0}
    for mc in (True, False):
        for s in range(2):
            g = pr.start_game((*(decks[(5 * s + k) % len(decks)] for k in range(4)), 40 + s, 0), multi_combat=mc)
            for _ in range(20_000):
                if g.is_over():
                    break
                o = g.observation(g.to_act())
                seen[mc] += sum(a[0] == "AttackPlayer" for a in o["legal_actions"])
                g.step(g.baseline())
    assert seen[True] > 0 and seen[False] == 0


@needs_multi_combat
@pytest.mark.skipif(not CKPT.exists(), reason=f"no farm checkpoint at {CKPT}")
def test_a_zero_shot_reference_seat_plays_multi_combat_games(monkeypatch):
    pytest.importorskip("bolt.mp_zero_shot")
    monkeypatch.setattr(pr, "PLAY_FORMAT", "commander")
    monkeypatch.setattr(pr, "PLAY_SET", "CMD")
    monkeypatch.setenv("BOLT_PLAY_SET", "CMD")
    net = load_checkpoint(CKPT, set_name="CMD").eval()
    decks = read(DECKS)
    jobs = [(*(decks[(9 * s + 2 * k) % len(decks)] for k in range(4)), 700 + s, s % 4) for s in range(2)]
    out = pr.run_games(net, jobs, seats=("zero", "net", "zero", "zero"), sample=False, record=(), zero_net=net,
                       multi_combat=True)  # fmt: skip
    assert [r["result"] for r in out["results"] if r["result"] in ("error", "timeout")] == []
    assert out["steps"] == []
