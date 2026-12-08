"""pool-grow: grown cards and tokens take card numbers after the pool's tokens (assets/<SET>_oracle_ext.json,
assets/<SET>_card_info_ext.json); the Python readers keep every old row where it was."""

import json

from bolt import cards


def _assets(tmp_path, base, ext, info, info_ext):
    (tmp_path / "XYZ_oracle.json").write_text(json.dumps(base))
    (tmp_path / "XYZ_oracle_ext.json").write_text(json.dumps(ext))
    (tmp_path / "XYZ_card_info.json").write_text(json.dumps(info))
    (tmp_path / "XYZ_card_info_ext.json").write_text(json.dumps(info_ext))


def test_grown_rows_follow_the_tokens(tmp_path, monkeypatch):
    monkeypatch.setattr(cards, "ASSETS", tmp_path)
    base = [{"name": "A"}, {"name": "B"}]
    ext = [{"name": "C"}, {"token": "ape"}, {"name": "D"}]
    info = [{"name": n, "color": "", "rarity": "common", "types": ["Creature"]} for n in "AB"]
    # Two base cards, then (say) three tokens (2-4); C is 5, the Ape token 6, D 7.
    info_ext = [{"name": "D", "color": "", "rarity": "common", "types": ["Land"]},
                {"name": "C", "color": "G", "rarity": "rare", "types": ["Creature"]}]  # fmt: skip
    _assets(tmp_path, base, ext, info, info_ext)
    assert [r["name"] for r in cards.oracle_rows("XYZ")] == ["A", "B", "C", "D"]
    assert cards.n_grown("XYZ") == 2
    rows = cards.card_info_rows("XYZ", n_tokens=3)
    assert [r["name"] for r in rows] == ["A", "B", "", "", "", "C", "", "D"]
    assert rows[2]["rarity"] == "token" and rows[5]["color"] == "G"
    # Rebased onto a base with two more tokens: the whole extension moves up.
    assert [r["name"] for r in cards.card_info_rows("XYZ", n_tokens=5)][7:] == ["C", "", "D"]


def test_no_extension_is_the_old_pool(tmp_path, monkeypatch):
    monkeypatch.setattr(cards, "ASSETS", tmp_path)
    (tmp_path / "XYZ_oracle.json").write_text(json.dumps([{"name": "A"}]))
    info = [{"name": "A", "color": "W", "rarity": "common", "types": ["Creature"]}]
    (tmp_path / "XYZ_card_info.json").write_text(json.dumps(info))
    assert cards.oracle_rows("XYZ") == [{"name": "A"}]
    assert cards.card_info_rows("XYZ") == info
    assert cards.n_grown("XYZ") == 0
