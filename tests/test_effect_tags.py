"""Card-effect tags (bolt.effect_tags): the rules, and the frozen files the encoder reads."""

import pytest

from bolt import effect_tags as et


def test_variant_names():
    assert et.variant("Damage { amount: 3, kicked: None, to: Target(0) }") == "Damage"
    assert et.variant("LaneS13(AddLandType { slot: 0 })") == "LaneS13::AddLandType"


def test_script_rules():
    creature = "Filter { creatures: true, controller: Any }"
    assert et.script_tags(["Destroy(0)"], [creature], "", []) == {"removal"}
    assert et.script_tags(["Destroy(0)"], ["Filter { artifacts: true, controller: Any }"], "", []) == set()
    assert et.script_tags(["DestroyAllCreatures"], [], "", []) == {"removal", "wipe"}
    assert et.script_tags(["Counter(0)"], [], "", []) == {"counterspell"}
    assert et.script_tags(["CountersSelf { n: 1 }"], [], "", []) == set()
    assert et.script_tags(["Search { what: BasicLand, to: Hand }"], [], "", []) == {"ramp"}
    assert et.script_tags(["Search { what: Any, to: Hand }"], [], "", []) == {"tutor"}
    assert et.script_tags(["Draw(2)"], [], "", []) == {"draw"}
    assert et.script_tags(["CreateToken { who: You, def: 1, n: 1 }"], [], "", ["x", "Treasure"]) == {"ramp"}
    rock = "CardDef { types: Types { land: false, artifact: true }, mana: Some(ManaSource { }) }"
    land = "CardDef { types: Types { land: true, artifact: false }, mana: Some(ManaSource { }) }"
    assert et.script_tags([], [], rock, []) == {"ramp"} and et.script_tags([], [], land, []) == set()
    yours = "Filter { creatures: true, graveyard: None, controller: You }"
    their_grave = "Filter { creatures: true, graveyard: Some(true), controller: Opponent }"
    assert et.script_tags([], [yours, their_grave], "", []) == {"targets_yours"}


def test_text_rules():
    assert et.text_tags("Destroy target creature. You draw a card.") == {"removal", "draw"}
    assert et.text_tags("Destroy all creatures.") == {"removal", "wipe"}
    assert et.text_tags("Counter target spell.") == {"counterspell"}
    assert et.text_tags("Search your library for a basic land card") == {"ramp"}
    assert et.text_tags("Search your library for a card, put it into your hand") == {"tutor"}
    assert et.text_tags("{T}: Add {G}.") == {"ramp"}
    assert et.text_tags("Exile target creature an opponent controls.") == {"removal", "targets_opponents"}
    assert et.text_tags("") == set()


@pytest.mark.parametrize("set_name", ["CMD", "FDN"])
def test_frozen_tags_match_the_scripts(set_name):
    """Fails when a card's derived tags change: a script or rule change moves a trained network's inputs. If the
    change is meant, rebuild the file (scripts/build_effect_tags.py) and bump bolt.effect_tags.VERSION. Cards
    added to the pool since the file was written read as untagged (zeros) until then, and don't fail."""
    be = pytest.importorskip("bolt_engine")
    if not hasattr(be, "card_effects"):
        pytest.skip("engine without card_effects")
    frozen = et.load(set_name)
    assert frozen is not None and frozen["version"] == et.VERSION and frozen["tags"] == et.TAGS
    now = et.derive(set_name)
    changed = [(f["name"], f["tags"], n["tags"]) for f, n in zip(frozen["cards"], now, strict=False)
               if f["name"] != n["name"] or f["tags"] != n["tags"]]  # fmt: skip
    assert not changed, f"{len(changed)} cards' tags changed, e.g. {changed[:5]}"


def test_rows_by_number_then_name(tmp_path, monkeypatch):
    import json

    monkeypatch.setattr(et, "ROOT", tmp_path)
    (tmp_path / "assets").mkdir()
    cards = [{"name": "A", "source": "script", "tags": ["draw"]}, {"name": "B", "source": "text", "tags": ["ramp"]}]
    et.path("X").write_text(json.dumps({"version": 1, "set": "X", "tags": et.TAGS, "cards": cards}))
    r = et.rows("X", ["B", "A", "C"])
    assert r[0][et.TAGS.index("ramp")] == 1 and r[1][et.TAGS.index("draw")] == 1 and sum(r[2]) == 0
    assert all(sum(x) == 0 for x in et.rows("NOPE", ["A"]))


