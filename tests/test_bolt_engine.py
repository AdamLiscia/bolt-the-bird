"""The Rust engine's Python bindings (engine/bolt-py).

Skipped unless `bolt_engine` is built: `cd engine/bolt-py && maturin develop --release`.
"""

import random

import pytest

be = pytest.importorskip("bolt_engine")

BASICS = ["Plains", "Island", "Swamp", "Mountain", "Forest"]


def deck(rng: random.Random) -> list[int]:
    """Two colors' basics and 23 random supported nonland cards."""
    lands = [be.index_of(n) for n in rng.sample(BASICS, 2)]
    names = be.card_names()
    spells = [be.index_of(n) for n in be.supported() if n not in BASICS]
    spells = [c for c in spells if "Land" not in names[c]]
    return [lands[i % 2] for i in range(17)] + [rng.choice(spells) for _ in range(23)]


def play_random(g, rng: random.Random, cap: int = 20_000) -> int:
    for n in range(cap):
        if g.is_over():
            return n
        g.step(rng.randrange(len(g.legal_actions())))
    raise AssertionError("game did not end")


def test_every_fdn_card_is_supported():
    assert len(be.supported()) == 286
    assert be.card_names()[be.index_of("Savannah Lions")] == "Savannah Lions"
    with pytest.raises(ValueError):
        be.index_of("Black Lotus")


def test_unsupported_or_unknown_cards_are_rejected():
    with pytest.raises(ValueError):
        be.Game([10_000] * 40, [0] * 40, seed=1)


def test_random_games_finish_with_a_result():
    rng = random.Random(7)
    for seed in range(20):
        g = be.Game(deck(rng), deck(rng), seed=seed, first=seed % 2)
        play_random(g, rng)
        assert g.result() in {"p0", "p1", "draw"}
        assert g.legal_actions() == []
        assert g.to_act() is None


def test_actions_are_flat_tuples_and_step_checks_the_index():
    g = be.Game(deck(random.Random(1)), deck(random.Random(2)), seed=3)
    kind, a, b, c = g.legal_actions()[0]
    assert isinstance(kind, str) and all(isinstance(x, int) for x in (a, b, c))
    assert {k for k, *_ in g.legal_actions()} <= {"Keep", "Mulligan"}
    with pytest.raises(IndexError):
        g.step(len(g.legal_actions()))


def test_observation_hides_the_opponents_hand():
    g = be.Game(deck(random.Random(1)), deck(random.Random(2)), seed=3)
    o = g.observation(0)
    me, them = o["players"]
    assert len(me["hand"]) == me["hand_size"] == 7
    assert them["hand"] is None and them["hand_size"] == 7
    assert o["players"][1]["life"] == 20
    assert g.observation(1)["players"][1]["hand"] is not None


def test_clones_are_independent_and_games_replay_exactly():
    a, b = deck(random.Random(4)), deck(random.Random(5))
    g = be.Game(a, b, seed=9)
    h = g.clone()
    play_random(g, random.Random(0))
    assert h.turn == 0 and not h.is_over()
    play_random(h, random.Random(0))
    assert (g.result(), g.turn) == (h.result(), h.turn)


def test_the_baseline_player_beats_random():
    # The rules player wins about 70% against random (1,200 games, 2026-11-29). The old bar, 28 of
    # 40, sat right at that rate, so harmless engine changes failed it about half the time. 400 games
    # with a 60% bar is several standard deviations below the true rate and still well clear of 50%.
    rng = random.Random(11)
    wins = 0
    for seed in range(400):
        g = be.Game(deck(rng), deck(rng), seed=seed)
        smart = seed % 2
        while not g.is_over():
            n = len(g.legal_actions())
            g.step(g.baseline() if g.to_act() == smart else rng.randrange(n))
        wins += g.result() == f"p{smart}"
    assert wins >= 240, wins


def test_play_baseline_runs_a_whole_game_in_rust():
    a, b = deck(random.Random(1)), deck(random.Random(2))
    result, turns = be.play_baseline(a, b, seed=5)
    assert result in {"p0", "p1", "draw", "timeout"} and turns > 0
    assert be.play_baseline(a, b, seed=5) == (result, turns), "deterministic"


def test_play_games_plays_a_batch_on_threads_in_order():
    rng = random.Random(7)
    jobs = [(deck(rng), deck(rng), s, s % 2) for s in range(8)]
    smart = be.play_games(jobs, pilot="smart", rollouts=1, candidates=2, threads=4)
    assert len(smart) == 8
    assert all(r in ("p0", "p1", "draw", "timeout") and t >= 1 for r, t in smart)
    # Order and results don't depend on the thread count.
    assert be.play_games(jobs, pilot="smart", rollouts=1, candidates=2, threads=1) == smart
    # The baseline pilot here is the same player as play_baseline.
    base = be.play_games(jobs, pilot="baseline", threads=3)
    assert base == [be.play_baseline(a, b, seed=s, first=f) for a, b, s, f in jobs]


def test_play_games_rejects_bad_input():
    rng = random.Random(8)
    good = deck(rng)
    with pytest.raises(ValueError):
        be.play_games([(good, [10_000] * 40, 1, 0)])
    with pytest.raises(ValueError):
        be.play_games([(good, good, 1, 2)])
    with pytest.raises(ValueError):
        be.play_games([(good, good, 1, 0)], pilot="genius")


