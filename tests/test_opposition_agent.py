"""Opposition Agent (CR 722.2: "you control your opponents while they're searching their libraries") through
the bindings, the service view and the bot pilot. The search stays the searcher's decision (`to_act()`, decided
from their observation); `chooser()` is the Agent's controller, who answers it. Skipped on an engine without the
CMD set or without `chooser()`."""

import pytest

be = pytest.importorskip("bolt_engine")
try:
    be.card_names("CMD")
except TypeError:
    pytest.skip("this engine has no card sets", allow_module_level=True)
if not hasattr(be.Game, "chooser"):
    pytest.skip("this engine has no chooser()", allow_module_level=True)

import bolt.service_view as sv  # noqa: E402

NAMES = be.card_names("CMD")


def searched_game(seed=3):
    """Seat 0: Swamps and Opposition Agents; seat 1: Forests and Wood Elves (its enters trigger searches for a
    Forest). Played by the rules player until seat 1 searches with seat 0's Agent out. Returns the game at that
    search."""
    agent, swamp, elves, forest, kaalia = (
        NAMES.index(n) for n in ("Opposition Agent", "Swamp", "Wood Elves", "Forest", "Kaalia of the Vast")
    )
    a = [swamp] * 60 + [agent] * 39
    b = [forest] * 60 + [elves] * 39
    g = be.Game.commander(a, b, [kaalia], [kaalia], seed, first=0, set="CMD")
    for _ in range(20_000):
        assert not g.is_over(), "no controlled search"
        if g.to_act() == 1 and g.chooser() == 0:
            return g
        g.step(g.baseline())
    raise AssertionError("no controlled search")


@pytest.fixture
def cmd_names(monkeypatch):
    monkeypatch.setattr(sv, "_NAMES", NAMES)


def test_the_agents_controller_answers_the_search_and_its_view_has_the_choice(cmd_names):
    g = searched_game()
    assert g.pending() == "Decide"
    s = sv.state(g, 0, version=1, game_id="t")
    assert s["to_act"] == 0
    assert s["view"]["controlling_search"] == {"seat": 1}
    own = g.observation(1)
    assert s["legal_actions"] == sv.actions(own, 1, viewer=0) and s["legal_actions"]
    assert s["view"]["players"][1]["hand"] is None, "the searcher's hand stays hidden"
    assert s["pending"]["player"] == 1
    # The searcher neither answers nor sees a choice.
    mine = sv.state(g, 1, version=1, game_id="t")
    assert mine["legal_actions"] == [] and mine["to_act"] == 0 and "controlling_search" not in mine["view"]


def test_the_rules_player_answers_for_the_controller_and_the_find_is_exiled():
    g = searched_game()
    before = g.observation(0)
    lib, exiled = before["players"][1]["library"], len(before["exile"])
    while g.to_act() == 1 and g.chooser() == 0:  # the bot pilot's line: baseline() for chooser()
        g.step(g.baseline())
    after = g.observation(0)
    found = lib - after["players"][1]["library"]
    assert found in (0, 1)
    assert len(after["exile"]) == exiled + found, "what was found is exiled, not put onto the battlefield"
