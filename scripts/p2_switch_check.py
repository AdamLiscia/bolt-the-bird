"""Can the farm switch engines? cmd_mp_2 (2/3/4-seat Commander PPO) from a base tree (engine + Python, e.g. mp-1c
97483a4c with the farm's mp-3b-c Python) to a candidate (p2-int: ~442 newly supported CMD cards and 9 tokens appended
to bolt_engine.card_names("CMD"), 4092 -> 4101, the old list an unchanged prefix).

    python scripts/p2_switch_check.py \\
        --base-src ~/farm-tree/src --base-py ~/wheels/base-py \\
        --cand-src ~/cand-tree/src --cand-py ~/wheels/cand-py \\
        --ckpts checkpoints/play/cmd_play_1/iter_3918.pt checkpoints/play/cmd_mp_2/state.pt \\
        --decks handoff/cmd/playable_decks.txt [--positions 300] [--speed-rounds 3] [--seed 1]

`--*-src` is a tree's src/ (its assets/ are read from the tree above it); `--*-py` is the directory holding that
tree's built bolt_engine package. The two engines share a module name, so each side runs in its own `python -I`
subprocess with sys.path = [wheel dir, src]; this process never imports bolt or bolt_engine, it compares the
pickles the two sides write.

Checks (each prints PASS/FAIL/SKIP with its numbers; the exit code is 1 if any FAILs):

0. pool: card_names lengths, base a prefix of the candidate; supported counts (supported_mask); the effect-tag rows
   the encoder reads (bolt.effect_tags.rows over each tree's assets/CMD_effect_tags.json) for every card number in
   the deck pool: 0 may differ.
1. positions: seeded rules-player games at 2, 3 and 4 seats on the deck pool (2 seats: Game.commander, as the
   runner; 3+: Game.commander_seats with multi_combat, as cmd_mp_2), every 7th decision with more than one legal
   move. Both sides play the same seeds; their observation JSON must match position for position.
2. checkpoints: each --ckpts file loaded as the farm loads it (a {"config", "model"} checkpoint through
   play_net.load_checkpoint(set_name="CMD"), train_ppo_play.load_net; a farm step/state.pt {"model", "card_names",
   ...} through load_into on a net of today's pool, train_ppo_play.resume_into without the optimizer). Param counts
   both sides (they may differ only by the appended cards' embedding rows). Policy logits and value on the base's
   2- and 4-seat positions: max |diff| <= 1e-6.
3. encoder: every field of play_encoding.encode() on the base's positions (2, 3, 4 seats) and every tensor of
   collate() over them: exactly equal. Seat counts a tree's encoder can't take (a 2-player-only play_encoding,
   no MAX_SEATS) are SKIPped.
4. speed: rules-vs-rules full games per second at 2 and 4 seats, base/cand interleaved for --speed-rounds rounds on
   the same seeds; each round printed (with how many games ran the same number of moves on both engines: a
   rewritten card script can change a game's path), PASS when the median cand/base ratio is >= --min-speed-ratio.
   Timing is wall clock on one thread: run it on an otherwise quiet box, or read the ratio as noise.
"""

import argparse
import json
import math
import os
import pickle
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

SET = "CMD"
STRIDE = 7  # every 7th multi-choice decision: positions spread through each game
PER_GAME = 25  # at most this many positions from one game
LOGIT_TOL = 1e-6
LOGIT_SEATS = (2, 4)
ENC_SEATS = (2, 3, 4)
SPEED_SEATS = (2, 4)


# ---------------------------------------------------------------------------------------------------------------
# The side: runs in a subprocess with one tree's src and engine on sys.path, writes a pickle.


def _side_imports(task: dict):
    sys.path[:0] = [task["py"], task["src"]]
    os.environ["BOLT_PLAY_SET"] = SET
    os.environ["BOLT_PLAY_FORMAT"] = "commander"
    import bolt_engine as be
    import torch

    from bolt import play_encoding

    torch.set_num_threads(1)
    for mod, where in ((be, task["py"]), (play_encoding, task["src"])):
        if not str(Path(mod.__file__).resolve()).startswith(str(Path(where).resolve())):
            raise SystemExit(f"{mod.__name__} came from {mod.__file__}, not {where}")
    return be, torch, play_encoding


