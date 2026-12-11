"""Plays many games at once with the play network (Phase 4, P3b; docs/play/P3_DESIGN.md).

`run_games` keeps a batch of games in lockstep. Seats are "net" (the network chooses), "rules" (the
rules-based player), "search" (the network with lookahead, bolt.search) or "smart" (the smart player, via
Game.smart with the seed the engine's own smart games use, so its games match the engine's exactly). Whenever games wait on the network, all their
decisions go through one forward pass. Moves with one legal option are played without asking.

Recorded steps (the network's seats by default, or the seats in `record`, e.g. the smart player as a
teacher for distillation) carry the encoding, the chosen move, and, for network moves, its log
probability and the value estimate. `run_parallel` splits the jobs across worker processes; a worker
that dies (the engine's rare memory corruption) has its share rerun in a fresh process.

Multiplayer (phase 3b): a job is (deck, deck, ..., seed, first) with 2-6 decks (Commander only past 2), and
`seats` has one entry per deck. 3+ seat games come from be.Game.commander_seats; their results carry "pK" (or
"draw") and "placements", their caps scale with the seat count (seat_caps), and the lookahead search is refused
(it is a 2-player negamax). A 2-player job plays exactly as before: same games, records and results.
"""

import json
import math
import multiprocessing as mp
import os
import time
from dataclasses import dataclass

import bolt_engine as be
import torch

from bolt import search as _search
from bolt.play_encoding import KINDS, collate, encode

# The card set games are played in (BOLT_PLAY_SET, default FDN: the engine's original call).
PLAY_SET = os.environ.get("BOLT_PLAY_SET", "FDN").upper()
SET_KW = {} if PLAY_SET == "FDN" else {"set": PLAY_SET}
# BOLT_PLAY_FORMAT=commander: 1v1 Commander (be.Game.commander, 40 life), each deck a (commanders, cards)
# pair (bolt.cmd_decks); otherwise the 40-card game, each deck a list of card numbers.
PLAY_FORMAT = os.environ.get("BOLT_PLAY_FORMAT", "limited").lower()


def new_game(a, b, seed, first):
    """The engine game for one job's decks, in PLAY_FORMAT."""
    if PLAY_FORMAT == "commander":
        return be.Game.commander(a[1], b[1], a[0], b[0], seed, first=first, set=PLAY_SET)
    return be.Game(a, b, seed=seed, first=first, **SET_KW)


def new_game_seats(decks, seed, first, multi_combat=False):
    """A 3-6 seat Commander game (be.Game.commander_seats), each deck a (commanders, cards) pair. multi_combat
    (phase 1c): each attacker picks its own defending player (AttackPlayer moves) instead of combat-lite's one
    ChooseOpponent per combat."""
    if PLAY_FORMAT != "commander":
        raise ValueError(f"{len(decks)}-seat games are Commander only (BOLT_PLAY_FORMAT=commander)")
    if not hasattr(be.Game, "commander_seats"):
        raise RuntimeError("this engine has no multiplayer games (bolt_engine.Game.commander_seats)")
    kw = {"multi_combat": True} if multi_combat else {}
    return be.Game.commander_seats([d[1] for d in decks], [d[0] for d in decks], seed, first=first, set=PLAY_SET,
                                   **kw)  # fmt: skip


def job_decks(job) -> list:
    """A job's decks: (deck, ..., seed, first)."""
    return list(job[:-2])


def job_seed(job) -> int:
    return job[-2]


def start_game(job, multi_combat=False):
    """The engine game for a job: new_game for 2 decks (unchanged), new_game_seats for more."""
    decks = job_decks(job)
    if len(decks) == 2:
        return new_game(decks[0], decks[1], job[-2], job[-1])
    if multi_combat:
        return new_game_seats(decks, job[-2], job[-1], multi_combat=True)
    return new_game_seats(decks, job[-2], job[-1])


MAX_TURNS = 200  # the engine's own limit (bolt-cards play.rs)
# A player can loop inside one turn (activating an ability forever), where the turn limit never
# triggers; normal games take a few hundred moves. Capped games count as timeouts.
MAX_MOVES = 20_000
# Commander: 100-card decks at 40 life run longer per move, and one runaway game holds up its whole worker
# chunk (2026-11-27, the desktop's first cmd_play_1 iteration). Real 1v1 games end long before turn 80;
# capped games count as timeouts (a draw).
CMD_MAX_TURNS = 80
CMD_MAX_MOVES = 6_000
# Moves in one turn before the game is called a loop: a draw (scored as a timeout) with its samples dropped.
# 2026-11-29: cmd_play_1's move caps were free repeatable actions taken thousands of times in one turn (Chain of
# Smog copies, Lightning Greaves re-equips, Blessing of Leeches regenerations); normal turns take tens of moves.
TURN_MOVES = int(os.environ.get("BOLT_TURN_MOVES", "1500"))


def seat_caps(n: int) -> tuple[int, int]:
    """(turns, moves) caps for an n-seat Commander game: max(80, 40 n) and max(6000, 1500 n) (phase-0 design
    section 5); for 2 seats exactly CMD_MAX_TURNS and CMD_MAX_MOVES."""
    if n <= 2:
        return CMD_MAX_TURNS, CMD_MAX_MOVES
    return max(CMD_MAX_TURNS, 40 * n), max(CMD_MAX_MOVES, 1500 * n)


def seat_scale(n: int) -> float:
    """How much longer an n-seat game's turns are than a 1v1's: every stack item and step needs n passes, so moves
    per turn grow ~n/2 (TURN_MOVES and HANG_S scale by it). 1 for 2 seats."""
    return max(1.0, n / 2)


