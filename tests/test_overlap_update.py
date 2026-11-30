"""--overlap-update (async PPO): the next iteration's games play while this one's update runs, on the newest
published weights, one version stale at most. Each decision keeps the log-probability and the version of the
network that played it; the ratio, clipping, ratio_dev and the behaviour KL all use those."""

import copy
import functools
import json
import sys

import numpy as np
import pytest
import torch
from fake_overlap_worker import steps_for
from test_train_stop import fake_run_parallel, trainer  # noqa: F401 - trainer is a fixture

from bolt.play_data import batch, to_arrays
from bolt.play_net import PlayNet, load_checkpoint
from bolt.play_ppo import WeightBoard, behaviour_stats, ppo_step
from bolt.play_runner import run_parallel

ORIGINAL_ROW = ["iter", "games", "decisions", "dropped_big", "dropped_nan", "dropped_error", "loops", "skipped_nan",
                "kl_coef", "errors", "timeouts", "won_self", "loss", "clipped", "kl", "value_mse", "entropy",
                "ratio_dev", "value_mse_z", "entropy_norm", "log_legal", "by_kind", "play_s", "update_s", "time"]  # fmt: skip
OVERLAP_ROW = ["overlap", "wait_s", "iter_s", "staleness", "staleness_max", "kl_behav", "ratio_dev_by_staleness",
               "versions"]  # fmt: skip


@pytest.fixture(autouse=True)
def no_oracle(monkeypatch):
    monkeypatch.setattr("bolt.play_encoding.card_table", lambda s: ())


def tiny(seed):
    torch.manual_seed(seed)
    return PlayNet(n_cards=8, dim=16, layers=1, heads=2).eval()


def lp_now(net, arr, idx):
    x, action, _ = batch(arr, idx)
    with torch.no_grad():
        return torch.log_softmax(net(x)[0], -1).gather(1, action[:, None]).squeeze(1)


# --- 3. the ratio and KL with stale samples -------------------------------------------------------------------


def test_behaviour_stats_measure_the_ratio_and_kl_against_the_stored_log_probability():
    now = torch.tensor([-0.5, -1.0, -2.0])
    played = torch.tensor([-0.5, -1.5, -1.0])  # unchanged, now likelier, now less likely
    s = behaviour_stats(now, played)
    r = torch.exp(now - played)
    assert torch.allclose(s["ratio"], r) and torch.allclose(s["dev"], (r - 1).abs())
    assert torch.allclose(s["kl_behav"], (r - 1) - (now - played))
    assert s["kl_behav"][0] == 0 and (s["kl_behav"] >= 0).all()


def stale_batch(net_then, n_games=4):
    """Decisions played by `net_then`: half by version 4 (stale), half by version 5."""
    steps, results = steps_for(net_then, [None] * n_games, (0, 1), seed=3)
    arr = to_arrays(steps, results)
    arr["version"] = np.where(np.arange(len(arr["action"])) % 2 == 0, 4, 5).astype(np.int32)
    return arr


def test_a_stale_batch_uses_the_stored_log_probabilities_never_the_current_networks():
    then, now = tiny(1), tiny(2)  # the update's network differs from the one that played
    arr = stale_batch(then)
    idx = np.arange(len(arr["action"]))
    current = lp_now(now, arr, idx)
    stored = torch.as_tensor(arr["logp"])
    assert torch.allclose(stored, lp_now(then, arr, idx), atol=1e-5), "stored = the behaviour network's"
    assert not torch.allclose(current, stored, atol=1e-3)
    opt = torch.optim.SGD(now.parameters(), lr=0.0)  # a step that changes nothing: the stats are of `now`
    st = ppo_step(now.train(), None, opt, arr, idx, torch.ones(len(idx)), clip=0.2, kl_coef=0.0, version=5)
    bs = behaviour_stats(current, stored)
    assert st["ratio_dev"] == pytest.approx(float(bs["dev"].mean()), rel=1e-4)
    assert st["clipped"] == pytest.approx(float(((bs["ratio"] - 1).abs() > 0.2).float().mean()), rel=1e-4)
    assert st["kl_behav"] == pytest.approx(float(bs["kl_behav"].mean()), rel=1e-4) and st["kl_behav"] > 0
    assert st["staleness"] == pytest.approx(0.5) and st["staleness_max"] == 1
    assert sorted(st["by_stale"]) == [0, 1] and sum(c for c, _ in st["by_stale"].values()) == len(idx)
    stale1 = (arr["version"] == 4).nonzero()[0]
    assert st["by_stale"][1][1] == pytest.approx(float(bs["dev"][stale1].sum()), rel=1e-4)


