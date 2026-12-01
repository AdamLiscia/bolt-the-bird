"""bolt.search: determinized PUCT over the play network. The tree is tested on a toy game with the network
stubbed out; the real engine (Game.determinized) where the built bolt_engine has it."""

import math
import random
import time

import pytest

from bolt import search
from bolt.search import SearchConfig


class Nim:
    """A pile of stones; the mover takes 1 or 2 (or only 1 when one is left), taking the last stone wins.
    `again` lists pile sizes after which the same player moves again (players needn't alternate). The
    engine Game's API, as much as search uses."""

    def __init__(self, n, who=0, again=(), worlds=None, panic_at=None):
        self.n, self.who, self.again, self.worlds, self.panic_at = n, who, set(again), worlds, panic_at
        self.winner = None

    def legal_actions(self):
        return [] if self.winner is not None else [("Take", k, 0, 0) for k in (1, 2)[: min(2, self.n)]]

    def step(self, i):
        k = i + 1
        if self.panic_at == (self.n, k):
            raise BaseException("engine panic")  # a pyo3 PanicException is a BaseException
        self.n -= k
        if self.n == 0:
            self.winner = self.who
        elif self.n not in self.again:
            self.who = 1 - self.who
        return self.winner is not None

    def is_over(self):
        return self.winner is not None

    def to_act(self):
        return None if self.winner is not None else self.who

    def result(self):
        return None if self.winner is None else f"p{self.winner}"

    def clone(self, keep_log=True):
        g = Nim(self.n, self.who, self.again, self.worlds, self.panic_at)
        g.winner = self.winner
        return g

    def determinized(self, viewer, seed):
        g = self.clone(keep_log=False)
        if self.worlds is not None:
            self.worlds.append(seed)
        return g

    def baseline(self):
        return 0

    def observation(self, who):
        return {"pending": ("Priority", who), "n": len(self.legal_actions())}


@pytest.fixture
def stub(monkeypatch):
    """The network: uniform priors and a value of 0 everywhere, counting forward passes and batch sizes."""
    calls = []
    monkeypatch.setattr(search, "encode", lambda obs, who: {"act_kind": [0] * obs["n"]})

    def evaluate(net, encs):
        calls.append(len(encs))
        return [([1 / len(e["act_kind"])] * len(e["act_kind"]), 0.0) for e in encs]

    monkeypatch.setattr(search, "_evaluate", evaluate)
    return calls


def test_finds_the_winning_move(stub):
    # 4 stones: take 1 (leaving 3, a loss for the opponent); taking 2 lets them take the last 2
    i, info = search.choose(None, Nim(4), 0, SearchConfig(sims=200, worlds=2, batch=4), seed=1)
    assert i == 0 and info["searched"]
    assert info["visits"][0] > info["visits"][1]
    assert info["sims"] == 200


def _wins(n, who, again, memo):
    """Whether the player to move at a pile of n wins with perfect play (who moves next follows `again`)."""
    if (n, who) not in memo:
        outs = []
        for k in (1, 2)[: min(2, n)]:
            m = n - k
            outs.append(m == 0 or (_wins(m, who, again, memo) if m in again else not _wins(m, 1 - who, again, memo)))
        memo[(n, who)] = any(outs)
    return memo[(n, who)]


def test_value_sign_follows_who_acts_not_depth(stub):
    # After a pile of 3 the same player moves again: a tree that flipped signs by depth would misjudge it.
    again = (3,)
    memo = {}
    good = [
        i
        for i, k in enumerate((1, 2))
        if (5 - k in again and _wins(5 - k, 0, again, memo))
        or (5 - k not in again and not _wins(5 - k, 1, again, memo))
    ]
    assert len(good) == 1  # one winning move here
    i, _ = search.choose(None, Nim(5, again=again), 0, SearchConfig(sims=400, worlds=1, batch=8), seed=3)
    assert i == good[0]


