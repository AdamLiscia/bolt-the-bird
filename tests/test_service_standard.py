"""format "standard" in the CMD service (docs/api.md, Standard games): the plain 1v1 game (20 life, no command zone)
with Standard's deck rules: a 60+ card main deck, at most 4 copies (basics and "any number" cards exempt), and a
sideboard of up to 15 that is checked but never played."""

import json

import pytest

be = pytest.importorskip("bolt_engine")
from fastapi.testclient import TestClient  # noqa: E402

import bolt.service as service  # noqa: E402
import bolt.service_view as sv  # noqa: E402

KEY = {"X-Bolt-Key": "std-key"}


def _cmd_names():
    try:
        return be.card_names("CMD")
    except TypeError:
        return None


pytestmark = pytest.mark.skipif(_cmd_names() is None, reason="this engine has no card sets")


@pytest.fixture(scope="module")
def kit():
    return service.load_cmd_kit()


@pytest.fixture
def client(kit, monkeypatch):
    monkeypatch.setattr(service, "SET", "CMD")
    monkeypatch.setattr(service, "SETS", ["CMD"])
    monkeypatch.setattr(sv, "_NAMES", _cmd_names())
    return TestClient(create(kit))


def create(kit):
    return service.create_app(kit, key=KEY["X-Bolt-Key"], max_games=4, archive="/dev/null")


@pytest.fixture(scope="module")
def spells(kit):
    """Nine scripted red commons for 4-ofs (36 cards), with no copy rule of their own."""
    mask = be.supported_mask("CMD")
    rules = {n for n, t in sv.ORACLE.items() if "A deck can have" in t}
    out = [c["name"] for i, c in enumerate(kit.info.info) if c["color"] == "R" and c["rarity"] == "common"
           and "Land" not in " ".join(c["types"]) and mask[i] and kit.info.index[c["name"]] == i
           and c["name"] not in rules]  # fmt: skip
    assert len(out) >= 9, out
    return out[:9]


def deck(spells, basic="Mountain", n_basic=24):
    return [{"name": n, "qty": 4} for n in spells] + [{"name": basic, "qty": n_basic}]


def validate(client, main, sideboard=(), fmt="standard"):
    r = client.post("/v1/deck/validate", headers=KEY,
                    json={"format": fmt, "deck": main, "sideboard": list(sideboard)})  # fmt: skip
    assert r.status_code == 200, r.text
    return r.json()


def test_a_good_deck_is_ok(client, spells):
    out = validate(client, deck(spells), [{"name": spells[0], "qty": 0}, {"name": "Forest", "qty": 15}])
    assert out == {"ok": True, "problems": [], "warnings": [], "missing": []}


def test_too_few_cards(client, spells):
    out = validate(client, deck(spells, n_basic=23))
    assert not out["ok"] and out["problems"] == ["59 cards in the main deck, at least 60"]


def test_a_fifth_copy_counts_main_and_sideboard(client, spells):
    out = validate(client, deck(spells), [{"name": spells[1], "qty": 1}])
    assert not out["ok"] and out["problems"] == [f"5 copies of {spells[1]}, at most 4"]
    main = deck(spells)
    main[0]["qty"] = 5
    assert validate(client, main)["problems"] == [f"5 copies of {spells[0]}, at most 4"]


def test_basics_and_any_number_cards_are_exempt(client, spells):
    assert validate(client, deck(spells, n_basic=40))["ok"]
    assert validate(client, deck(spells, basic="Snow-Covered Mountain", n_basic=24))["ok"]
    assert validate(client, deck(spells[:8], n_basic=20) + [{"name": "Rat Colony", "qty": 20}])["ok"]
    out = validate(client, deck(spells) + [{"name": "Seven Dwarves", "qty": 8}])
    assert out["problems"] == ["8 copies of Seven Dwarves, at most 7"]


def test_an_unsupported_card_is_missing_and_a_game_with_it_is_a_422(client, kit, spells):
    mask = be.supported_mask("CMD")
    unsupported = next(n for n, i in kit.info.index.items() if n and not mask[i] and "/" not in n and "Basic" not in n)
    bad = deck(spells[:8], n_basic=28) + [{"name": unsupported, "qty": 4}]
    out = validate(client, bad)
    assert not out["ok"] and out["missing"] == [unsupported] and out["problems"] == []
    r = client.post("/v1/game", headers=KEY, json={"set": "CMD", "format": "standard", "pilot": "smart",
                                                   "deck_a": bad, "deck_b": deck(spells)})  # fmt: skip
    assert r.status_code == 422 and r.json()["seat"] == 0 and r.json()["missing"] == [unsupported]
    # In the sideboard it's only a warning: a Bo1 game never plays it.
    out = validate(client, deck(spells), [{"name": unsupported, "qty": 1}])
    assert out["ok"] and out["warnings"] == [f"sideboard card the engine doesn't play yet: {unsupported}"]


def test_a_16_card_sideboard_is_a_422(client, spells):
    side = [{"name": "Forest", "qty": 16}]
    assert validate(client, deck(spells), side)["problems"] == ["16 cards in the sideboard, at most 15"]
    r = client.post("/v1/game", headers=KEY, json={"set": "CMD", "format": "standard", "pilot": "smart",
                                                   "deck_a": deck(spells), "deck_b": deck(spells),
                                                   "sideboard_b": side})  # fmt: skip
    assert r.status_code == 422, r.text
    assert r.json() == {"error": "invalid_deck", "seat": 1, "problems": ["16 cards in the sideboard, at most 15"]}


