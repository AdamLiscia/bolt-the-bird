"""scripts/mp_card_stats.py on a fake N-seat game: one game's record (casts, board wipes, result, placements), the
per-card and per-wipe numbers against 1/N, the seeded jobs and the heavy lock. The real engine isn't needed."""

import importlib.util
import sys
from pathlib import Path

import pytest

pytest.importorskip("bolt_engine")
ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("mp_card_stats", ROOT / "scripts" / "mp_card_stats.py")
stats = importlib.util.module_from_spec(spec)
sys.modules["mp_card_stats"] = stats
spec.loader.exec_module(stats)

BEAR, WIPE, LAND = 1, 9, 2


class Table:
    """N seats. On its turn the active seat casts the next card of its `plan` (a creature or a wipe), else
    passes. A wipe goes on the stack and resolves at the next pass, destroying every creature. After `turns`
    turns the seat with the most permanents wins; the others place by seat."""

    def __init__(self, plans, turns=8):
        self.n_players, self.plans, self.last = len(plans), [list(p) for p in plans], turns
        self.turn, self.active, self.stack, self.field, self.next_id = 1, 0, [], [], 1000
        self.lands = [self._new(p, land=True) for p in range(self.n_players)]

    def _new(self, ctrl, land=False):
        self.next_id += 1
        self.field.append({"id": self.next_id, "card": LAND if land else BEAR, "controller": ctrl,
                           "creature": not land})  # fmt: skip
        return self.next_id

    def is_over(self):
        return self.turn > self.last

    def to_act(self):
        return self.active

    def observation(self, p):
        if self.stack:
            legal, cards = [("PassPriority", -1, -1, -1)], [(-1, -1, -1)]
        else:
            legal, cards = [("PassPriority", -1, -1, -1)], [(-1, -1, -1)]
            if self.plans[self.active]:
                legal.append(("Cast", 500 + self.turn, -1, -1))
                cards.append((self.plans[self.active][0], -1, -1))
        return {"battlefield": [dict(e) for e in self.field], "stack": [(1, WIPE, self.active)] if self.stack else [],
                "legal_actions": legal, "legal_cards": cards}  # fmt: skip

    def baseline(self):
        return len(self.observation(self.active)["legal_actions"]) - 1  # cast when it can

    def step(self, i):
        if self.stack:
            self.stack = []
            self.field = [e for e in self.field if not e["creature"]]
            self._end_turn()
            return
        if i == 1:
            card = self.plans[self.active].pop(0)
            if card == WIPE:
                self.stack = [WIPE]
                return
            self._new(self.active)
        self._end_turn()

    def _end_turn(self):
        self.active = (self.active + 1) % self.n_players
        self.turn += 1

    def counts(self):
        return [sum(e["controller"] == p for e in self.field) for p in range(self.n_players)]

    def result(self):
        c = self.counts()
        return f"p{c.index(max(c))}"

    def placements(self):
        w = int(self.result()[1:])
        rest = [p for p in range(self.n_players) if p != w]
        out = [0] * self.n_players
        out[w] = 1
        for k, p in enumerate(rest):
            out[p] = k + 2
        return out


def rules(g, seat, m):
    return g.baseline()


def test_one_game_records_casts_wipes_and_the_result():
    # seat 0 wipes on its third cast (turn 9): two creatures each of seats 0-2, one of seat 3 (lands stay);
    # then seat 2 casts a bear (turn 11) and wins
    plans = [[BEAR, BEAR, WIPE], [BEAR, BEAR], [BEAR, BEAR, BEAR], [BEAR]]
    g = Table(plans, turns=11)
    rec = stats.play_game(g, ["rules"] * 4, {"rules": rules}, {WIPE}, 100, 1000, 0)
    assert rec["error"] is None and rec["result"] == "p2" and rec["winner"] == 2
    assert rec["placements"] == [2, 3, 1, 4]
    assert rec["cast"] == [[BEAR, WIPE], [BEAR], [BEAR], [BEAR]]
    assert rec["turns"] == 12 and rec["moves"] == 12
    (w,) = rec["wipes"]
    assert w["turn"] == 9 and w["seat"] == 0 and w["card"] == WIPE and w["pilot"] == "rules"
    assert w["removed_own"] == 2 and w["removed_opponents"] == 2 + 2 + 1
    assert w["removed_by_seat"] == [2, 2, 2, 1] and w["opponents_hit"] == [1, 2, 3]


def test_an_engine_error_ends_the_game_as_an_error():
    class Broken(Table):
        def step(self, i):
            if self.turn == 3:
                raise RuntimeError("index out of bounds")
            super().step(i)

    rec = stats.play_game(Broken([[BEAR]] * 3), ["rules"] * 3, {"rules": rules}, set(), 100, 1000, 0)
    assert rec["result"] == "error" and rec["winner"] is None and "index out of bounds" in rec["error"]