def _decks(path):
    from bolt.cmd_decks import read

    return read(path)


def _new_game(be, decks, n, s, seed):
    """Game s at n seats: n distinct pool decks (13 apart; 13 is coprime to the pool's 68), first player rotating."""
    ds = [decks[(7 * s + 13 * k + n) % len(decks)] for k in range(n)]
    first = s % n
    if n == 2:
        (ca, da), (cb, db) = ds
        return be.Game.commander(da, db, ca, cb, seed, first=first, set=SET)
    return be.Game.commander_seats([d[1] for d in ds], [d[0] for d in ds], seed, first=first, set=SET,
                                   multi_combat=True)  # fmt: skip


def _caps(n):
    """play_runner.seat_caps: (turns, moves)."""
    return (80, 6000) if n <= 2 else (max(80, 40 * n), max(6000, 1500 * n))


def _positions(be, decks, n, want, seed, hashes=None):
    """[(n, game, move, obs, me)]: every STRIDE-th multi-choice decision of seeded rules games, PER_GAME a game.
    `hashes` (a dict, --attribute only): (n, game) -> per-move sha1 of (seat to act, its observation, move taken)."""
    import hashlib

    out, s = [], 0
    turns, moves = _caps(n)
    while len(out) < want and s < 10 * want:
        g = _new_game(be, decks, n, s, seed * 100_000 + 1000 * n + s)
        multi, taken, m = 0, 0, 0
        hs = hashes.setdefault((n, s), []) if hashes is not None else None
        try:
            while not g.is_over() and m < moves and g.turn <= turns and taken < PER_GAME and len(out) < want:
                who = g.to_act()
                if len(g.legal_actions()) > 1:
                    if multi % STRIDE == s % STRIDE:
                        out.append((n, s, m, g.observation(who), who))
                        taken += 1
                    multi += 1
                i = g.baseline()
                if hs is not None:
                    hs.append(hashlib.sha1((_canon(g.observation(who)) + f"|{who}|{i}").encode()).hexdigest()[:16])
                g.step(i)
                m += 1
        except Exception as e:  # an engine error ends the game; the other side must hit it too
            out.append((n, s, m, {"engine_error": repr(e)}, -1))
        s += 1
    return out


def _can_encode(pe, n):
    return n == 2 or n <= getattr(pe, "MAX_SEATS", 2)


def _load_ckpt(torch, path):
    """As the farm: load_net for a checkpoint with a config; resume_into's load_into for a step/state.pt."""
    from bolt import play_net

    c = torch.load(path, map_location="cpu", weights_only=False)
    if "config" in c:
        return play_net.load_checkpoint(c, set_name=SET).eval(), "load_checkpoint"
    model = c["model"]
    names = c.get("card_names")
    if names is None:
        names = play_net.legacy_names(SET, model["card.weight"].shape[0] - 2)
    layers = 1 + max(int(k.split(".")[2]) for k in model if k.startswith("encoder.layers."))
    now = play_net.current_names(SET)
    net = play_net.PlayNet(len(now), dim=model["card.weight"].shape[1], layers=layers, set_name=SET, card_names=now)
    play_net.load_into(net, model, names)
    return net.eval(), "load_into (step/state file)"


def _np(t):
    return t.detach().cpu().numpy()


def _named(e, names):
    """An event with its card's name added (for --attribute's traces)."""
    if isinstance(e, dict) and isinstance(e.get("card"), int) and 0 <= e["card"] < len(names):
        return {**e, "name": names[e["card"]]}
    return e


