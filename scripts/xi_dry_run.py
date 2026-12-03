"""Training with lookahead, stage 0's dry run: a few self-play Commander games with a share of the decisions
searched, and the checks the design asks for (~/bolt-handoff/merger/expert_iteration_design_20261201.md, section 5).

    BOLT_PLAY_FORMAT=commander BOLT_PLAY_SET=CMD BOLT_DECKS=handoff/cmd/playable_decks.txt \
        python scripts/xi_dry_run.py --ckpt checkpoints/play/cmd_init_from_tdm.pt --games 4 --frac 0.2 --sims 512

Plays as train_ppo_play does (run_parallel, compact arrays, GAE per call), then reports: rows recorded and dropped
(finite_rows, --max-objects, engine errors), the policy targets' sums, that a distill coefficient of 0 reproduces
the PPO step's losses and weights exactly, the share of searched decisions whose top prior is >= 0.95, ms per
searched decision and the worker's peak RSS. Nothing is saved but results/<name>.json.
"""

import argparse
import copy
import json
import os
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))
sys.path.insert(0, str(ROOT / "scripts"))


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--ckpt", default="checkpoints/play/cmd_init_from_tdm.pt")
    ap.add_argument("--games", type=int, default=4)
    ap.add_argument("--workers", type=int, default=1)
    ap.add_argument("--frac", type=float, default=0.2)
    ap.add_argument("--sims", type=int, default=512)
    ap.add_argument("--worlds", type=int, default=4)
    ap.add_argument("--budget-s", type=float, default=2.0)
    ap.add_argument("--skip-prior", type=float, default=None)
    ap.add_argument("--max-objects", type=int, default=256)
    ap.add_argument("--lam", type=float, default=0.95)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--name", default="xi_dry_run")
    a = ap.parse_args(argv)
    os.environ.setdefault("BOLT_PLAY_FORMAT", "commander")
    os.environ.setdefault("BOLT_PLAY_SET", "CMD")
    os.environ.setdefault("BOLT_DECKS", str(ROOT / "handoff" / "cmd" / "playable_decks.txt"))
    import numpy as np
    import torch
    import train_ppo_play as tpp

    from bolt.play_data import finite_rows, within
    from bolt.play_ppo import gae, ppo_step
    from bolt.play_runner import SearchTrain, run_parallel
    from bolt.search import SearchConfig

    torch.set_num_threads(1)
    net = tpp.load_net(ROOT / a.ckpt).eval()
    decks = tpp.deck_sets()[0]
    import random

    rng = random.Random(a.seed)
    jobs = []
    for i in range(a.games):
        d1, d2 = rng.sample(range(len(decks)), 2)
        jobs.append((decks[d1], decks[d2], 30_000_000 + a.seed * 1_000 + i, i % 2))
    st = SearchTrain(frac=a.frac, cfg=SearchConfig(sims=a.sims, worlds=a.worlds, budget_s=a.budget_s or None,
                                                     skip_prior=a.skip_prior),
                     max_objects=a.max_objects)  # fmt: skip
    t0 = time.time()
    r = run_parallel(net, jobs, workers=a.workers, chunk=1, seats=("net", "net"), sample=True, seed=a.seed,
                     record=(0, 1), compact=True, search_train=st)  # fmt: skip
    play_s = time.time() - t0
    arr = r["arrays"]
    arr["adv"], arr["ret"] = gae(arr, lam=a.lam)
    n = len(arr["action"])
    keep = within(arr, a.max_objects)
    fin = finite_rows(arr)
    s = arr["searched"]
    ao = arr["act_off"]
    sums = np.array([arr["pi"][ao[i] : ao[i + 1]].astype(np.float64).sum() for i in np.flatnonzero(s == 1)])
    play = tpp.xi_play_stats(r["results"])

    # beta = 0 against the plain PPO step: the same arrays without the lookahead keys, the same (masked) advantages
    k = keep[fin[keep]]
    adv = arr["adv"].copy()
    adv = (adv - adv[k].mean()) / (adv[k].std() + 1e-6)
    adv, ret = tpp.xi_targets(arr, adv, arr["ret"], 0.0)
    idx = np.sort(k)
    plain = {key: v for key, v in arr.items() if key not in ("pi", "searched", "q_root")}

    def step(data, **kw):
        m = copy.deepcopy(net).train()
        opt = torch.optim.AdamW(m.parameters(), lr=5e-5, weight_decay=0.0)
        out = ppo_step(m, None, opt, data, idx, torch.as_tensor(adv[idx]), 0.2, 0.0, 0.5,
                       ret=torch.as_tensor(ret[idx]), ent_coef=0.005, **kw)  # fmt: skip
        return m, out

    m0, s0 = step(plain)
    m1, s1 = step(arr, distill_coef=0.0)
    _, s2 = step(arr, distill_coef=1.0)
    same_w = all(torch.equal(v, m1.state_dict()[key]) for key, v in m0.state_dict().items())
    keys = ("loss", "value_mse", "kl", "entropy", "clipped", "ratio_dev")
    out = {
        "config": vars(a),
        "games": len(r["results"]),
        "results": [x["result"] for x in r["results"]],
        "play_s": round(play_s),
        "rows": n,
        "rows_searched_with_target": int((s == 1).sum()),
        "rows_searched_no_target": int((s == 2).sum()),
        "rows_dropped_nonfinite": int((~fin).sum()),
        "rows_dropped_nonfinite_searched": int((~fin & (s > 0)).sum()),
        "rows_over_max_objects": int(n - len(keep)),
        "rows_dropped_engine_error_or_slow": sum(x.get("dropped_steps", 0) for x in r["results"]),
        "pi_sum_min": float(sums.min()) if len(sums) else None,
        "pi_sum_max": float(sums.max()) if len(sums) else None,
        "searched_share": round(float((s > 0).mean()), 4) if n else None,
        **play,
        "beta0_vs_ppo": {
            "ppo": {x: s0[x] for x in keys},
            "beta0": {x: s1[x] for x in keys},
            "identical_losses": all(s0[x] == s1[x] for x in keys),
            "identical_weights": same_w,
        },  # fmt: skip
        "beta1": {
            "loss": s2["loss"],
            "ce_search": s2["ce_search"],
            "top1_agree": s2["top1_agree"],
            "searched_rows": s2["searched_rows"],
        },  # fmt: skip
    }
    (ROOT / "results" / f"{a.name}.json").write_text(json.dumps(out, indent=2) + "\n")
    print(json.dumps(out, indent=2), flush=True)


if __name__ == "__main__":
    main()
