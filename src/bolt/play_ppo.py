"""Self-play PPO for the play network (Phase 4, P3d; docs/play/P3_DESIGN.md).

Reward: +1 for a win, -1 for a loss, 0 otherwise, at the end of the game only. Advantages come from
`gae` (generalised advantage estimation, gamma = 1): with lambda = 1 a move's advantage is the
result minus the value estimate made when it was played; lower lambda credits each move more with the
change in the value estimate it caused, which is less noisy in a ~100-move game. The update is the drafter's clipped PPO
objective (bolt.rl.ppo_loss) with a KL leash to a fixed reference policy (the distilled network),
plus value regression to the result.
"""

import numpy as np
import torch

from bolt.play_data import batch, groups
from bolt.play_encoding import GLOBAL_NAMES, PENDING
from bolt.rl import ppo_loss

PENDING_AT = GLOBAL_NAMES.index(f"pending_{PENDING[0]}")

FIXED = (("net", "rules"), ("rules", "net"), ("net", "smart"), ("smart", "net"))


def league(n_games: int, past: list, self_only: bool = False) -> list:
    """(seats, games) for one iteration: a quarter against the rules-based player, a quarter against the
    smart player, a quarter against past checkpoints (seat "opp"), a quarter self-play (both seats
    recorded); with no past checkpoints yet, self-play takes that quarter too. Every pairing is
    played from both seats."""
    if self_only:  # half against past checkpoints (once there are any), the rest against itself
        parts = {}
        if past:
            parts[("net", "opp")] = parts[("opp", "net")] = n_games // 4
        parts[("net", "net")] = n_games - sum(parts.values())
        return list(parts.items())
    parts = {s: n_games // 8 for s in FIXED}
    if past:
        parts[("net", "opp")] = parts[("opp", "net")] = n_games // 8
    parts[("net", "net")] = n_games - sum(parts.values())
    return list(parts.items())


def gae(arr: dict, lam: float = 0.95, gamma: float = 1.0):
    """(advantages, returns) per recorded move. A trajectory is one seat's moves in one game, in
    recording order (steps of different games interleave). The only reward is the result `z` after
    the last move; delta_t = gamma * V_{t+1} - V_t, and z - V_last for the last move."""
    v = arr["value"].astype(np.float64)
    z = arr["z"].astype(np.float64)
    adv = np.zeros(len(v))
    traj: dict = {}
    for i, key in enumerate(zip(arr["game"].tolist(), arr["seat"].tolist(), strict=True)):
        traj.setdefault(key, []).append(i)
    for rows in traj.values():
        nxt = 0.0
        for k in range(len(rows) - 1, -1, -1):
            i = rows[k]
            target = z[i] if k == len(rows) - 1 else gamma * v[rows[k + 1]]
            nxt = (target - v[i]) + gamma * lam * nxt
            adv[i] = nxt
    return adv.astype(np.float32), (adv + v).astype(np.float32)


def behaviour_stats(lp_now: torch.Tensor, lp_behaviour: torch.Tensor) -> dict:
    """Per decision, how far the current policy is from the one that played it, from the chosen move's
    log-probability now and the one stored when it was played (bolt.rl.ppo_loss's `old_lp`): the PPO ratio,
    |ratio - 1| (the logged ratio_dev) and k3 = (ratio - 1) - log(ratio), an unbiased, never negative estimate of
    KL(behaviour || current) from the moves the behaviour policy sampled (Schulman's "Approximating KL")."""
    log_ratio = lp_now - lp_behaviour
    ratio = log_ratio.exp()
    return {"ratio": ratio, "dev": (ratio - 1).abs(), "kl_behav": (ratio - 1) - log_ratio}


def ppo_step(net, ref_net, opt, arr, idx, adv, clip=0.2, kl_coef=0.02, value_coef=0.5, max_grad=1.0,
             ret=None, on_bad=None, ent_coef=0.0, version=None, distill_coef=0.0) -> dict:  # fmt: skip
    """One gradient step on the decisions at idx (advantages `adv`, aligned with idx). The value head
    regresses to `ret` (aligned with idx) when given, otherwise to the game result.

    The ratio and its clipping always use arr["logp"], the log-probability stored when the move was played, by
    the network that played it; nothing recomputes it here. With `version` (the update's network version,
    --overlap-update) and arr["version"] (each decision's behaviour network version, run_parallel's
    net_source), the stats also carry the staleness (versions behind: mean, max, decisions per value),
    "kl_behav" (k3 KL from the behaviour policy, behaviour_stats) and |ratio - 1| per staleness
    ("by_stale": staleness -> [decisions, |ratio - 1| sum]). Without them, nothing changes.

    A group whose loss isn't finite is left out of the step (on_bad(rows, x, parts) is called with it, to dump
    it) and counted in stats["bad_groups"]; a non-finite gradient skips the whole step (stats["bad_grad"]).
    2026-11-27: one non-finite group in iteration 30 ended cmd_play_1.

    Training with lookahead (arr has "pi" and "searched", train_ppo_play --search-frac): the stats also carry
    "ce_search" (cross-entropy of the network's policy against the search's visit shares, averaged over this step's
    rows with a target, searched == 1), "top1_agree" (share of them whose network argmax is the move the search
    played) and "searched_rows"; with distill_coef > 0, distill_coef x ce_search is added to the loss. The PPO
    surrogate of searched rows is masked by the caller (advantage 0, after standardization). Without "pi" in arr
    nothing changes."""
    n = len(idx)
    xi = "pi" in arr and "searched" in arr
    if xi:
        n_target = int((arr["searched"][idx] == 1).sum())
        stats_xi = {"ce_search": 0.0, "top1_agree": 0.0, "searched_rows": n_target}
    pos = {int(i): k for k, i in enumerate(idx)}
    total = 0.0
    bad_groups = 0
    stats = {"clipped": 0.0, "kl": 0.0, "value_mse": 0.0, "entropy": 0.0, "ratio_dev": 0.0, "value_mse_z": 0.0,
             "entropy_norm": 0.0, "log_legal": 0.0}  # fmt: skip
    by_kind: dict = {}  # pending kind -> [decisions, entropy sum, normalized entropy sum, |ratio - 1| sum]
    stale = version is not None and "version" in arr
    if stale:
        behind = version - arr["version"][idx].astype(np.int64)
        stats["staleness"], stats["staleness_max"], stats["kl_behav"] = float(behind.mean()), int(behind.max()), 0.0
        by_stale: dict = {}
    for g in groups(arr, idx):
        x, action, z = batch(arr, g)
        logits, value = net(x)
        if ref_net is not None:
            with torch.no_grad():
                ref = ref_net(x)[0]
        else:
            ref = logits.detach()
        a = adv[[pos[int(i)] for i in g]]
        old = torch.as_tensor(arr["logp"][g])
        pl, st = ppo_loss(logits, ref, action, old, a, clip, kl_coef)
        with torch.no_grad():  # against the game's result whatever the target: comparable across --lam settings
            mse_z = torch.nn.functional.mse_loss(value, z).item()
        if ret is not None:
            z = ret[[pos[int(i)] for i in g]]
        vl = torch.nn.functional.mse_loss(value, z)
        w = len(g) / n
        if not (torch.isfinite(pl) and torch.isfinite(vl)):
            bad_groups += 1
            if on_bad is not None:
                on_bad(g, x, {"policy_loss": float(pl), "value_loss": float(vl), "adv": a, "old_logp": old,
                              "logits": logits.detach(), "value": value.detach(), "target": z})  # fmt: skip
            continue
        if ent_coef:
            # an entropy bonus, the logged `entropy`: each decision's entropy over its legal moves, averaged. The
            # padded moves are -inf: their probability is exactly 0 and their log-prob is masked to 0, so they add
            # nothing, not a NaN gradient (2026-11-29: entropy_norm falling toward 0.06 at cmd_play_1 iteration 512)
            lsm = torch.log_softmax(logits, -1)
            ent_bonus = -(lsm.exp() * torch.where(lsm.isfinite(), lsm, torch.zeros_like(lsm))).sum(-1).mean()
            pl = pl - ent_coef * ent_bonus
        if xi and n_target:
            ce, agree, k = distill_terms(logits, action, arr, g)
            if k:
                if distill_coef:
                    if not torch.isfinite(ce):
                        bad_groups += 1
                        if on_bad is not None:
                            on_bad(g, x, {"ce_search": float(ce), "logits": logits.detach()})
                        continue
                    # weighted so the step adds distill_coef x (the mean CE over its target rows): w x this term
                    # summed over the groups
                    pl = pl + distill_coef * ce * k / (n_target * w)
                stats_xi["ce_search"] += float(ce.detach()) * k / n_target
                stats_xi["top1_agree"] += agree / n_target
        total = total + w * (pl + value_coef * vl)
        stats["clipped"] += w * st["clipped"]
        stats["kl"] += w * st["kl"]
        stats["value_mse_z"] += w * mse_z
        stats["ratio_dev"] += w * st["ratio_dev"]
        with torch.no_grad():  # diagnostics only
            # Entropy over each decision's legal moves, so it grows with how many there are (log n at most): a
            # batch richer in many-option decisions has more of it with the policy unchanged. entropy_norm divides
            # each decision's by log(its legal moves), and by_kind splits both by the pending decision's kind.
            lp = torch.log_softmax(logits, -1)
            ent = -torch.where(lp.isfinite(), lp.exp() * lp, 0.0).sum(-1)
            log_n = (~x["act_pad"]).sum(-1).clamp(min=2).float().log()
            norm = ent / log_n
            ratio = (lp.gather(1, action[:, None]).squeeze(1) - old).exp()
            dev = (ratio - 1).abs()
            stats["entropy"] += w * float(ent.mean())
            stats["entropy_norm"] += w * float(norm.mean())
            stats["log_legal"] += w * float(log_n.mean())
            kinds = x["globals"][:, PENDING_AT : PENDING_AT + len(PENDING)].argmax(1).tolist()
            for r, k in enumerate(kinds):
                b = by_kind.setdefault(PENDING[k], [0, 0.0, 0.0, 0.0])
                b[0] += 1
                b[1] += float(ent[r])
                b[2] += float(norm[r])
                b[3] += float(dev[r])
            if stale:
                bs = behaviour_stats(lp.gather(1, action[:, None]).squeeze(1), old)
                stats["kl_behav"] += w * float(bs["kl_behav"].mean())
                for b_, d_ in zip((version - arr["version"][g].astype(np.int64)).tolist(), bs["dev"].tolist(),
                                  strict=True):  # fmt: skip
                    e = by_stale.setdefault(int(b_), [0, 0.0])
                    e[0] += 1
                    e[1] += d_
        stats["value_mse"] += w * vl.item()
    stats["bad_groups"], stats["bad_grad"] = bad_groups, 0
    if xi:
        stats.update(stats_xi)
    stats["by_kind"] = by_kind
    if stale:
        stats["by_stale"] = by_stale
    if not isinstance(total, torch.Tensor):  # every group was bad: nothing to step on
        stats["loss"] = 0.0
        return stats
    opt.zero_grad()
    total.backward()
    gn = torch.nn.utils.clip_grad_norm_(net.parameters(), max_grad)
    if not torch.isfinite(gn):
        opt.zero_grad()
        stats["bad_grad"] = 1
        stats["loss"] = float(total.detach())
        return stats
    opt.step()
    stats["loss"] = float(total.detach())
    return stats


def distill_terms(logits, action, arr, g):
    """For the rows at g (one group, `logits` its network output, -inf on padded moves): the mean cross-entropy
    H(pi, softmax(logits)) over the rows with a search target (searched == 1; pi renormalized after its float16
    storage), how many of them have the network's argmax at the move played (the search's pick), and how many
    there are. (tensor 0 and 0, 0 with none.)"""
    g = np.asarray(g)
    rows = np.flatnonzero(arr["searched"][g] == 1)
    if not len(rows):
        return logits.sum() * 0.0, 0, 0
    lsm = torch.log_softmax(logits[rows], -1)
    target = torch.zeros_like(lsm)
    ao = arr["act_off"]
    for r, i in enumerate(g[rows]):
        p = arr["pi"][ao[i] : ao[i + 1]].astype(np.float32)
        target[r, : len(p)] = torch.as_tensor(p / p.sum())
    ce = -torch.where(target > 0, target * lsm, torch.zeros_like(lsm)).sum(-1)
    agree = int((lsm.detach().argmax(-1) == action[rows]).sum())
    return ce.mean(), agree, len(rows)


class WeightBoard:
    """The weights the play workers use while an update runs (--overlap-update): (version, (config, state)),
    version = the number of updates the weights have had (the run's iteration). publish() copies the state dict
    (clones, off the live network the optimizer keeps changing) before swapping it in under a lock, so a reader
    gets either the old copy or the new one, never a half-updated one; a published copy is never written to
    again. run_parallel(net_source=board.latest) reads it once per chunk it starts."""

    def __init__(self):
        import threading

        self._lock = threading.Lock()
        self._latest = None

    def publish(self, version: int, net) -> None:
        with torch.no_grad():
            state = {k: v.detach().cpu().clone() for k, v in net.state_dict().items()}
        entry = (int(version), (dict(net.config), state))
        with self._lock:
            self._latest = entry

    def latest(self):
        with self._lock:
            if self._latest is None:
                raise RuntimeError("WeightBoard: nothing published yet")
            return self._latest

    @property
    def version(self):
        with self._lock:
            return None if self._latest is None else self._latest[0]