def test_push4_lane_wrappers():
    """Push-4 lanes wrap effects the word rules can't read: LaneW4cMass sweeps, LaneW4cP3 edicts and nested
    Villainous/Offer effects, W4cP2 granted abilities, lane mana and Treasure variants."""
    sweep = "LaneW4cMass(All {{ who: Everyone, tests: [{}], acts: [{}] }})"
    assert et.script_tags([sweep.format("OneOf([Creature]), NoneOf([Enchantment])", "Destroy")], [], "", []) == {
        "removal", "wipe"}  # fmt: skip
    assert et.script_tags([sweep.format("OneOf([Flier])", "Damage(N(1))")], [], "", []) == {"removal", "wipe", "damage"}
    assert et.script_tags([sweep.format("OneOf([Artifact])", "Destroy")], [], "", []) == set()
    assert et.script_tags([sweep.format("NoneOf([Land]), NamedLikeSlot(0)", "Exile")], [], "", []) == {"removal"}
    assert (
        et.script_tags(["LaneW4cMass(All { who: You, tests: [OneOf([Creature])], acts: [Tap] })"], [], "", []) == set()
    )
    pick = "LaneW4cP3(Pick(W4cP3Pick {{ who: {}, by_you: false, from: Controls({}), may: false, distinct: false, then: {} }}))"
    assert et.script_tags([pick.format("Opponents", "Creature", "Sacrifice")], [], "", []) == {"removal"}
    assert et.script_tags([pick.format("ThatPlayer", "Artifact", "Sacrifice")], [], "", []) == set()
    villainous = f"LaneW4cP3(Villainous {{ a: [{pick.format('ThatPlayer', 'Creature', 'Sacrifice')}], b: [Draw {{ who: You, n: 2 }}] }})"
    assert et.script_tags([villainous], [], "", []) == {"removal", "draw"}
    names = ["x", "Treasure"]
    assert et.script_tags(["CreateTokensTapped { def: 1, n: 1 }"], [], "", names) == {"ramp"}
    assert et.script_tags(["LaneW3cA(Mana(Source(LoreCounters), Color(3)))"], [], "", []) == {"ramp"}
    grant = ("CardDef { w4c_p2: W4cP2Ext { grants: [W4cP2Grant { who: W4cP2Who { controller: Any }, gives: Activated("
             "Activated { ability: Ability { targets: [Filter { any_permanent: true, controller: Any }], effects: "
             "[Destroy(0)] } }) }], gifts: [(\"Song\", Mana { source: ManaSource { }, amount: 1 })] } }")  # fmt: skip
    assert et.script_tags([], [], grant, []) == {"removal", "ramp"}


# the board wipes push 4 moved onto LaneW4cMass / LaneW4cP3 / LaneW4cZonecast2 scripts (they lost "wipe" at b90939fc)
PUSH4_WIPES = ["Harbinger of the Hunt", "Fell the Mighty", "Ravnica at War", "Raise the Palisade", "Pest Control",
               "Magmaquake", "Extinguish All Hope", "Thundermaw Hellkite", "Famine", "Wash Out", "Fortunate Few",
               "Perilous Vault", "Slinn Voda, the Rising Deep", "Whelming Wave", "Silklash Spider", "Whirlwind",
               "Dread Cacodemon", "Citywide Bust", "Child of Alara", "The Day of the Doctor", "Sudden Demise",
               "Beyond the Quiet", "Mandate of Abaddon"]  # fmt: skip


def test_push4_wipes_are_tagged_wipe():
    frozen = et.load("CMD")
    by_name = {c["name"]: c for c in frozen["cards"]}
    assert len(PUSH4_WIPES) == 23
    missing = [n for n in PUSH4_WIPES if n not in by_name or "wipe" not in by_name[n]["tags"]]
    assert not missing, f"not tagged wipe: {missing}"
    be = pytest.importorskip("bolt_engine")
    if not hasattr(be, "card_effects"):
        pytest.skip("engine without card_effects")
    now = {c["name"]: c for c in et.derive("CMD")}
    assert all(now[n]["source"] == "script" and "wipe" in now[n]["tags"] for n in PUSH4_WIPES)
