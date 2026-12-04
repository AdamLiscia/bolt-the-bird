"""Training with lookahead (expert iteration), stage 0: the section 0 checks of
~/bolt-handoff/merger/expert_iteration_design_20261201.md. Target alignment, the concat key rule, zero-advantage
masking, resume, and that everything is off by default."""

import math
import random

import numpy as np
import pytest
import torch

be = pytest.importorskip("bolt_engine")

import train_ppo_play as tpp  # noqa: E402

from bolt.play_data import batch, concat, finite_rows, to_arrays  # noqa: E402
from bolt.play_net import PlayNet  # noqa: E402
from bolt.play_ppo import gae, ppo_step  # noqa: E402
from bolt.play_runner import SearchTrain, run_games  # noqa: E402
from bolt.search import SearchConfig  # noqa: E402


def deck(seed):
    rng = random.Random(seed)
    names = be.card_names()
    spells = [be.index_of(n) for n in be.supported() if "Land" not in names[be.index_of(n)]]
    return [be.index_of("Plains")] * 9 + [be.index_of("Mountain")] * 8 + rng.sample(spells, 23)


def jobs(n):
    return [(deck(2 * i), deck(2 * i + 1), 700 + i, i % 2) for i in range(n)]


def net(seed=0):
    torch.manual_seed(seed)
    return PlayNet(len(be.card_names()), dim=32, layers=2, heads=4).eval()


XI = SearchTrain(frac=0.5, cfg=SearchConfig(sims=16, worlds=2, batch=4))


@pytest.fixture(scope="module")
def played():
    """Two self-play games with half the decisions searched: (steps, results, arrays)."""
    out = run_games(net(), jobs(2), seats=("net", "net"), sample=True, seed=3, search_train=XI)
    return out["steps"], out["results"], to_arrays(out["steps"], out["results"], xi=True)


# ---- off by default ----


def test_every_lookahead_flag_is_off_by_default():
    a = tpp.parser().parse_args([])
    assert a.search_frac == 0.0 and a.distill_coef == 0.0 and a.value_mix == 0.0 and a.distill_ramp == 0
    assert a.init_state is None
    assert tpp.search_train(a) is None  # nothing is passed to the games, nothing changes in the update


def test_without_search_train_the_games_and_arrays_are_unchanged():
    a = run_games(net(), jobs(1), seats=("net", "net"), sample=True, seed=5)
    b = run_games(net(), jobs(1), seats=("net", "net"), sample=True, seed=5, search_train=None)
    assert a["results"] == b["results"] and "xi" not in a["results"][0]
    assert [s["action"] for s in a["steps"]] == [s["action"] for s in b["steps"]]
    assert all("pi" not in s and "searched" not in s for s in a["steps"])
    assert not {"pi", "searched", "q_root"} & set(to_arrays(a["steps"], a["results"]))


def test_a_zero_frac_plays_the_same_games_as_no_search():
    # the coin has its own RNG: the sampling generator, and so every move, is untouched
    a = run_games(net(), jobs(1), seats=("net", "net"), sample=True, seed=5)
    b = run_games(net(), jobs(1), seats=("net", "net"), sample=True, seed=5,
                  search_train=SearchTrain(frac=0.0, cfg=XI.cfg))  # fmt: skip
    assert [s["action"] for s in a["steps"]] == [s["action"] for s in b["steps"]]
    assert all(s["searched"] == 0 for s in b["steps"])


# ---- target alignment ----


