"""The farm's per-game replay record (Bolt TV, 2026-12-04): run_games' end summary carries every chosen action and
the life totals at each turn's start, and the game replays exactly from its seed and those actions."""

from pathlib import Path

import pytest

from bolt import play_runner as pr

ROOT = Path(__file__).resolve().parents[1]
DECKS = ROOT / "handoff" / "cmd" / "playable_decks.txt"


def test_actions_round_trip_through_their_text_form():
    acts = [0, 1, 9, 10, 35, 36, 37, 100, 1295, 1296, 0]
    text = pr.encode_actions(acts)
    assert pr.decode_actions(text) == acts
    assert pr.encode_actions([0, 5, 12]) == "05c"  # one character a move below 36


@pytest.mark.skipif(not DECKS.exists(), reason="no Commander deck file")
def test_a_recorded_commander_game_replays_exactly(monkeypatch):
    be = pytest.importorskip("bolt_engine")
    from bolt import cmd_decks

    monkeypatch.setattr(pr, "PLAY_FORMAT", "commander")
    monkeypatch.setattr(pr, "PLAY_SET", "CMD")
    decks = cmd_decks.read(DECKS)
    jobs = [(decks[0], decks[5], 4242, 0), (decks[46 % len(decks)], decks[3], 777, 1)]
    out = pr.run_games(None, jobs, seats=("rules", "rules"))["results"]
    for (a, b, seed, first), r in zip(jobs, out, strict=True):
        s = r["summary"]
        acts = pr.decode_actions(s["actions"])
        assert len(acts) == r["moves"] > 0
        assert s["life_by_turn"][0][1:] == [40, 40] and [t for t, *_ in s["life_by_turn"]] == sorted(
            t for t, *_ in s["life_by_turn"]
        )
        g = pr.new_game(a, b, seed, first)
        for i in acts:
            g.step(i)
        assert (g.result() if g.is_over() else "timeout") == r["result"]
        assert g.turn == r["turn"]
        assert [p["life"] for p in g.observation(0)["players"]] == s["life"]
    assert be is not None
