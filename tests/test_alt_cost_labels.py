"""CastAlternative labels name the cost (12-13: Adam didn't recognize "Cast Cradle Clearcutter (alternative cost)"
as its prototype). The page gets no oracle text, so the label carries it. Oracle lines as in CMD_oracle.json."""

import pytest

import bolt.service_view as sv

ORACLE = {
    "Cradle Clearcutter": "Prototype {2}{G} — 1/3 (You may cast this spell with different mana cost, color, and "
    "size. It keeps its abilities and types.)\n{T}: Add an amount of {G} equal to this creature's power.",
    "Exalted Sunborn": "Flying, lifelink\nWarp {1}{W} (You may cast this card from your hand for its warp cost.)",
    "Grim Haruspex": "Morph {B} (You may cast this card face down as a 2/2 creature for {3}.)",
    "Wash Away": "Cleave {1}{U}{U} (You may cast this spell for its cleave cost.)",
    "Overpowering Attack": "Freerunning {2}{R} (You may cast this spell for its freerunning cost.)",
    "Dismember": "({B/P} can be paid with either {B} or 2 life.)\nTarget creature gets -5/-5 until end of turn.",
}


@pytest.fixture(autouse=True)
def oracle(monkeypatch):
    monkeypatch.setattr(sv, "ORACLE", ORACLE)


def label(card):
    return sv._label("CastAlternative", [card], (), 0, (-1, -1, -1))


def test_each_alternative_cost_is_named():
    assert label("Cradle Clearcutter") == "Cast Cradle Clearcutter with its prototype cost ({2}{G}, 1/3)"
    assert label("Exalted Sunborn") == "Cast Exalted Sunborn with warp ({1}{W})"
    assert label("Grim Haruspex") == "Cast Grim Haruspex with morph, face down for {3} (turn it up for {B})"
    assert label("Wash Away") == "Cast Wash Away with cleave ({1}{U}{U})"
    assert label("Overpowering Attack") == "Cast Overpowering Attack with freerunning ({2}{R})"


def test_phyrexian_life_keeps_the_generic_label():
    assert label("Dismember") == "Cast Dismember (alternative cost)"


def test_the_page_log_pattern_still_finds_the_card():
    import re

    for card in ORACLE:
        assert re.match(r"^Cast (.+?)( with| \(|$)", label(card)).group(1) == card