def test_searched_rows_carry_a_target_aligned_with_the_encodings_moves(played):
    steps, results, arr = played
    searched = [s for s in steps if s["searched"] == 1]
    assert searched, "half the decisions searched: some must have been"
    assert any(s["searched"] == 0 for s in steps)
    for s in searched:
        n = len(s["enc"]["act_kind"])
        assert len(s["pi"]) == n and math.isclose(sum(s["pi"]), 1.0, abs_tol=1e-9)
        assert s["pi"][s["action"]] == max(s["pi"])  # the search plays its most visited move
        assert math.isfinite(s["logp"]) and math.isfinite(s["value"]) and s["q_root"] is not None
    ao = arr["act_off"]
    for i, s in enumerate(steps):
        p = arr["pi"][ao[i] : ao[i + 1]].astype(np.float32)
        assert len(p) == len(s["enc"]["act_kind"])
        if s["searched"] == 1:
            assert abs(p.sum() - 1) < 5e-3 and np.allclose(p, s["pi"], atol=1e-3)
        else:
            assert not p.any() and np.isnan(arr["q_root"][i])
    tally = [r["xi"] for r in results]
    assert sum(t["searched"] for t in tally) == len(searched) + sum(s["searched"] == 2 for s in steps)
    assert all(t["rss_mb"] > 0 for t in tally)


def test_searched_rows_are_not_dropped_by_finite_rows_or_gae(played):
    _, _, arr = played
    arr = dict(arr)
    arr["adv"], arr["ret"] = gae(arr, lam=0.95)
    ok = finite_rows(arr)
    assert ok.all(), "the search's rows keep a finite logp and value, so nothing is dropped"
    assert (arr["searched"] == 1).sum() > 0


def test_a_search_the_clock_cut_short_keeps_its_move_but_gives_no_target(monkeypatch):
    from bolt import play_runner

    def short(net_, g, who, cfg, seed):
        n = len(g.legal_actions())
        visits = [0] * n
        visits[n - 1] = 3  # 3 of 16 sims: under half
        return n - 1, {"searched": True, "worlds": 2, "sims": 3, "ms": 1.0, "visits": visits,
                       "prior": [1 / n] * n, "value": 0.1, "q_root": 0.2, "panics": 0, "timed_out": True}  # fmt: skip

    monkeypatch.setattr(play_runner._search, "choose", short)
    out = run_games(net(), jobs(1), seats=("net", "net"), sample=True, seed=3,
                    search_train=SearchTrain(frac=1.0, cfg=SearchConfig(sims=16, worlds=2)))  # fmt: skip
    cut = [s for s in out["steps"] if s["searched"] == 2]
    assert cut and all(not any(s["pi"]) and s["action"] == len(s["pi"]) - 1 for s in cut)
    assert all(s["searched"] == 2 for s in out["steps"])
    arr = to_arrays(out["steps"], out["results"], xi=True)
    assert not arr["pi"].any()


def test_a_decision_the_search_skips_is_sampled_as_usual(monkeypatch):
    from bolt import play_runner

    monkeypatch.setattr(play_runner._search, "choose", lambda *a_: (0, {"searched": False, "ms": 0.0}))
    a = run_games(net(), jobs(1), seats=("net", "net"), sample=True, seed=5)
    b = run_games(net(), jobs(1), seats=("net", "net"), sample=True, seed=5,
                  search_train=SearchTrain(frac=1.0, cfg=XI.cfg))  # fmt: skip
    assert [s["action"] for s in a["steps"]] == [s["action"] for s in b["steps"]]
    assert all(s["searched"] == 0 for s in b["steps"])
    assert sum(r["xi"]["heads"] for r in b["results"]) > 0 == sum(r["xi"]["searched"] for r in b["results"])


def test_skip_prior_is_off_by_default():
    a = tpp.parser().parse_args(["--search-frac", "0.2"])
    assert a.search_skip_prior is None and tpp.search_train(a).cfg.skip_prior is None
    b = tpp.parser().parse_args(["--search-frac", "0.2", "--search-skip-prior", "0.95"])
    assert tpp.search_train(b).cfg.skip_prior == 0.95


def test_a_decision_the_net_is_sure_of_plays_as_a_plain_ppo_row():
    # skip_prior 0: every top prior clears it, so no search runs and every sampled head plays as without search
    a = run_games(net(), jobs(1), seats=("net", "net"), sample=True, seed=5)
    b = run_games(net(), jobs(1), seats=("net", "net"), sample=True, seed=5,
                  search_train=SearchTrain(frac=1.0, cfg=SearchConfig(sims=16, worlds=2, skip_prior=0.0)))  # fmt: skip
    assert [s["action"] for s in a["steps"]] == [s["action"] for s in b["steps"]]
    assert all(s["searched"] == 0 and s["pi"] is None and s["logp"] is not None for s in b["steps"])
    x = [r["xi"] for r in b["results"]]
    assert sum(t["searched"] for t in x) == 0 and 0 < sum(t["skipped_prior"] for t in x) <= sum(t["heads"] for t in x)