def test_the_loss_is_the_clipped_objective_on_the_stored_log_probabilities():
    then, now = tiny(1), tiny(2)
    arr = stale_batch(then)
    idx = np.arange(len(arr["action"]))
    adv = torch.linspace(-1, 1, len(idx))
    stored = torch.as_tensor(arr["logp"])
    x, action, z = batch(arr, idx)  # one group: the step's loss is this group's
    logits, value = now.train()(x)
    ratio = torch.exp(torch.log_softmax(logits, -1).gather(1, action[:, None]).squeeze(1) - stored)
    want = -torch.minimum(ratio * adv, ratio.clamp(0.8, 1.2) * adv).mean() + 0.5 * torch.nn.functional.mse_loss(
        value, z
    )
    st = ppo_step(now, None, torch.optim.SGD(now.parameters(), lr=0.0), arr, idx, adv, clip=0.2, kl_coef=0.0, version=5)
    assert st["loss"] == pytest.approx(float(want.detach()), rel=1e-4)


def test_without_a_version_the_step_is_unchanged():
    then = tiny(1)
    arr = stale_batch(then)
    idx = np.arange(len(arr["action"]))
    adv = torch.linspace(-1, 1, len(idx))
    a, b = tiny(2).train(), tiny(2).train()
    oa, ob = torch.optim.AdamW(a.parameters(), lr=1e-3), torch.optim.AdamW(b.parameters(), lr=1e-3)
    sa = ppo_step(a, None, oa, arr, idx, adv)  # flag off: no version argument
    sb = ppo_step(b, None, ob, arr, idx, adv, version=5)
    assert set(sb) - set(sa) == {"staleness", "staleness_max", "kl_behav", "by_stale"}
    assert all(sa[k] == sb[k] for k in sa), "the extra diagnostics change nothing else"
    assert all(torch.equal(p, q) for p, q in zip(a.parameters(), b.parameters(), strict=True))
    no_version = {k: v for k, v in arr.items() if k != "version"}
    sc = ppo_step(tiny(2).train(), None, torch.optim.AdamW(tiny(2).parameters()), no_version, idx, adv, version=5)
    assert "staleness" not in sc, "samples without versions (flag off): no staleness stats"


# --- weights publishing and version tagging --------------------------------------------------------------------


def test_published_weights_are_a_copy_the_optimizer_never_touches():
    board, net = WeightBoard(), tiny(1)
    with pytest.raises(RuntimeError):
        board.latest()
    board.publish(3, net)
    v, (config, state) = board.latest()
    before = {k: t.clone() for k, t in state.items()}
    with torch.no_grad():
        for p in net.parameters():
            p.add_(1.0)
    assert v == 3 and board.version == 3 and config == net.config
    assert all(torch.equal(before[k], state[k]) for k in state), "a published copy is never changed"
    assert all(state[k].data_ptr() != t.data_ptr() for k, t in net.state_dict().items())
    board.publish(4, net)
    assert board.latest()[0] == 4 and v == 3


def test_each_chunk_plays_and_is_tagged_with_the_newest_weights_when_it_starts():
    from fake_overlap_worker import worker

    nets = {0: tiny(1), 1: tiny(2)}
    calls = []

    def source():  # a newer version for every chunk started
        v = len(calls)
        calls.append(v)
        n = nets[v]
        return v, (n.config, {k: t.clone() for k, t in n.state_dict().items()})

    jobs = [(None, None, 100 + i, 0) for i in range(4)]
    r = run_parallel(None, jobs, workers=1, chunk=2, worker=worker, net_source=source, compact=True, seed=5,
                     record=(0,), hang_s=0)  # fmt: skip
    arr = r["arrays"]
    assert calls == [0, 1] and sorted(set(arr["version"].tolist())) == [0, 1]
    for v, n in nets.items():
        rows = np.nonzero(arr["version"] == v)[0]
        assert len(rows) == 4  # 2 games x 2 decisions
        assert np.allclose(arr["logp"][rows], lp_now(n, arr, rows).numpy(), atol=1e-5), "played by version v"
    plain = run_parallel(nets[0], jobs, workers=1, chunk=2, worker=worker, compact=True, seed=5, record=(0,),
                         hang_s=0)  # fmt: skip
    assert "version" not in plain["arrays"], "without net_source, nothing changes"


