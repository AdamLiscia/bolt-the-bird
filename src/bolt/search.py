"""Lookahead search for the play network ("Expert+", v1): determinized PUCT.

At a decision with more than one legal move, `choose` guesses `worlds` versions of what the player can't see
(Game.determinized: the opponent's hand, both libraries, face-down cards), grows a PUCT tree in each with
sims // worlds simulations, and plays the move with the most visits summed over the worlds.

- Priors: the network's softmax over the legal moves at each node, as the "net" seat plays.
- Leaves: the value head only, from the player to act there (a game that ended: +1 / -1, a draw 0). Players
  don't alternate in Magic, so a value is turned to each node's player by who acts there, not by depth.
- The opponent inside a world is the same network (opp="net"), or the rules player (opp="rules", an
  ablation: its moves are played out, never branched on).
- Leaves are evaluated `batch` at a time in one forward pass; virtual loss spreads one batch's paths.
- A move whose step panics in the engine is pruned from its node. Paths stop growing at `depth` moves.
- Moves with one legal option are played straight through; Mulligan and Bottom aren't searched (the
  network's own argmax is played), nor, with skip_prior set, a decision whose top prior is at least that.

Searching never changes the game it was given: every world is a copy.

Budget. A decision runs either a fixed number of simulations or against the clock:
- `sims` set (eval_search.py, run_expertplus.py, tests): exactly that many, split over the worlds, and no clock
  at all unless `budget_s` is also set, so an eval is as deterministic as it always was.
- `sims` None (the default, SearchConfig()): as many as fit in `budget_s` seconds (DEFAULT_BUDGET_S when that
  is None too), timed from the start of `choose`.
- both set: at most `sims`, stopping early at `budget_s`.
The clock is read before every simulation, at every move down the tree and at every forced move played
through (_advance), so the overshoot is at most one engine step plus one batch's forward pass. A simulation cut
off mid-path has its virtual loss undone and is not counted. info["timed_out"] says the clock stopped it.
"""

from __future__ import annotations

import math
import random
import time
from dataclasses import dataclass

import torch

from bolt.play_encoding import collate, encode

SKIP_PENDING = frozenset({"Mulligan", "Bottom"})
FORCED_CAP = 500  # single-legal moves played through after one step, before a node is made anyway
DEFAULT_BUDGET_S = 1.0  # a decision's wall-clock budget when neither sims nor budget_s is given


@dataclass
class SearchConfig:
    sims: int | None = None  # None: as many as fit in the budget
    worlds: int = 4
    c_puct: float = 2.0
    batch: int = 16
    depth: int = 40
    skip_prior: float | None = None
    opp: str = "net"  # "net" or "rules"
    budget_s: float | None = None  # seconds per decision; None: none with sims set, else DEFAULT_BUDGET_S

    def deadline_s(self) -> float | None:
        """The decision's time budget in seconds, or None for no clock (a fixed sims count alone)."""
        if self.budget_s is not None:
            return self.budget_s
        return None if self.sims is not None else DEFAULT_BUDGET_S


class _OutOfTime(Exception):
    """The decision's deadline passed in the middle of a simulation."""


def _fatal(e: BaseException) -> bool:
    return isinstance(e, (KeyboardInterrupt, SystemExit))


def _result_value(g, p: int) -> float:
    """A finished game's value to player p."""
    r = g.result()
    if r == f"p{p}":
        return 1.0
    if r in ("p0", "p1"):
        return -1.0
    return 0.0


class Node:
    """A position in one world: its game (a search copy), who acts there, and its moves' statistics. W is
    the summed value to `who` of the moves' subtrees, so a node's player picks by its own W / N."""

    __slots__ = ("game", "who", "terminal", "value", "P", "N", "W", "kids", "dead", "waiting")

    def __init__(self, game, root: int):
        self.game = game
        self.terminal = game.is_over()
        self.who = None if self.terminal else game.to_act()
        # the value to player 0: set at once for a finished game, by the network otherwise
        self.value = _result_value(game, 0) if self.terminal else None
        self.P: list[float] | None = None
        self.N: list[int] = []
        self.W: list[float] = []
        self.kids: list[Node | None] = []
        self.dead: list[bool] = []
        self.waiting: list | None = None  # paths waiting on this leaf's evaluation, in the current batch

    def expand(self, priors: list[float]) -> None:
        self.P = priors
        n = len(priors)
        self.N, self.W, self.kids, self.dead = [0] * n, [0.0] * n, [None] * n, [False] * n

    def to(self, p: int) -> float:
        """This node's value to player p (it has one)."""
        return self.value if p == 0 else -self.value