def test_panicking_moves_are_pruned(stub):
    i, info = search.choose(None, Nim(4, panic_at=(4, 1)), 0, SearchConfig(sims=40, worlds=2, batch=4))
    assert i == 1 and info["panics"] >= 1
    assert info["visits"][0] == 0


def test_single_legal_and_skipped_decisions_are_not_searched(stub, monkeypatch):
    i, info = search.choose(None, Nim(1), 0)
    assert (i, info["searched"]) == (0, False)
    g = Nim(4)
    g.observation = lambda who: {"pending": ("Mulligan", who), "n": 2}
    assert search.choose(None, g, 0)[1]["searched"] is False
    # a confident network: skip_prior
    monkeypatch.setattr(search, "_evaluate", lambda net, encs: [([0.95, 0.05], 0.0) for _ in encs])
    i, info = search.choose(None, Nim(4), 0, SearchConfig(skip_prior=0.9))
    assert (i, info["searched"]) == (0, False)


def test_worlds_are_seeded_and_the_search_is_reproducible(stub):
    seen_a, seen_b = [], []
    a = search.choose(None, Nim(7, worlds=seen_a), 0, SearchConfig(sims=64, worlds=4), seed=9)
    b = search.choose(None, Nim(7, worlds=seen_b), 0, SearchConfig(sims=64, worlds=4), seed=9)
    assert seen_a == seen_b and len(set(seen_a)) == 4
    assert a[0] == b[0] and a[1]["visits"] == b[1]["visits"]


def test_leaves_are_batched(stub):
    search.choose(None, Nim(30), 0, SearchConfig(sims=64, worlds=4, batch=8))
    assert stub[0] == 1  # the root
    assert max(stub[1:]) <= 8 and sum(stub[1:]) <= 64
    assert any(n > 1 for n in stub[1:])


def test_virtual_loss_is_undone(stub):
    s = search._Search(None, Nim(6), 0, SearchConfig(sims=32, worlds=1, batch=8), 0, [0.5, 0.5])
    s.run(32)

    def check(node):
        if node is None or node.P is None:
            return
        for i, kid in enumerate(node.kids):
            if kid is not None and node.N[i]:
                # every backed-up value is in [-1, 1]: a leftover virtual loss would push W below -N
                assert -node.N[i] - 1e-9 <= node.W[i] <= node.N[i] + 1e-9
            check(kid)

    check(s.roots[0])
    assert sum(s.roots[0].N) == 32
    assert all(math.isfinite(w) for w in s.roots[0].W)


def test_the_rules_opponent_is_played_out_not_branched(stub):
    s = search._Search(None, Nim(6), 0, SearchConfig(sims=16, worlds=1, opp="rules"), 0, [0.5, 0.5])
    s.run(16)

    def nodes(n):
        if n is None:
            return []
        return [n] + [m for k in n.kids for m in nodes(k)]

    assert all(n.who in (0, None) for n in nodes(s.roots[0]))


class Slow(Nim):
    """Nim whose every step sleeps `step_s`, and after the root move plays `forced` single-legal moves before
    the pile is taken: a stand-in for a giant board, where each engine step is slow."""

    def __init__(self, n, step_s=0.0, forced=0, **kw):
        super().__init__(n, **kw)
        self.step_s, self.forced, self.left = step_s, forced, None

    def legal_actions(self):
        if self.left:
            return [("Pass", 0, 0, 0)]
        return super().legal_actions()

    def step(self, i):
        time.sleep(self.step_s)
        if self.left:
            self.left -= 1
            return False
        over = super().step(i)
        if self.left is None:
            self.left = self.forced
        return over

    def clone(self, keep_log=True):
        g = Slow(self.n, self.step_s, self.forced, who=self.who, again=self.again)
        g.winner, g.left = self.winner, self.left
        return g