def test_a_skip_prior_no_prior_reaches_searches_as_before():
    c = SearchTrain(frac=0.5, cfg=SearchConfig(sims=16, worlds=2, batch=4, skip_prior=1.01))
    a = run_games(net(), jobs(1), seats=("net", "net"), sample=True, seed=3, search_train=XI)
    b = run_games(net(), jobs(1), seats=("net", "net"), sample=True, seed=3, search_train=c)
    assert [(s["action"], s["searched"]) for s in a["steps"]] == [(s["action"], s["searched"]) for s in b["steps"]]
    assert sum(r["xi"]["skipped_prior"] for r in b["results"]) == 0


def test_past_checkpoints_never_search():
    out = run_games(net(), jobs(1), seats=("net", "opp"), sample=True, seed=3, opp_net=net(1),
                    search_train=SearchTrain(frac=1.0, cfg=XI.cfg))  # fmt: skip
    assert all(s["seat"] == 0 for s in out["steps"])


# ---- the concat key rule ----


def test_every_part_carries_the_new_keys_even_without_a_searched_row(played):
    _, _, arr = played
    plain = run_games(net(), jobs(1), seats=("net", "net"), sample=True, seed=9,
                      search_train=SearchTrain(frac=0.0, cfg=XI.cfg))  # fmt: skip
    part = to_arrays(plain["steps"], plain["results"], xi=True)
    empty = to_arrays([], [], xi=True)
    for p in (part, empty):
        assert {"pi", "searched", "q_root"} <= set(p)
    both = concat([arr, part, empty])
    assert {"pi", "searched", "q_root"} <= set(both)
    assert len(both["pi"]) == both["act_off"][-1] and len(both["searched"]) == len(both["action"])
    # why every part must: one part without the keys drops them for the whole iteration (the trainer then raises)
    old = to_arrays(plain["steps"], plain["results"])
    assert "pi" not in concat([arr, old])


# ---- zero-advantage masking and the distillation term ----


def _update(arr, adv, distill_coef=None, seed=0, steps=1, **kw):
    m = net(seed).train()
    opt = torch.optim.Adam(m.parameters(), lr=1e-3)
    idx = np.arange(len(arr["action"]))
    extra = {} if distill_coef is None else {"distill_coef": distill_coef}
    st = None
    for _ in range(steps):
        st = ppo_step(m, None, opt, arr, idx, torch.as_tensor(adv, dtype=torch.float32), clip=0.2, kl_coef=0.0,
                      value_coef=kw.get("value_coef", 0.5), ret=kw.get("ret"), **extra)  # fmt: skip
    return m, st


def test_searched_rows_get_zero_advantage_after_standardization(played):
    _, _, arr = played
    adv = np.linspace(-1, 1, len(arr["action"])).astype(np.float32)
    ret = np.full(len(adv), 0.5, np.float32)
    new_adv, new_ret = tpp.xi_targets(arr, adv, ret, value_mix=0.0)
    s = arr["searched"] > 0
    assert (new_adv[s] == 0).all() and np.array_equal(new_adv[~s], adv[~s]) and np.array_equal(new_ret, ret)
    _, mixed = tpp.xi_targets(arr, adv, ret, value_mix=0.25)
    assert np.allclose(mixed[s], 0.75 * 0.5 + 0.25 * arr["q_root"][s]) and np.array_equal(mixed[~s], ret[~s])


def test_a_zero_advantage_gives_the_surrogate_no_gradient(played):
    # every row's advantage 0, no KL, no value loss: Adam's step is exactly zero, so no weight moves
    _, _, arr = played
    before = net(0).state_dict()
    m, _ = _update(arr, np.zeros(len(arr["action"])), distill_coef=0.0, value_coef=0.0)
    for k, v in m.state_dict().items():
        assert torch.equal(v, before[k]), k