def game_time_scale(n: int) -> float:
    """An n-seat game's time budget (GAME_S) against a 1v1's: ~n/2 times the turns, each ~n/2 times the moves (the
    design's ~8-12x wall time at 4 seats is mostly that), so (n/2)^2: 4x at 4 seats, 9x at 6. 1 for 2 seats."""
    return seat_scale(n) ** 2


# A worker's heartbeat (set by _proc): a shared array, and this worker's slot in it, holding the time of
# its last engine call and the game (index in its chunk) the call was for. The parent kills a worker whose
# heartbeat stops for HANG_S seconds: a single engine call that never returns (2026-11-27, cmd_play_1: a
# worker 9.5 minutes at full CPU inside one call, so no move cap ever got a turn).
_BEAT = None
HANG_S = float(os.environ.get("BOLT_HANG_S", "120"))
HANG_LOG = os.environ.get("BOLT_HANG_LOG")
# A game's own time budget (its engine calls and encoding, not the shared network passes): past it the game is
# a timeout with no samples. 2026-11-27: a cmd_play_1 game crawled instead of freezing (each move slower, the
# heartbeat still beating), and ran the same seed into the ground three times. Normal games take 1-30 s.
GAME_S = float(os.environ.get("BOLT_GAME_S", "150"))
# Smart moves are slow by design (up to their ms cap each): a game gets its smart moves' allowance on top of
# GAME_S (ms per move made, or the measured time when uncapped), so an eval game of ~350 capped smart moves
# (~70 s) isn't cut as a crawl (2026-11-27, BOLT_GAME_S=60: eval seeds 9030 and 9033).  # where hung games are written (one JSON line each), if set


def _beat(gi: int) -> None:
    if _BEAT is not None:
        arr, slot = _BEAT
        arr[2 * slot] = time.time()
        arr[2 * slot + 1] = gi


CAST_KINDS = {"Cast", "CastKicked", "CastWith", "CastFlashback", "CastModal", "CastAlternative", "CastX",
              "CastFromGraveyard", "CastFromGraveyardAs", "CastHarmonize", "CastOmen"}  # fmt: skip


def _commander_cards(g, n: int = 2) -> list:
    """Each player's commander card numbers, from the opening command zones ([] each outside Commander)."""
    try:
        o = g.observation(0)
        return [{c for _i, c, _t in o["players"][p].get("command") or []} for p in range(n)]
    except BaseException as e:
        if isinstance(e, (KeyboardInterrupt, SystemExit)):
            raise
        return [set() for _ in range(n)]


def _hand(g, p: int) -> list:
    """Player p's hand as card numbers, from their own observation."""
    return [c for _i, c in g.observation(p)["players"][p].get("hand") or []]


def _n(track: dict) -> int:
    """The game's seat count (run_games puts it in each game's track; 2 when absent)."""
    return track.get("n", 2)


def opening_hands(g, track: dict) -> None:
    """Once the mulligans are over (turn 1 has begun): each player's kept hand, and where the event log stands then,
    so cards_drawn counts only what came into hand afterwards. Two observations a game; nothing else changes."""
    if g is None or g.turn < 1:
        return
    try:
        track["opening"] = ([_hand(g, p) for p in range(_n(track))], len(g.events(0)), g.turn)
    except BaseException as e:  # a Rust panic too: the game's draw record is then left out
        if isinstance(e, (KeyboardInterrupt, SystemExit)):
            raise
        track["opening"] = False


def cards_drawn(g, track: dict) -> list | None:
    """[[turn, card], ...] per player: the kept opening hand at turn 0, then every card that moved from its owner's
    library to a hand (draws, and tutors or "put it into your hand" from the library), at the turn it happened.
    Returns to hand from the battlefield, graveyard, exile or stack don't count. From the engine's event log
    (Moved Library -> Hand), so a card drawn, put back and drawn again is listed twice. None without an opening hand
    (the game ended or failed before turn 1). Limits: the log stops at the engine's MAX_LOG (200k) events, and a card
    face down on the battlefield or in exile when the game ends is named -2 by the log and left out."""
    opening = track.get("opening")
    if not opening or g is None:
        return None
    hands, since, turn = opening
    out = [[[0, c] for c in hands[p]] for p in range(len(hands))]
    for e in g.events(since):
        kind = e["kind"]
        if kind == "TurnBegan":
            turn = e["turn"]
        elif kind == "Moved" and e["from"] == "Library" and e["to"] == "Hand" and e["card"] >= 0:
            out[e["owner"]].append([turn, e["card"]])
    return out


