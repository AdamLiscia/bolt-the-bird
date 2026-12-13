"""Zero-shot Bolt at a 3-6 seat Commander table (multiplayer phase 3a; merger/mp_phase0_design.md section 7).

Today's 1v1 network plays an N-seat game by seeing every live opponent as ONE opponent: `merged_observation`
squeezes an N-player observation into the 2-player shape that the unchanged `bolt.play_encoding.encode` reads.
No training, no change to the encoding or the network. Choices the merged view can't express go to the rules
player (`game.baseline()`), which already has the which-opponent heuristics.

The merge rules (seat `me` becomes seat 0, every live opponent becomes seat 1):

- Objects: every opponent's permanents, graveyard cards, stack items and command-zone objects become the
  opponent's (`opp_field`, `opp_grave`, `opp_stack`, `opp_command`). Object ids are kept, so move pointers still
  find them. Every seat field on an object (battlefield `controller`/`owner`/`protector`, stack controller,
  `choosing.controller`, `commanders` owner) is mapped me -> 0, anyone else -> 1.
- opp life = the LOWEST live opponent's life (the opponent nearest to losing; design section 7).
- opp hand = the TOTAL of the live opponents' hand sizes (design section 7: "opp_hand and similar = totals").
- opp library = the LOWEST live opponent's library. Deliberately not the total: the library is a "how close is
  someone to losing" counter like life (mill), and three libraries summed (~270) would sit far outside anything
  the network saw (~92 at most), with no meaning a total adds.
- opp commander tax: each opponent's commanders keep their own tax; `encode` sums them, so it is the TOTAL.
- commander damage taken (mine) is unchanged: the most from any one commander. Commander damage dealt = my
  commander's most to any one live opponent (the opponents' lists concatenated, owner mapped).
- opp graveyard / command zone: the live opponents' concatenated, in seat order.
- opp lands_played, pool, pool_colors: zeros (`encode` never reads the opponent's).
- Players who have left (`left`) count for nothing: their life, hand, library, graveyard and command zone are
  dropped (CR 800.4a removes their objects anyway). Their `left`/`placement` keys go: the result is 2-player shaped.
- `active`, `pending`'s player, `monarch`, `combat.defender`, `combat.attacked`'s players, `TargetPlayer`'s
  player: me -> 0, else 1.
- multi_combat (per-attacker combat): `AttackPlayer(creature, player)` becomes the 1v1 `Attack(creature)`,
  whichever opponent it attacks, so the network decides whether the creature attacks, not whom (below).
  `MyriadCopy` is an ordinary Yes/No decision and goes to the network.
- With 2 players the observation is returned as it is, with `me` unchanged, so 1v1 encodes byte-identically.

The pilot (`bolt_pilot`), for whoever is to act:
- one legal move: that move (as the 1v1 network seat, `play_runner.run_games` with sample=False);
- a ChooseOpponent decision (attack target, "target opponent") or any `ChoosePlayer` move: `game.baseline()`;
- otherwise the network's argmax over the merged encoding. With 3+ players, when that move is one of several legal
  moves that encode identically (they differ only in which opponent they name: `TargetPlayer` at two opponents,
  one creature's `AttackPlayer` at each opponent), the rules player's move is taken if it is in that group, else
  the group's move naming the live opponent with the lowest life (the merged view's opp_life).
With 2 players it is exactly the 1v1 network seat: encode(observation, me, set_name()), argmax.
"""

import os
import threading
from pathlib import Path

import torch

from bolt.play_encoding import collate, encode


def set_name() -> str:
    """The card set the encoding's printed-facts table is read for: BOLT_PLAY_SET (scripts and the farm), else the
    service's BOLT_SET, else FDN (the default of both play_encoding.encode and the service)."""
    return (os.environ.get("BOLT_PLAY_SET") or os.environ.get("BOLT_SET") or "FDN").upper()


# The policy the zero-shot pilot loads when the kit carries none (the CMD service's kit has no player).
NET_ENV = "BOLT_MP_NET"
BASELINE_PENDING = {"ChooseOpponent", "ChoosePlayer"}
BASELINE_KINDS = {"ChoosePlayer"}

_net = None
_net_path = None
_net_lock = threading.Lock()

# The native multiplayer pilot ("net"): a network trained on 3+ seat games (the league run, cmd_mp_3) sees the
# table as it is, through play_encoding.encode(obs, seat), and plays greedily, exactly as eval_h2h_n.py judged it.
PLAY_NET_ENV = "BOLT_MP_PLAY_NET"
_play_net = None
_play_net_path = None