def test_a_zero_distill_coef_reproduces_the_ppo_losses_and_weights(played):
    _, _, arr = played
    plain = {k: v for k, v in arr.items() if k not in ("pi", "searched", "q_root")}
    adv = np.random.default_rng(0).standard_normal(len(arr["action"])).astype(np.float32)
    m0, s0 = _update(plain, adv, steps=2)
    m1, s1 = _update(arr, adv, distill_coef=0.0, steps=2)
    assert s0["loss"] == s1["loss"] and s0["value_mse"] == s1["value_mse"]
    for k, v in m0.state_dict().items():
        assert torch.equal(v, m1.state_dict()[k]), k
    assert "ce_search" in s1 and "ce_search" not in s0 and 0 <= s1["top1_agree"] <= 1


def test_the_distillation_term_pulls_the_policy_toward_the_visit_shares(played):
    _, _, arr = played
    zero = np.zeros(len(arr["action"]), np.float32)
    _, first = _update(arr, zero, distill_coef=1.0, value_coef=0.0)
    _, later = _update(arr, zero, distill_coef=1.0, value_coef=0.0, steps=30)
    assert later["ce_search"] < first["ce_search"]


def test_the_distillation_loss_is_the_mean_ce_over_the_target_rows_however_rows_are_grouped(played):
    from bolt import play_data

    _, _, arr = played
    zero = np.zeros(len(arr["action"]), np.float32)
    m = net(0)
    idx = np.arange(len(arr["action"]))
    x, action, _ = batch(arr, idx)
    with torch.no_grad():
        lsm = torch.log_softmax(m(x)[0], -1)
    want, k = 0.0, 0
    for r, i in enumerate(idx):
        if arr["searched"][i] == 1:
            p = arr["pi"][arr["act_off"][i] : arr["act_off"][i + 1]].astype(np.float32)
            p = p / p.sum()
            want -= float((torch.as_tensor(p) * lsm[r, : len(p)]).sum())
            k += 1
    old = play_data.GROUP_ROWS
    try:
        _, st = _update(arr, zero, distill_coef=1.0)
        play_data.GROUP_ROWS = 3  # many small groups: the same mean
        _, st3 = _update(arr, zero, distill_coef=1.0)
    finally:
        play_data.GROUP_ROWS = old
    assert st["searched_rows"] == k
    assert math.isclose(st["ce_search"], want / k, rel_tol=1e-4) and math.isclose(st3["ce_search"], want / k,
                                                                                    rel_tol=1e-4)  # fmt: skip


def test_the_distill_coef_ramps_up_over_its_iterations():
    a = tpp.parser().parse_args(["--distill-coef", "1.0", "--distill-ramp", "10"])
    assert [tpp.distill_coef(a, i) for i in (1, 5, 10, 50)] == [0.1, 0.5, 1.0, 1.0]
    a = tpp.parser().parse_args(["--distill-coef", "0.5"])
    assert tpp.distill_coef(a, 1) == 0.5


# ---- resume ----


def test_init_state_brings_weights_and_adam_moments_and_resets_nothing_else(tmp_path, played):
    _, _, arr = played
    m, _ = _update(arr, np.ones(len(arr["action"]), np.float32), distill_coef=1.0, steps=2)
    opt = torch.optim.AdamW(m.parameters(), lr=1e-3)
    idx = np.arange(len(arr["action"]))
    ppo_step(m, None, opt, arr, idx, torch.ones(len(idx)), distill_coef=1.0)
    saved = tpp.snapshot(m, opt, {"iter": 2000, "history": [{"iter": 2000}], "evals": [], "past": [], "best": None})
    tpp.save_atomic(saved, tmp_path / "state.pt")
    s = torch.load(tmp_path / "state.pt", map_location="cpu", weights_only=False)
    fresh = net(5)
    fresh_opt = torch.optim.AdamW(fresh.parameters(), lr=5e-5)
    tpp.resume_into(fresh, fresh_opt, s, lr=5e-5)
    for k, v in m.state_dict().items():
        assert torch.equal(v, fresh.state_dict()[k]), k
    a_st, b_st = opt.state_dict()["state"], fresh_opt.state_dict()["state"]
    assert a_st.keys() == b_st.keys()
    for k in a_st:
        assert torch.equal(a_st[k]["exp_avg"], b_st[k]["exp_avg"])
        assert torch.equal(a_st[k]["exp_avg_sq"], b_st[k]["exp_avg_sq"])
    assert all(g["lr"] == 5e-5 for g in fresh_opt.param_groups)
    # the saved state is the same with the flags on or off: nothing new goes into a checkpoint
    assert set(saved) == {"model", "opt", "state", "card_names"}


