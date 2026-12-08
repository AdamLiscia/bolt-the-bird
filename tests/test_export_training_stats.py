"""scripts/export_training_stats.py on a tiny synthetic farm (tests/fixtures/export_stats): never posts.

golden_zt2p.json is the payload the desktop's deployed exporter (commit a12d649d, unchanged copy) built from
this fixture; every later version must build it byte for byte for a 2-player run.
"""

import datetime
import importlib.util
import json
import shutil
import types
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "export_training_stats.py"
FIX = Path(__file__).resolve().parent / "fixtures" / "export_stats"
NOW = datetime.datetime(2026, 12, 7, 11, 0, 0)
ENV = ("FARM_ROOT", "STATS_RUN", "DECK_EPOCHS", "BOLT_STATS_CONFIG", "BOLT_STATS_TOKEN_FILE", "BOLT_NL_DECKS",
       "BOLT_LADDER", "BOLT_STATS_LOG")  # fmt: skip


class FrozenDT(datetime.datetime):
    @classmethod
    def now(cls, tz=None):
        return NOW.replace(tzinfo=datetime.timezone.utc) if tz else NOW  # noqa: UP017


def load(tmp_path, monkeypatch, **env):
    """The exporter, imported fresh against a copy of the fixture (HOME and FARM_ROOT point into it)."""
    fx = tmp_path / "fx"
    shutil.copytree(FIX, fx)
    for k in ENV:
        monkeypatch.delenv(k, raising=False)
    monkeypatch.setenv("HOME", str(fx / "home"))
    monkeypatch.setenv("FARM_ROOT", str(fx / "farm"))
    for k, v in env.items():
        monkeypatch.setenv(k, v)
    spec = importlib.util.spec_from_file_location(f"ets_{id(tmp_path)}", SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    mod.dt = types.SimpleNamespace(datetime=FrozenDT, timedelta=datetime.timedelta, timezone=datetime.timezone)
    mod.status_and_workers = lambda *a, **k: ("running", 12)
    mod.engine_hash = lambda: "abc1234"
    mod.post = lambda *a, **k: pytest.fail("the tests never post")
    return mod


def payload(mod, run):
    return json.dumps(mod.build(run), separators=(",", ":"))


def test_two_player_payload_is_byte_identical(tmp_path, monkeypatch):
    mod = load(tmp_path, monkeypatch)
    assert payload(mod, "zt2p") == (FIX / "golden_zt2p.json").read_text()


def test_ladder_is_optional(tmp_path, monkeypatch):
    with_ladder = json.loads(payload(load(tmp_path / "a", monkeypatch), "zt2p"))
    without = json.loads(payload(load(tmp_path / "b", monkeypatch, BOLT_LADDER="none"), "zt2p"))
    assert with_ladder["best_iter"] == 2  # farm-ops/ladder.json
    assert without["best_iter"] == 8  # the eval lines' best_iter
    gone = load(tmp_path / "c", monkeypatch, BOLT_LADDER=str(tmp_path / "missing.json"))
    assert json.loads(payload(gone, "zt2p"))["best_iter"] == 8


def test_no_default_url(tmp_path, monkeypatch):
    mod = load(tmp_path, monkeypatch)
    assert mod.cfg()["url"] is None
    # the module's own post (load() stubs it): it must refuse before reading the token or opening a socket
    spec = importlib.util.spec_from_file_location("ets_post", SCRIPT)
    real = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(real)
    real.LOG = str(tmp_path / "x.log")
    assert real.post(None, {"run": "x"}) is None
    assert "no url" in Path(real.LOG).read_text()


def test_args_override_paths_and_dry_run_prints(tmp_path, monkeypatch, capsys):
    mod = load(tmp_path, monkeypatch)
    farm = tmp_path / "fx" / "farm"
    monkeypatch.setenv("FARM_ROOT", "/nowhere")
    mod.main(["--dry-run", "--farm-root", str(farm), "--run", "zt2p", "--ladder", "none"])
    out = capsys.readouterr()
    body = json.loads(out.out)
    assert body["run"] == "zt2p" and body["best_iter"] == 8 and "decks 4" in out.err


# ---- multiplayer -------------------------------------------------------------------------------------------


def records(mod, run):
    return [json.loads(x) for x in (Path(mod.REPO) / f"results/games_{run}.jsonl").read_text().splitlines()]


def test_mp_payload_adds_only_the_contract_fields(tmp_path, monkeypatch):
    mod = load(tmp_path, monkeypatch)
    body = mod.build("ztmp")
    old = json.loads((FIX / "golden_zt2p.json").read_text())
    assert set(body) - set(old) == {"seat_mix", "tables", "learning", "pod_cards"}  # no wipes: the replay is off
    assert body["seat_mix"] == {"2": 0.4, "3": 0.2, "4": 0.4}
    recs = [r for r in records(mod, "ztmp") if r["phase"] in ("opp", "self")]
    for n in ("2", "3", "4"):
        mine = [r for r in recs if len(r["seats"]) == int(n)]
        t = body["tables"][n]
        assert t["games"] == len(mine) and len(t["seat_wins"]) == int(n)
        assert sum(t["seat_wins"]) == sum(r["result"] != "draw" for r in mine)
        assert t["draws"] + t["timeouts"] == sum(r["result"] == "draw" for r in mine)
    assert [x["iter"] for x in body["learning"]] == list(range(1, 9))  # the row with neither kind is left out
    assert body["learning"][0] == {"iter": 1, "choose_opponent": 0.98, "declare_attackers": 0.7}
    assert body["learning"][1] == {"iter": 2, "choose_opponent": 0.96}  # no DeclareAttackers in that row
    for d in body["decks"]:
        bs = d["by_seats"]
        assert sum(v["games"] for v in bs.values()) == d["games"] and sum(v["wins"] for v in bs.values()) == d["wins"]
        assert "places" not in bs.get("2", {}) and all(len(bs[k]["places"]) == int(k) for k in bs if k != "2")
        assert all(sum(bs[k]["places"]) <= bs[k]["games"] for k in bs if k != "2")
        assert all("cast_wins" in c and c["cast_wins"] <= c["cast"] and 0 < c["cast_fair"] <= c["cast"] / 2
                   for c in d["cards"] if c["cast"])  # fmt: skip


def test_mp_pairs_wins_and_fair_share(tmp_path, monkeypatch):
    """Three seats, seat 2 wins: it beats both others; the two losers are no result against each other."""
    mod = load(tmp_path, monkeypatch, BOLT_LADDER="none")
    base = next(r for r in records(mod, "ztmp") if len(r["seats"]) == 3)
    win = dict(base, result="p2", placements=[3, 2, 1], first=1, cards_played=[[[2, 4]], [], [[3, 13], [4, 12]]],
               decks=[{"key": 0, "commander": "Alpha Lord"}, {"key": 1, "commander": "Beta Sage"},
                      {"key": 2, "commander": "Gamma Beast"}])  # fmt: skip
    draw = dict(win, result="draw", placements=[None, None, None], timeout=False, end_reason="draw")
    (Path(mod.REPO) / "results/games_ztmp.jsonl").write_text(json.dumps(win) + "\n" + json.dumps(draw) + "\n")
    body = mod.build("ztmp")
    d = {x["commander"]: x for x in body["decks"]}
    opp = {k: {o["commander"]: (o["games"], o["wins"]) for o in v["opponents"]} for k, v in d.items()}
    assert opp["Gamma Beast"] == {"Alpha Lord": (1, 1), "Beta Sage": (1, 1)}
    assert opp["Alpha Lord"] == {"Gamma Beast": (1, 0)} and opp["Beta Sage"] == {"Gamma Beast": (1, 0)}
    assert d["Gamma Beast"]["by_seats"] == {"3": {"games": 2, "wins": 1, "places": [1, 0, 0]}}
    assert d["Alpha Lord"]["by_seats"]["3"]["places"] == [0, 0, 1]
    t = body["tables"]["3"]
    assert t["seat_wins"] == [0, 1, 0] and t["draws"] == 1 and t["games"] == 2  # seat 2 played second (first = 1)
    gamma = {c["name"]: c for c in d["Gamma Beast"]["cards"]}
    assert gamma["Card 13"]["cast_wins"] == 1 and gamma["Card 13"]["cast_fair"] == round(2 / 3, 3)
    assert gamma["Card 13"]["lift"] is None  # cast in every game
    pc = {c["name"]: c for c in body["pod_cards"]}
    assert pc["Card 4"] == {"name": "Card 4", "games": 2, "wins": 0, "fair": round(2 / 3, 3)}
    assert pc["Card 12"]["wins"] == 1  # the draw is no win


class FakeGame:
    """Scripted observations: a wipe cast by seat 0, its stack resolving one move later."""

    def __init__(self, frames):
        self.frames, self.k = frames, 0

    def to_act(self):
        return self.frames[self.k]["who"]

    def observation(self, who):
        return self.frames[min(self.k, len(self.frames) - 1)]

    def step(self, i):
        self.k += 1


def test_wipe_replay_attribution():
    import importlib.util as u

    spec = u.spec_from_file_location("ets_wipe", SCRIPT)
    mod = u.module_from_spec(spec)
    spec.loader.exec_module(mod)
    field = [{"id": i, "controller": c} for i, c in ((1, 0), (2, 1), (3, 1), (4, 2), (5, 2), (9, 0))]
    after = [e for e in field if e["id"] in (5, 9)]
    frames = [
        {
            "who": 0,
            "legal_actions": [["Cast"], ["Pass"]],
            "legal_cards": [[7], [-1]],
            "battlefield": field,
            "stack": [],
        },
        {"who": 1, "legal_actions": [["Pass"]], "legal_cards": [[-1]], "battlefield": field, "stack": [{"id": 50}]},
        {"who": 1, "legal_actions": [["Pass"]], "legal_cards": [[-1]], "battlefield": after, "stack": []},
    ]
    be = types.SimpleNamespace(Game=types.SimpleNamespace(commander_seats=lambda *a, **k: FakeGame(frames)))
    rec = {"decks": [{"key": 0}, {"key": 1}, {"key": 2}], "seed": 1, "first": 0, "actions": "00"}
    got = mod.replay_wipes(be, rec, [([0], [1]), ([2], [3]), ([4], [5])], {7}, {"Cast"})
    assert got == [{"card": 7, "seat": 0, "opp_removed": 3, "own_removed": 1, "opp_hit": 2}]
    assert mod.replay_wipes(be, dict(rec, actions="5"), [([0], [1])] * 3, {7}, {"Cast"}) is None  # diverged


def test_wipes_skip_cleanly_without_the_engine(tmp_path, monkeypatch):
    mod = load(tmp_path, monkeypatch, BOLT_STATS_WIPES="8")
    monkeypatch.setitem(__import__("sys").modules, "bolt_engine", None)  # import bolt_engine -> ImportError
    body = mod.build("ztmp")
    assert "wipes" not in body and "tables" in body
    assert "wipe replay skipped" in Path(mod.LOG).read_text()


def test_rows_of_an_iteration_not_yet_logged_are_left_out(tmp_path, monkeypatch):
    """The runner writes an iteration's rows before its {"iter"} log line: totals count logged iterations only."""
    mod = load(tmp_path, monkeypatch)
    before = mod.build("ztmp")
    games = Path(mod.REPO) / "results" / "games_ztmp.jsonl"
    rows = [json.loads(x) for x in games.read_text().splitlines() if x.strip()]
    ahead = [dict(r, iter=9) for r in rows if r.get("iter") == 8 and r.get("phase") == "self"]
    assert ahead
    with games.open("a") as fh:
        fh.writelines(json.dumps(r) + "\n" for r in ahead)
    after = mod.build("ztmp")
    assert after["tables"] == before["tables"] and after["decks"] == before["decks"]