def test_a_standard_game_starts_at_20_life_with_no_commander(client, spells, tmp_path, kit):
    body = {"set": "CMD", "format": "standard", "pilot": "rules", "seed": 5, "first": 0,
            "deck_a": deck(spells), "deck_b": deck(spells[1:] + spells[:1], n_basic=24),
            "sideboard_a": [{"name": "Forest", "qty": 15}], "deck_name_a": "Burn"}  # fmt: skip
    archive = tmp_path / "a.jsonl"
    c = TestClient(service.create_app(kit, key=KEY["X-Bolt-Key"], max_games=4, archive=str(archive)))
    r = c.post("/v1/game", headers=KEY, json=body)
    assert r.status_code == 200, r.text
    gid = r.json()["game_id"]
    s = r.json()["state"]
    text = str(s).lower()
    assert "commander" not in text and "command zone" not in text
    assert [p["life"] for p in s["view"]["players"]] == [20, 20]
    assert all(not p.get("command") and not p.get("commander_damage") for p in s["view"]["players"])
    assert c.delete(f"/v1/game/{gid}", headers=KEY).status_code in (200, 204)

    rec = json.loads(archive.read_text().splitlines()[-1])
    assert rec["format"] == "standard" and rec["life"] == [20, 20]
    assert rec["decks"][0]["commanders"] == [] and rec["decks"][0]["sideboard"] == [["Forest", 15]]
    assert rec["decks"][1]["sideboard"] == []


def test_the_engine_gets_the_plain_game(client, spells, monkeypatch):
    """No Game.commander call: the plain 1v1 constructor (20 life, two players, no command zone)."""
    made = []
    real = service.engine_game

    def spy(a, b, seed, first=0):
        g = real(a, b, seed=seed, first=first)
        made.append((len(a), len(b), g))
        return g

    def no_commander(*a, **k):
        raise AssertionError("a standard game never builds a Commander game")

    monkeypatch.setattr(service, "engine_game", spy)
    monkeypatch.setattr(be.Game, "commander", no_commander, raising=False)
    r = client.post("/v1/game", headers=KEY, json={"set": "CMD", "format": "standard", "pilot": "rules", "seed": 9,
                                                   "first": 1, "deck_a": deck(spells), "deck_b": deck(spells)})  # fmt: skip
    assert r.status_code == 200, r.text
    ((na, nb, g),) = made
    assert (na, nb) == (60, 60)
    obs = g.observation(0)
    assert [p["life"] for p in obs["players"]] == [20, 20]
    assert obs.get("starting_life", 20) == 20
    assert not obs.get("is_commander_game")


def test_commander_validate_still_needs_its_commander(client, spells):
    r = client.post("/v1/deck/validate", headers=KEY, json={"deck": deck(spells)})
    assert r.status_code == 422
    r = client.post("/v1/deck/validate", headers=KEY, json={"format": "legacy", "deck": deck(spells)})
    assert r.status_code == 422 and "standard" in r.json()["error"] and "modern" in r.json()["error"]


def test_modern_has_the_same_deck_rules(client, spells):
    """format "modern": the same checks as Standard (legality is the caller's)."""
    assert validate(client, deck(spells), [{"name": "Forest", "qty": 15}], fmt="modern")["ok"]
    assert validate(client, deck(spells, n_basic=23), fmt="modern")["problems"] == [
        "59 cards in the main deck, at least 60"
    ]
    out = validate(client, deck(spells), [{"name": spells[2], "qty": 1}], fmt="modern")
    assert out["problems"] == [f"5 copies of {spells[2]}, at most 4"]
    assert validate(client, deck(spells), [{"name": "Forest", "qty": 16}], fmt="modern")["problems"] == [
        "16 cards in the sideboard, at most 15"
    ]


def test_a_modern_game_starts_at_20_life_with_no_commander_and_archives_its_format(spells, tmp_path, kit, monkeypatch):
    monkeypatch.setattr(service, "SET", "CMD")
    monkeypatch.setattr(service, "SETS", ["CMD"])
    monkeypatch.setattr(sv, "_NAMES", _cmd_names())
    archive = tmp_path / "m.jsonl"
    c = TestClient(service.create_app(kit, key=KEY["X-Bolt-Key"], max_games=4, archive=str(archive)))
    body = {"set": "CMD", "format": "modern", "pilot": "rules", "seed": 7, "first": 1,
            "decks": [{"deck": deck(spells), "sideboard": [{"name": "Forest", "qty": 3}], "name": "Burn"},
                      {"deck": deck(spells), "name": "Burn too"}]}  # fmt: skip
    r = c.post("/v1/game", headers=KEY, json=body)
    assert r.status_code == 200, r.text
    s = r.json()["state"]
    assert [p["life"] for p in s["view"]["players"]] == [20, 20]
    assert not any(p.get("command") for p in s["view"]["players"])
    c.delete(f"/v1/game/{r.json()['game_id']}", headers=KEY)
    rec = json.loads(archive.read_text().splitlines()[-1])
    assert rec["format"] == "modern" and rec["decks"][0]["sideboard"] == [["Forest", 3]]
    bad = dict(body, decks=[{"deck": deck(spells, n_basic=10)}, {"deck": deck(spells)}])
    r = c.post("/v1/game", headers=KEY, json=bad)
    assert r.status_code == 422 and r.json()["problems"] == ["46 cards in the main deck, at least 60"]
