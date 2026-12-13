"""P3d: self-play PPO for the play network (docs/play/P3_DESIGN.md).

    python scripts/train_ppo_play.py --name ppo1                 # fresh, from --init
    python scripts/train_ppo_play.py --name ppo1 --resume        # after a stop or a crash

Each iteration: --games games on the training decks (data/m7/decks.txt lines 0-511) against a league
(bolt.play_ppo.league: the rules-based player, the smart 1 x 2 player, past checkpoints, itself), the
network sampling its moves; then --epochs passes of clipped PPO over the recorded moves, advantage =
result - value estimate (standardised), with a KL leash to --init that decays over --kl-iters.
Every iteration's weights are kept (checkpoints/play/<name>/iter_N.pt); state.pt holds everything
needed to resume, written atomically. Every --eval-every iterations: greedy play against the
rules-based and smart players on unseen decks (lines 512-1023), into results/ppo_play_<name>.json.

--overlap-update (off by default; on the farm, add it to the job file's "cmd"): iteration N + 1's games play, in
a thread, while iteration N's update runs, so an iteration costs about max(play, update) instead of their sum.
- Weights: bolt.play_ppo.WeightBoard. The update publishes a cloned state dict as version N (= iterations
  applied) when it finishes, swapped in under a lock; run_parallel(net_source=board.latest) reads the newest
  copy each time it starts a chunk and pickles it into that worker, so no worker sees half-updated weights.
- Samples: each decision keeps the log-probability its own network gave the move when it played (as always)
  and, in arrays["version"], that network's version. Iteration N + 1's update starts from version N on games
  played by version N - 1 (chunks started before N was published) or N: staleness 0 or 1, never more.
- Loss: the ratio and its clipping use the stored log-probabilities (no "old" log-probability is ever
  recomputed, flag on or off). ratio_dev and the new kl_behav (k3 KL from the behaviour policy) measure
  against them; each row also gets staleness (mean, max), ratio_dev per staleness, the versions that played,
  and wait_s / iter_s, appended after the usual keys ("play_s" is then the overlapped games' own time).
- No overlap before an evaluation (it plays on the same workers) or after the last iteration. A past checkpoint
  joins the league one iteration later than without the flag (the games ahead started before it existed).
- Resume: nothing new is saved; state.pt is still written once an update finishes, so it holds exactly the
  iterations whose update finished. Games playing ahead when the run stops (SIGTERM, crash, an error) are
  dropped, never saved; their workers are stopped. The resumed run plays that iteration again, from its own
  seeds and deck draws, on the saved weights (version = the saved iteration, staleness 0), then overlaps
  again. No iteration is lost or counted twice. Checkpoints load the same with the flag on or off.

Training with lookahead (expert iteration, stage 0; ~/bolt-handoff/merger/expert_iteration_design_20261201.md),
off by default (--search-frac 0: none of it runs, the run is the PPO above byte for byte):
- --search-frac p: each recorded network decision (multi-choice, at most --max-objects objects) is searched with
  probability p (bolt.search.choose, --search-sims / --search-worlds / --search-budget-s); the search's pick is
  played and its visit shares stored as the row's policy target (bolt.play_runner.SearchTrain). Past checkpoints
  ("opp") and evaluations never search. Decisions the search skips (Mulligan, Bottom, no world kept) sample as usual.
- Searched rows keep the network's logp of the pick and its root value, so finite_rows and GAE keep them; their
  advantage is set to 0 after standardization (out of the PPO surrogate) and --distill-coef x the cross-entropy
  to the visit shares is added (ramped over --distill-ramp iterations). --value-mix mixes the search's root Q into
  their value target. Rows: distill_coef, searched_share, ce_search, top1_agree, search panics / timeouts / ms,
  top_prior95_share and worker_rss_mb, appended after the usual keys.
- --init-state: start from another run's state.pt (weights and Adam moments), counters reset.
Nothing new is saved: checkpoints and state.pt are unchanged; the new arrays live only within an iteration.

Multiplayer (phase 3b; off unless --seat-mix is given, and then 2-seat games play exactly as without it):
- --seat-mix "2:0.4,3:0.2,4:0.4": each iteration's --games are split by seat count (bolt.play_ppo.split_games);
  each game deals its seat count's decks from the deck file (distinct decks). 2-seat games use league() as
  always; 3+ seat games use league_seats() (the network in one seat against past checkpoints / rules / smart in the
  others, rotated, or every seat the network). Commander only.
- Reward is win-only per seat (+1 winner, -1 every other seat, 0 draw or timeout); GAE per (game, seat).
- Rows add won_<label><n> per 3+ seat league label (the network's seats: 1 a win, 1/n a draw or timeout) and
  "won_by_seat" {n: win rate per absolute seat, over the network's seats}; 2-seat labels are unchanged.
- --max-objects stays the 2-seat cap; --max-objects-mp (default 512) caps 3+ seat positions.
- The lookahead (--search-frac) is 2-player only and refused with 3+ seats. Evaluations stay 1v1.
- --multi-combat: 3+ seat games use the engine's per-attacker combat (AttackPlayer moves, phase 1c).
"""

import argparse
import collections
import json
import os
import random
import sys
import threading
import time
from pathlib import Path

import numpy as np
import torch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))
sys.path.insert(0, str(ROOT / "scripts"))

from bolt.backup import upload_quietly  # noqa: E402
from bolt.play_data import concat, finite_rows, within  # noqa: E402
from bolt.play_net import load_into, pad_optimizer, pad_optimizer_state  # noqa: E402
from bolt.play_ppo import WeightBoard, gae, league, league_seats, parse_seat_mix, ppo_step, split_games  # noqa: E402
from bolt.play_runner import Stopped, run_parallel  # noqa: E402