def end_summary(g, r: dict, track: dict, max_moves: int, max_turns: int) -> dict:
    """How a game ended and what it looked like, for the trainer's game log: end_reason, final life and
    commander damage taken per player, and the loop/board flags (cheap: one observation at the end)."""
    engine = getattr(g, "end_reason", None) if g is not None else None
    res = r["result"]
    n = _n(track)
    out: dict = {"loop_capped": bool(engine and "loop cap" in engine),
                 "board_too_large": bool(engine and engine.startswith("board too large"))}  # fmt: skip
    obs = None
    if g is not None and res != "error":
        try:
            obs = g.observation(0)
        except BaseException as e:
            if isinstance(e, (KeyboardInterrupt, SystemExit)):
                raise
    if obs is not None and "players" not in obs:  # a stand-in game without a full observation
        obs = None
    if obs is not None:
        out["life"] = [obs["players"][p]["life"] for p in range(n)]
        out["commander_damage_taken"] = [max((x for *_, x in obs["players"][p].get("commander_damage") or []),
                                             default=0) for p in range(n)]  # fmt: skip
        field = obs["battlefield"]
        for p in range(n):
            track["max_permanents"][p] = max(track["max_permanents"][p], sum(e["controller"] == p for e in field))
    if res == "error":
        why = "error"
    elif r.get("loop"):
        why = "loop"
    elif r.get("hung") or r.get("slow"):
        why = "timeout"
    elif res == "timeout":
        why = (
            "move_cap" if r.get("moves", 0) >= max_moves else "turn_cap" if r.get("turn", 0) > max_turns else "timeout"
        )
    elif engine:
        why = "board_too_large" if out["board_too_large"] else "loop_cap" if out["loop_capped"] else engine
    elif n > 2 and res.startswith("p"):  # the last one standing: the others left one by one
        why = "last_standing"
    elif res in ("p0", "p1") and obs is not None:
        q = 1 - int(res[1])
        pl = obs["players"][q]
        why = ("life" if pl["life"] <= 0 else "commander_damage" if out["commander_damage_taken"][q] >= 21
               else "decked" if pl["library"] == 0 else "other")  # fmt: skip
    else:
        why = "draw" if res == "draw" else "other"
    out["end_reason"] = why
    if engine:
        out["engine_reason"] = engine
    if g is not None and track.get("opening"):  # the draw record: new keys, logging only
        try:
            drawn = cards_drawn(g, track)
            hands = [_hand(g, p) for p in range(n)]
        except BaseException as e:  # a Rust panic too: the record goes without them
            if isinstance(e, (KeyboardInterrupt, SystemExit)):
                raise
            drawn = None
        if drawn is not None:
            out.update(cards_drawn=drawn, hand_at_end=hands, commander_cards=[sorted(x) for x in track["cmd"]])
    out.update(cards_played=track["cards"], lands_played=[sum(1 for _t, _c, land in x if land) for x in
               track["kinds"]], commander_cast_turn=track["cmd_turn"], commander_casts=track["cmd_casts"],
               max_permanents=track["max_permanents"])  # fmt: skip
    if "actions" in track:  # the replay record: the game again from its seed, on the same engine and deck file
        out.update(actions=encode_actions(track["actions"]), life_by_turn=track["life_by_turn"])
    return out


def _life_at_turn(g, track: dict) -> None:
    """[turn, life 0, life 1] as a new turn begins (one observation a turn), for the replay picker's comebacks."""
    try:
        pl = g.observation(0)["players"]
        track["life_by_turn"].append([g.turn, *(x["life"] for x in pl[: _n(track)])])
    except BaseException as e:  # a Rust panic too: the record goes without that turn
        if isinstance(e, (KeyboardInterrupt, SystemExit)):
            raise


_DIGITS = "0123456789abcdefghijklmnopqrstuvwxyz"


def encode_actions(actions: list) -> str:
    """A game's chosen action indices as text: one base-36 digit each when below 36, else "(" + base 36 + ")"."""
    out = []
    for i in actions:
        if 0 <= i < 36:
            out.append(_DIGITS[i])
        else:
            n, d = i, ""
            while True:
                n, r = divmod(n, 36)
                d = _DIGITS[r] + d
                if not n:
                    break
            out.append(f"({d})")
    return "".join(out)


def decode_actions(text: str) -> list:
    out, k = [], 0
    while k < len(text):
        if text[k] == "(":
            j = text.index(")", k)
            out.append(int(text[k + 1 : j], 36))
            k = j + 1
        else:
            out.append(int(text[k], 36))
            k += 1
    return out


def _card_names() -> list:
    try:
        return list(be.card_names() if PLAY_SET == "FDN" else be.card_names(PLAY_SET))
    except BaseException as e:
        if isinstance(e, (KeyboardInterrupt, SystemExit)):
            raise
        return []


def board_summary(g, n: int = 2) -> dict:
    """Moves aside, what a stopped game's board looked like: permanents per player and the 5 most common."""
    import collections

    try:
        field = g.observation(0)["battlefield"]
        names = be.card_names() if PLAY_SET == "FDN" else be.card_names(PLAY_SET)
    except BaseException as e:  # a Rust panic too
        if isinstance(e, (KeyboardInterrupt, SystemExit)):
            raise
        return {}
    per = [sum(1 for e in field if e["controller"] == p) for p in range(n)]
    top = collections.Counter(names[e["card"]] if 0 <= e["card"] < len(names) else "hidden" for e in field)
    return {"turn": g.turn, "permanents": per, "most_common": top.most_common(5)}


def _result(g) -> str:
    return g.result()


def _placements(g) -> list | None:
    """A 3+ seat game's places by seat (1 = the winner; None for a seat still in), if the engine reports them."""
    try:
        return [int(x) or None for x in g.placements()] if hasattr(g, "placements") else None
    except BaseException as e:  # a Rust panic too: the result goes without them
        if isinstance(e, (KeyboardInterrupt, SystemExit)):
            raise
        return None


@torch.no_grad()
def _forward(net, encs, chunk=256):
    logits, values = [], []
    for i in range(0, len(encs), chunk):
        lg, v = net(collate(encs[i : i + chunk]))
        logits += list(lg)
        values += v.tolist()
    return logits, values