def side_main(task: dict) -> dict:
    be, torch, pe = _side_imports(task)
    from bolt import effect_tags

    out = {"engine": be.__file__, "encoding": pe.__file__, "max_seats": getattr(pe, "MAX_SEATS", 2)}
    decks = _decks(task["decks"])
    if task["mode"] == "speed":
        n, games, seed = task["n"], task["games"], task["seed"]
        turns, moves = _caps(n)
        made = [_new_game(be, decks, n, s, seed * 100_000 + 50_000 + 1000 * n + s) for s in range(games)]
        t, per, capped = time.perf_counter(), [], 0
        for g in made:
            m = 0
            while not g.is_over() and m < moves and g.turn <= turns:
                g.step(g.baseline())
                m += 1
            per.append(m)
            capped += not g.is_over()
        out.update(seconds=time.perf_counter() - t, games=games, moves=sum(per), per_game=per, capped=capped)
        return out

    names = list(be.card_names(SET))
    if task["mode"] == "trace":  # --attribute: each (n, game, move): the state where the two sides first differ
        got = []
        for n, s, stop in task["at"]:
            turns, moves = _caps(n)
            g = _new_game(be, decks, n, s, task["seed"] * 100_000 + 1000 * n + s)
            info = {"n": n, "game": s, "move": stop, "decks": [names[c] for d in
                    [decks[(7 * s + 13 * k + n) % len(decks)] for k in range(n)] for c in d[0]]}  # fmt: skip
            try:
                for _m in range(stop):
                    g.step(g.baseline())
                who = g.to_act()
                info.update(over=g.is_over(), turn=g.turn, who=who, obs=g.observation(who), chose=g.baseline(),
                            legal=[str(x)[:120] for x in g.legal_actions()][:30],
                            events=[str(_named(e, names))[:240] for e in g.events()[-25:]])  # fmt: skip
            except Exception as e:  # noqa: BLE001
                info["error"] = repr(e)
            got.append(info)
        out["trace"] = got
        return out
    pool = sorted({c for cmd, cards in decks for c in (*cmd, *cards)})
    rows = effect_tags.rows(SET, names)
    out.update(
        names=names,
        tokens=len(be.token_info(SET)),
        supported=int(sum(bool(x) for x in be.supported_mask(SET))),
        pool_tags={c: (names[c], rows[c]) for c in pool},
    )
    if task.get("attribute"):
        out["all_tags"] = [rows[c] for c in range(len(names))]
    own, hashes = [], ({} if task.get("attribute") else None)
    for n in sorted(set(ENC_SEATS) | set(LOGIT_SEATS)):
        own += _positions(be, decks, n, task["positions"], task["seed"], hashes if n > 2 else None)
    out["hashes"] = hashes
    out["positions"] = own
    if task.get("eval_from"):  # the candidate evaluates the base's positions
        with open(task["eval_from"], "rb") as f:
            pos = pickle.load(f)["positions"]
    else:
        pos = own
    pos = [p for p in pos if p[4] >= 0]
    enc = {}
    for n in ENC_SEATS:
        ps = [p for p in pos if p[0] == n]
        if not _can_encode(pe, n):
            enc[n] = None
            continue
        encs = [pe.encode(o, me, SET) for _n, _s, _m, o, me in ps]
        tens = []
        for i in range(0, len(encs), 64):
            tens.append({k: _np(v) for k, v in pe.collate(encs[i : i + 64]).items()})
        enc[n] = {"encs": encs, "collated": tens}
    out["enc"] = enc
    ck = {}
    for path in task["ckpts"]:
        try:
            net, how = _load_ckpt(torch, path)
        except Exception as e:
            ck[path] = {"error": f"{type(e).__name__}: {e}"}
            continue
        r = {"how": how, "params": sum(p.numel() for p in net.parameters()), "dim": net.config["dim"],
             "n_cards": net.config["n_cards"], "logits": {}}  # fmt: skip
        with torch.no_grad():
            for n in LOGIT_SEATS:
                if enc.get(n) is None:
                    r["logits"][n] = None
                    continue
                encs, got = enc[n]["encs"], []
                for i in range(0, len(encs), 64):
                    lg, v = net(pe.collate(encs[i : i + 64]))
                    for j, e in enumerate(encs[i : i + 64]):
                        got.append((_np(lg[j, : len(e["act_kind"])]), float(v[j])))
                r["logits"][n] = got
        ck[path] = r
    out["ckpts"] = ck
    return out


# ---------------------------------------------------------------------------------------------------------------
# The parent: runs both sides, compares.


class Report:
    def __init__(self):
        self.fails = []

    def line(self, status: str, name: str, msg: str):
        print(f"[{status}] {name}: {msg}", flush=True)
        if status == "FAIL":
            self.fails.append(name)

    def check(self, ok: bool, name: str, msg: str):
        self.line("PASS" if ok else "FAIL", name, msg)