def test_a_fixed_sims_count_never_reads_the_clock(stub, monkeypatch):
    # an eval passes sims: no deadline, so a clock that says time is long up changes nothing
    assert SearchConfig(sims=64).deadline_s() is None
    ref = search.choose(None, Nim(7), 0, SearchConfig(sims=64, worlds=4), seed=9)
    ticks = iter(range(0, 10**9, 10**6))
    monkeypatch.setattr(search.time, "perf_counter", lambda: float(next(ticks)))
    got = search.choose(None, Nim(7), 0, SearchConfig(sims=64, worlds=4), seed=9)
    assert got[0] == ref[0] and got[1]["visits"] == ref[1]["visits"] and got[1]["sims"] == 64
    assert got[1]["timed_out"] is False


def test_the_default_is_a_time_budget(stub):
    assert SearchConfig().deadline_s() == search.DEFAULT_BUDGET_S
    assert SearchConfig(budget_s=0.3).deadline_s() == 0.3
    t = time.perf_counter()
    i, info = search.choose(None, Slow(30, step_s=0.002), 0, SearchConfig(budget_s=0.2, worlds=2, batch=4))
    took = time.perf_counter() - t
    assert info["searched"] and info["timed_out"] and info["sims"] > 0
    assert took < 0.2 + 0.15
    assert 0 <= i < 2


def test_a_budget_caps_a_fixed_sims_count(stub):
    t = time.perf_counter()
    _, info = search.choose(None, Slow(30, step_s=0.002), 0, SearchConfig(sims=10**6, budget_s=0.15, worlds=2))
    assert info["timed_out"] and 0 < info["sims"] < 10**6
    assert time.perf_counter() - t < 0.15 + 0.15


def test_the_budget_is_checked_between_forced_moves(stub):
    # every child plays 400 slow forced moves (4 s at 10 ms each): the clock must cut in during _advance
    t = time.perf_counter()
    _, info = search.choose(None, Slow(5, step_s=0.01, forced=400), 0, SearchConfig(budget_s=0.1, worlds=1))
    assert info["timed_out"]
    assert time.perf_counter() - t < 0.1 + 0.1


def test_a_cut_off_simulation_leaves_no_virtual_loss(stub):
    s = search._Search(
        None, Slow(30, step_s=0.002), 0, SearchConfig(worlds=1, batch=8), 0, [0.5, 0.5],
        deadline=time.perf_counter() + 0.1,
    )  # fmt: skip
    backed = []
    real = s._backup
    s._backup = lambda path, leaf: (backed.append(1), real(path, leaf))
    s.run(None)
    assert s.timed_out
    # every visit counted at the root was backed up: a cut-off path's virtual loss was taken back
    assert sum(s.roots[0].N) == len(backed) > 0

    def check(node):
        if node is None or node.P is None:
            return
        for i, kid in enumerate(node.kids):
            assert node.N[i] >= 0
            if node.N[i]:
                assert -node.N[i] - 1e-9 <= node.W[i] <= node.N[i] + 1e-9
                assert kid is not None and (kid.P is None or sum(kid.N) <= node.N[i])
            check(kid)

    check(s.roots[0])


# The real engine: a Commander-free 40-card game (FDN), where Game.determinized exists.
be = pytest.importorskip("bolt_engine")
needs_determinized = pytest.mark.skipif(
    not hasattr(be.Game, "determinized"), reason="bolt_engine built before Game.determinized"
)


def _midgame(seed=3):
    from test_bolt_engine import deck

    rng = random.Random(seed)
    g = be.Game(deck(rng), deck(rng), seed=seed)
    while not g.is_over() and g.turn < 4:
        g.step(g.baseline())
    return g


@needs_determinized
def test_search_on_a_real_game_returns_a_legal_move():
    import torch

    from bolt.play_net import PlayNet

    torch.manual_seed(0)
    net = PlayNet(len(be.card_names())).eval()
    g = _midgame()
    while not g.is_over() and len(g.legal_actions()) < 2:
        g.step(0)
    me = g.to_act()
    before = g.legal_actions()
    i, info = search.choose(net, g, me, SearchConfig(sims=16, worlds=2, batch=4), seed=1)
    assert 0 <= i < len(before) and g.legal_actions() == before
    if info["searched"]:
        assert info["sims"] == 16 and info["worlds"] >= 1