def n_players(obs: dict) -> int:
    return len(obs["players"])


def _live_opponents(obs: dict, me: int) -> list[int]:
    return [p for p, pl in enumerate(obs["players"]) if p != me and not pl.get("left")]


def merged_observation(obs: dict, me: int) -> tuple[dict, int]:
    """(a 2-player-shaped observation, the seat `me` has in it). See the module docstring for every rule."""
    if n_players(obs) <= 2:
        return obs, me

    def seat(p):
        return p if p is None or p < 0 else (0 if p == me else 1)

    players = obs["players"]
    opps = _live_opponents(obs, me)
    mine = {k: v for k, v in players[me].items() if k not in ("left", "placement")}
    mine["commander_damage"] = [(i, c, seat(o), n) for i, c, o, n in players[me].get("commander_damage") or []]
    them = [players[p] for p in opps]
    opp = {
        "life": min((pl["life"] for pl in them), default=0),
        "library": min((pl["library"] for pl in them), default=0),
        "hand_size": sum(pl["hand_size"] for pl in them),
        "hand": None,
        "graveyard": [x for pl in them for x in pl["graveyard"]],
        "lands_played": 0,
        "pool": 0,
        "pool_colors": dict.fromkeys(players[me].get("pool_colors") or {}, 0),
        "command": [x for pl in them for x in pl.get("command") or []],
        "commander_damage": [(i, c, seat(o), n) for pl in them for i, c, o, n in pl.get("commander_damage") or []],
    }
    if any("commander_tax" in pl for pl in them):
        opp["commander_tax"] = [x for pl in them for x in pl.get("commander_tax") or []]

    def field(e):
        e = dict(e)
        for k in ("controller", "owner", "protector"):
            if k in e:
                e[k] = seat(e[k])
        return e

    out = dict(obs)
    out["players"] = [mine, opp]
    out["active"] = seat(obs["active"])
    kind, who = obs["pending"]
    out["pending"] = (kind, seat(who) if isinstance(who, int) else who)
    out["battlefield"] = [field(e) for e in obs["battlefield"]]
    out["stack"] = [(i, c, seat(ctrl)) for i, c, ctrl in obs["stack"]]
    if obs.get("choosing"):
        out["choosing"] = {**obs["choosing"], "controller": seat(obs["choosing"]["controller"])}
    out["commanders"] = [(i, seat(o)) for i, o in obs.get("commanders") or []]
    if isinstance(obs.get("monarch"), int):
        out["monarch"] = seat(obs["monarch"])
    cb = obs.get("combat")
    if cb and "defender" in cb:
        out["combat"] = {**cb, "defender": seat(cb["defender"])}
        if "attacked" in cb:
            out["combat"]["attacked"] = [(x, seat(p)) for x, p in cb["attacked"]]
    out["legal_actions"] = [_merged_move(m, seat) for m in obs["legal_actions"]]
    return out, 0


def _merged_move(move: tuple, seat) -> tuple:
    """One legal move as the 1v1 network knows it: TargetPlayer's player mapped; multi_combat's
    AttackPlayer(creature, player) becomes the 1v1 Attack(creature), whichever opponent it attacks."""
    k, a, b, c = move
    if k == "TargetPlayer":
        return (k, seat(a), b, c)
    if k == "AttackPlayer":
        return ("Attack", a, -1, c)
    return move


def named_player(move: tuple) -> int | None:
    """The player a move names (TargetPlayer's, AttackPlayer's), or None."""
    k, a, b, _c = move
    return a if k == "TargetPlayer" else b if k == "AttackPlayer" else None


def encode_merged(obs: dict, me: int) -> dict:
    """`me`'s decision as the 1v1 network sees it (play_encoding.encode, unchanged, on the merged view)."""
    merged, m = merged_observation(obs, me)
    return encode(merged, m, set_name())


def needs_baseline(obs: dict) -> bool:
    """A decision the merged view can't express: which opponent (attack target, "target opponent", a player)."""
    return obs["pending"][0] in BASELINE_PENDING or any(a[0] in BASELINE_KINDS for a in obs["legal_actions"])


def _move_key(enc: dict, i: int) -> tuple:
    return (enc["act_kind"][i], tuple(enc["act_ptr"][i]), tuple(enc["act_card"][i]), tuple(enc["act_num"][i]),
            enc["act_player"][i])  # fmt: skip


def same_encoding(enc: dict, i: int) -> list[int]:
    """The legal moves whose encoded token equals move i's (i included): the network can't tell them apart."""
    k = _move_key(enc, i)
    return [j for j in range(len(enc["act_kind"])) if _move_key(enc, j) == k]