def run_side(label, src, py, task, python, tmp) -> dict:
    task = {**task, "src": str(Path(src).expanduser().resolve()), "py": str(Path(py).expanduser().resolve())}
    tin = Path(tmp) / f"{label}_task.json"
    tout = Path(tmp) / f"{label}_out.pkl"
    tin.write_text(json.dumps(task))
    env = {k: v for k, v in os.environ.items() if not k.startswith("PYTHON")}
    r = subprocess.run([python, "-I", str(Path(__file__).resolve()), "--side", str(tin), str(tout)], env=env,
                       capture_output=True, text=True)  # fmt: skip
    if r.returncode != 0:
        sys.stderr.write(r.stdout + r.stderr)
        raise SystemExit(f"{label} side failed (exit {r.returncode})")
    with open(tout, "rb") as f:
        return pickle.load(f)


def _canon(o) -> str:
    return json.dumps(o, sort_keys=True, default=repr)


def check_pool(rep, b, c):
    nb, nc = b["names"], c["names"]
    rep.check(nc[: len(nb)] == nb, "card_names",
              f"base {len(nb)} ({b['tokens']} tokens), cand {len(nc)} ({c['tokens']} tokens), "
              f"base a prefix of cand: {nc[: len(nb)] == nb}")  # fmt: skip
    rep.line("INFO", "supported", f"base {b['supported']}, cand {c['supported']} (+{c['supported'] - b['supported']})")
    diff = [k for k in b["pool_tags"] if b["pool_tags"][k] != c["pool_tags"].get(k)]
    eg = "; ".join(f"{k} {b['pool_tags'][k][0]}: {b['pool_tags'][k][1]} -> {c['pool_tags'].get(k)}" for k in diff[:5])
    rep.check(not diff, "effect_tags", f"{len(diff)} of {len(b['pool_tags'])} pool cards' tag rows differ"
              + (f" ({eg})" if diff else ""))  # fmt: skip
    if b.get("all_tags") is not None:  # --attribute: every moved row, pool or not
        for k, (x, y) in enumerate(zip(b["all_tags"], c["all_tags"], strict=False)):
            if x != y:
                rep.line("ATTR", "tag row", f"{k} {nb[k]}{' (pool)' if k in b['pool_tags'] else ''}: {x} -> {y}")


def check_positions(rep, b, c):
    for n in sorted(set(ENC_SEATS) | set(LOGIT_SEATS)):
        pb = [p for p in b["positions"] if p[0] == n]
        pc = [p for p in c["positions"] if p[0] == n]
        same, first = 0, None
        for x, y in zip(pb, pc, strict=False):
            if x[:3] == y[:3] and x[4] == y[4] and _canon(x[3]) == _canon(y[3]):
                same += 1
            elif first is None:
                first = f"first differs: base game {x[1]} move {x[2]} vs cand game {y[1]} move {y[2]}"
                if x[:3] == y[:3]:
                    keys = sorted(k for k in set(x[3]) | set(y[3]) if _canon(x[3].get(k)) != _canon(y[3].get(k)))
                    first += f", keys {keys}"
        errs = sum(p[4] < 0 for p in pb)
        ok = same == len(pb) == len(pc) and not errs
        rep.check(ok, f"positions {n}p",
                  f"{same}/{len(pb)} observations identical (cand {len(pc)}; {len({p[1] for p in pb})} games"
                  + (f"; {errs} base engine errors" if errs else "") + (f"; {first}" if first else "") + ")")  # fmt: skip


