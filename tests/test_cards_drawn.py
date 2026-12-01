"""cards_drawn on the real engine (Commander, CMD decks), and game_report's per-card table on a synthetic log, an
old-format log and the real games. Skipped on an engine without the CMD set."""

import collections
import sys
from pathlib import Path

import pytest

be = pytest.importorskip("bolt_engine")
try:
    be.card_names("CMD")
except TypeError:
    pytest.skip("this engine has no card sets", allow_module_level=True)

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))

from game_report import card_table, format_cards, report  # noqa: E402

import bolt.play_runner as pr  # noqa: E402
from bolt.cmd_decks import read  # noqa: E402

DECKS = read(Path(__file__).resolve().parents[1] / "handoff" / "cmd" / "playable_decks.txt")


def libraries(g):
    o = g.observation(0)
    return [o["players"][p]["library"] for p in (0, 1)]


@pytest.mark.parametrize("seed", [3, 11])
def test_draws_are_the_opening_hand_then_every_card_from_library_to_hand(seed):
    (ca, a), (cb, b) = DECKS[0], DECKS[1]
    g = be.Game.commander(a, b, ca, cb, seed, first=seed % 2, set="CMD")
    track = {"cmd": pr._commander_cards(g)}
    lib_kept = None
    while not g.is_over() and g.turn <= 14:
        g.step(g.baseline())
        if "opening" not in track and g.turn >= 1:
            pr.opening_hands(g, track)
            lib_kept = libraries(g)
    drawn = pr.cards_drawn(g, track)
    since = track["opening"][1]
    ev = g.events(since)
    lib_end = libraries(g)
    for p, deck in ((0, a), (1, b)):
        opening = [c for t, c in drawn[p] if t == 0]
        # the kept hand is turn 0, and with the library it makes up the whole deck (commanders aside)
        assert 1 <= len(opening) <= 7 and len(opening) + lib_kept[p] == len(deck)
        assert collections.Counter(opening) <= collections.Counter(deck)
        later = [x for x in drawn[p] if x[0] != 0]
        assert all(t >= 1 for t, _c in later) and [t for t, _ in later] == sorted(t for t, _ in later)
        # the library shrank by exactly the cards drawn, plus its other ways out, less its ways in (from the log)
        mine = [e for e in ev if e["kind"] == "Moved" and e["owner"] == p]
        out_other = sum(e["from"] == "Library" and e["to"] not in ("Hand", "Library") for e in mine)
        back_in = sum(e["to"] == "Library" and e["from"] != "Library" for e in mine)
        assert lib_kept[p] - lib_end[p] == len(later) + out_other - back_in
        # a draw a turn at least: every finished turn of theirs after the first player's first
        turns = [e["turn"] for e in ev if e["kind"] == "TurnBegan" and e["player"] == p and 1 < e["turn"] < g.turn]
        assert len(later) >= len(turns) > 0
        # every card that left their hand for the stack or the battlefield (casts and land plays) was drawn or in
        # the opening hand; casts from the command zone are their commanders; other zones (graveyard, exile,
        # library) are allowed without a draw
        have = collections.Counter(c for _t, c in drawn[p])
        for e in mine:
            if e["to"] in ("Stack", "Battlefield") and e["from"] == "Hand":
                assert have[e["card"]] > 0, f"{e['card']} left the hand without being drawn"
            elif e["to"] == "Stack" and e["from"] == "Command":
                assert e["card"] in track["cmd"][p]


def run_cmd_games(monkeypatch, n=4):
    monkeypatch.setattr(pr, "PLAY_FORMAT", "commander")
    monkeypatch.setattr(pr, "PLAY_SET", "CMD")
    jobs = [(DECKS[i % 2], DECKS[(i + 1) % 2], 40 + i, i % 2) for i in range(n)]
    out = pr.run_games(None, jobs, seats=("rules", "rules"), max_turns=12)
    rows = []
    for i, r in enumerate(out["results"]):
        k = (i % 2, (i + 1) % 2)
        rows.append({"phase": "self", "deck_a": {"key": k[0], "commander": f"D{k[0]}"},
                     "deck_b": {"key": k[1], "commander": f"D{k[1]}"}, "result": r["result"], "turn": r["turn"],
                     **r["summary"]})  # fmt: skip
    return rows


