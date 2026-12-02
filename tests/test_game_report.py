"""scripts/game_report.py on a synthetic game log."""

import json

from game_report import load, report


def test_per_deck_rows_and_cards_by_win_rate_when_cast(tmp_path):
    rows = []
    for g in range(10):  # deck 0 (A) wins 7 of 10 against deck 1 (B); card 3 is in all of A's wins
        a_wins = g < 7
        rows.append({"iter": 1, "phase": "self", "deck_a": {"key": 0, "commander": "A"},
                     "deck_b": {"key": 1, "commander": "B"}, "result": "p0" if a_wins else "p1", "turn": 10 + g,
                     "end_reason": "life" if g else "commander_damage",
                     "cards_played": [[[2, 3]] if a_wins else [[2, 4]], [[1, 8]]]})  # fmt: skip
    path = tmp_path / "games.jsonl"
    path.write_text("".join(json.dumps(r) + "\n" for r in rows) + json.dumps({**rows[0], "phase": "eval_rules"}) + "\n")
    out = report(load(path, ["self"]), names=[f"card{i}" for i in range(10)], min_casts=3)
    a, b = out[0], out[1]
    assert a["name"] == "A" and a["games"] == 10 and abs(a["win_rate"] - 0.7) < 1e-9 and b["win_rate"] == 0.3
    assert a["avg_win_turn"] == sum(range(10, 17)) / 7
    assert a["ends"] == {"life": 9, "commander_damage": 1}
    assert a["best"][0] == ("card3", 7, 1.0, 1.0), "won all 7 games it was cast, none of the 3 without"
    assert a["best"][-1] == ("card4", 3, 0.0, -1.0)
    assert b["best"] == [], "card8 is in every game: no games without it to compare"
    assert len(load(path)) == 11


def test_the_log_rotates_daily_to_gzip_and_the_report_reads_both(tmp_path, monkeypatch):
    import os
    import sys
    from pathlib import Path

    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
    import train_ppo_play as t

    monkeypatch.setattr(t, "PLAY_SET", None)
    log = t.GameLog(tmp_path / "games_run.jsonl", [[1], [2]])
    r = {"result": "p0", "turn": 5, "moves": 40}
    log.write(1, "self", [(0, 1)], [("a", "b", 7, 0)], ("net", "net"), [r])
    os.utime(log.path, (1_700_000_000, 1_700_000_000))  # written on an earlier day (2023-11-14)
    log.write(2, "self", [(1, 0)], [("b", "a", 8, 1)], ("net", "net"), [r])
    archives = sorted(tmp_path.glob("games_run.*.jsonl.gz"))
    assert len(archives) == 1 and log.path.exists()
    rows = load([*archives, log.path])
    assert [x["iter"] for x in rows] == [1, 2]
    assert log.rotate() is None, "today's file stays"


def test_lift_keeps_an_every_game_land_near_zero():
    rows = []
    for g in range(20):  # deck 0 wins 10 of 20; it plays Forest (1) every game, Bolt (2) in 8 of its 10 wins
        won = g < 10
        cast = [[1, 1]] + ([[3, 2]] if (won and g < 8) or g in (18, 19) else [])
        rows.append({"phase": "self", "deck_a": {"key": 0}, "deck_b": {"key": 1}, "result": "p0" if won else "p1",
                     "turn": 9, "cards_played": [cast, []]})  # fmt: skip
    rows.append({**rows[0], "cards_played": [[[2, 5]], []]})  # one game without Forest
    a = report(rows, names=["c0", "Forest", "Bolt", "c3", "c4", "c5"], min_casts=1)[0]
    lifts = {n: lift for n, _g, _w, lift in a["best"]}
    assert lifts["Bolt"] > 0.5 and abs(lifts["Forest"]) < 0.6


def test_two_decks_with_one_commander_stay_apart_by_their_deck_file_label(tmp_path, monkeypatch):
    """Kenrith cEDH (NL 3480) and Kenrith casual (NL 426) share a commander (2026-12-01): the game log carries
    each line's label, and the report names decks by it."""
    import sys
    from pathlib import Path

    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
    import train_ppo_play as t

    deck_file = tmp_path / "decks.txt"
    deck_file.write_text("5 | 1 2 3 # Adam: Kenrith cEDH\n5 | 1 2 4 # Adam: Kenrith casual\n")
    monkeypatch.setattr(t, "PLAY_SET", None)
    monkeypatch.setattr(t, "COMMANDER", True)
    monkeypatch.setattr(t, "DECKS", deck_file)
    log = t.GameLog(tmp_path / "games_run.jsonl", [([5], [1, 2, 3]), ([5], [1, 2, 4])])
    log.write(1, "self", [(0, 1)], [("a", "b", 7, 0)], ("net", "net"), [{"result": "p0", "turn": 5, "moves": 40}])
    rows = load(log.path)
    assert rows[0]["deck_a"]["label"] == "Adam: Kenrith cEDH" and rows[0]["deck_b"]["label"] == "Adam: Kenrith casual"
    out = report(rows, names=[], min_casts=1)
    assert out[0]["name"] == "Adam: Kenrith cEDH" and out[1]["name"] == "Adam: Kenrith casual"