def check_ckpts(rep, b, c, ckpts):
    for path in ckpts:
        name = f"ckpt {Path(path).name}"
        rb, rc = b["ckpts"][path], c["ckpts"][path]
        if "error" in rb or "error" in rc:
            rep.check(False, name, f"load failed: base {rb.get('error', 'ok')}; cand {rc.get('error', 'ok')}")
            continue
        extra = (rc["n_cards"] - rb["n_cards"]) * rb["dim"]
        ok_p = rc["params"] - rb["params"] == extra
        rep.check(ok_p, f"{name} params",
                  f"base {rb['params']:,} ({rb['n_cards']} cards), cand {rc['params']:,} ({rc['n_cards']} cards); "
                  f"diff {rc['params'] - rb['params']:,}, expected {extra:,} (new card rows x dim); via {rb['how']}")  # fmt: skip
        for n in LOGIT_SEATS:
            lb, lc = rb["logits"][n], rc["logits"][n]
            if lb is None or lc is None:
                rep.line("SKIP", f"{name} logits {n}p",
                         f"encoder can't take {n} seats (base max {b['max_seats']}, cand max {c['max_seats']})")  # fmt: skip
                continue
            dl, dv, bad = 0.0, 0.0, 0
            for (xb, vb), (xc, vc) in zip(lb, lc, strict=True):
                if xb.shape != xc.shape:
                    bad += 1
                    continue
                fin = (xb != float("-inf")) | (xc != float("-inf"))
                d = abs(xb[fin].astype("float64") - xc[fin].astype("float64"))
                dl = max(dl, float(d.max()) if d.size else 0.0)
                dv = max(dv, abs(vb - vc))
            ok = bad == 0 and dl <= LOGIT_TOL and dv <= LOGIT_TOL and not math.isnan(dl)
            rep.check(ok, f"{name} logits {n}p",
                      f"{len(lb)} positions, max |logit diff| {dl:.3g}, max |value diff| {dv:.3g} (tol {LOGIT_TOL:g})"
                      + (f", {bad} with different move counts" if bad else ""))  # fmt: skip


def _first_diff(eb, ec):
    import numpy as np

    for i, (x, y) in enumerate(zip(eb["encs"], ec["encs"], strict=True)):
        for k in sorted(set(x) | set(y)):
            if _canon(x.get(k)) != _canon(y.get(k)):
                return f"position {i} field {k}"
    for i, (x, y) in enumerate(zip(eb["collated"], ec["collated"], strict=True)):
        for k in sorted(set(x) | set(y)):
            if k not in x or k not in y or x[k].shape != y[k].shape or not np.array_equal(x[k], y[k]):
                return f"collated chunk {i} tensor {k}"
    return None


def check_encoder(rep, b, c):
    for n in ENC_SEATS:
        eb, ec = b["enc"][n], c["enc"][n]
        if eb is None or ec is None:
            rep.line("SKIP", f"encoder {n}p",
                     f"encoder can't take {n} seats (base max {b['max_seats']}, cand max {c['max_seats']})")  # fmt: skip
            continue
        d = _first_diff(eb, ec)
        fields = sorted(eb["encs"][0]) if eb["encs"] else []
        tens = sorted(eb["collated"][0]) if eb["collated"] else []
        rep.check(d is None and len(eb["encs"]) > 0, f"encoder {n}p",
                  f"{len(eb['encs'])} positions, {len(fields)} encode fields + {len(tens)} collate tensors "
                  + ("all equal" if d is None else f"differ: {d}"))  # fmt: skip