# --- 1. flag off unchanged; 2. a short flag-on run -------------------------------------------------------------


def argv_with(iters, *extra):
    """The trainer fixture's 18-word command line (whatever an earlier call here appended), --iters set."""
    return [*sys.argv[:7], str(iters), *sys.argv[8:18], *extra]


def test_flag_off_plays_on_the_live_network_and_keeps_the_original_row(trainer, monkeypatch):  # noqa: F811
    t, made, s3, tmp_path = trainer
    seen = []

    def spy(net, jobs, **kw):
        seen.append((net, kw.get("net_source")))
        return fake_run_parallel(net, jobs, **kw)

    monkeypatch.setattr(t, "run_parallel", spy)
    monkeypatch.setattr(sys, "argv", argv_with(2))
    t.main()
    assert seen and all(n is not None and src is None for n, src in seen)
    rows = json.loads((tmp_path / "results" / "ppo_play_stoptest.json").read_text())["history"]
    assert [list(r) for r in rows] == [ORIGINAL_ROW, ORIGINAL_ROW]


def in_process():
    """run_parallel's stand-in: the fake worker in this process, on net_source's weights (and tagged with their
    version) when given."""
    from fake_overlap_worker import worker

    def run(net, jobs, record=(0, 1), stop=None, net_source=None, seed=0, **kw):
        if net_source is not None:
            v, state = net_source()
        else:
            state = (net.config, net.state_dict())
        out = worker((state, jobs, {"record": record, "seed": seed, "compact": True}))
        if net_source is not None:
            out["arrays"]["version"] = np.full(len(out["arrays"]["action"]), v, np.int32)
        return out

    return run


def test_a_short_overlapped_run_records_versions_and_stays_one_version_behind(trainer, monkeypatch):  # noqa: F811
    """Real spawned workers (2), a tiny network, 4 games an iteration. The update is slowed a little so the next
    iteration's games certainly start while it runs."""
    import time

    from fake_overlap_worker import worker

    t, made, s3, tmp_path = trainer
    monkeypatch.setattr(t, "run_parallel", functools.partial(run_parallel, worker=worker, hang_s=0))
    real_step = t.ppo_step
    ck = tmp_path / "checkpoints" / "play" / "stoptest"
    seen = []  # (update's version, its decisions' versions, stored logp, logp now, the step's stats)

    def step(net, ref, opt, arr, idx, *a, **kw):
        time.sleep(0.3)
        now = lp_now(net, arr, idx)
        versions = arr["version"][idx]
        for v in np.unique(versions):  # the network of version v (saved when it was published) played these
            played_by = t.load_net(tmp_path / "init.pt" if v == 0 else ck / f"iter_{v}.pt").eval()
            rows = idx[versions == v]
            assert np.allclose(arr["logp"][rows], lp_now(played_by, arr, rows).numpy(), atol=1e-5), v
        st = real_step(net, ref, opt, arr, idx, *a, **kw)
        seen.append((kw["version"], versions.copy(), arr["logp"][idx].copy(), now, st))
        return st

    monkeypatch.setattr(t, "ppo_step", step)
    monkeypatch.setattr(sys, "argv", argv_with(3, "--workers", "2", "--overlap-update"))
    t.main()
    rows = json.loads((tmp_path / "results" / "ppo_play_stoptest.json").read_text())["history"]
    assert [r["iter"] for r in rows] == [1, 2, 3]
    for r in rows:
        assert list(r) == ORIGINAL_ROW + OVERLAP_ROW and r["overlap"] is True
        assert 0 <= r["staleness"] <= r["staleness_max"] <= 1 and r["kl_behav"] >= 0
    assert rows[0]["versions"] == {"0": rows[0]["decisions"]} and rows[0]["staleness_max"] == 0
    assert rows[1]["versions"] == {"0": rows[1]["decisions"]} and rows[1]["staleness_max"] == 1, "played ahead"
    assert {s[0] for s in seen} == {0, 1, 2}
    for version, versions, stored, now, st in seen:
        behind = version - versions
        assert ((behind >= 0) & (behind <= 1)).all()
        want = float((torch.exp(now - torch.as_tensor(stored)) - 1).abs().mean())
        assert st["ratio_dev"] == pytest.approx(want, rel=1e-4, abs=1e-6), "ratio from the stored behaviour logp"


