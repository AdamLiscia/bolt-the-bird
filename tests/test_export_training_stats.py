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