# One deck per line (card numbers of BOLT_PLAY_SET): lines 0-511 train, 512-1023 evaluate. In Commander
# (BOLT_PLAY_FORMAT=commander) a bolt.cmd_decks file, every deck both trained and evaluated on: the
# playgroup's decks are the decks it will play, and there are only a handful.
DECKS = Path(os.environ.get("BOLT_DECKS", str(ROOT / "data" / "m7" / "decks.txt")))
COMMANDER = os.environ.get("BOLT_PLAY_FORMAT", "").lower() == "commander"


def deck_sets():
    """(training decks, evaluation decks)."""
    if COMMANDER:
        from bolt.cmd_decks import read

        decks = read(DECKS)
        if len(decks) < 2:
            raise SystemExit(f"{DECKS}: Commander needs at least two decks, found {len(decks)}")
        return decks, decks
    lines = DECKS.read_text().split("\n")
    return [list(map(int, x.split())) for x in lines[:512]], [list(map(int, x.split())) for x in lines[512:1024]]


def eval_pairs(n, pairs):
    """(deck index, deck index) of each evaluation game: each deck against each other in turn (never itself)."""
    return [(i % n, (i + 1 + (i // n) % (n - 1)) % n) for i in range(pairs)]


def eval_jobs(decks, pairs):
    """Evaluation games: each deck against each other in turn (never itself), seeds fixed."""
    return [(decks[a], decks[b], 9_000 + i, i % 2) for i, (a, b) in enumerate(eval_pairs(len(decks), pairs))]


def engine_commit() -> str | None:
    """The code's commit (BOLT_ENGINE_COMMIT, else git at ROOT), so a logged game can be replayed on that engine."""
    if os.environ.get("BOLT_ENGINE_COMMIT"):
        return os.environ["BOLT_ENGINE_COMMIT"]
    try:
        import subprocess

        out = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "--short", "HEAD"], capture_output=True, text=True,
                             timeout=10)  # fmt: skip
        return out.stdout.strip() or None
    except (OSError, subprocess.SubprocessError):
        return None


class GameLog:
    """One JSON line per game played, appended to results/games_<run>.jsonl (Adam, 2026-11-28): which decks (by
    commander and by line in the deck file), who went first, the seats, the result, its length, and run_games'
    end summary (end_reason, final life, commander damage taken, cards cast or played as [turn, card] per player,
    lands played, commander first cast turn and casts, max permanents, loop_capped, board_too_large).
    scripts/game_report.py reads it."""

    def __init__(self, path: Path, decks: list):
        self.path, self.decks = path, decks
        try:
            from bolt.play_net import current_names

            names = current_names(PLAY_SET) if PLAY_SET else []
        except Exception:  # noqa: BLE001 - names are a convenience: without an engine, keys only
            names = []
        self.names = names
        # What a replay of a logged game needs besides its seed and actions (Bolt TV, 2026-12-04): the engine commit
        # and the deck file it was played on.
        self.engine, self.deck_sha = engine_commit(), None
        if COMMANDER:
            try:
                import hashlib

                self.deck_sha = hashlib.sha256(Path(DECKS).read_bytes()).hexdigest()[:16]
            except OSError:
                self.deck_sha = None
        # The deck file's line labels ("Adam: Kenrith cEDH" / "Adam: Kenrith casual"): two decks can share a
        # commander, so reports key on these, not on the commander's name (2026-12-01).
        self.labels: list[str] = []
        if COMMANDER:
            try:
                from bolt.cmd_decks import names as deck_labels

                found = deck_labels(DECKS)
                self.labels = found if len(found) == len(decks) else []
            except Exception:  # noqa: BLE001 - labels are a convenience, like names
                self.labels = []

    def rotate(self, today: str | None = None) -> Path | None:
        """Once a day: the log written on an earlier day is gzipped to games_<run>.<that day>.jsonl.gz (~870 B a
        line, ~51 MB per 60k lines uncompressed) and a fresh file started. Returns the archive, if one was made."""
        import datetime
        import gzip
        import shutil

        if not self.path.exists() or self.path.stat().st_size == 0:
            return None
        day = datetime.date.fromtimestamp(self.path.stat().st_mtime).isoformat()
        if day >= (today or datetime.date.today().isoformat()):
            return None
        out = self.path.with_name(f"{self.path.stem}.{day}.jsonl.gz")
        k = 1
        while out.exists():  # a second rotation on the same day keeps both
            out = self.path.with_name(f"{self.path.stem}.{day}.{k}.jsonl.gz")
            k += 1
        tmp = out.with_suffix(".tmp")
        with open(self.path, "rb") as src, gzip.open(tmp, "wb") as dst:
            shutil.copyfileobj(src, dst)
        tmp.replace(out)
        self.path.unlink()
        return out

    def deck(self, k: int, decks=None) -> dict:
        d = (decks or self.decks)[k]
        cmd = d[0] if COMMANDER else []
        name = " + ".join(self.names[c] for c in cmd if 0 <= c < len(self.names)) or None
        out = {"key": k, "commander": name}
        if decks is None and 0 <= k < len(self.labels) and self.labels[k]:
            out["label"] = self.labels[k]
        return out

    def write(self, it: int, phase: str, pairs: list, jobs: list, seats, results: list, decks=None) -> None:
        """`pairs`: each game's deck indices into `decks` (default the training decks; keys are deck-file lines in
        Commander, where every deck both trains and evaluates). A 3+ seat game's line also has "decks" (every
        seat's) and "placements"; deck_a / deck_b are its first two seats."""
        self.rotate()
        with open(self.path, "a") as f:
            for idx, job, r in zip(pairs, jobs, results, strict=True):
                res = r["result"]
                a, b = idx[0], idx[1]
                ok = ("p0", "p1") if len(idx) == 2 else tuple(f"p{k}" for k in range(len(idx)))
                more = {} if len(idx) == 2 else {"decks": [self.deck(k, decks) for k in idx],
                                                 "placements": r.get("placements")}  # fmt: skip
                f.write(json.dumps({"iter": it, "phase": phase, "deck_a": self.deck(a, decks), "deck_b": self.deck(b, decks),
                                    "seed": job[-2], "first": job[-1], "seats": list(seats),
                                    "result": res if res in ok else "draw", "turn": r.get("turn"),
                                    "moves": r.get("moves"), "timeout": res == "timeout",
                                    "error": res == "error", "engine": self.engine, "deck_file_sha": self.deck_sha,
                                    **more, **r.get("summary", {})}) + "\n")  # fmt: skip


PLAY_SET = os.environ.get("BOLT_PLAY_SET", "FDN").upper()


def load_net(path):
    """A play checkpoint on today's card pool for BOLT_PLAY_SET (rows moved if the pool grew since it was saved)."""
    from bolt.play_net import load_checkpoint

    return load_checkpoint(path, set_name=PLAY_SET)


def resume_into(net, opt, s, lr=None):
    """A saved {"model", "opt", ...} into net and opt: inputs grown, card rows moved to today's pool (by the names
    it was saved with, or for a state saved before names were kept, the pool of its size; bolt.play_net).
    Adam's moments carry over; `lr` (this run's --lr) replaces the saved one, which load_state_dict restores."""
    from bolt.play_net import legacy_names

    names = s.get("card_names")
    if names is None and net.config.get("set_name"):
        names = legacy_names(PLAY_SET, s["model"]["card.weight"].shape[0] - 2)
    rows = load_into(net, s["model"], names)
    opt.load_state_dict(pad_optimizer_state(s["opt"], net))  # a state saved before the multiplayer inputs
    pad_optimizer(opt, net, rows)
    if lr is not None:
        for group in opt.param_groups:
            group["lr"] = lr


def pending_kind(globals_row) -> str:
    """The pending decision's kind from an encoded globals row (its pending one-hot; with 3+ seats possibly one of
    the multiplayer decisions, bolt.play_ppo.pending_kinds)."""
    from bolt.play_ppo import pending_kinds

    return pending_kinds(np.asarray(globals_row, dtype=np.float32))[0]


def by_kind_row(kinds: dict) -> dict:
    """Per pending kind: its share of the updated decisions, mean entropy, normalized entropy and |ratio - 1|."""
    total = sum(b[0] for b in kinds.values()) or 1
    return {k: {"share": round(b[0] / total, 4), "entropy": round(b[1] / b[0], 4),
                "entropy_norm": round(b[2] / b[0], 4), "ratio_dev": round(b[3] / b[0], 4)}
            for k, b in sorted(kinds.items(), key=lambda kv: -kv[1][0])}  # fmt: skip


class Background:
    """fn() in a daemon thread (--overlap-update's games playing ahead). result() waits for it and returns its value,
    or raises what it raised (Stopped too)."""

    def __init__(self, fn):
        self._out = None
        self._thread = threading.Thread(target=self._run, args=(fn,), daemon=True)
        self._thread.start()

    def _run(self, fn):
        try:
            self._out = (True, fn())
        except BaseException as e:  # noqa: BLE001 - handed to result()
            self._out = (False, e)

    def join(self, timeout=None) -> None:
        self._thread.join(timeout)

    def result(self):
        self._thread.join()
        ok, value = self._out
        if not ok:
            raise value
        return value


def snapshot(net, opt, state):
    return {
        "model": net.state_dict(),
        "opt": opt.state_dict(),
        "state": state,
        "card_names": net.config.get("card_names"),
    }


def save_atomic(obj, path: Path):
    tmp = path.with_suffix(".tmp")
    torch.save(obj, tmp)
    tmp.replace(path)


def evaluate(net, pairs, workers, smart_ms=None, stop=None, log=None):
    """Win rates against the rules and smart players (eval_play.match: the network in each seat in turn). With
    log=(GameLog, iteration), every game is also written to the game log."""
    from eval_play import score, summary

    decks = deck_sets()[1]
    jobs = eval_jobs(decks, pairs)
    idx = eval_pairs(len(decks), pairs)
    net.eval()
    out = {}
    for opp in ("rules", "smart"):
        t = time.time()
        smart = (1, 2) if smart_ms is None else (1, 2, smart_ms)
        scores = []
        for me, seats in ((0, ("net", opp)), (1, (opp, "net"))):
            r = run_parallel(net, jobs, workers=workers, seats=seats, sample=False, record=(), smart=smart,
                             stop=stop)  # fmt: skip
            scores += score(r["results"], me)
            if log is not None:
                log[0].write(log[1], f"eval_{opp}", idx, jobs, seats, r["results"], decks)
        out[opp] = summary(scores)["win_rate"]
        out[f"{opp}_s"] = round(time.time() - t)  # wall seconds for its 2 x pairs games
    return out


def parser() -> argparse.ArgumentParser:
    """The trainer's flags; tests/test_job_files.py parses every jobs/*.json command line with it."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--name", default="ppo1")
    ap.add_argument("--init", default="checkpoints/play/distill2/step_17353.pt")
    ap.add_argument("--ref", default=None,
                    help="the KL leash's reference net (default --init); kept in the run's state, so a resume without "
                         "--ref keeps the one it had")  # fmt: skip
    ap.add_argument("--iters", type=int, default=1000)
    ap.add_argument("--games", type=int, default=320)
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--epochs", type=int, default=2)
    ap.add_argument("--batch", type=int, default=256)
    ap.add_argument("--lr", type=float, default=2e-5)
    ap.add_argument("--clip", type=float, default=0.2)
    ap.add_argument("--kl", type=float, default=0.05)
    ap.add_argument("--kl-final", type=float, default=0.005)
    ap.add_argument("--kl-iters", type=int, default=100)
    ap.add_argument("--value-coef", type=float, default=0.5)
    ap.add_argument("--ent-coef", type=float, default=0.0,
                    help="entropy bonus on the policy loss (0 = none): keeps the policy from sharpening too far")  # fmt: skip
    ap.add_argument("--lam", type=float, default=1.0, help="GAE lambda: 1 = result minus value; lower = per-step")
    ap.add_argument("--past-every", type=int, default=10)
    ap.add_argument("--eval-every", type=int, default=10)
    ap.add_argument("--eval-pairs", type=int, default=200)
    ap.add_argument("--stall-minutes", type=float, default=30)
    ap.add_argument(
        "--smart-ms",
        type=int,
        default=200,
        help="cap on every smart-player move in training games (0 = none): uncapped, one move can take minutes",
    )
    ap.add_argument("--eval-smart-ms", type=int, default=None, help="the same cap in evaluations (default --smart-ms)")
    ap.add_argument(
        "--max-objects",
        type=int,
        default=256,
        help="drop positions with more objects than this from the update, whole (0 keeps all)",
    )
    ap.add_argument("--seat-mix", default=None,
                    help='multiplayer: games per seat count, e.g. "2:0.4,3:0.2,4:0.4" (Commander only; off: 1v1 only)')  # fmt: skip
    ap.add_argument("--multi-combat", action="store_true",
                    help="with --seat-mix: 3+ seat games use per-attacker combat (commander_seats multi_combat, phase "
                         "1c: AttackPlayer moves); off: combat-lite. 2-seat games and evaluations are unaffected")  # fmt: skip
    ap.add_argument("--max-objects-mp", type=int, default=512,
                    help="with --seat-mix: --max-objects for positions of 3+ seat games (0 keeps all)")  # fmt: skip
    ap.add_argument("--resume", action="store_true")
    ap.add_argument(
        "--overlap-update",
        action="store_true",
        help="play the next iteration's games while this one's update runs, on the newest published weights (one "
        "version stale at most; the ratio uses the stored behaviour log-probabilities). Off: unchanged",
    )
    ap.add_argument(
        "--self-play",
        action="store_true",
        help="train only against itself and its past checkpoints (no rules or smart opponents)",
    )
    # Training with lookahead (expert iteration, ~/bolt-handoff/merger/expert_iteration_design_20261201.md). Every
    # flag is off by default, and with --search-frac 0 nothing below runs: the PPO run is unchanged.
    xi = ap.add_argument_group("training with lookahead (all off by default)")
    xi.add_argument("--search-frac", type=float, default=0.0,
                    help="share of the recorded network decisions searched (bolt.search.choose) in training games; "
                         "the search's pick is played and its visit shares kept as a policy target (0 = off)")  # fmt: skip
    xi.add_argument("--search-sims", type=int, default=512, help="simulations per searched decision")
    xi.add_argument("--search-worlds", type=int, default=4, help="determinized worlds per searched decision")
    xi.add_argument("--search-budget-s", type=float, default=2.0,
                    help="seconds cap per searched decision (a safety cap on top of --search-sims; 0 = none)")  # fmt: skip
    xi.add_argument("--distill-coef", type=float, default=0.0,
                    help="weight of the cross-entropy to the search's visit shares, on searched rows (0 = none)")  # fmt: skip
    xi.add_argument("--distill-ramp", type=int, default=0,
                    help="iterations over which --distill-coef ramps up from 0 (iteration i: coef x min(1, i / ramp))")  # fmt: skip
    xi.add_argument("--value-mix", type=float, default=0.0,
                    help="searched rows' value target: (1 - mix) x the GAE return + mix x the search's root Q (0 = none)")  # fmt: skip
    ap.add_argument("--init-state", default=None,
                    help="a state.pt to start from (weights and optimizer moments; LR replaced by --lr) with the run's "
                         "counters reset; ignored when the run resumes")  # fmt: skip
    return ap


def search_train(a):
    """bolt.play_runner.SearchTrain for these flags, or None (--search-frac 0: off)."""
    if not a.search_frac:
        return None
    from bolt.play_runner import SearchTrain
    from bolt.search import SearchConfig

    cfg = SearchConfig(sims=a.search_sims, worlds=a.search_worlds, budget_s=a.search_budget_s or None)
    return SearchTrain(frac=a.search_frac, cfg=cfg, max_objects=a.max_objects)


def distill_coef(a, it: int) -> float:
    """--distill-coef at iteration it (from 1), ramped up over --distill-ramp iterations."""
    return a.distill_coef * (min(1.0, it / a.distill_ramp) if a.distill_ramp else 1.0)


def xi_targets(arr: dict, adv: np.ndarray, ret: np.ndarray, value_mix: float):
    """Searched rows (arr["searched"] > 0) leave the PPO surrogate: their advantage, already standardized, is set to
    0 (the move was the search's, not sampled from the network, so the ratio means nothing). With value_mix their
    value target becomes (1 - mix) x ret + mix x q_root. Returns new (adv, ret); the inputs are not changed."""
    s = arr["searched"] > 0
    adv = np.where(s, 0.0, adv).astype(adv.dtype)
    if value_mix:
        q = arr["q_root"]
        mix = s & np.isfinite(q)
        ret = np.where(mix, (1 - value_mix) * ret + value_mix * np.nan_to_num(q), ret).astype(ret.dtype)
    return adv, ret


def xi_play_stats(results: list) -> dict:
    """Per iteration, from run_games' per-game "xi": searched decisions, heads, panics, timeouts, the share of
    searched decisions whose top prior was >= 0.95, ms per searched decision, peak worker RSS."""
    t = collections.Counter()
    ms, rss = [], 0.0
    for r in results:
        x = r.get("xi")
        if not x:
            continue
        for k in ("heads", "searched", "no_target", "panics", "timed_out", "top95"):
            t[k] += x[k]
        ms += x["ms"]
        rss = max(rss, x.get("rss_mb", 0.0))
    n = t["searched"]
    return {"search_heads": t["heads"], "searched": n, "search_no_target": t["no_target"],
            "search_panics": t["panics"], "search_timeouts": t["timed_out"],
            "top_prior95_share": round(t["top95"] / n, 4) if n else None,
            "search_ms_avg": round(float(np.mean(ms)), 1) if ms else None,
            "search_ms_p95": round(float(np.percentile(ms, 95)), 1) if ms else None, "worker_rss_mb": rss}  # fmt: skip


def won_n(results: list, seats, n: int) -> tuple[list, dict]:
    """A 3+ seat matchup's scores for the network's seats, one per (game, net seat): 1 a win, 1/n a draw or timeout,
    0 otherwise; and the same split by absolute seat ({seat: [scores]})."""
    out, by_seat = [], {}
    for x in results:
        res = x["result"]
        for k, s in enumerate(seats):
            if s != "net":
                continue
            w = 1.0 if res == f"p{k}" else 1.0 / n if res in ("draw", "timeout") else 0.0
            out.append(w)
            by_seat.setdefault(k, []).append(w)
    return out, by_seat


def main():
    a = parser().parse_args()
    mix = parse_seat_mix(a.seat_mix) if a.seat_mix else None
    if mix and max(mix) > 2:
        if not COMMANDER:
            raise SystemExit("--seat-mix with 3+ seats needs BOLT_PLAY_FORMAT=commander")
        if a.search_frac:
            raise SystemExit("--search-frac is 2-player only (a negamax search): not with 3+ seats in --seat-mix")
    if a.eval_smart_ms is None:
        a.eval_smart_ms = a.smart_ms or None
    if os.environ.get("BOLT_THREADS"):  # farm.py --job-threads (the 12-thread nights)
        a.workers = a.threads = int(os.environ["BOLT_THREADS"])
    torch.set_num_threads(a.threads)
    ck = ROOT / "checkpoints" / "play" / a.name
    ck.mkdir(parents=True, exist_ok=True)
    results = ROOT / "results" / f"ppo_play_{a.name}.json"
    import bolt.play_runner as play_runner

    if not play_runner.HANG_LOG:  # games whose engine call never returned: one JSON line each, for lane S
        play_runner.HANG_LOG = str(ROOT / "results" / f"hangs_{a.name}.jsonl")
    net = load_net(ROOT / a.init)
    opt = torch.optim.AdamW(net.parameters(), lr=a.lr, weight_decay=0.0)
    state = {"iter": 0, "history": [], "evals": [], "past": [], "best": None}
    xi = search_train(a)
    resumed = False
    if a.resume and (ck / "state.pt").exists():
        s = torch.load(ck / "state.pt", map_location="cpu", weights_only=False)
        resume_into(net, opt, s, lr=a.lr)
        state = s["state"]
        resumed = True
        print(f"resumed at iteration {state['iter']}", flush=True)
    # On the farm (BOLT_JOB set by farm.py): power-cut-safe checkpoints on S3 (bolt.jobs), resumed first.
    job = None
    if os.environ.get("BOLT_JOB"):
        from bolt.jobs import Job

        job = Job(os.environ["BOLT_JOB"])
        s = job.resume()
        if s is not None:
            resume_into(net, opt, s, lr=a.lr)
            state = s["state"]
            for f in state["past"]:  # a fresh disk: fetch the past opponents too
                if not (ck / f).exists():
                    data = job._get(f"{job.prefix}/past/{f}")
                    if data is not None:
                        (ck / f).write_bytes(data)
            state["past"] = [f for f in state["past"] if (ck / f).exists()]
            resumed = True
            print(f"resumed from S3 at iteration {state['iter']}", flush=True)
    if a.init_state and not resumed:  # weights and Adam moments from another run's state.pt, counters from 0
        s = torch.load(ROOT / a.init_state, map_location="cpu", weights_only=False)
        resume_into(net, opt, s, lr=a.lr)
        print(f"started from {a.init_state} (its iteration {s['state']['iter']}), counters reset", flush=True)
    decks = deck_sets()[0]
    if mix and len(decks) < max(mix):
        raise SystemExit(f"--seat-mix: {max(mix)} seats need at least that many decks, {DECKS} has {len(decks)}")
    game_log = GameLog(ROOT / "results" / f"games_{a.name}.jsonl", decks)
    # The KL leash's reference: --ref, else the one this run had (resume), else --init; loaded on today's pool
    state["ref"] = a.ref or state.get("ref") or a.init
    ref = load_net(ROOT / state["ref"]).eval()
    for p in ref.parameters():
        p.requires_grad_(False)
    print(f"KL reference: {state['ref']}", flush=True)

    def stopping() -> bool:
        return job is not None and job.stop_requested

    def stop_now() -> None:
        """SIGTERM: put the last finished iteration (state.pt, written before its line was printed) on S3, exit."""
        if (ck / "state.pt").exists():
            s = torch.load(ck / "state.pt", map_location="cpu", weights_only=False)
            job.save(s, step=s["state"]["iter"])
            print(f"stopped at iteration {s['state']['iter']} (SIGTERM); checkpoint saved", flush=True)
        else:
            print("stopped before the first iteration finished (SIGTERM)", flush=True)

    beat = {"t": time.time()}

    def watchdog():
        while True:
            time.sleep(30)
            if time.time() - beat["t"] > a.stall_minutes * 60:
                print(f"STALL: no progress for {a.stall_minutes} minutes at iteration {state['iter']}; exiting",
                      flush=True)  # fmt: skip
                os._exit(3)

    threading.Thread(target=watchdog, daemon=True).start()

    def write_results():
        results.write_text(json.dumps({"args": vars(a), "history": state["history"], "evals": state["evals"]},
                                      indent=1))  # fmt: skip

    if state["iter"] == 0 and not state["evals"]:
        e = evaluate(net, a.eval_pairs, a.workers, a.eval_smart_ms, log=(game_log, 0))
        state["evals"].append({"iter": 0, **e})
        print(json.dumps({"eval": 0, **e}), flush=True)
        write_results()

    def play(it, past, net_source=None, stop=stopping):
        """Iteration it's games against the league of `past`: (arrays with advantages, per-label scores, error and
        timeout counts, decisions dropped with error games, move-capped games, seconds). With `net_source`
        (--overlap-update) every chunk plays with the newest published weights instead of `net`, and the arrays
        carry each decision's weight version. Raises Stopped when `stop` says so."""
        t = time.time()
        rng = random.Random(it)
        parts, won, ends = [], {}, {"error": 0, "timeout": 0}
        all_results = []  # every game's result, for the lookahead stats (--search-frac)
        dropped_error = 0  # decisions of games an engine error ended, dropped before GAE (run_games)
        loops = 0  # games ended by the per-turn move cap (run_games' TURN_MOVES), counted in timeouts too
        if mix is None:  # 1v1 only: exactly as before
            plan = [(seats, n, 2) for seats, n in league(a.games, past, self_only=a.self_play)]
        else:
            plan = []
            for n_seats, n_games in split_games(a.games, mix).items():
                if n_seats == 2:
                    plan += [(seats, n, 2) for seats, n in league(n_games, past, self_only=a.self_play)]
                else:
                    plan += [(seats, n, n_seats) for seats, n in league_seats(n_games, past, n_seats, a.self_play)]
        by_seat: dict = {}  # 3+ seats: n -> absolute seat -> the network's scores there
        for k, (seats, n, n_seats) in enumerate(plan):
            if not n and mix is not None:  # (1v1 only: unchanged, an empty matchup still draws its opponent)
                continue
            jobs, pairs = [], []
            for i in range(n):
                if mix is None:
                    d1, d2 = rng.sample(range(len(decks)), 2)
                    jobs.append((decks[d1], decks[d2], 20_000_000 + it * 10_000 + k * 1_000 + i, i % 2))
                    pairs.append((d1, d2))
                else:  # its own seed range: more matchups an iteration than the 1v1 layout leaves room for
                    ds = rng.sample(range(len(decks)), n_seats)
                    jobs.append((*(decks[d] for d in ds), 30_000_000 + it * 100_000 + k * 1_000 + i, i % n_seats))
                    pairs.append(tuple(ds))
            opp = load_net(ck / rng.choice(past)) if "opp" in seats else None
            record = tuple(i for i, s in enumerate(seats) if s == "net")
            # Commander games vary a lot in length: small chunks (4 a worker) keep every worker busy to the end
            chunk = max(1, -(-len(jobs) // (4 * a.workers))) if COMMANDER else 20
            smart = (1, 2, a.smart_ms) if a.smart_ms else (1, 2)
            source = {} if net_source is None else {"net_source": net_source}
            if a.multi_combat and n_seats > 2:
                source["multi_combat"] = True
            if xi is not None:
                source["search_train"] = xi
            r = run_parallel(net if net_source is None else None, jobs, workers=a.workers, chunk=chunk, seats=seats,
                             sample=True, seed=it * 100 + k, smart=smart, record=record, opp_net=opp, compact=True,
                             stop=stop, **source)  # fmt: skip
            game_log.write(it, "opp" if "opp" in seats else "self", pairs, jobs, seats, r["results"])
            all_results += r["results"]
            part = r["arrays"]
            part["adv"], part["ret"] = gae(part, lam=a.lam)  # per matchup: game numbers restart per call
            parts.append(part)
            other = [s for s in seats if s != "net"]
            label = other[0] if other else "self"
            if n_seats == 2:
                me = seats.index("net")
                w = [1.0 if x["result"] == f"p{me}" else 0.5 if x["result"] in ("draw", "timeout") else 0.0
                     for x in r["results"]]  # fmt: skip
                won.setdefault(label, []).extend(w)
            else:
                w, per = won_n(r["results"], seats, n_seats)
                won.setdefault(f"{label}{n_seats}", []).extend(w)
                for seat, ws in per.items():
                    by_seat.setdefault(n_seats, {}).setdefault(seat, []).extend(ws)
            for x in r["results"]:
                if x["result"] in ends:
                    ends[x["result"]] += 1
                if x["result"] == "error":
                    dropped_error += x.get("dropped_steps", 0)
                loops += bool(x.get("loop"))
            beat["t"] = time.time()
        arr = concat(parts)
        if xi is not None:
            # concat keeps only the keys every part has: one part without them would drop the targets silently
            missing = [k for k in ("pi", "searched", "q_root") if k not in arr]
            if missing:
                raise RuntimeError(f"iteration {it}: lookahead arrays {missing} missing after concat")
            won["_xi"] = xi_play_stats(all_results)
        if by_seat:
            won["_by_seat"] = {str(n_): [round(float(np.mean(v[s])), 3) if v.get(s) else None for s in range(n_)]
                               for n_, v in sorted(by_seat.items())}  # fmt: skip
        return arr, won, ends, dropped_error, loops, time.time() - t

    # --overlap-update: iteration it + 1's games play (in a thread, its workers on the newest weights `board` has)
    # while iteration it's update runs. A decision's samples carry the version (= iteration) of the weights that
    # played it; the update's ratio uses the log-probability stored when it was played, never one recomputed.
    board = WeightBoard() if a.overlap_update else None
    abort = threading.Event()  # set when this loop ends, for whatever reason: the play thread stops its workers
    ahead = None  # (iteration, Background) of the games playing ahead
    last_line = time.time()

    def stop_ahead() -> bool:
        return stopping() or abort.is_set()

    try:
        while state["iter"] < a.iters:
            if stopping():  # a SIGTERM between iterations: the finished one is saved before anything else starts
                return stop_now()
            it = state["iter"] + 1
            t0 = time.time()
            kl_coef = a.kl + (a.kl_final - a.kl) * min(1.0, (it - 1) / max(1, a.kl_iters))
            if board is None:
                net.eval()
                try:
                    arr, won, ends, dropped_error, loops, _ = play(it, state["past"])
                except Stopped:  # SIGTERM mid-play: this iteration is dropped, the last finished one saved
                    return stop_now()
            else:
                try:
                    if ahead is not None and ahead[0] == it:
                        arr, won, ends, dropped_error, loops, play_s = ahead[1].result()
                    else:  # the first iteration, one after an evaluation, or after a resume: nothing played ahead
                        if board.version != state["iter"]:
                            board.publish(state["iter"], net)
                        arr, won, ends, dropped_error, loops, play_s = play(it, list(state["past"]), board.latest,
                                                                            stop_ahead)  # fmt: skip
                except Stopped:  # the games in flight are dropped; the last finished iteration is saved
                    return stop_now()
                ahead = None
                # The next iteration's games start now, on the weights this update is about to change, except before an
                # evaluation (which plays on the same workers) and after the last iteration
                if it < a.iters and it % a.eval_every != 0:
                    past = list(state["past"])
                    ahead = (it + 1, Background(lambda n=it + 1, p=past: play(n, p, board.latest, stop_ahead)))
            n_all = len(arr["action"])
            # Positions over --max-objects are dropped whole, never truncated (2026-11-27: Scute Swarm boards of
            # 213-559 permanents made the update grow 185 -> 344 s). Advantages were computed per game beforehand.
            keep = within(arr, a.max_objects, a.max_objects_mp if mix else None)
            dropped_big = n_all - len(keep)
            # Rows with anything non-finite are dropped too (2026-11-27: a non-finite loss ended iteration 30)
            finite = finite_rows(arr)
            dropped_nan = int((~finite[keep]).sum())
            if dropped_nan:
                bad = keep[~finite[keep]]
                kinds_bad = collections.Counter(pending_kind(arr["globals"][i]) for i in bad)
                print(f"NAN: {dropped_nan} decisions with non-finite inputs dropped; kinds {dict(kinds_bad)}, results "
                      f"{dict(collections.Counter(int(arr['z'][i]) for i in bad))}", flush=True)  # fmt: skip
                keep = keep[finite[keep]]
            n = len(keep)
            adv = arr["adv"]
            if n > 1:
                adv = (adv - adv[keep].mean()) / (adv[keep].std() + 1e-6)
            ret = arr["ret"]
            xi_stats = won.pop("_xi", None)
            won_by_seat = won.pop("_by_seat", None)
            beta = distill_coef(a, it) if xi is not None else 0.0
            if xi is not None:  # searched rows: out of the surrogate (after standardization), value target mixed
                adv, ret = xi_targets(arr, adv, ret, a.value_mix)
            adv = torch.as_tensor(adv)
            ret = torch.as_tensor(ret)
            t1 = time.time()
            net.train()
            sums, steps = (
                {
                    "loss": 0.0,
                    "clipped": 0.0,
                    "kl": 0.0,
                    "value_mse": 0.0,
                    "entropy": 0.0,
                    "ratio_dev": 0.0,
                    "value_mse_z": 0.0,
                    "entropy_norm": 0.0,
                    "log_legal": 0.0,
                },
                0,
            )
            if xi is not None:
                sums.update(ce_search=0.0, top1_agree=0.0)
            kinds: dict = {}  # pending kind -> summed [decisions, entropy, normalized entropy, |ratio - 1|]
            stale = {"staleness": 0.0, "staleness_max": 0, "kl_behav": 0.0, "by_stale": {}}  # --overlap-update
            prng = np.random.default_rng(it)
            skipped = 0
            nan_dir = ROOT / "results"

            def dump_bad(rows, x, parts, it=it, arr=arr):
                """A group whose loss wasn't finite: saved for a look, then left out of the step."""
                path = ROOT / "results" / f"nan_{a.name}_{it}_{int(rows[0])}.pt"
                torch.save({"rows": np.asarray(rows), "x": x, **parts,
                            "z": arr["z"][rows], "kinds": [pending_kind(arr["globals"][i]) for i in rows]}, path)  # fmt: skip
                print(
                    f"NAN: a group of {len(rows)} decisions had a non-finite loss; skipped, saved to {path}", flush=True
                )

            for _ in range(a.epochs):
                perm = keep[prng.permutation(n)]
                for s in range(0, n - a.batch + 1, a.batch):
                    if stopping():
                        return stop_now()
                    idx = np.sort(perm[s : s + a.batch])
                    st = ppo_step(
                        net,
                        ref,
                        opt,
                        arr,
                        idx,
                        adv[idx],
                        a.clip,
                        kl_coef,
                        a.value_coef,
                        ret=ret[idx],
                        on_bad=dump_bad,
                        ent_coef=a.ent_coef,
                        **({} if board is None else {"version": it - 1}),
                        **({} if xi is None else {"distill_coef": beta}),
                    )
                    skipped += st["bad_groups"] + st["bad_grad"]
                    if skipped > 3:
                        raise FloatingPointError(f"iteration {it}: {skipped} groups or steps non-finite; see {nan_dir}")
                    for key in sums:
                        sums[key] += st[key]
                    for kind, b in st["by_kind"].items():
                        kinds[kind] = [x + y for x, y in zip(kinds.get(kind, [0, 0.0, 0.0, 0.0]), b, strict=True)]
                    if board is not None:
                        stale["staleness"] += st["staleness"]
                        stale["kl_behav"] += st["kl_behav"]
                        stale["staleness_max"] = max(stale["staleness_max"], st["staleness_max"])
                        for b_, (c, d) in st["by_stale"].items():
                            e = stale["by_stale"].setdefault(b_, [0, 0.0])
                            e[0], e[1] = e[0] + c, e[1] + d
                    steps += 1
                    beat["t"] = time.time()
            if board is not None:  # the games playing ahead pick these up for every chunk they start from now on
                board.publish(it, net)
            state["iter"] = it
            torch.save({"config": net.config, "model": net.state_dict()}, ck / f"iter_{it}.pt")
            upload_quietly(ck / f"iter_{it}.pt")
            if it % a.past_every == 0:
                state["past"].append(f"iter_{it}.pt")
                if job:
                    job._put(f"{job.prefix}/past/iter_{it}.pt", (ck / f"iter_{it}.pt").read_bytes())
            row = {"iter": it, "games": a.games, "decisions": n, "dropped_big": dropped_big, "dropped_nan": dropped_nan,
                   "dropped_error": dropped_error,
                   "loops": loops,
                   "skipped_nan": skipped, "kl_coef": round(kl_coef, 4), "errors": ends["error"],
                   "timeouts": ends["timeout"],
                   **{f"won_{k}": round(float(np.mean(v)), 3) for k, v in won.items()},
                   **{k: round(v / max(1, steps), 4) for k, v in sums.items()},
                   "by_kind": by_kind_row(kinds),
                   "play_s": round(t1 - t0), "update_s": round(time.time() - t1), "time": time.strftime("%H:%M:%S")}  # fmt: skip
            if won_by_seat:  # 3+ seats (--seat-mix): appended after the usual keys
                row["won_by_seat"] = won_by_seat
            if xi is not None:  # appended after the usual keys, as --overlap-update's are
                row.update({"distill_coef": round(beta, 4), "value_mix": a.value_mix,
                            "searched_share": round(float((arr["searched"][keep] > 0).mean()), 4) if n else 0.0,
                            **(xi_stats or {})})  # fmt: skip
            if board is not None:  # its own play time (overlapped), not the wait; the rest appended, keys unchanged
                versions = collections.Counter(arr["version"][keep].tolist())
                row["play_s"] = round(play_s)
                row.update({"overlap": True, "wait_s": round(t1 - t0), "iter_s": round(time.time() - last_line),
                            "staleness": round(stale["staleness"] / max(1, steps), 4),
                            "staleness_max": stale["staleness_max"], "kl_behav": round(stale["kl_behav"] / max(1, steps), 5),
                            "ratio_dev_by_staleness": {str(b_): round(d / c, 4) for b_, (c, d) in
                                                       sorted(stale["by_stale"].items())},
                            "versions": {str(v): c for v, c in sorted(versions.items())}})  # fmt: skip
                last_line = time.time()
            state["history"].append(row)
            # Saved before its line is printed, so a printed iteration is a saved one (2026-11-27: a SIGTERM 4 s
            # after iteration 8's line resumed the farm at iteration 7).
            save_atomic(snapshot(net, opt, state), ck / "state.pt")
            write_results()
            if job and job.due():
                job.save(snapshot(net, opt, state), step=it)
            print(json.dumps(row), flush=True)
            if stopping():
                return stop_now()
            if it % a.eval_every == 0:
                try:
                    e = evaluate(net, a.eval_pairs, a.workers, a.eval_smart_ms, stop=stopping, log=(game_log, it))
                except Stopped:
                    return stop_now()
                state["evals"].append({"iter": it, **e})
                score = (e["rules"] + e["smart"]) / 2
                if state["best"] is None or score > state["best"]["score"]:
                    state["best"] = {"iter": it, "score": score}
                    torch.save({"config": net.config, "model": net.state_dict()}, ck / "best.pt")
                    upload_quietly(ck / "best.pt")
                print(json.dumps({"eval": it, **e, "best_iter": state["best"]["iter"]}), flush=True)
                beat["t"] = time.time()
                save_atomic(snapshot(net, opt, state), ck / "state.pt")  # with its eval
                write_results()
                if job and job.due():
                    job.save(snapshot(net, opt, state), step=it)
        if job:
            job.save(snapshot(net, opt, state), step=state["iter"], done=True)
    finally:
        abort.set()  # games still playing ahead (a stop, an error) stop and their workers are killed
        if ahead is not None:
            ahead[1].join(60)


if __name__ == "__main__":
    main()