def test_resume_mid_overlap_neither_loses_nor_repeats_an_iteration(trainer, monkeypatch):  # noqa: F811
    """A SIGTERM right after iteration 2's line, while iteration 3's games play ahead: those games are dropped, the
    run stops at 2, and the resumed run replays 3 on the saved weights (version 2, nothing stale) and goes on;
    every iteration is in the history once."""
    t, made, s3, tmp_path = trainer
    run = in_process()
    plays, real_print = [], print

    def playing(net, jobs, seed=0, **kw):
        plays.append(seed // 100)
        return run(net, jobs, seed=seed, **kw)

    def printing(*args, **kw):
        real_print(*args, **kw)
        if args and str(args[0]).startswith('{"iter": 2,'):
            made[-1].stop_requested = True  # what Job's SIGTERM handler does

    monkeypatch.setattr(t, "run_parallel", playing)
    monkeypatch.setattr(t, "print", printing, raising=False)
    monkeypatch.setattr(sys, "argv", argv_with(4, "--overlap-update"))
    t.main()
    state = torch.load(tmp_path / "checkpoints" / "play" / "stoptest" / "state.pt", weights_only=False)
    assert state["state"]["iter"] == 2 and [r["iter"] for r in state["state"]["history"]] == [1, 2]
    assert plays == [1, 2, 3], "iteration 3 was playing ahead when the stop came"
    monkeypatch.setattr(sys, "argv", argv_with(4, "--overlap-update", "--resume"))
    t.main()
    rows = json.loads((tmp_path / "results" / "ppo_play_stoptest.json").read_text())["history"]
    assert [r["iter"] for r in rows] == [1, 2, 3, 4]
    assert plays == [1, 2, 3, 3, 4], "the dropped games are played again, once"
    assert rows[2]["versions"] == {"2": rows[2]["decisions"]} and rows[2]["staleness_max"] == 0, "replayed fresh"
    assert rows[3]["staleness_max"] == 1


@pytest.mark.parametrize("first,second", [(False, True), (True, False)])
def test_checkpoints_resume_with_the_flag_on_or_off(trainer, monkeypatch, first, second):  # noqa: F811
    t, made, s3, tmp_path = trainer
    run = in_process()
    monkeypatch.setattr(t, "run_parallel", run)
    monkeypatch.setattr(sys, "argv", argv_with(2, *(["--overlap-update"] if first else [])))
    t.main()
    monkeypatch.setattr(sys, "argv", argv_with(4, "--resume", *(["--overlap-update"] if second else [])))
    t.main()
    rows = json.loads((tmp_path / "results" / "ppo_play_stoptest.json").read_text())["history"]
    assert [r["iter"] for r in rows] == [1, 2, 3, 4]
    assert [("overlap" in r) for r in rows] == [first, first, second, second]
    if second:
        assert rows[2]["versions"] == {"2": rows[2]["decisions"]}, "the resumed version is the saved iteration"


def test_a_dead_play_thread_ends_the_run_instead_of_hanging(trainer, monkeypatch):  # noqa: F811
    t, made, s3, tmp_path = trainer
    run = in_process()

    def dying(net, jobs, seed=0, **kw):
        if seed // 100 == 2:
            raise RuntimeError("worker processes kept dying on job chunks [0]")
        return run(net, jobs, seed=seed, **kw)

    monkeypatch.setattr(t, "run_parallel", dying)
    monkeypatch.setattr(sys, "argv", argv_with(3, "--overlap-update"))
    with pytest.raises(RuntimeError, match="kept dying"):
        t.main()
    state = torch.load(tmp_path / "checkpoints" / "play" / "stoptest" / "state.pt", weights_only=False)
    assert state["state"]["iter"] == 1, "the iteration whose games failed is not counted"


def test_load_checkpoint_of_published_weights_round_trips():
    board, net = WeightBoard(), tiny(4)
    board.publish(0, net)
    _, (config, state) = board.latest()
    back = load_checkpoint({"config": config, "model": copy.deepcopy(state)})
    assert all(torch.equal(a, b) for a, b in zip(back.state_dict().values(), net.state_dict().values(), strict=True))
