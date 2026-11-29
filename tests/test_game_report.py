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
    assert a["best"][0] == ("card3", 7, 1.0) and ("card4", 3, 0.0) in a["best"]
    assert b["best"] == [("card8", 10, 0.3)] and a["worst"] == []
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