def test_a_resumed_run_continues_the_same_ramp():
    a = tpp.parser().parse_args(["--distill-coef", "1.0", "--distill-ramp", "10", "--resume"])
    # the ramp is a function of the iteration alone, which state.pt keeps
    assert tpp.distill_coef(a, 7) == pytest.approx(0.7)


def test_play_stats_summarize_the_searches():
    r = [{"xi": {"heads": 3, "searched": 2, "no_target": 0, "panics": 1, "timed_out": 0, "top95": 1,
                 "ms": [10.0, 30.0], "rss_mb": 400.0}},
         {"xi": {"heads": 1, "searched": 0, "no_target": 0, "panics": 0, "timed_out": 0, "top95": 0, "ms": [],
                 "rss_mb": 420.0}}, {}]  # fmt: skip
    st = tpp.xi_play_stats(r)
    assert st["searched"] == 2 and st["search_heads"] == 4 and st["top_prior95_share"] == 0.5
    assert st["search_ms_avg"] == 20.0 and st["worker_rss_mb"] == 420.0 and st["search_panics"] == 1


def test_play_stats_count_timeouts_over_the_searches_run_and_the_skipped_heads():
    r = [{"xi": {"heads": 10, "searched": 4, "no_target": 1, "panics": 0, "timed_out": 1, "top95": 0,
                 "skipped_prior": 6, "ms": [10.0], "rss_mb": 1.0}}]  # fmt: skip
    st = tpp.xi_play_stats(r)
    assert st["skipped_prior"] == 6 and st["search_timeout_share"] == 0.25 and st["search_timeouts"] == 1


# ---- the head-to-head eval (scripts/eval_h2h.py) ----


def test_h2h_scores_from_the_pairs():
    import eval_h2h as h

    assert [h.game_score(r, 0) for r in ("p0", "p1", "draw", "timeout", "error")] == [1.0, 0.0, 0.5, 0.5, 0.5]
    assert h.game_score("p1", 1) == 1.0
    s = h.summarize([(1.0, 0.0)] * 10)  # each pair split: the seat decided it, not the network
    assert s["score"] == 0.5 and s["se"] == 0.0 and s["games"] == 20 and s["se_per_game"] > 0.1
    s = h.summarize([(1.0, 1.0), (0.0, 1.0), (1.0, 0.5), (0.0, 0.0)])
    assert s["score"] == 0.5625 and s["a_wins"] == 4 and s["draws"] == 1
    assert s["ci95"][0] < s["score"] < s["ci95"][1]


def test_h2h_decks_meet_each_other_in_rotation():
    import eval_h2h as h

    plan = h.deck_jobs(6, 10, 41_000)
    assert len(plan) == 60 and all(d != o for d, o, *_ in plan)
    assert len({(d, o) for d, o, *_ in plan}) == 30  # every ordered pair of different decks
    assert len({s for _, _, s, _ in plan}) == 60


def test_h2h_of_a_network_against_itself_is_exactly_even():
    import eval_h2h as h

    m = net(4)
    ra = run_games(m, jobs(3), seats=("net", "opp"), sample=False, record=(), opp_net=net(4))["results"]
    rb = run_games(m, jobs(3), seats=("opp", "net"), sample=False, record=(), opp_net=net(4))["results"]
    s = h.summarize([(h.game_score(x["result"], 0), h.game_score(y["result"], 1)) for x, y in zip(ra, rb, strict=True)])
    assert s["score"] == 0.5 and s["se"] == 0.0