def test_the_runner_logs_draws_hands_and_commanders_and_the_report_reads_them(monkeypatch):
    rows = run_cmd_games(monkeypatch)
    for r in rows:
        assert {"cards_drawn", "hand_at_end", "commander_cards"} <= r.keys()
        for p in (0, 1):
            assert any(t == 0 for t, _c in r["cards_drawn"][p])
            deck = DECKS[r[("deck_a", "deck_b")[p]]["key"]]
            assert r["commander_cards"][p] == sorted(deck[0])
            assert collections.Counter(r["hand_at_end"][p]) <= collections.Counter(deck[1])
            cmd = set(deck[0])
            # cast or played cards not drawn: commanders, or cards cast from the graveyard/exile/library
            assert {c for _t, c in r["cards_played"][p]} - {c for _t, c in r["cards_drawn"][p]} - cmd <= set(deck[1])
    names = list(be.card_names("CMD"))
    t = card_table(rows, names)
    assert set(t) == {0, 1} and all(d["games_with_draws"] == d["games"] == 4 for d in t.values())
    for k, d in t.items():
        rows_ = {x["card"]: x for x in d["cards"]}
        for c in DECKS[k][0]:
            assert rows_[c]["commander"] and rows_[c]["drawn"] == 0 and rows_[c]["win_not_drawn"] == [None, 0]
        for x in d["cards"]:
            assert x["win_cast"][1] + x["win_not_cast"][1] == 4
            assert x["commander"] or x["win_drawn"][1] + x["win_not_drawn"][1] == 4
    print(format_cards(card_table(rows, names, deck="D0")))


def g(won, played, drawn=None, hand=None):
    r = {"phase": "self", "deck_a": {"key": 0, "commander": "Chulane"}, "deck_b": {"key": 1, "commander": "B"},
         "result": "p0" if won else "p1", "turn": 9, "cards_played": [played, []]}  # fmt: skip
    if drawn is not None:
        r.update(cards_drawn=[drawn, []], hand_at_end=[hand or [], []], commander_cards=[[9], []])
    return r


def test_the_card_table_on_a_synthetic_log():
    rows = [
        g(True, [[3, 1], [5, 9]], [[0, 1], [0, 2], [2, 3]], [2]),  # card 2 drawn, stuck in hand; 3 drawn, not cast
        g(True, [[4, 1]], [[0, 1], [4, 2]], []),
        g(False, [[2, 2]], [[0, 2], [0, 3]], [3]),
        g(False, [], [[0, 4]], [4]),
    ]
    names = [f"c{i}" for i in range(10)]
    d = card_table(rows, names, deck="chul")[0]
    assert d["games"] == d["games_with_draws"] == 4
    by = {x["name"]: x for x in d["cards"]}
    c2 = by["c2"]
    assert (c2["drawn"], c2["cast"], c2["drawn_not_cast"], c2["stuck"]) == (3, 1, 2 / 3, 1 / 3)
    assert c2["win_cast"] == [0.0, 1] and c2["win_not_cast"] == [2 / 3, 3]
    assert c2["win_drawn"] == [2 / 3, 3] and c2["win_not_drawn"] == [0.0, 1]
    assert by["c1"]["avg_cast_turn"] == 3.5 and by["c1"]["win_cast"] == [1.0, 2]
    assert by["c9"]["commander"] and by["c9"]["drawn"] == 0 and by["c9"]["drawn_not_cast"] is None
    assert [x["name"] for x in d["cards"]][:3] == ["c3", "c4", "c2"], "most often drawn and never cast first"
    assert card_table(rows, names, deck="nobody") == {}
    assert "c2" in format_cards(card_table(rows, names, sort="drawn"))


def test_an_old_format_log_feeds_the_cast_columns_only():
    rows = [g(True, [[3, 1]]), g(False, [[2, 2]]), g(True, [[3, 1], [4, 2]])]
    d = card_table(rows, ["c0", "c1", "c2"])[0]
    assert d["games"] == 3 and d["games_with_draws"] == 0
    c1 = next(x for x in d["cards"] if x["name"] == "c1")
    assert c1["cast"] == 2 and c1["drawn"] == 0 and c1["drawn_not_cast"] is None and c1["win_drawn"] == [None, 0]
    assert c1["win_cast"] == [1.0, 2] and c1["win_not_cast"] == [0.0, 1]
    assert "c1" in format_cards({0: d})
    assert report(rows, ["c0", "c1", "c2"], min_casts=1)[0]["games"] == 3