def attribute(rep, a, b, c, python, tmp):
    """--attribute: (1) every 3+ seat encoder / logit difference on the same (base) position is put down to the moved
    tag rows when that position encodes one of their cards, else UNEXPLAINED; (2) every 3+ seat game whose two
    sides' move sequences differ is traced to its first different move (seat, legal moves, last events) on both."""
    import numpy as np

    moved = {k for k, (x, y) in enumerate(zip(b["all_tags"], c["all_tags"], strict=False)) if x != y}
    names = b["names"]
    unexplained = 0
    for n in ENC_SEATS:
        eb, ec = b["enc"].get(n), c["enc"].get(n)
        if n == 2 or eb is None or ec is None:
            continue
        diffs = []
        for i, (x, y) in enumerate(zip(eb["encs"], ec["encs"], strict=True)):
            fields = [k for k in sorted(set(x) | set(y)) if _canon(x.get(k)) != _canon(y.get(k))]
            if fields:
                # encode() stores card id + 1 (0 = padding); name each object row whose feats differ, say whether its
                # tag row moved, and which feature columns differ
                rows, cards = [], x.get("card", [])
                fx, fy = x.get("feats") or [], y.get("feats") or []
                for r, (u, v) in enumerate(zip(fx, fy, strict=False)):
                    if _canon(u) != _canon(v):
                        q = cards[r] - 1 if r < len(cards) else -1
                        cols = [j for j, (p1, p2) in enumerate(zip(u, v, strict=False)) if p1 != p2]
                        rows.append(
                            f"{names[q] if 0 <= q < len(names) else q}{' [moved tag]' if q in moved else ''} cols {cols}"
                        )
                tagged = sorted(names[q - 1] for q in set(cards) if q - 1 in moved)
                diffs.append((i, fields + rows, tagged))
        for path in a.ckpts:
            lb, lc = b["ckpts"][path].get("logits", {}).get(n), c["ckpts"][path].get("logits", {}).get(n)
            if not lb or not lc:
                continue
            for i, ((xb, vb), (xc, vc)) in enumerate(zip(lb, lc, strict=True)):
                d = (
                    0.0
                    if xb.shape != xc.shape
                    else float(np.max(np.abs(xb.astype("float64") - xc.astype("float64")), initial=0))
                )
                if (d > LOGIT_TOL or abs(vb - vc) > LOGIT_TOL) and not any(i == j for j, _f, _t in diffs):
                    diffs.append((i, [f"logits only ({Path(path).name})"], []))
        tagged = [d for d in diffs if d[2]]
        rest = [d for d in diffs if not d[2]]
        unexplained += len(rest)
        rep.line("ATTR", f"encoder/logits {n}p", f"{len(diffs)} positions differ: {len(tagged)} encode a moved-tag card, "
                 f"{len(rest)} do not")  # fmt: skip
        for i, fields, tags in diffs:
            rep.line("ATTR", f"  {n}p pos {i}", f"fields {fields}; moved-tag cards: {tags or 'NONE (unexplained)'}")
    # game-level divergence (the positions check's "N/300 identical")
    at = []
    for key in sorted(set(b["hashes"] or {}) | set(c["hashes"] or {})):
        hb, hc = b["hashes"].get(key, []), c["hashes"].get(key, [])
        if hb != hc:
            m = next((j for j, (u, v) in enumerate(zip(hb, hc, strict=False)) if u != v), min(len(hb), len(hc)))
            at.append([key[0], key[1], m])
    rep.line(
        "ATTR", "games", f"{len(at)} games at 3+ seats differ between the sides; tracing each to its first difference"
    )
    if at:
        task = {"mode": "trace", "decks": a.decks, "seed": a.seed, "at": at}
        tb = run_side("trace_base", a.base_src, a.base_py, task, python, tmp)["trace"]
        tc = run_side("trace_cand", a.cand_src, a.cand_py, task, python, tmp)["trace"]
        for x, y in zip(tb, tc, strict=True):
            keys = sorted(k for k in set(x.get("obs", {})) | set(y.get("obs", {}))
                          if _canon(x.get("obs", {}).get(k)) != _canon(y.get("obs", {}).get(k)))  # fmt: skip
            same_move = x.get("chose") == y.get("chose") and x.get("who") == y.get("who")
            how = "OBS ONLY, same move" if same_move and set(keys) <= {"vote"} else "PLAY DIFFERS"
            rep.line("ATTR", f"  {x['n']}p game {x['game']} move {x['move']} [{how}]",
                     f"decks {x['decks']}; turn {x.get('turn')}/{y.get('turn')}; seat {x.get('who')}/{y.get('who')}; "
                     f"chose {x.get('chose')}/{y.get('chose')}; obs keys differ {keys}; "
                     f"legal only base {sorted(set(x.get('legal', [])) - set(y.get('legal', [])))[:4]}; "
                     f"only cand {sorted(set(y.get('legal', [])) - set(x.get('legal', [])))[:4]}")  # fmt: skip
            rep.line("ATTR", "    base events", " || ".join(x.get("events", [])[-6:]) or x.get("error", ""))
            rep.line("ATTR", "    cand events", " || ".join(y.get("events", [])[-6:]) or y.get("error", ""))
        if a.attr_out:
            Path(a.attr_out).write_text(json.dumps({"base": tb, "cand": tc}, default=repr, indent=1))
    rep.line("ATTR", "summary", f"{unexplained} encoder/logit positions not on a moved-tag card; {len(at)} games to "
             "attribute by their first difference (above)")  # fmt: skip