def run_games(net, jobs, seats=("net", "rules"), sample=True, seed=0, smart=(1, 2), record=None,
              max_turns=None, game_offset=0, max_moves=None, label_with=None, opp_net=None, progress=0,
              skip=(), game_s=None, search=None, search_train=None, multi_combat=False, loop_sink=None):  # fmt: skip
    """jobs: (deck_a, deck_b, seed, first), a Commander deck being (commanders, cards), or with 3-6 seats
    (deck, ..., seed, first) and one seat per deck (every job the same count). Returns
    {"results": [{"result", "turn"[, "placements"]}], "steps": [...]}. smart=(rollouts, candidates[, ms]): the smart seat's
    search, ms capping its time per move.

    label_with=(rollouts, candidates[, ms]): recorded network steps get the smart player's choice in that
    position as "action" (the label) and the network's own move as "played", which is what the game
    follows (DAgger: the teacher labels the positions the student reaches).

    skip: games (indices into jobs) not played: an earlier run hung on them. Each is a timeout with no steps.
    game_s: each game's own time budget (default GAME_S, 0 = none), plus its smart moves' allowance (ms each, or
    their time when uncapped); a game past it is a timeout with no steps,
    its result carrying "slow": {moves, turn, permanents, most_common} for the hang log.

    Seat "search" (Expert+): `net` with lookahead (bolt.search.choose, configured by `search`, a SearchConfig;
    default SearchConfig(): about a second a decision), seeded per move like the smart seat. It is never recorded unless named in
    `record`. Each game's result carries "search_ms": the milliseconds of each searched decision; search time
    is allowed on top of game_s, like smart moves'.

    multi_combat (train_ppo_play --multi-combat): 3+ seat games use the engine's per-attacker combat (phase 1c).
    2-player jobs ignore it.
    loop_sink (lane LS hook, default None = off, and then nothing here changes): a callable given
    (game index, [loop-found event dicts]) once per game after play, for a games-side loop log. With it,
    each 2-player game's engine tracks loops passively for both seats (no offers, no change to any move or record).

    search_train (training with lookahead, train_ppo_play --search-frac; None = off, and then nothing here changes):
    a SearchTrain. At each recorded "net" decision with more than one legal move and at most its max_objects
    objects, a coin (its own RNG, so the sampling generator is untouched) comes up heads with probability
    `frac`; on heads bolt.search.choose runs, and if it searched (worlds and sims > 0) its pick is played and the
    step carries "searched" 1, "pi" (the visit shares, one per legal move, summing to 1), "q_root", and the
    network's own logp of the pick and root value (so finite_rows and GAE keep it). A search the clock cut below
    min_sims of its sims keeps its move and its value but no target: "searched" 2, "pi" all 0. Every other decision
    (tails, or a search that didn't run: Mulligan, Bottom, skip_prior, no world kept) samples as today, "searched"
    0. Each game's result gets "xi": its searched decisions, heads, panics, timeouts, top priors >= 0.95, ms."""
    counts = {len(job_decks(j)) for j in jobs}
    if len(counts) > 1:
        raise ValueError(f"run_games: every job needs the same number of decks, got {sorted(counts)}")
    n_seats = counts.pop() if counts else 2
    if len(seats) != n_seats:
        raise ValueError(f"run_games: {len(seats)} seats for {n_seats}-deck jobs")
    if n_seats > 2 and ("search" in seats or search_train is not None):
        raise ValueError("the lookahead search is 2-player only (a negamax): no search seat or --search-frac with "
                         f"{n_seats} seats")  # fmt: skip
    game_s = GAME_S * game_time_scale(n_seats) if game_s is None else game_s
    turn_cap = int(TURN_MOVES * seat_scale(n_seats)) if TURN_MOVES else 0
    xi_rng = None
    if search_train is not None:
        import random as _random

        xi_rng = _random.Random(seed * 7_919 + 17)
        xi = [{"heads": 0, "searched": 0, "no_target": 0, "panics": 0, "timed_out": 0, "top95": 0, "ms": []}
              for _ in jobs]  # fmt: skip
    record = {i for i, s in enumerate(seats) if s == "net"} if record is None else set(record)
    commander = PLAY_FORMAT == "commander"
    if max_turns is None:
        max_turns = seat_caps(n_seats)[0] if commander else MAX_TURNS
    if max_moves is None:
        max_moves = seat_caps(n_seats)[1] if commander else MAX_MOVES
    # seat "opp": another network (a past checkpoint) samples its moves; it is never recorded
    gen = torch.Generator().manual_seed(seed)
    skip = set(skip)
    games = []
    for gi, job in enumerate(jobs):
        _beat(gi)
        games.append(None if gi in skip else start_game(job, multi_combat))
        if loop_sink is not None and games[-1] is not None and len(job) == 4 and hasattr(games[-1], "enable_loops"):
            games[-1].enable_loops([], [0, 1])
    # what each game did, for the game log: [[turn, card], ...] cast or played per player, and the rest
    n = n_seats
    track = [{"n": n, "cards": [[] for _ in range(n)], "kinds": [[] for _ in range(n)], "cmd_turn": [None] * n,
              "cmd_casts": [0] * n, "max_permanents": [0] * n,
              "cmd": _commander_cards(g, n) if g is not None else [set() for _ in range(n)],
              "actions": [], "life_by_turn": []}
             for g in games]  # fmt: skip
    moves = [0] * len(games)
    results: list = [{"result": "timeout", "turn": 0, "hung": True} if gi in skip else None for gi in range(len(games))]
    steps = []
    live = [gi for gi in range(len(games)) if gi not in skip]
    t0 = time.time()
    own = [0.0] * len(games)  # each game's own seconds so far
    slow: set = set()

    allowance = [0.0] * len(games)  # each game's smart moves' allowance, on top of game_s

    def smart_call(gi, args, cap):
        t = time.time()
        try:
            return games[gi].smart(*args)
        finally:
            allowance[gi] += cap / 1000 if cap else time.time() - t

    def over(gi, since):
        if not game_s or own[gi] + time.time() - since <= game_s + allowance[gi]:
            return False
        own[gi] += time.time() - since
        results[gi] = {"result": "timeout", "turn": games[gi].turn, "hung": True,
                       "slow": {"moves": moves[gi], "seconds": round(own[gi]), **board_summary(games[gi], n)}}  # fmt: skip
        slow.add(gi)
        return True

    import collections

    last = [collections.deque(maxlen=30) for _ in games]  # each game's last moves: panic and loop records
    turn_moves = [[0, 0] for _ in games]  # per game: [turn, moves made in it]
    names = _card_names()

    def play(gi, i, obs=None, enc=None):
        _beat(gi)
        try:  # (pending kind, action kind, card name or None): cheap, and what a panic's replay needs to find its spot
            if obs is not None:
                kind, cards = obs["legal_actions"][i][0], obs["legal_cards"][i]
            elif enc is not None:  # the network's move: its encoding has the kind and the cards (+1)
                k = enc["act_kind"][i]
                kind, cards = KINDS[k] if k < len(KINDS) else "?", [c - 1 for c in enc["act_card"][i]]
            else:
                kind, cards = games[gi].legal_actions()[i][0], ()
            c = next((x for x in cards if x >= 0), None)
            pk = getattr(games[gi], "pending", lambda: None)()  # the decision asked, e.g. "ChooseTarget"
            last[gi].append((pk, kind, names[c] if c is not None and c < len(names) else None))
            if kind in CAST_KINDS or kind == "PlayLand":
                g, t = games[gi], track[gi]
                who = g.to_act()
                if c is None:  # a rules or smart move: its card from the observation (casts and lands only)
                    c = next((x for x in g.observation(who)["legal_cards"][i] if x >= 0), None)
                if c is not None:
                    t["cards"][who].append([g.turn, c])
                    t["kinds"][who].append((g.turn, c, kind == "PlayLand"))
                    if kind != "PlayLand" and c in t["cmd"][who]:
                        t["cmd_casts"][who] += 1
                        if t["cmd_turn"][who] is None:
                            t["cmd_turn"][who] = g.turn
            if obs is not None:  # permanents per player, from observations already at hand
                field = obs["battlefield"]
                mp = track[gi]["max_permanents"]
                for p in range(n):
                    mp[p] = max(mp[p], sum(e["controller"] == p for e in field))
        except BaseException as e:
            if isinstance(e, (KeyboardInterrupt, SystemExit)):
                raise
        games[gi].step(i)
        track[gi]["actions"].append(i)  # the replay record (Bolt TV): every chosen index, both seats, in order
        moves[gi] += 1
        if track[gi].get("opening") is None and games[gi].turn >= 1:
            opening_hands(games[gi], track[gi])
        tm = turn_moves[gi]
        if tm[0] != games[gi].turn:
            tm[0], tm[1] = games[gi].turn, 0
            _life_at_turn(games[gi], track[gi])
        tm[1] += 1

    def failed(gi, e) -> None:
        """An engine error ends game gi: its result says what it was doing, for the hang log."""
        slow.add(gi)  # its samples go too: a game cut short by the engine has no real outcome
        results[gi] = {"result": "error", "turn": games[gi].turn,
                       "panic": {"message": str(e)[:300], "moves": moves[gi], "turn": games[gi].turn,
                                 "last": list(last[gi])}}  # fmt: skip

    while live:
        waiting = []
        for gi in live:
            g = games[gi]
            since = time.time()
            try:
                while True:
                    _beat(gi)
                    if over(gi, since):
                        break
                    if g.is_over():
                        results[gi] = {"result": _result(g), "turn": g.turn}
                        if n > 2:
                            results[gi]["placements"] = _placements(g)
                        break
                    if g.turn > max_turns or moves[gi] >= max_moves:
                        results[gi] = {"result": "timeout", "turn": g.turn}
                        break
                    if turn_cap and turn_moves[gi][1] >= turn_cap:  # a loop: draw, and its samples go
                        results[gi] = {"result": "timeout", "turn": g.turn, "loop": True}
                        slow.add(gi)
                        break
                    who = g.to_act()
                    seat = seats[who]
                    if seat in ("net", "opp"):
                        obs = g.observation(who)
                        if not obs["legal_actions"]:  # an engine bug: nothing legal to do
                            failed(gi, "no legal actions")
                            break
                        if len(obs["legal_actions"]) == 1:
                            play(gi, 0, obs)
                            continue
                        enc = encode(obs, who)
                        if (
                            xi_rng is not None
                            and seat == "net"
                            and who in record
                            and len(enc["card"]) <= (search_train.max_objects or len(enc["card"]))
                            and xi_rng.random() < search_train.frac
                        ):
                            step = _search_step(net, g, who, enc, search_train, job_seed(jobs[gi]), moves[gi], xi[gi])
                            if step is not None:
                                allowance[gi] += step.pop("_s")
                                step["game"] = game_offset + gi
                                steps.append(step)
                                play(gi, step["action"], enc=enc)
                                continue
                        waiting.append((gi, who, enc))
                        break
                    if seat == "rules":
                        i = g.baseline()
                    elif seat == "search":
                        t_s = time.time()
                        seed_ = (job_seed(jobs[gi]) * 1_000_003 + moves[gi]) % 2**64
                        i, info = _search.choose(net, g, who, search, seed_)
                        allowance[gi] += time.time() - t_s
                        if info["searched"]:
                            track[gi].setdefault("search_ms", []).append(round(info["ms"], 2))
                    else:
                        seed_ = (job_seed(jobs[gi]) * 1_000_003 + moves[gi]) % 2**64
                        i = smart_call(
                            gi, (smart[0], smart[1], seed_, *smart[2:]), smart[2] if len(smart) > 2 else None
                        )
                    seen = None
                    if who in record:
                        seen = g.observation(who)
                        if len(seen["legal_actions"]) > 1:
                            steps.append({"game": game_offset + gi, "seat": who, "enc": encode(seen, who),
                                          "action": i, "logp": None, "value": None})  # fmt: skip
                    play(gi, i, seen)
            except BaseException as e:  # an engine error (a Rust panic is a BaseException) ends that game
                if isinstance(e, (KeyboardInterrupt, SystemExit)):
                    raise
                failed(gi, e)
            if gi not in slow:
                own[gi] += time.time() - since
        if waiting:
            _beat(-1)  # the network's forward pass: no game's engine call
            t_fwd = time.time()
            mine = [w for w in waiting if seats[w[1]] == "net"]
            theirs = [w for w in waiting if seats[w[1]] == "opp"]
            logits, values = _forward(net, [e for _, _, e in mine]) if mine else ([], [])
            if theirs:
                lo, vo = _forward(opp_net, [e for _, _, e in theirs])
                logits, values = logits + lo, values + vo
            t_fwd = time.time() - t_fwd
            for gi, _, _ in waiting:  # each waiting game is charged the whole pass: a huge board slows it
                own[gi] += t_fwd
            for (gi, who, enc), lg, v in zip(mine + theirs, logits, values, strict=True):
                lp = torch.log_softmax(lg[: len(enc["act_kind"])], 0)
                i = int(torch.multinomial(lp.exp(), 1, generator=gen)) if sample else int(lp.argmax())
                if who in record and seats[who] == "net":
                    step = {"game": game_offset + gi, "seat": who, "enc": enc, "action": i, "logp": float(lp[i]),
                            "value": v}  # fmt: skip
                    if xi_rng is not None:
                        step.update(searched=0, pi=None, q_root=None)
                    if label_with is not None:
                        seed_ = (job_seed(jobs[gi]) * 1_000_003 + moves[gi]) % 2**64
                        step["played"] = i
                        try:
                            _beat(gi)
                            step["action"] = smart_call(gi, (label_with[0], label_with[1], seed_, *label_with[2:]),
                                                        label_with[2] if len(label_with) > 2 else None)  # fmt: skip
                        except BaseException as e:  # a Rust panic too
                            if isinstance(e, (KeyboardInterrupt, SystemExit)):
                                raise
                            step = None
                    if step is not None:
                        steps.append(step)
                since = time.time()
                try:
                    play(gi, i, enc=enc)
                except BaseException as e:  # a Rust panic too
                    if isinstance(e, (KeyboardInterrupt, SystemExit)):
                        raise
                    failed(gi, e)
                own[gi] += time.time() - since
        before = len(games) - len(live)
        live = [gi for gi in live if results[gi] is None]
        done = len(games) - len(live)
        if progress and (done // progress > before // progress or (done == len(games) and done != before)):
            # a stalled game shows as a worker that stops reporting (2026-11-27, the desktop's cmd_play_1)
            # (not `slow`: that name is the set of games whose samples are dropped, 2026-11-27)
            longest = max(live, key=lambda gi: moves[gi], default=None)
            tail = (
                f"; longest still playing: game {game_offset + longest}, {moves[longest]} moves"
                if longest is not None
                else ""
            )
            print(f"[worker {os.getpid()}] {done}/{len(games)} games done, {time.time() - t0:.0f}s{tail}", flush=True)
    for gi, r in enumerate(results):  # every game's length and ending, for the trainer's game log
        r.setdefault("moves", moves[gi])
        if "search_ms" in track[gi]:
            r["search_ms"] = track[gi]["search_ms"]
        if xi_rng is not None:
            r["xi"] = {**xi[gi], "rss_mb": _rss_mb()}
        r["summary"] = end_summary(games[gi], r, track[gi], max_moves, max_turns)
        if r["summary"]["end_reason"] in ("loop", "move_cap", "turn_cap"):  # loops name themselves
            r["summary"]["last_actions"] = [list(x) for x in last[gi]]
    if loop_sink is not None:
        for gi, g in enumerate(games):
            if g is not None and getattr(g, "loops_enabled", False):
                loop_sink(game_offset + gi, [json.loads(js) | {"seat": s} for s, js in g.loop_found()])
    if slow:  # games stopped for time, or ended by an engine error, leave no samples
        for st in steps:
            gi = st["game"] - game_offset
            if gi in slow:
                results[gi]["dropped_steps"] = results[gi].get("dropped_steps", 0) + 1
        steps = [st for st in steps if st["game"] - game_offset not in slow]
    return {"results": results, "steps": steps}


def _rss_mb() -> float:
    """This process's peak resident memory so far, in MB (ru_maxrss: bytes on macOS, KB on Linux)."""
    import resource
    import sys

    r = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return round(r / (1 << 20) if sys.platform == "darwin" else r / 1024, 1)


@dataclass
class SearchTrain:
    """Training with lookahead (run_games' search_train): search a `frac` share of the recorded network decisions
    with `cfg` (a bolt.search.SearchConfig), never those with more than `max_objects` objects (0 = no limit). A
    search the clock cut off below `min_sims` x cfg.sims gives no policy target."""

    frac: float
    cfg: object
    max_objects: int = 256
    min_sims: float = 0.5


def _search_step(net, g, who, enc, st: SearchTrain, job_seed: int, move: int, tally: dict) -> dict | None:
    """One heads decision: bolt.search.choose on the real game, and the recorded step for it, or None when the
    search didn't run (the caller samples instead). The step's "_s" is the search's seconds."""
    t = time.time()
    seed_ = (job_seed * 1_000_003 + move) % 2**64  # as the "search" seat seeds its moves
    tally["heads"] += 1
    i, info = _search.choose(net, g, who, st.cfg, seed_)
    if not (info.get("searched") and info.get("worlds", 0) > 0 and info.get("sims", 0) > 0):
        return None
    visits, prior = info["visits"], info["prior"]
    n = len(enc["act_kind"])
    assert len(visits) == n and len(prior) == n, (len(visits), len(prior), n)  # visits[i] is the encoding's move i
    tally["searched"] += 1
    tally["panics"] += info["panics"]
    tally["timed_out"] += bool(info["timed_out"])
    tally["top95"] += max(prior) >= 0.95
    tally["ms"].append(round(info["ms"], 2))
    total = sum(visits)
    cut = info["timed_out"] and st.cfg.sims is not None and total < st.min_sims * st.cfg.sims
    if cut:
        tally["no_target"] += 1
    return {"seat": who, "enc": enc, "action": i,
            # the network's own log-probability of the move played (floored, so a zero prior stays finite) and its
            # value of the root: the row stays in finite_rows and GAE; its advantage is zeroed in the update
            "logp": math.log(max(prior[i], 1e-30)), "value": float(info["value"]),
            "searched": 2 if cut else 1, "pi": [0.0] * n if cut else [v / total for v in visits],
            "q_root": info["q_root"], "_s": time.time() - t}  # fmt: skip


def _die_with_parent(parent: int) -> None:
    """Pool initializer: a worker whose parent is gone exits instead of playing on (2026-11-18:
    workers of killed evaluations looped for two hours at full CPU)."""
    import os
    import threading
    import time

    def watch():
        while True:
            time.sleep(1)
            if os.getppid() != parent:
                os._exit(1)

    threading.Thread(target=watch, daemon=True).start()


def _load(net_state):
    if net_state is None:
        return None
    from bolt.play_net import load_checkpoint

    config, state = net_state
    return load_checkpoint({"config": config, "model": state}).eval()


def _state(net):
    return None if net is None else (net.config, {k: v.cpu() for k, v in net.state_dict().items()})


def _worker(args):
    torch.set_num_threads(1)
    net_state, jobs, kw = args
    kw.setdefault("progress", 16)
    compact = kw.pop("compact", False)
    net = _load(net_state)
    if "opp_net" in kw:
        kw["opp_net"] = _load(kw["opp_net"])
    out = run_games(net, jobs, **kw)
    if compact:  # arrays, not Python dicts: ~30x smaller to send back and to hold
        from bolt.play_data import to_arrays

        off = kw.get("game_offset", 0)
        for st in out["steps"]:
            st["game"] -= off
        arr = to_arrays(out["steps"], out["results"], xi=kw.get("search_train") is not None)
        arr["game"] += off
        out = {"results": out["results"], "arrays": arr}
    return out


def _versioned(worker, version, args):
    """run_parallel(net_source=...): the chunk's result, with the version of the weights it was played with."""
    out = worker(args)
    out["version"] = version
    return out


def _proc(slot, beats, out_q, worker, key, args, parent):
    """One worker process: plays its chunk, heartbeat in beats[slot], and sends (key, result) back."""
    global _BEAT
    _die_with_parent(parent)
    _BEAT = (beats, slot)
    out_q.put((key, worker(args)))


def _hang_record(job, seats, kw, index):
    decks, seed_, first = job_decks(job), job[-2], job[-1]
    more = {f"deck_{k}": d for k, d in enumerate(decks[2:], 2)}  # 3+ seats: deck_2, deck_3, ...
    a, b = decks[0], decks[1]
    return {"time": time.strftime("%Y-%m-%d %H:%M:%S"), "set": PLAY_SET, "format": PLAY_FORMAT, "job": index,
            "seed": seed_, "first": first, "seats": list(seats), "sample": kw.get("sample", True),
            # the smart player's settings only where it played (a smart seat) or labelled (label_with)
            **({"smart": list(kw.get("smart", (1, 2)))} if "smart" in seats else {}),
            **({"label_with": list(kw["label_with"])} if kw.get("label_with") else {}),
            **({"multi_combat": True} if kw.get("multi_combat") and len(job_decks(job)) > 2 else {}),
            "deck_a": a, "deck_b": b, **more}  # fmt: skip


class Stopped(Exception):
    """run_parallel's `stop` said to stop: its workers are killed, nothing is returned."""


def run_parallel(net, jobs, workers=6, chunk=None, seed=0, retries=2, compact=False, hang_s=None, hang_log=None,
                 worker=None, stop=None, net_source=None, **kw):  # fmt: skip
    """run_games split across spawn worker processes; results in job order. With compact=True the
    workers return recorded steps as bolt.play_data arrays ("arrays") instead of "steps".

    A worker whose heartbeat stops for hang_s seconds (default HANG_S; 0 turns it off), an engine call that
    never returns, is killed, and its chunk rerun without that game: a timeout with no steps, written to
    hang_log (default BOLT_HANG_LOG) as one JSON line with its decks, seed, seats and pilot settings. A worker
    that dies (the engine's rare memory corruption) has its chunk rerun, up to `retries` times. `stop`, a
    callable checked about once a second, ends the run early: workers killed, Stopped raised.

    `net_source` (train_ppo_play --overlap-update; `net` is then unused): a callable returning (version,
    (config, state dict)), e.g. bolt.play_ppo.WeightBoard.latest, read each time a chunk starts (a rerun
    too), so chunks started later play with newer weights. The state it returns must never be changed
    afterwards (WeightBoard publishes copies). Every recorded step then carries the version that played it:
    "version" in the arrays (compact) or in each step."""
    import collections
    import functools
    import json
    import queue

    worker = worker or _worker
    n_seats = max((len(job_decks(j)) for j in jobs), default=2)
    hang_s = HANG_S * seat_scale(n_seats) if hang_s is None else hang_s
    hang_log = hang_log or HANG_LOG
    net_state = _state(net) if net_source is None else None
    if kw.get("opp_net") is not None:
        kw["opp_net"] = _state(kw["opp_net"])
    chunk = chunk or max(1, -(-len(jobs) // workers))
    parts = {k: jobs[k : k + chunk] for k in range(0, len(jobs), chunk)}
    ctx = mp.get_context("spawn")
    out_q = ctx.Queue()
    beats = ctx.RawArray("d", 2 * workers)
    pending = collections.deque(sorted(parts))
    running: dict = {}  # chunk key -> (process, slot)
    free = list(range(workers))
    done: dict = {}
    crashes: collections.Counter = collections.Counter()
    skip: dict = collections.defaultdict(set)
    seats = kw.get("seats", ("net", "rules"))

    def drain(wait):
        while True:
            try:
                key, out = out_q.get(timeout=wait)
            except queue.Empty:
                return
            done[key] = out
            wait = 0.05

    def log(rec):
        if hang_log:
            with open(hang_log, "a") as f:
                f.write(json.dumps(rec) + "\n")

    def leave_out(k, gi, why):
        """Leave game gi of chunk k out of its rerun: a timeout, logged."""
        skip[k].add(gi)
        rec = {**_hang_record(parts[k][gi], seats, kw, k + gi), "why": why}
        print(f"HANG: game {k + gi} (seed {rec['seed']}): {why}; worker killed, chunk rerun without it", flush=True)
        log(rec)

    def release(k):
        p, slot = running.pop(k)
        p.join(timeout=10)
        if p.is_alive():
            p.kill()
            p.join()
        free.append(slot)

    while pending or running:
        if stop is not None and stop():  # e.g. SIGTERM: the caller saves what it has and exits
            for k in list(running):
                running[k][0].kill()
                release(k)
            raise Stopped()
        while pending and free:
            k = pending.popleft()
            slot = free.pop()
            beats[2 * slot], beats[2 * slot + 1] = time.time(), -1
            args = (
                net_state,
                parts[k],
                {**kw, "seed": seed + k, "game_offset": k, "compact": compact, "skip": skip[k]},
            )
            run = worker
            if net_source is not None:  # the newest published weights, and their version with the result
                version, state = net_source()
                args = (state, *args[1:])
                run = functools.partial(_versioned, worker, version)
            p = ctx.Process(target=_proc, args=(slot, beats, out_q, run, k, args, os.getpid()), daemon=True)
            p.start()
            running[k] = (p, slot)
        drain(1.0)
        for k in list(running):
            p, slot = running[k]
            if k in done:
                release(k)
            elif not p.is_alive():
                drain(0.5)  # a result sent just before it exited
                if k not in done:
                    gi = int(beats[2 * slot + 1])
                    release(k)
                    crashes[k] += 1
                    if crashes[k] > retries:
                        raise RuntimeError(f"worker processes kept dying on job chunks {[k]}")
                    if crashes[k] > 1 and 0 <= gi < len(parts[k]) and gi not in skip[k]:
                        # died twice: the second time, leave out the game it was playing (a seed that kills
                        # its worker every time, e.g. out of memory, must not end the run)
                        leave_out(k, gi, "worker died twice")
                        # its next game gets the same chance: a chunk with two such seeds (r7's Cloud
                        # recursion, 12-11) leaves out both instead of raising; a run that never hit two
                        # plays the same games as before
                        crashes[k] = 1
                    pending.append(k)
            elif hang_s and time.time() - beats[2 * slot] > hang_s:
                gi = int(beats[2 * slot + 1])
                p.kill()
                release(k)
                if 0 <= gi < len(parts[k]) and gi not in skip[k]:
                    leave_out(k, gi, f"no engine call returned for {hang_s:.0f}s")
                else:  # stalled outside a game's engine call: rerun the chunk as for a crash
                    crashes[k] += 1
                    if crashes[k] > retries:
                        raise RuntimeError(f"job chunk {k} kept stalling outside a game")
                pending.appendleft(k)
    keys = sorted(done)
    for k in keys:  # games stopped by their time budget, or by an engine panic: logged here, once
        for gi, r in enumerate(done[k]["results"]):
            if r.get("slow"):
                rec = {**_hang_record(parts[k][gi], seats, kw, k + gi), "why": "over its time budget", **r["slow"]}
                print(f"SLOW: game {k + gi} (seed {rec['seed']}) stopped after {r['slow'].get('seconds')}s, "
                      f"{r['slow'].get('moves')} moves, permanents {r['slow'].get('permanents')}", flush=True)  # fmt: skip
                log(rec)
            if r.get("panic"):
                rec = {**_hang_record(parts[k][gi], seats, kw, k + gi), "why": "engine panic", **r["panic"],
                       "dropped_steps": r.get("dropped_steps", 0)}  # fmt: skip
                print(f"PANIC: game {k + gi} (seed {rec['seed']}) at move {rec['moves']}, {rec['dropped_steps']} "
                      f"recorded decisions dropped: {rec['message'][:120]}",
                      flush=True)  # fmt: skip
                log(rec)
    results = [r for k in keys for r in done[k]["results"]]
    if net_source is not None:
        import numpy as np

        for k in keys:
            v = done[k]["version"]
            if compact:
                done[k]["arrays"]["version"] = np.full(len(done[k]["arrays"]["action"]), v, dtype=np.int32)
            else:
                for st in done[k]["steps"]:
                    st["version"] = v
    if compact:
        from bolt.play_data import concat

        return {"results": results, "arrays": concat([done[k]["arrays"] for k in keys])}
    return {"results": results, "steps": [st for k in keys for st in done[k]["steps"]]}
