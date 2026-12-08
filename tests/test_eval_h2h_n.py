"""scripts/eval_h2h_n.py: seatings, scoring, block summaries, and whole runs over a stand-in run_parallel."""

import importlib.util
import json
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("eval_h2h_n", ROOT / "scripts" / "eval_h2h_n.py")
H = importlib.util.module_from_spec(spec)
spec.loader.exec_module(H)


def test_seatings_rotate_the_candidate_and_cover_every_mixed_table():
    assert H.seatings(4, "field") == [("net", "opp", "opp", "opp"), ("opp", "net", "opp", "opp"),
                                      ("opp", "opp", "net", "opp"), ("opp", "opp", "opp", "net")]  # fmt: skip
    mixed = ["".join("A" if x == "net" else "B" for x in s) for s in H.seatings(4, "mixed")]
    assert sorted(mixed) == ["AABB", "ABAB", "ABBA", "BAAB", "BABA", "BBAA"]
    assert len(H.seatings(3, "mixed")) == 3 and len(H.seatings(6, "mixed")) == 20
    assert H.fair_share(H.seatings(4, "mixed")[0]) == 0.5 and H.fair_share(H.seatings(4, "field")[0]) == 0.25


def test_scores_and_fair_share_for_undecided_games():
    s = ("opp", "net", "opp", "net")
    assert [H.game_score(f"p{k}", s) for k in range(4)] == [0.0, 1.0, 0.0, 1.0]
    assert H.game_score("draw", s) == 0.5 and H.game_score("timeout", ("net", "opp", "opp")) == pytest.approx(1 / 3)
    assert H.game_score("p1", ("opp", "net")) == 1.0 and H.game_score("error", ("opp", "net")) == 0.5


def test_summary_uses_blocks_as_the_unit():
    out = H.summarize([[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0]], 0.25)
    assert out["score"] == pytest.approx(2 / 12, abs=1e-4) and out["edge"] == pytest.approx(2 / 12 - 0.25, abs=1e-4)
    assert out["blocks"] == 3 and out["games"] == 12 and out["a_wins"] == 2 and out["b_wins"] == 10
    assert out["ci95"][0] < out["score"] < out["ci95"][1]


def test_tables_are_seeded_and_use_distinct_decks():
    t = H.tables(68, 4, 50, 41_000)
    assert t == H.tables(68, 4, 50, 41_000) and t != H.tables(68, 4, 50, 41_001)
    assert all(len(set(ds)) == 4 and all(0 <= d < 68 for d in ds) and 0 <= f < 4 for ds, _s, f in t)


def test_game_counts_for_the_same_power():
    # 95% half-width 0.04 (a 600-game 1v1's naive per-game interval): 600 games at 2A+2B like 1v1, fewer in the field
    assert H.games_for(2, "mixed", 0.04) == H.games_for(4, "mixed", 0.04) == 601
    assert H.games_for(4, "field", 0.04) == 451


def fake_run_parallel(calls):
    def run(net, jobs, seats, **kw):
        calls.append((tuple(seats), len(jobs), kw))
        # A wins whenever it sits in seat 0 or seat 1; otherwise B in seat 0 wins; seed % 7 == 0 is a draw
        res = []
        for job in jobs:
            seed = job[-2]
            if seed % 7 == 0:
                res.append({"result": "draw"})
            else:
                k = next((i for i in (0, 1) if seats[i] == "net"), 0)
                res.append({"result": f"p{k}"})
        return {"results": res}

    return run


def test_a_four_seat_mixed_run(tmp_path):
    calls = []
    out = H.main(["--a", "A.pt", "--b", "B.pt", "--seats", "4", "--mode", "mixed", "--blocks", "10", "--out",
                  str(tmp_path), "--name", "t", "--no-lock", "--multi-combat"],
                 run_parallel=fake_run_parallel(calls), load=lambda p: p)  # fmt: skip
    assert len(calls) == 6 and all(n == 10 and kw["opp_net"] == "B.pt" and kw["multi_combat"] for _s, n, kw in calls)
    assert all(kw["sample"] is False and kw["record"] == () for *_x, kw in calls)
    o = out["overall"]
    assert o["games"] == 60 and o["fair"] == 0.5 and o["blocks"] == 10
    # A sits in seat 0 or 1 in 5 of the 6 seatings (all but BBAA)
    draws = sum(1 for _ds, seed, _f, _b in out["block_log"] if seed % 7 == 0)
    assert o["score"] == pytest.approx(((10 - draws) * 5 + draws * 6 * 0.5) / 60, abs=1e-4)
    assert json.loads((tmp_path / "t.json").read_text())["seatings"] == out["seatings"]


def test_a_four_seat_field_run_reports_per_deck(tmp_path):
    calls = []
    out = H.main(["--a", "A.pt", "--b", "B.pt", "--seats", "4", "--mode", "field", "--blocks", "5", "--out",
                  str(tmp_path), "--name", "f", "--no-lock"], run_parallel=fake_run_parallel(calls),
                 load=lambda p: p)  # fmt: skip
    assert len(calls) == 4 and out["overall"]["games"] == 20 and out["overall"]["fair"] == 0.25
    assert sum(v["games"] for v in out["per_deck"].values()) == 20
    assert out["per_seating"]["ABBB"]["games"] == 5


def test_the_1v1_mode_is_eval_h2h(tmp_path):
    spec2 = importlib.util.spec_from_file_location("eval_h2h", ROOT / "scripts" / "eval_h2h.py")
    E = importlib.util.module_from_spec(spec2)
    spec2.loader.exec_module(E)
    calls = []
    out = H.main(["--a", "A.pt", "--b", "B.pt", "--seats", "2", "--seeds", "3", "--out", str(tmp_path), "--name",
                  "p", "--no-lock"], run_parallel=fake_run_parallel(calls), load=lambda p: p)  # fmt: skip
    assert [c[0] for c in calls] == [("net", "opp"), ("opp", "net")] and calls[0][1] == 18
    pairs = [(x, y) for *_l, x, y in out["pair_log"]]
    assert out["overall"] == E.summarize(pairs) and set(out["overall"]) >= {"score", "se", "ci95", "pairs", "games"}
    assert len(out["per_deck"]) == 6


def test_the_heavy_lock_waits_and_releases(tmp_path):
    lock = tmp_path / "lock"
    with H.HeavyLock("me", lock, poll=0.01):
        assert (lock / "owner").read_text() == "me\n"
    assert not lock.exists()


def test_both_modes_with_the_zero_shot_reference(tmp_path):
    calls = []
    out = H.main(["--a", "A.pt", "--b", "B.pt", "--seats", "4", "--mode", "both", "--b-pilot", "zero", "--blocks", "3",
                  "--multi-combat", "--out", str(tmp_path), "--no-lock"],
                 run_parallel=fake_run_parallel(calls), load=lambda p: p)  # fmt: skip
    assert len(calls) == 4 + 6
    assert all("opp" not in s and s.count("zero") == 4 - s.count("net") for s, _n, _kw in calls)
    assert all(kw["zero_net"] == "B.pt" and "opp_net" not in kw and kw["multi_combat"] for *_x, kw in calls)
    assert out["field"]["overall"]["games"] == 12 and out["mixed"]["overall"]["games"] == 18
    assert out["field"]["seatings"][0] == "ABBB" and out["b_pilot"] == "zero"
    assert (tmp_path / "h2h4_both_zero_A_vs_B.json").exists()
    assert H.n_games(H.parser().parse_args(["--a", "x", "--b", "y", "--mode", "both", "--blocks", "100"])) == 1000