def test_limits_call_a_timeout():
    rec = stats.play_game(Table([[BEAR]] * 3, turns=50), ["rules"] * 3, {"rules": rules}, set(), 5, 1000, 0)
    assert rec["timeout"] == "turns" and rec["winner"] is None and rec["result"] is None


def test_aggregate_scores_cards_and_wipes_against_one_in_n():
    decks = [([100], [BEAR, LAND]), ([101], [BEAR, WIPE]), ([102], [LAND]), ([103], [LAND])]
    names = [f"card{i}" for i in range(110)]
    names[BEAR], names[WIPE] = "Bear", "Wipe"
    wipe = {"turn": 7, "seat": 1, "pilot": "bolt", "card": WIPE, "kind": "Cast", "removed_own": 1,
            "removed_opponents": 4, "removed_by_seat": [2, 1, 2, 0], "opponents_hit": [0, 2]}  # fmt: skip
    recs = [
        {"game": 0, "decks": [0, 1, 2, 3], "pilots": ["rules", "bolt", "rules", "rules"], "winner": 1,
         "result": "p1", "error": None, "turns": 20, "moves": 900, "seconds": 2.0,
         "cast": [[BEAR], [BEAR, WIPE], [], []], "wipes": [wipe]},
        {"game": 1, "decks": [0, 1, 2, 3], "pilots": ["bolt", "rules", "rules", "rules"], "winner": 0,
         "result": "p0", "error": None, "turns": 30, "moves": 1100, "seconds": 4.0,
         "cast": [[BEAR], [], [], []], "wipes": []},
        {"game": 2, "decks": [0, 1, 2, 3], "pilots": ["rules"] * 4, "winner": None, "result": "error",
         "error": "PanicException: boom", "turns": 3, "moves": 10, "seconds": 0.1, "cast": [[BEAR]] * 4, "wipes": []},
    ]  # fmt: skip
    out = stats.aggregate(recs, decks, names, ["A", "B", "C", "D"], 4)
    assert out["games"] == 3 and out["games_ok"] == 2 and out["baseline_share"] == 0.25
    assert out["errors"] == [{"message": "PanicException: boom", "games": 1}]
    cards = {c["name"]: c for c in out["cards"]}
    # Bear: cast by seat 0 twice (won once) and seat 1 once (won): 3 games, 2 wins
    assert cards["Bear"]["games_cast"] == 3 and cards["Bear"]["wins"] == 2
    assert cards["Bear"]["delta"] == round(2 / 3 - 0.25, 4)
    assert cards["Bear"]["games_in_deck"] == 4 and cards["Bear"]["win_share_in_deck"] == 0.5
    assert cards["Wipe"]["win_share"] == 1.0 and cards["Wipe"]["delta"] == 0.75
    (wc,) = out["wipe_cards"]
    assert wc["name"] == "Wipe" and wc["times"] == 1 and wc["mean_removed_opponents"] == 4
    assert wc["mean_opponents_hit"] == 2 and wc["caster_win_share"] == 1.0
    assert out["wipes"][0]["caster_won"] is True and out["wipes"][0]["game"] == 0
    assert out["by_pilot"]["bolt"] == {"seat_games": 2, "wins": 2, "win_share": 1.0}
    assert out["by_seat"][0]["wins"] == 1 and out["length"]["turns_mean"] == 25
    assert [p["wins"] for p in out["by_position"]] == [1, 1, 0, 0], "no 'first': seat order is turn order"
    assert out["by_deck"][0]["win_share"] == 0.5


def test_jobs_are_seeded_and_rotate_the_pilots():
    a = stats.make_jobs(68, 8, 4, ["bolt", "rules", "rules", "rules"], 3, True)
    assert a == stats.make_jobs(68, 8, 4, ["bolt", "rules", "rules", "rules"], 3, True)
    assert a != stats.make_jobs(68, 8, 4, ["bolt", "rules", "rules", "rules"], 4, True)
    assert [j["pilots"].index("bolt") for j in a] == [0, 3, 2, 1, 0, 3, 2, 1]
    assert all(len(set(j["decks"])) == 4 and 0 <= j["first"] < 4 for j in a)
    assert stats.parse_pilots("bolt", 3) == ["bolt"] * 3
    with pytest.raises(SystemExit):
        stats.parse_pilots("bolt,smart", 2)


def test_the_heavy_lock_is_taken_and_released(tmp_path, monkeypatch):
    lock = tmp_path / "heavy.lock"
    monkeypatch.setattr(stats, "LOCK", lock)
    stats.take_lock("me-1")
    assert (lock / "owner").read_text() == "me-1\n"
    stats.release_lock("someone-else")
    assert lock.exists(), "only its owner releases it"
    stats.release_lock("me-1")
    assert not lock.exists()