def check_speed(rep, a, python, tmp):
    for n in SPEED_SEATS:
        ratios = []
        for r in range(a.speed_rounds):
            got = {}
            for label in ("base", "cand"):
                task = {"mode": "speed", "decks": a.decks, "n": n, "games": a.speed_games, "seed": a.seed + r}
                s = run_side(f"speed_{label}", getattr(a, f"{label}_src"), getattr(a, f"{label}_py"), task, python, tmp)
                got[label] = s
            gps = {k: v["games"] / v["seconds"] for k, v in got.items()}
            mps = {k: v["moves"] / v["seconds"] for k, v in got.items()}
            ratios.append(gps["cand"] / gps["base"])
            same = sum(x == y for x, y in zip(got["base"]["per_game"], got["cand"]["per_game"], strict=True))
            rep.line("INFO", f"speed {n}p round {r + 1}",
                     f"base {gps['base']:.2f} games/s ({mps['base']:.0f} moves/s, {got['base']['moves']} moves, "
                     f"{got['base']['capped']} capped), cand {gps['cand']:.2f} games/s ({mps['cand']:.0f} moves/s, "
                     f"{got['cand']['moves']} moves, {got['cand']['capped']} capped), ratio {ratios[-1]:.3f}; "
                     f"{same}/{a.speed_games} games the same length both sides")  # fmt: skip
        med = statistics.median(ratios)
        rep.check(med >= a.min_speed_ratio, f"speed {n}p",
                  f"median cand/base games/s {med:.3f} over {len(ratios)} rounds (min {a.min_speed_ratio})")  # fmt: skip


def main():
    if len(sys.argv) == 4 and sys.argv[1] == "--side":
        task = json.loads(Path(sys.argv[2]).read_text())
        out = side_main(task)
        with open(sys.argv[3], "wb") as f:
            pickle.dump(out, f)
        return 0
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--base-src", required=True)
    ap.add_argument("--base-py", required=True)
    ap.add_argument("--cand-src", required=True)
    ap.add_argument("--cand-py", required=True)
    ap.add_argument("--ckpts", nargs="+", required=True)
    ap.add_argument("--decks", required=True, help="the 68-deck pool, e.g. handoff/cmd/playable_decks.txt")
    ap.add_argument("--positions", type=int, default=300, help="positions per seat count")
    ap.add_argument("--speed-rounds", type=int, default=3)
    ap.add_argument("--speed-games", type=int, default=40, help="rules games per side per seat count per round")
    ap.add_argument("--min-speed-ratio", type=float, default=0.85)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--python", default=sys.executable, help="interpreter for the two sides (needs torch)")
    ap.add_argument(
        "--attribute",
        action="store_true",
        help="also attribute 3+ seat differences: moved tag rows, and each differing game's first difference",
    )
    ap.add_argument("--attr-out", help="--attribute: write the traced states here (JSON)")
    ap.add_argument("--no-speed", action="store_true", help="skip the speed rounds")
    a = ap.parse_args()
    a.decks = str(Path(a.decks).expanduser().resolve())
    a.ckpts = [str(Path(p).expanduser().resolve()) for p in a.ckpts]
    rep = Report()
    t0 = time.time()
    with tempfile.TemporaryDirectory(prefix="p2check_") as tmp:
        task = {
            "mode": "check",
            "decks": a.decks,
            "positions": a.positions,
            "seed": a.seed,
            "ckpts": a.ckpts,
            "attribute": a.attribute,
        }
        b = run_side("base", a.base_src, a.base_py, task, a.python, tmp)
        c = run_side("cand", a.cand_src, a.cand_py, {**task, "eval_from": str(Path(tmp) / "base_out.pkl")},
                     a.python, tmp)  # fmt: skip
        print(f"base: engine {b['engine']}, encoding {b['encoding']}")
        print(f"cand: engine {c['engine']}, encoding {c['encoding']}")
        check_pool(rep, b, c)
        check_positions(rep, b, c)
        check_ckpts(rep, b, c, a.ckpts)
        check_encoder(rep, b, c)
        if a.attribute:
            attribute(rep, a, b, c, a.python, tmp)
        del b, c
        if not a.no_speed:
            check_speed(rep, a, a.python, tmp)
    print(f"{'FAIL: ' + ', '.join(rep.fails) if rep.fails else 'ALL PASS'} ({time.time() - t0:.0f} s)")
    return 1 if rep.fails else 0


if __name__ == "__main__":
    sys.exit(main())