def test_observation_shows_combat_and_the_cards_each_move_names():
    rng = random.Random(11)
    g = be.Game(deck(rng), deck(rng), seed=11)
    saw_attack = saw_block = False
    for _ in range(3000):
        if g.is_over():
            break
        who = g.to_act()
        obs = g.observation(who)
        assert len(obs["legal_cards"]) == len(obs["legal_actions"])
        field = {e["id"]: e["card"] for e in obs["battlefield"]}
        for (kind, a, b, _c), (ca, cb, _cc) in zip(obs["legal_actions"], obs["legal_cards"], strict=True):
            if kind in ("Attack", "Block") and a in field:
                assert ca == field[a], "the card named by the move"
            if kind == "Block":
                assert cb == field[b] and b in obs["combat"]["attackers"]
                saw_block = True
            if kind in ("PassPriority", "Yes", "No", "Mode", "Amount", "TargetPlayer"):
                assert ca == -1
        if obs["combat"] and obs["combat"]["attackers"]:
            saw_attack = True
            assert all(a in field for a in obs["combat"]["attackers"])
            for _blocker, attacker in obs["combat"]["blocks"]:
                assert attacker in obs["combat"]["attackers"]
        g.step(g.baseline())
    assert saw_attack and saw_block


def test_smart_choice_move_by_move_matches_the_engines_own_smart_games():
    rng = random.Random(21)
    jobs = [(deck(rng), deck(rng), s, s % 2) for s in range(4)]
    whole = be.play_games(jobs, pilot="smart", rollouts=1, candidates=2, threads=2)
    for (a, b, seed, first), expect in zip(jobs, whole, strict=True):
        g = be.Game(a, b, seed=seed, first=first)
        n = 0
        while not g.is_over() and g.turn <= 200:
            g.step(g.smart(1, 2, seed * 1_000_003 + n))
            n += 1
        assert (g.result(), g.turn) == expect


def test_the_event_list_follows_the_game():
    rng = random.Random(31)
    g = be.Game(deck(rng), deck(rng), seed=31)
    for _ in range(400):
        if g.is_over():
            break
        g.step(g.baseline())
    ev = g.events(0)
    kinds = {e["kind"] for e in ev}
    assert {"TurnBegan", "Drew", "Moved", "Cast"} <= kinds
    assert g.events(len(ev)) == [] and g.events(len(ev) - 3) == ev[-3:]
    for e in ev:
        if e["kind"] in ("Drew", "Moved", "Cast", "Resolved"):
            assert 0 <= e["card"] < len(be.card_names()) and e["id"] >= 0
    lost = [
        sum(e["amount"] for e in ev if e["kind"] == k and e["player"] == p)
        for k in ("LifeLost", "LifeGained")
        for p in (0, 1)
    ]
    lives = [g.observation(0)["players"][p]["life"] for p in (0, 1)]
    assert lives == [20 - lost[0] + lost[2], 20 - lost[1] + lost[3]], "life totals add up from the events"


def test_turning_auto_pass_off_changes_no_decision():
    rng = random.Random(41)
    a, b = deck(rng), deck(rng)
    on = be.Game(a, b, seed=41)
    off = be.Game(a, b, seed=41)
    off.auto_pass = False
    for _ in range(5000):
        if on.is_over():
            break
        while not off.is_over() and len(off.legal_actions()) == 1 and off.legal_actions()[0][0] == "PassPriority":
            off.step(0)  # the passes auto-pass would have made
        assert on.legal_actions() == off.legal_actions()
        i = on.baseline()
        on.step(i)
        off.step(i)
    while not off.is_over() and len(off.legal_actions()) == 1 and off.legal_actions()[0][0] == "PassPriority":
        off.step(0)
    assert on.result() == off.result() and on.turn == off.turn


def _midgame(seed: int):
    rng = random.Random(seed)
    g = be.Game(deck(rng), deck(rng), seed=seed)
    while not g.is_over() and g.turn < 5:
        g.step(g.baseline())
    return g


def _hand(g, p):
    return [c for _, c in g.observation(p)["players"][p]["hand"]]


def test_determinized_copies_keep_what_the_viewer_sees_and_no_log():
    g = _midgame(3)
    me = g.to_act()
    opp = 1 - me
    n = len(g.events())
    assert n > 0
    worlds = [g.determinized(me, s) for s in range(20)]
    for w in worlds:
        assert w.legal_actions() == g.legal_actions()  # the viewer's options, index for index
        assert _hand(w, me) == _hand(g, me)
        assert w.events() == []
    assert len({tuple(_hand(w, opp)) for w in worlds}) > 1  # the guessed hands differ
    w = worlds[0]
    w.step(0)
    assert w.events() == [] and len(g.events()) == n  # a search copy logs nothing; the game is untouched
    a, b = g.determinized(me, 7), g.determinized(me, 7)
    assert _hand(a, opp) == _hand(b, opp)
    with pytest.raises(ValueError):
        g.determinized(2, 0)


def test_clone_can_leave_the_event_log_behind():
    g = _midgame(4)
    n = len(g.events())
    c = g.clone(keep_log=False)
    assert c.events() == [] and c.legal_actions() == g.legal_actions()
    assert len(g.clone().events()) == n
    if not c.is_over():
        c.step(0)
        assert c.events() == [] and len(g.events()) == n