def _advance(g, root: int, opp: str, deadline: float | None = None) -> None:
    """Plays forced moves on `g`: single-legal moves, and with opp="rules" the opponent's moves. Raises
    _OutOfTime once `deadline` (a perf_counter time) has passed."""
    for _ in range(FORCED_CAP):
        if g.is_over():
            return
        if deadline is not None and time.perf_counter() >= deadline:
            raise _OutOfTime
        legal = g.legal_actions()
        if len(legal) == 1:
            g.step(0)
        elif opp == "rules" and g.to_act() != root:
            g.step(g.baseline())
        else:
            return


@torch.no_grad()
def _evaluate(net, encs: list[dict]) -> list[tuple[list[float], float]]:
    """(priors over the legal moves, value to the encoded player) for each encoding, in one forward pass."""
    logits, values = net(collate(encs))
    out = []
    for e, lg, v in zip(encs, logits, values.tolist(), strict=True):
        p = torch.softmax(lg[: len(e["act_kind"])], 0)
        out.append((p.tolist(), float(v)))
    return out


class _Search:
    def __init__(
        self,
        net,
        root_game,
        me: int,
        cfg: SearchConfig,
        seed: int,
        root_priors: list[float],
        deadline: float | None = None,
    ):
        self.net, self.me, self.cfg = net, me, cfg
        self.deadline = deadline  # a perf_counter time, or None: no clock
        self.timed_out = False
        self._path: list = []  # the simulation in progress's path, for undoing it when time runs out
        self.roots: list[Node] = []
        want = root_game.legal_actions()
        rng = random.Random(seed)
        for _ in range(cfg.worlds):
            w = root_game.determinized(me, rng.getrandbits(64))
            if w.legal_actions() != want:  # a guess that changes the player's own options: not this world
                continue
            node = Node(w, me)
            node.expand(list(root_priors))
            self.roots.append(node)
        self.panics = 0

    def _child(self, node: Node, i: int) -> Node | None:
        """The node after move i from `node`, made on first visit; None (and the move pruned) on a panic."""
        kid = node.kids[i]
        if kid is not None:
            return kid
        try:
            g = node.game.clone(keep_log=False)
            g.step(i)
            _advance(g, self.me, self.cfg.opp, self.deadline)
        except BaseException as e:  # a Rust panic is a BaseException
            if _fatal(e) or isinstance(e, _OutOfTime):
                raise
            node.dead[i] = True
            self.panics += 1
            return None
        kid = Node(g, self.me)
        node.kids[i] = kid
        return kid

    def _pick(self, node: Node) -> int | None:
        total = sum(node.N)
        sq = math.sqrt(total + 1)
        fpu = node.to(node.who) if node.value is not None else 0.0
        best, best_i = -math.inf, None
        for i, p in enumerate(node.P):
            if node.dead[i]:
                continue
            n = node.N[i]
            q = node.W[i] / n if n else fpu
            u = q + self.cfg.c_puct * p * sq / (1 + n)
            if u > best:
                best, best_i = u, i
        return best_i

    def _descend(self, root: Node):
        """One simulation's path down to a leaf, with virtual loss applied: (path, leaf). path is a list of
        (node, move). The leaf is finished, at the depth cap, or not yet evaluated."""
        path, node = [], root
        self._path = path
        while True:
            self._check_clock()
            if node.terminal or node.P is None or len(path) >= self.cfg.depth:
                return path, node
            i = self._pick(node)
            if i is None:  # every move panicked: a loss to whoever acts here
                node.terminal, node.value = True, (-1.0 if node.who == 0 else 1.0)
                return path, node
            kid = self._child(node, i)
            if kid is None:
                continue  # pruned: pick again at this node
            node.N[i] += 1  # virtual loss: the path looks like a loss to the mover until it's backed up
            node.W[i] -= 1.0
            path.append((node, i))
            node = kid

    def _check_clock(self) -> None:
        if self.deadline is not None and time.perf_counter() >= self.deadline:
            raise _OutOfTime

    @staticmethod
    def _undo(path) -> None:
        """Takes back a cut-off simulation's virtual loss."""
        for node, i in path:
            node.N[i] -= 1
            node.W[i] += 1.0

    @staticmethod
    def _backup(path, leaf: Node) -> None:
        for node, i in path:
            node.W[i] += 1.0 + leaf.to(node.who)  # the virtual loss undone, the real value added

    def run(self, sims: int | None) -> None:
        """Runs `sims` simulations split over the worlds (None: no count, only the deadline stops it). Past the
        deadline it stops: the batch so far is still evaluated and backed up, the cut-off simulation dropped."""
        if not self.roots:
            return
        if sims is None and self.deadline is None:
            raise ValueError("a search needs a sims count or a deadline")
        per = max(1, sims // len(self.roots)) if sims is not None else math.inf
        left = [per] * len(self.roots)
        while any(left) and not self.timed_out:
            pending: list[Node] = []
            done_paths = []
            k = 0
            taken = 0  # paths this pass: those meeting a leaf already waiting share its evaluation
            while taken < self.cfg.batch and any(left):
                w = k % len(self.roots)
                k += 1
                if not left[w]:
                    continue
                try:
                    self._check_clock()
                    path, leaf = self._descend(self.roots[w])
                except _OutOfTime:
                    self._undo(self._path)
                    self.timed_out = True
                    break
                left[w] -= 1
                taken += 1
                if leaf.value is not None and (leaf.terminal or leaf.P is not None):
                    done_paths.append((path, leaf))
                elif leaf.waiting is not None:
                    leaf.waiting.append(path)
                else:
                    leaf.waiting = [path]
                    pending.append(leaf)
            if pending:
                encs = [encode(n.game.observation(n.who), n.who) for n in pending]
                for n, (pri, v) in zip(pending, _evaluate(self.net, encs), strict=True):
                    n.value = v if n.who == 0 else -v
                    n.expand(pri)
                    for path in n.waiting:
                        done_paths.append((path, n))
                    n.waiting = None
            for path, leaf in done_paths:
                self._backup(path, leaf)

    def q_root(self) -> float | None:
        """The root's value to `me` from the search: sum W / sum N over the root's moves, across the worlds (the
        root's player is `me`, so W is already from that side). None when nothing was visited."""
        n = sum(sum(r.N) for r in self.roots)
        return sum(sum(r.W) for r in self.roots) / n if n else None

    def visits(self, n: int) -> list[int]:
        out = [0] * n
        for r in self.roots:
            for i, v in enumerate(r.N):
                out[i] += v
        return out


def choose(net, game, me: int, cfg: SearchConfig | None = None, seed: int = 0) -> tuple[int, dict]:
    """The index into game.legal_actions() that `me` (to act) plays, and what the search did: searched
    (bool), sims (simulations run), ms, visits (per move, summed over worlds), prior, panics, and for training
    with lookahead (train_ppo_play --search-frac) `value` (the network's value of the root to `me`) and `q_root`
    (Search.q_root; None when nothing was visited)."""
    if getattr(game, "n_players", 2) > 2:  # the backup is a 2-player negamax: stays 1v1 until max^n
        raise ValueError(f"bolt.search is 2-player only; this game has {game.n_players} seats")
    cfg = cfg or SearchConfig()
    t = time.perf_counter()
    budget = cfg.deadline_s()
    deadline = None if budget is None else t + budget
    legal = game.legal_actions()
    if len(legal) == 1:
        return 0, {"searched": False, "ms": 0.0}
    obs = game.observation(me)
    ((prior, value),) = _evaluate(net, [encode(obs, me)])
    base = max(range(len(prior)), key=prior.__getitem__)
    pending = obs["pending"][0]
    if pending in SKIP_PENDING or (cfg.skip_prior is not None and prior[base] >= cfg.skip_prior):
        return base, {"searched": False, "ms": (time.perf_counter() - t) * 1000, "prior": prior, "value": value}
    s = _Search(net, game, me, cfg, seed, prior, deadline)
    s.run(cfg.sims)
    visits = s.visits(len(legal))
    # no world kept, or nothing ran: the network's own move
    pick = max(range(len(legal)), key=lambda i: (visits[i], prior[i])) if any(visits) else base
    return pick, {
        "searched": True,
        "sims": sum(visits),
        "worlds": len(s.roots),
        "ms": (time.perf_counter() - t) * 1000,
        "visits": visits,
        "prior": prior,
        "value": value,
        "q_root": s.q_root(),
        "panics": s.panics,
        "timed_out": s.timed_out,
    }
