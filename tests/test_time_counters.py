"""Lane suspend: `Game.time_counters()` is for the service's view only. The observation has no key for it,
so what the play network reads doesn't change."""

import pytest

be = pytest.importorskip("bolt_engine")
if not hasattr(be.Game, "time_counters"):
    pytest.skip("this engine predates lane suspend", allow_module_level=True)

from bolt.play_encoding import encode  # noqa: E402

NAMES = be.card_names("CMD")
IDX = {n: i for i, n in enumerate(NAMES)}
VISION, WURM = IDX["Ancestral Vision"], IDX["Waning Wurm"]


def cards_of(g, who):
    """Object id -> card number for the hand of `who`."""
    return dict(tuple(x) for x in g.observation(who)["players"][who]["hand"])


def choose(g, who):
    """Suspends Ancestral Vision, casts Waning Wurm, plays lands; otherwise passes the time."""
    legal = g.legal_actions()
    hand = cards_of(g, who)
    for kind, card in (("Activate", VISION), ("Cast", WURM)):
        for i, a in enumerate(legal):
            if a[0] == kind and hand.get(a[1]) == card:
                return i
    kinds = [a[0] for a in legal]
    for kind in ("PlayLand", "PassPriority", "FinishAttacks", "FinishBlocks", "Keep"):
        if kind in kinds:
            return kinds.index(kind)
    return 0


def game_with_both():
    deck = [IDX["Island"]] * 28 + [IDX["Swamp"]] * 28 + [VISION] * 21 + [WURM] * 22
    kind = [IDX["Mogis, God of Slaughter"]]
    g = be.Game.commander(deck, deck, kind, kind, 3, first=0, set="CMD")
    for _ in range(3000):
        assert not g.is_over(), "no turn had both cards out"
        counts = dict(g.time_counters())
        who = g.to_act()
        obs = g.observation(who)
        exiled = {i for i, c in obs["exile"] if c == VISION}
        out = {o["id"] for o in obs["battlefield"] if o["card"] == WURM}
        if exiled & counts.keys() and out & counts.keys():
            return g, who, counts, exiled, out
        g.step(choose(g, who))
    pytest.fail("never had both cards out")


def test_time_counters_shows_suspended_cards_and_vanishing_permanents():
    _g, _who, counts, exiled, out = game_with_both()
    assert set(counts) <= exiled | out
    assert all(1 <= counts[c] <= 4 for c in exiled & counts.keys())
    assert all(1 <= counts[c] <= 2 for c in out & counts.keys())


def keys(x):
    if isinstance(x, dict):
        return set(x) | {k for v in x.values() for k in keys(v)}
    if isinstance(x, (list, tuple)):
        return {k for v in x for k in keys(v)}
    return set()


def test_the_observation_and_the_networks_input_dont_have_them():
    g, who, counts, _exiled, _out = game_with_both()
    obs = g.observation(who)
    assert not [k for k in keys(obs) if isinstance(k, str) and "time" in k]
    before = encode(obs, who, "CMD")
    with_counts = {**obs, "time_counters": sorted(counts.items())}
    assert encode(with_counts, who, "CMD") == before
    g.time_counters()
    assert encode(g.observation(who), who, "CMD") == before  # reading them changes nothing
