"""A stand-in play worker for tests/test_overlap_update.py: plays no engine game, but records two decisions per
network seat per game on a hand-made position, each sampled from the network it was given (so its stored
log-probability is that network's), the way run_games records them."""

import time

import torch

import bolt.play_encoding as pe
from bolt import play_runner as pr


def steps_for(net, jobs, record, seed, offset=0):
    from test_play_commander import obs

    gen = torch.Generator().manual_seed(seed)
    steps, results = [], []
    for gi in range(len(jobs)):
        for seat in record:
            for _ in range(2):
                enc = pe.encode(obs(), seat)
                logits, values = pr._forward(net, [enc])
                lp = torch.log_softmax(logits[0][: len(enc["act_kind"])], 0)
                i = int(torch.multinomial(lp.exp(), 1, generator=gen))
                steps.append({"game": offset + gi, "seat": seat, "enc": enc, "action": i, "logp": float(lp[i]),
                              "value": values[0]})  # fmt: skip
        results.append({"result": "p0" if gi % 2 == 0 else "p1", "turn": 3})
    return steps, results


def worker(args):
    import multiprocessing as mp

    from bolt.play_data import to_arrays

    if mp.current_process().name != "MainProcess":  # a spawned worker doesn't see the test's monkeypatch; patching
        pe.card_table = lambda s: ()  # here, never at import, keeps other tests' card tables intact
    net_state, jobs, kw = args
    net = pr._load(net_state)
    for gi in range(len(jobs)):
        pr._beat(gi)
    time.sleep(kw.get("delay", 0.0))
    steps, results = steps_for(net, jobs, kw.get("record", (0, 1)), kw["seed"])
    if kw.get("compact"):
        arr = to_arrays(steps, results)
        arr["game"] += kw.get("game_offset", 0)
        return {"results": results, "arrays": arr}
    return {"results": results, "steps": steps}