def load_net(path: str | os.PathLike):
    """The play network from a checkpoint, on `set_name()`'s card pool, in eval mode (cached per path)."""
    global _net, _net_path
    with _net_lock:
        if _net is None or _net_path != str(path):
            from bolt.play_net import load_checkpoint

            net = load_checkpoint(str(path), set_name())
            net.eval()
            _net, _net_path = net, str(path)
        return _net


def net_for(kit=None):
    """The network the pilot plays with: the kit's player if it has one, else the checkpoint named by
    BOLT_MP_NET. None when neither is there (the service then refuses the "bolt" pilot)."""
    net = getattr(kit, "net", None)
    if net is not None:
        return net
    path = os.environ.get(NET_ENV)
    if not path or not Path(path).is_file():
        return None
    return load_net(path)


def choose(net, obs: dict, me: int, baseline=None, model_lock=None) -> int:
    """The move (index into obs's legal actions) for `me`. `baseline()` gives the rules player's move for this
    position (called only when needed)."""
    legal = obs["legal_actions"]
    if len(legal) == 1:
        return 0
    multi = n_players(obs) > 2
    if multi and needs_baseline(obs):
        return int(baseline())
    enc = encode_merged(obs, me)
    lock = model_lock if model_lock is not None else _nolock()
    with lock, torch.no_grad():
        logits, _value = net(collate([enc]))
    i = int(torch.log_softmax(logits[0][: len(enc["act_kind"])], 0).argmax())
    if multi:
        group = same_encoding(enc, i)
        if len({legal[j] for j in group}) > 1:
            b = int(baseline())
            if b in group:
                return b
            return lowest_life_choice(obs, group)
    return i


def lowest_life_choice(obs: dict, group: list[int]) -> int:
    """Among moves that differ only in the player they name: the one naming the live opponent with the lowest
    life (the merged view's opp_life); the first of the group when none names an opponent."""
    players = obs["players"]

    def key(j):
        p = named_player(obs["legal_actions"][j])
        alive = p is not None and 0 <= p < len(players) and not players[p].get("left")
        return (0, players[p]["life"], p) if alive else (1, 0, j)

    return min(group, key=key)


class _nolock:
    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False


def bolt_pilot(game, seat: int, seed: int, kit=None, model_lock=None, net=None) -> int:
    """service.MP_PILOTS["bolt"]: the zero-shot network's move for `seat` (the seat to act). `net` overrides the
    kit's / BOLT_MP_NET's network (scripts and tests)."""
    net = net if net is not None else net_for(kit)
    if net is None:
        raise RuntimeError(f"no play network for the 'bolt' pilot (kit.net or {NET_ENV})")
    return choose(net, game.observation(seat), seat, game.baseline, model_lock)


def play_net():
    """The native pilot's network: the checkpoint named by BOLT_MP_PLAY_NET, on `set_name()`'s card pool, in eval
    mode (cached per path). None when it's unset or missing (the service then refuses the "net" pilot)."""
    global _play_net, _play_net_path
    path = os.environ.get(PLAY_NET_ENV)
    if not path or not Path(path).is_file():
        return None
    with _net_lock:
        if _play_net is None or _play_net_path != path:
            from bolt.play_net import load_checkpoint

            net = load_checkpoint(path, set_name())
            net.eval()
            _play_net, _play_net_path = net, path
        return _play_net


def native_choose(net, obs: dict, me: int, model_lock=None) -> int:
    """The move (index into obs's legal actions) for `me`: the argmax of the network's policy over the native
    encoding (no merged opponents, no rules-player fallback), as play_runner.run_games(sample=False) plays."""
    if len(obs["legal_actions"]) == 1:
        return 0
    enc = encode(obs, me, set_name())
    lock = model_lock if model_lock is not None else _nolock()
    with lock, torch.no_grad():
        logits, _value = net(collate([enc]))
    return int(torch.log_softmax(logits[0][: len(enc["act_kind"])], 0).argmax())


def net_pilot(game, seat: int, seed: int, kit=None, model_lock=None, net=None) -> int:
    """service.MP_PILOTS["net"]: the native multiplayer network's move for `seat` (the seat to act). `net`
    overrides BOLT_MP_PLAY_NET's network (scripts and tests)."""
    net = net if net is not None else play_net()
    if net is None:
        raise RuntimeError(f"no multiplayer network for the 'net' pilot ({PLAY_NET_ENV})")
    return native_choose(net, game.observation(seat), seat, model_lock)
