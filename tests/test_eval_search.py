"""scripts/eval_search.py's NL side: deck ids, the Expert+ URL, the body, the tally, and that the token is
only ever a header."""

import json

import eval_search as es
import pytest


@pytest.fixture
def deck_map(tmp_path):
    m = {
        "Korvold, Fae-Cursed King": 101,
        "Henrika Domnathi // Henrika, Infernal Seer": 410,
        "Tymna the Weaver + Thrasios, Triton Hero": 7,
        "Atraxa, Praetors' Voice": 55,
    }
    p = tmp_path / "nl_decks.json"
    p.write_text(json.dumps(m))
    return json.loads(p.read_text())


def test_deck_ids_match_exact_then_front_face_then_partner_set(deck_map):
    assert es.match_deck_id(["Korvold, Fae-Cursed King"], deck_map) == 101
    assert es.match_deck_id(["Henrika Domnathi // Henrika, Infernal Seer"], deck_map) == 410
    assert es.match_deck_id(["Henrika Domnathi"], deck_map) == 410  # the front face
    assert es.match_deck_id(["Thrasios, Triton Hero", "Tymna the Weaver"], deck_map) == 7  # either order
    assert es.match_deck_id(["Tymna the Weaver + Thrasios, Triton Hero"], deck_map) == 7  # one string, joined
    assert es.match_deck_id(["Tymna the Weaver"], deck_map) is None  # half a partner pair isn't the deck
    assert es.match_deck_id(["Kenrith, the Returned King"], deck_map) is None


def test_a_deck_file_label_picks_between_decks_sharing_a_commander():
    """Kenrith cEDH (NL 3480) and Kenrith casual (NL 426), 2026-12-01: the label wins over the commander's name."""
    m = {"Kenrith, the Returned King": 3480, "Adam: Kenrith cEDH": 3480, "Adam: Kenrith casual": 426}
    assert es.match_deck_id(["Kenrith, the Returned King"], m, "Adam: Kenrith casual") == 426
    assert es.match_deck_id(["Kenrith, the Returned King"], m, "Adam: Kenrith cEDH") == 3480
    assert es.match_deck_id(["Kenrith, the Returned King"], m, "Adam: Kenrith") == 3480  # no label entry: the name


def test_expertplus_url_comes_from_the_ingest_url():
    assert es.expertplus_url({"url": "https://x.test/admin/bolt/api/training/ingest"}, None) == (
        "https://x.test/admin/bolt/api/training/ingest-expertplus"
    )
    assert es.expertplus_url({"url": "https://x.test/a/ingest"}, "https://y.test/z") == "https://y.test/z"
    assert es.expertplus_url({}, None) is None
    with pytest.raises(SystemExit):
        es.expertplus_url({"url": "https://x.test/other"}, None)


def test_stats_config_missing_is_empty(tmp_path):
    assert es.read_stats_config(tmp_path / "nope.json") == {}


def _tally(deck_id, **kw):
    d = {"deck_id": deck_id, "commander": "C", "owner": "O", "games": 0, "wins_search": 0, "wins_base": 0,
         "draws": 0, "errors": 0, "ms": []}  # fmt: skip
    d.update(kw)
    return d


def test_tally_counts_each_pair_from_the_search_players_side():
    t = [_tally(1), _tally(2)]
    ra = [{"result": "p0", "search_ms": [10.0, 30.0]}, {"result": "p1"}]  # search on seat 0
    rb = [{"result": "p1", "search_ms": [20.0]}, {"result": "error"}]  # search on seat 1
    es.tally_round(t, ra, rb)
    assert (t[0]["games"], t[0]["wins_search"], t[0]["wins_base"], t[0]["draws"]) == (2, 2, 0, 0)
    assert (t[1]["games"], t[1]["wins_search"], t[1]["wins_base"], t[1]["draws"], t[1]["errors"]) == (2, 0, 1, 1, 1)
    assert t[0]["ms"] == [10.0, 30.0, 20.0]


def test_body_follows_the_contract():
    t = [_tally(1, games=4, wins_search=2, wins_base=1, draws=1, ms=[float(x) for x in range(1, 101)]),
         _tally(None, games=2), _tally(9, games=2)]  # fmt: skip
    b = es.build_body("expertplus_iter780_s128k4_20261201", "abc1234", "iter_780", 128, 4, "running", t, exclude=[9])
    assert set(b) == {"test", "at", "engine", "checkpoint", "budget", "status", "decks"}
    assert b["at"].endswith("Z") and len(b["at"]) == 20
    assert b["budget"] == {"sims": 128, "determinizations": 4}
    assert [d["deck_id"] for d in b["decks"]] == [1]  # no id, or excluded: left out
    d = b["decks"][0]
    assert d["ms_per_move_avg"] == 50.5 and d["ms_per_move_p95"] == 96.0
    assert set(d) == {"deck_id", "commander", "owner", "games", "wins_search", "wins_base", "draws",
                      "ms_per_move_avg", "ms_per_move_p95"}  # fmt: skip


def test_post_sends_the_token_only_as_a_header(tmp_path, monkeypatch, capsys):
    tok = tmp_path / "stats_token"
    tok.write_text("s3cret-token\n")
    seen = {}

    class Resp:
        status = 200

        def __enter__(self):
            return self

        def __exit__(self, *a):
            return False

    def urlopen(req, timeout):
        seen["headers"] = dict(req.header_items())
        seen["data"] = req.data.decode()
        seen["url"] = req.full_url
        return Resp()

    monkeypatch.setattr(es.urllib.request, "urlopen", urlopen)
    assert es.post({"test": "t"}, "https://x.test/ingest-expertplus", tok) == 200
    assert seen["headers"]["X-stats-token"] == "s3cret-token"
    assert "s3cret" not in seen["data"] and "s3cret" not in capsys.readouterr().out