def test_combo_triggers_fire_on_counters_completing_combo_pieces_and_opponent_combo_spells():
    """--search-force (12-03/04): the moments that always search."""
    be = pytest.importorskip("bolt_engine")
    from bolt import combo_triggers as ct

    names = be.card_names("CMD")
    kaalia, master = names.index("Kaalia of the Vast"), names.index("Master of Cruelties")
    fow, bears = names.index("Force of Will"), names.index("Grizzly Bears")
    deck = ([kaalia], [master, bears])
    own = ct.deck_combos(deck)
    assert frozenset({kaalia, master}) in own and bears not in ct.deck_pieces(deck)
    assert ct.deck_combos(([kaalia], [bears])) == (), "one piece alone is no combo"

    def obs(stack=(), field=(), acts=(), command=()):
        return {"battlefield": [{"id": i, "card": c, "controller": p} for i, c, p in field], "stack": list(stack),
                "players": [{"hand": [], "command": [(950, c, 0) for c in command]}, {"hand": None, "command": []}],
                "legal_actions": [("PassPriority", -1, -1, -1)] + [(k, 0, 0, -1) for k, _ in acts],
                "legal_cards": [(-1, -1, -1)] + [(c, -1, -1) for _, c in acts]}  # fmt: skip

    none = ()
    # an opponent's spell on the stack and a castable Force of Will: "counter"
    assert ct.fired(obs(stack=[(50, bears, 1)], acts=[("Cast", fow)]), 0, none, none) == ["counter"]
    # Force of Will with nothing of theirs on the stack: nothing; our own spell on the stack: nothing
    assert ct.fired(obs(acts=[("Cast", fow)]), 0, none, none) == []
    assert ct.fired(obs(stack=[(50, bears, 0)], acts=[("Cast", fow)]), 0, none, none) == []
    # casting Master of Cruelties with Kaalia in the command zone completes the combo; without Kaalia it doesn't
    assert ct.fired(obs(acts=[("Cast", master)], command=[kaalia]), 0, own, none) == ["own_combo"]
    assert ct.fired(obs(acts=[("Cast", master)]), 0, own, none) == []
    # their Master on the stack with their Kaalia on the battlefield: "opp_combo"; an ability (its source on the
    # battlefield) isn't a spell; without their Kaalia, nothing
    theirs = [(70, kaalia, 1)]
    assert ct.fired(obs(stack=[(60, master, 1)], field=theirs), 0, none, own) == ["opp_combo"]
    assert ct.fired(obs(stack=[(60, master, 1)], field=theirs + [(60, master, 1)]), 0, none, own) == []
    assert ct.fired(obs(stack=[(60, master, 1)]), 0, none, own) == []


def test_search_force_is_off_by_default_and_counts_its_triggers():
    from bolt.play_runner import SearchTrain

    assert SearchTrain(frac=0.2, cfg=None).force is False


def test_search_force_per_turn_caps_forced_searches_per_seat_per_turn(monkeypatch):
    from bolt import play_runner as pr

    monkeypatch.setattr(pr, "_forced", lambda st, obs, who, job, tally: ["counter"])
    st = pr.SearchTrain(frac=0.2, cfg=None, force=True, force_per_turn=1)
    tally = {}
    assert pr._forced_now(st, {}, 0, None, tally, 5) == ["counter"]  # seat 0's first trigger on turn 5
    assert pr._forced_now(st, {}, 0, None, tally, 5) == []  # its second that turn plays from the net
    assert pr._forced_now(st, {}, 1, None, tally, 5) == ["counter"]  # the other seat has its own
    assert pr._forced_now(st, {}, 0, None, tally, 6) == ["counter"]  # a new turn
    assert tally["forced_capped"] == 1
    uncapped = pr.SearchTrain(frac=0.2, cfg=None, force=True)
    assert [pr._forced_now(uncapped, {}, 0, None, {}, 5) for _ in range(3)] == [["counter"]] * 3
