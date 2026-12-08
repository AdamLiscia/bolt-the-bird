#!/usr/bin/env python3
"""Training-stats exporter for a desktop training run -> Nerd Leagues admin "Bolt Training" page.

Read-only on the farm: it reads ~/bolt-the-bird/logs/farm_<run>.log, results/games_<run>*.jsonl[.gz] and
handoff/cmd/playable_decks.txt, and never touches the trainer. Run as a sidecar (--watch) at low priority.

  export_training_stats.py --dry-run --out /tmp/stats.json     # build once, write the JSON, send nothing
  export_training_stats.py --once                              # build and POST once
  export_training_stats.py --watch                             # after every new iteration line: build + POST

Config: ~/.config/bolt/stats.json  {"url": "...", "run": "cmd_play_1", "send": false}
  There is no default url: with none in the config, nothing is sent (and --once says so).
Token:  ~/.config/bolt/stats_token (mode 600), sent as X-Stats-Token. Never printed or logged.
NL deck ids: ~/.config/bolt/nl_decks.json {"<commander name>": {"deck_id": N, "owner": "..."}} when available
(built from playgroup_all.json / lowgame_all.json); until then deck_id is null and owner comes from the deck file.

Every machine-specific path is an env var or an argument (the argument wins), defaulting to the desktop's:
  --farm-root  FARM_ROOT                ~/bolt-the-bird
  --run        STATS_RUN                (stats.json "run", else cmd_play_1)
  --config     BOLT_STATS_CONFIG        ~/.config/bolt/stats.json
  --token-file BOLT_STATS_TOKEN_FILE    ~/.config/bolt/stats_token
  --nl-decks   BOLT_NL_DECKS            ~/.config/bolt/nl_decks.json
  --epochs     DECK_EPOCHS              ~/farm-ops/deck_epochs.json
  --ladder     BOLT_LADDER              ~/farm-ops/ladder.json ("best" = Bolt's best iteration; optional,
                                        "none" skips it and best_iter comes from the eval lines)
  --log        BOLT_STATS_LOG           ~/farm-ops/export_training_stats.log
  --wipes N    BOLT_STATS_WIPES         0 (off): replay up to N recent 3+ seat games for the board-wipe table

Multiplayer runs (a game record with 3+ seats, or results/ppo_play_<run>.json args.seat_mix naming 3+): the
payload gains only the optional fields of Nerd Leagues' contract (blueprints/bolt_training.py docstring):
seat_mix, tables, learning, pod_cards, wipes; per deck by_seats; per card cast_wins and cast_fair. In 3+ seat
games a win is the last deck standing (a draw or timeout is no one's), a matchup pair counts only when one of
the two won (so Bolt Elo has the winner beat every other seat), and lift counts wins only. A 2-player run's payload is byte for byte what it was.
"""

import argparse
import collections
import contextlib
import datetime as dt
import glob
import gzip
import hashlib
import json
import os
import re
import subprocess
import sys
import time
import urllib.request

HOME = os.path.expanduser("~")
REPO = os.environ.get("FARM_ROOT") or os.path.join(HOME, "bolt-the-bird")  # pilot: the run's tree
CFG = os.environ.get("BOLT_STATS_CONFIG") or os.path.join(HOME, ".config/bolt/stats.json")
TOKEN = os.environ.get("BOLT_STATS_TOKEN_FILE") or os.path.join(HOME, ".config/bolt/stats_token")
NLMAP = os.environ.get("BOLT_NL_DECKS") or os.path.join(HOME, ".config/bolt/nl_decks.json")
LOG = os.environ.get("BOLT_STATS_LOG") or os.path.join(HOME, "farm-ops/export_training_stats.log")
LADDER = os.environ.get("BOLT_LADDER") or os.path.join(HOME, "farm-ops/ladder.json")
WIPES = os.environ.get("BOLT_STATS_WIPES") or "0"  # games to replay for the wipe table (0 = off)
PLAY_SET = os.environ.get("BOLT_PLAY_SET") or "CMD"  # the card set the farm's Commander games use
RUN = os.environ.get("STATS_RUN")  # pilot: post this run instead of the config's (--run sets it too)
MAX_BYTES = 2_000_000


def _json(path):
    with open(path) as f:
        return json.load(f)


def _text(path):
    with open(path) as f:
        return f.read()


def log(msg):
    with open(LOG, "a") as f:
        f.write(f"{time.strftime('%F %T')} {msg}\n")


def cfg():
    c = {"url": None, "run": "cmd_play_1", "send": False}  # no default url: never post to a stale tunnel
    if os.path.exists(CFG):
        c.update(_json(CFG))
    if RUN:
        c["run"] = RUN
    return c


def oracle():
    return _json(os.path.join(REPO, "assets/CMD_oracle.json"))


def colors_of(cards):
    s = set()
    for c in cards:
        s |= set(c.get("colors") or [])
        s |= set(re.findall(r"\{([WUBRG])(?:/[WUBRGP])?\}", (c.get("mana_cost") or "") + (c.get("oracle_text") or "")))
    return "".join(x for x in "WUBRG" if x in s) or "C"


EPOCHS = os.environ.get("DECK_EPOCHS") or os.path.join(
    HOME, "farm-ops/deck_epochs.json"
)  # [{"from_iter": N, "rev": farm commit}], appended by restart_sd.sh


def parse_decks(text, orc):
    """The deck file's deck lines in order (a game's deck.key is the 0-based index among them)."""
    out = []
    for line in text.splitlines():
        if "|" not in line:
            continue
        body, _, comment = line.partition("#")
        cmds = [orc[int(x)] for x in body.split("|")[0].split(",")]
        comment = comment.strip()
        out.append(
            {
                "cmd": " + ".join(c["name"] for c in cmds),
                "comment": comment,
                "owner": comment.split(":")[0].strip() if ":" in comment else "",
                "label": comment.split(":", 1)[1].strip() if ":" in comment else comment,
                "colors": colors_of(cmds),
                "names": [c["name"] for c in cmds],
                "ids": frozenset(int(x) for x in re.findall(r"\d+", body)),
            }
        )
    return out


def deck_file(orc):
    """identity -> deck meta for the current deck file. The identity is the commander name, or, for a commander
    with more than one deck in the file, "<commander> [<label from '# Owner: Label'>]"."""
    entries = parse_decks(_text(os.path.join(REPO, "handoff/cmd/playable_decks.txt")), orc)
    n = collections.Counter(e["cmd"] for e in entries)
    out = {}
    for e in entries:
        e["ident"] = e["cmd"] if n[e["cmd"]] == 1 else f"{e['cmd']} [{e['label']}]"
        out[e["ident"]] = e
    return out


def deck_resolver(decks, orc):
    """A function (game deck dict, iteration) -> deck identity. Commanders with one deck resolve by name (as
    always); a duplicated commander resolves through deck.key in the deck file live at that iteration (from
    deck_epochs.json), matched to the current file's deck with the most cards in common."""
    base = {}  # commander -> {"names"} for name matching, one entry per commander
    for e in decks.values():
        base.setdefault(e["cmd"], {"names": e["names"]})
    dup = {c for c in base if sum(e["cmd"] == c for e in decks.values()) > 1}
    try:
        epochs = sorted(_json(EPOCHS), key=lambda x: x["from_iter"])
    except (OSError, ValueError):
        epochs = []
    cache = {}

    def entries_at(it):
        rev = None
        for ep in epochs:
            if it is not None and ep["from_iter"] <= it:
                rev = ep["rev"]
        if rev is None and epochs and it is None:
            rev = epochs[-1]["rev"]
        if rev is None:
            return None
        if rev not in cache:
            txt = subprocess.run(
                ["git", "-C", REPO, "show", f"{rev}:handoff/cmd/playable_decks.txt"],
                capture_output=True,
                text=True,
                timeout=20,
            ).stdout
            cache[rev] = parse_decks(txt, orc) if txt else None
        return cache[rev]

    def resolve(d, it):
        cmd = full_name(d["commander"], base)
        if cmd not in dup:
            return cmd
        cands = [e for e in decks.values() if e["cmd"] == cmd]
        lab = d.get("label")  # games logged from tarkir-decks12 on carry the deck file's label: prefer it
        if lab:
            hit = [e for e in cands if lab in (e["comment"], e["label"])]
            if len(hit) == 1:
                return hit[0]["ident"]
        ents, k = entries_at(it), d.get("key")
        then = ents[k] if ents and isinstance(k, int) and 0 <= k < len(ents) and ents[k]["cmd"] == cmd else None
        if then is None and ents:  # older games (keys from an earlier deck file): the commander's only line then
            same = [e for e in ents if e["cmd"] == cmd]
            then = same[0] if len(same) == 1 else None
        if then is None:
            return f"{cmd} [unresolved]"

        def jac(a, b):
            return len(a & b) / max(1, len(a | b))

        return max(cands, key=lambda e: jac(then["ids"], e["ids"]))["ident"]

    return resolve


def iter_lines(run):
    its, evs = [], []
    with open(os.path.join(REPO, f"logs/farm_{run}.log")) as f:
        for line in f:
            if line.startswith('{"iter"'):
                with contextlib.suppress(ValueError):
                    its.append(json.loads(line))
            elif line.startswith('{"eval"'):
                with contextlib.suppress(ValueError):
                    evs.append(json.loads(line))
    return its, evs


def iter_times(its, now):
    """iteration -> local datetime, walking back from now (iter lines carry HH:MM:SS only); a time-of-day that
    goes up while walking back means the previous day."""
    out, day = {}, now.date()
    prev = None
    for r in reversed(its):
        t = r.get("time")
        if not t:
            continue
        tt = dt.datetime.strptime(t, "%H:%M:%S").time()
        if prev is not None and tt > prev:
            day -= dt.timedelta(days=1)
        out.setdefault(r["iter"], dt.datetime.combine(day, tt))
        prev = tt
    return out


def games(run):
    files = sorted(glob.glob(os.path.join(REPO, f"results/games_{run}.*.jsonl.gz"))) + [
        os.path.join(REPO, f"results/games_{run}.jsonl")
    ]
    for f in files:
        if not os.path.exists(f):
            continue
        op = gzip.open if f.endswith(".gz") else open
        with op(f, "rt") as fh:
            for line in fh:
                try:
                    yield json.loads(line)
                except ValueError:
                    continue


def full_name(cmd_str, decks):
    """The game log's commander string -> the deck file key (handles 'A // B' faces and partners)."""
    if cmd_str in decks:
        return cmd_str
    for k, v in decks.items():
        if any(cmd_str.startswith(n) or n.startswith(cmd_str.split(" // ")[0]) for n in v["names"]):
            return k
    return cmd_str


def engine_hash():
    try:
        return subprocess.run(
            ["git", "-C", REPO, "merge-base", "HEAD", "origin/tarkir"], capture_output=True, text=True, timeout=10
        ).stdout.strip()[:7]
    except Exception:
        return ""


def status_and_workers(its, now_ts, run="cmd_play_1"):
    status, workers = "stopped", None
    p = subprocess.run(
        ["pgrep", "-f", f"train_ppo_play.py --name {run}"], capture_output=True, text=True
    ).stdout.split()
    if p:
        st = _text(f"/proc/{p[-1]}/stat").split()[2]
        status = "paused" if st == "T" else "running"
    f = subprocess.run(["pgrep", "-af", "scripts/farm.py"], capture_output=True, text=True).stdout
    m = re.search(r"--job-threads (\d+)", f)
    workers = int(m.group(1)) if m else None
    return status, workers


# ---- multiplayer (3+ seat) extras -------------------------------------------------------------------------


def seat_mix_of(run):
    """{"2": 0.4, ...} from results/ppo_play_<run>.json args.seat_mix ("2:0.4,3:0.2,4:0.4"), else None."""
    with contextlib.suppress(OSError, ValueError, KeyError, TypeError, AttributeError):
        txt = ppo_json(run)["args"]["seat_mix"]
        mix = {}
        for part in str(txt).split(","):
            k, _, w = part.partition(":")
            if k.strip():
                mix[str(int(k))] = float(w)
        return mix or None
    return None


_ppo = {}  # run -> (mtime, parsed): the trainer rewrites the file every iteration


def ppo_json(run):
    path = os.path.join(REPO, f"results/ppo_play_{run}.json")
    m = os.path.getmtime(path)
    hit = _ppo.get(run)
    if not hit or hit[0] != m:
        _ppo[run] = hit = (m, _json(path))
    return hit[1]


def learning_of(run, cap=2000):
    """[{"iter", "choose_opponent", "declare_attackers"?}] per iteration from history[i].by_kind[kind].entropy_norm
    (1.0 = random): ChooseOpponent, and DeclareAttackers when the row has it (under multi_combat the attack target
    is part of each attack, so ChooseOpponent all but disappears). Thinned evenly to at most `cap` rows (the last
    kept); None without the file or any such row."""

    def norm(h, kind):
        v = ((h.get("by_kind") or {}).get(kind) or {}).get("entropy_norm")
        return None if v is None else round(min(1.0, max(0.0, float(v))), 4)

    with contextlib.suppress(OSError, ValueError, KeyError, TypeError, AttributeError):
        rows = []
        for h in ppo_json(run).get("history") or []:
            co, da = norm(h, "ChooseOpponent"), norm(h, "DeclareAttackers")
            if (co is not None or da is not None) and h.get("iter") is not None:
                rows.append(
                    {
                        "iter": int(h["iter"]),
                        "choose_opponent": co,
                        **({"declare_attackers": da} if da is not None else {}),
                    }
                )
        if len(rows) > cap:
            step = len(rows) / cap
            rows = [rows[int(i * step)] for i in range(cap - 1)] + rows[-1:]
        return rows or None
    return None


def winner_of(r, n):
    """The winning seat of a record, or None (a draw, a timeout or an error)."""
    res = r.get("result")
    if isinstance(res, str) and res[:1] == "p" and res[1:].isdigit() and int(res[1:]) < n:
        return None if r.get("error") else int(res[1:])
    return None


ACTIVATE_KINDS = {"Activate", "ActivateWith", "ActivateX", "Loyalty"}
_wipe_cache = {}  # (iter, seed, first) -> [wipe dicts] (a game is replayed once per process)


def decode_actions(text):
    """bolt.play_runner.decode_actions: one base-36 digit per action, "(" + base 36 + ")" past 35."""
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


def replay_wipes(be, rec, deck_list, wipes, cast_kinds):
    """The board wipes in one recorded 3+ seat game, by replaying its actions from its seed (the attribution of
    scripts/mp_card_stats.py on origin/mp-svc: removed = permanents on the battlefield at the cast or activation that
    are gone the next time the stack is empty, the source itself never counted). None if it can't be replayed."""
    ds = [deck_list[d["key"]] for d in rec["decks"]]
    g = be.Game.commander_seats([d[1] for d in ds], [d[0] for d in ds], rec["seed"], first=rec["first"], set=PLAY_SET)
    open_, done = [], []

    def board(obs):
        return {e["id"]: e["controller"] for e in obs["battlefield"]}

    def close(obs):
        now = board(obs)
        for w in open_:
            src = w["source"]
            gone = collections.Counter(c for i, c in w["before"].items() if i not in now and i != src)
            seat = w["seat"]
            done.append({"card": w["card"], "seat": seat, "opp_removed": sum(v for p, v in gone.items() if p != seat),
                         "own_removed": gone.get(seat, 0), "opp_hit": sum(1 for p, v in gone.items() if p != seat and v)})  # fmt: skip
        open_.clear()

    for i in decode_actions(rec.get("actions") or ""):
        who = g.to_act()
        obs = g.observation(who)
        legal = obs["legal_actions"]
        if i >= len(legal):
            return None  # a different engine or deck file: the replay went its own way
        kind = legal[i][0]
        card = next((c for c in obs["legal_cards"][i] if c >= 0), None)
        if card is not None and card in wipes and (kind in cast_kinds or kind in ACTIVATE_KINDS):
            src = legal[i][1] if kind in ACTIVATE_KINDS else None
            open_.append({"seat": who, "card": card, "source": src, "before": board(obs)})
        g.step(i)
        if open_:
            o = g.observation(who)
            if not o["stack"]:
                close(o)
    if open_:
        close(dict(g.observation(0), stack=[]))
    return done


def wipes_of(records, deck_ident, sample, engine=None):
    """{"sampled_games", "cards": [{name, deck_id-less ident, casts, opp_removed, own_removed, opp_hit}]} from
    replaying up to `sample` of the most recent 3+ seat records on the current deck file, or None when off or the
    engine isn't importable. `deck_ident(rec, seat)` -> the deck identity; card names come from the engine."""
    if sample <= 0:
        return None
    try:
        if engine is None:
            if os.path.join(REPO, "src") not in sys.path:
                sys.path.insert(0, os.path.join(REPO, "src"))
            import bolt_engine as engine  # lazy: off by default, and only the farm has the wheel
        from bolt.cmd_decks import read
        from bolt.effect_tags import TAGS
        from bolt.effect_tags import rows as tag_rows
    except Exception as e:  # no engine here, or an older checkout: the table just waits
        log(f"wipe replay skipped: {type(e).__name__}: {str(e)[:120]}")
        return None
    deck_path = os.path.join(REPO, "handoff/cmd/playable_decks.txt")
    with open(deck_path, "rb") as f:
        sha = hashlib.sha256(f.read()).hexdigest()[:16]
    deck_list = read(deck_path)
    names = engine.card_names(PLAY_SET)
    w = TAGS.index("wipe")
    wipes = {c for c, r in enumerate(tag_rows(PLAY_SET, names)) if r[w]}
    cast_kinds = {
        "Cast",
        "CastKicked",
        "CastWith",
        "CastFlashback",
        "CastModal",
        "CastAlternative",
        "CastX",
        "CastFromGraveyard",
        "CastFromGraveyardAs",
        "CastHarmonize",
        "CastOmen",
    }  # fmt: skip (play_runner)
    pool = [r for r in records if r.get("deck_file_sha") == sha and r.get("actions") and not r.get("error")]
    pool = pool[-sample:]
    agg, games = {}, 0
    for r in pool:
        key = (r.get("iter"), r.get("seed"), r.get("first"))
        if key not in _wipe_cache:
            try:
                _wipe_cache[key] = replay_wipes(engine, r, deck_list, wipes, cast_kinds)
            except BaseException as e:  # a Rust panic too: skip that game
                if isinstance(e, (KeyboardInterrupt, SystemExit)):
                    raise
                _wipe_cache[key] = None
        got = _wipe_cache[key]
        if got is None:
            continue
        games += 1
        for x in got:
            k = (deck_ident(r, x["seat"]), x["card"])
            a = agg.setdefault(k, {"casts": 0, "opp_removed": 0, "own_removed": 0, "opp_hit": 0})
            a["casts"] += 1
            for f_ in ("opp_removed", "own_removed", "opp_hit"):
                a[f_] += x[f_]
    rows = [{"ident": k[0], "name": names[k[1]] if 0 <= k[1] < len(names) else str(k[1]), **v} for k, v in agg.items()]
    rows.sort(key=lambda x: (-x["casts"], x["name"]))
    return {"sampled_games": games, "cards": rows[:200]}


def build(run):
    now = dt.datetime.now()
    orc = oracle()
    decks = deck_file(orc)
    resolve = deck_resolver(decks, orc)
    nl = _json(NLMAP) if os.path.exists(NLMAP) else {}
    its, evs = iter_lines(run)
    times = iter_times(its, now)
    cut24 = now - dt.timedelta(hours=24)
    status, workers = status_and_workers(its, now, run)
    last = its[-1] if its else {}
    recent = [r for r in its[-5:] if r.get("play_s") is not None]
    iter_s = round(sum(r["play_s"] + r.get("update_s", 0) for r in recent) / len(recent)) if recent else None
    best = max((e.get("best_iter") or 0 for e in evs), default=None)
    # "Bolt's best" = the checkpoint ladder's winner (Adam 2026-12-06), not the trainer's eval-based best_iter.
    # Optional: a run with no ladder (BOLT_LADDER=none, or no file) keeps the eval lines' best_iter.
    if LADDER and LADDER.lower() != "none":
        with contextlib.suppress(OSError, ValueError, KeyError, TypeError):
            best = int(_json(LADDER)["best"])
    tot = collections.Counter()
    D = collections.defaultdict(
        lambda: {
            "games": 0,
            "wins": 0,
            "games_24h": 0,
            "wins_24h": 0,
            "turns": 0,
            "errors": 0,
            "caps": 0,
            "opp": collections.defaultdict(lambda: [0, 0]),
            "wpts": 0.0,  # win points (draw = 0.5), for lift
            "cards": collections.defaultdict(lambda: [0, 0, 0, 0.0]),
            "seats": {},  # table size -> {"games", "wins", "places": [n counts]} (multiplayer runs only)
            "pod": collections.defaultdict(lambda: [0, 0.0]),  # card id -> [wins when cast, sum of 1/N when cast]
        }
    )  # card id -> [drawn, cast, dead, win pts when cast]
    tables = {}  # table size -> counts (multiplayer runs only)
    pod = collections.defaultdict(lambda: [0, 0, 0.0])  # card name -> [games cast, wins, sum 1/N], 3+ seats
    multi = []  # the 3+ seat records (for the wipe replay)
    # The runner writes an iteration's game rows (in batches) before its {"iter"} log line: count only logged
    # iterations, so totals match the iteration shown. No log lines yet: count everything.
    done = max((x["iter"] for x in its if isinstance(x.get("iter"), int)), default=None)
    for r in games(run):
        if r.get("phase") not in ("opp", "self"):
            continue
        if done is not None and isinstance(r.get("iter"), int) and r["iter"] > done:
            continue
        er = r.get("end_reason")
        tot["games"] += 1
        tot["errors"] += er == "error" or bool(r.get("error"))
        tot["timeouts"] += er in ("timeout", "move_cap") or bool(r.get("timeout"))
        tot["turn_caps"] += er == "turn_cap"
        tot["loops"] += er in ("loop", "loop_cap")
        tot["board_cap"] += er == "board_too_large"
        when = times.get(r.get("iter"))
        sides = r.get("decks") or (r["deck_a"], r["deck_b"])  # a 3+ seat record lists every seat's deck
        n = len(sides)
        win_seat = winner_of(r, n)
        t = tables.setdefault(n, collections.Counter())
        t["games"] += 1
        if r.get("turn") is not None:
            t["turns"] += r["turn"]
            t["turned"] += 1
        timed = bool(r.get("timeout")) or er in ("timeout", "move_cap", "turn_cap")
        t["timeouts"] += timed
        t["errors"] += er == "error" or bool(r.get("error"))
        t["draws"] += r.get("result") == "draw" and not timed and not r.get("error")
        t["board_cap"] += bool(r.get("board_too_large")) or er == "board_too_large"
        t["loop_capped"] += bool(r.get("loop_capped")) or er in ("loop", "loop_cap")
        if win_seat is not None:
            t[("pos", (win_seat - (r.get("first") or 0)) % n)] += 1
        if n > 2:
            multi.append(r)
        idents = [resolve(x, r.get("iter")) for x in sides] if n > 2 else None
        for i, d in enumerate(sides):
            if r["seats"][i] != "net":
                continue
            k = resolve(d, r.get("iter"))
            s = D[k]
            win = r.get("result") == f"p{i}" if n == 2 else win_seat == i
            st = s["seats"].setdefault(n, {"games": 0, "wins": 0, "places": [0] * n})
            st["games"] += 1
            st["wins"] += win
            pl = (r.get("placements") or [None] * n)[i] if n > 2 else None
            if isinstance(pl, int) and 1 <= pl <= n:
                st["places"][pl - 1] += 1
            s["games"] += 1
            s["wins"] += win
            s["turns"] += r.get("turn", 0)
            s["errors"] += er == "error"
            s["caps"] += er in ("turn_cap", "move_cap", "loop_cap", "board_too_large")
            if when and when >= cut24:
                s["games_24h"] += 1
                s["wins_24h"] += win
            if n == 2:
                o = resolve(sides[1 - i], r.get("iter"))
                s["opp"][o][0] += 1
                s["opp"][o][1] += win
            else:  # a pair counts only when one of the two won: the winner beats every other seat
                for j, o in enumerate(idents):
                    if j != i and win_seat in (i, j):
                        s["opp"][o][0] += 1
                        s["opp"][o][1] += win
            # per-card (same definitions as game_report --cards: cast = cast or played; dead = drawn, never cast;
            # lift = win rate when cast - when not cast, a draw counting 0.5). cards_drawn exists from next10 on.
            if n == 2:
                pts = 1.0 if win else (0.5 if r.get("result") not in ("p0", "p1") else 0.0)
            else:  # win-only past two seats
                pts = 1.0 if win else 0.0
            s["wpts"] += pts
            cast = {c for _t, c in ((r.get("cards_played") or [[]] * n)[i])}
            drawn_l = r.get("cards_drawn")
            drawn = {c for _t, c in drawn_l[i]} if drawn_l else set()
            # Only the deck's own cards (its line in the deck file, commanders included): the game record's per-seat
            # lists can name an opponent's card (~0.1%: draw events attributed to the wrong owner, stolen or copied
            # spells) and tokens (e.g. Treasure, id 3808), which aren't deck cards.
            own = decks[k]["ids"] if k in decks else None
            if own:
                cast &= own
                drawn &= own
            for c in cast | drawn:
                e = s["cards"][c]
                if c in drawn:
                    e[0] += 1
                if c in cast:
                    e[1] += 1
                    e[3] += pts
                if c in drawn and c not in cast:
                    e[2] += 1
            for c in cast:
                p_ = s["pod"][c]
                p_[0] += win
                p_[1] += 1 / n
                if n > 2:
                    q = pod[orc[c]["name"] if 0 <= c < len(orc) else str(c)]
                    q[0] += 1
                    q[1] += win
                    q[2] += 1 / n

    seat_mix = seat_mix_of(run) if multi or run.startswith("cmd_mp_") else None
    mp = bool(multi) or any(int(k) > 2 for k in seat_mix or {})

    # nl_decks.json: {commander: deck_id} (flat) or {commander: {"deck_id", "owner"}}. Match the exact name, else
    # by faces/partners (a DFC's front face, or each of "A + B"); log anything unmatched for the orchestrator.
    def nl_entry(k):
        # a duplicated commander maps only by its deck-file comment ("Adam: Kenrith cEDH") or its identity
        comment = decks.get(k, {}).get("comment")
        v = nl.get(comment) if comment else None
        if v is None:
            v = nl.get(k)
        if v is None and k.endswith("]"):
            return {}
        if v is None:

            def front(s):
                return " + ".join(p.split(" // ")[0] for p in s.split(" + "))

            for name, x in nl.items():
                if front(name) == front(k):
                    v = x
                    break
        if isinstance(v, int):
            return {"deck_id": v}
        return v or {}

    unmatched = sorted(k for k in D if not nl_entry(k).get("deck_id")) if nl else []
    if unmatched:
        log(f"no NL deck_id for: {unmatched}")

    def did(k):
        return nl_entry(k).get("deck_id")

    def cards_of(s):
        rows = []
        G, W = s["games"], s["wpts"]
        for c, (drawn, cast, dead, wcast) in s["cards"].items():
            nc = G - cast
            lift = round(wcast / cast - (W - wcast) / nc, 3) if cast and nc else None
            rows.append(
                {
                    "name": orc[c]["name"] if 0 <= c < len(orc) else str(c),
                    "drawn": drawn,
                    "cast": cast,
                    "dead": dead,
                    "lift": lift,
                }
            )
            if mp:
                rows[-1]["cast_wins"] = s["pod"][c][0]
                rows[-1]["cast_fair"] = round(s["pod"][c][1], 3)
        rows.sort(key=lambda x: (-x["drawn"], -x["cast"], x["name"]))
        return rows[:120]

    out_decks = []
    excl = set(int(x) for x in cfg().get("exclude_deck_ids", []))

    def keep(k):
        return k in decks and did(k) not in excl

    for k, s in sorted(D.items(), key=lambda kv: -kv[1]["games"]):
        if not keep(k):  # only current decks, minus exclude_deck_ids (re-read from stats.json each build)
            continue
        s["opp"] = {o: v for o, v in s["opp"].items() if keep(o)}
        meta = decks.get(k, {})
        out_decks.append(
            {
                "deck_id": did(k),
                "owner": nl_entry(k).get("owner") or meta.get("owner", ""),
                "commander": k,
                "colors": meta.get("colors", ""),
                "games": s["games"],
                "wins": s["wins"],
                "games_24h": s["games_24h"],
                "wins_24h": s["wins_24h"],
                "avg_turns": round(s["turns"] / s["games"], 1) if s["games"] else 0,
                "errors": s["errors"],
                "caps": s["caps"],
                "opponents": [
                    {"deck_id": did(o), "commander": o, "games": g, "wins": w}
                    for o, (g, w) in sorted(s["opp"].items(), key=lambda x: -x[1][0])
                ],
                "cards": cards_of(s),
            }
        )
        if mp:
            out_decks[-1]["by_seats"] = {
                str(m): {"games": v["games"], "wins": v["wins"], **({"places": v["places"]} if m > 2 else {})}
                for m, v in sorted(s["seats"].items())
            }
    body = {
        "run": run,
        "iteration": last.get("iter"),
        "at": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),  # noqa: UP017 (system python may be 3.10)
        "engine": engine_hash(),
        "status": status,
        "workers": workers,
        "iter_s": iter_s,
        "best_iter": best,
        "evals": [{"iter": e["eval"], "vs_rules": e.get("rules"), "vs_smart": e.get("smart")} for e in evs],
        "totals": dict(tot),
        "decks": out_decks,
    }
    if mp:  # the optional multiplayer fields; a 2-player run's body above is unchanged
        if seat_mix:
            body["seat_mix"] = seat_mix
        body["tables"] = {
            str(m): {
                "games": t["games"],
                "avg_turns": round(t["turns"] / t["turned"], 1) if t["turned"] else None,
                "draws": t["draws"],
                "timeouts": t["timeouts"],
                "board_cap": t["board_cap"],
                "loop_capped": t["loop_capped"],
                "errors": t["errors"],
                "seat_wins": [t[("pos", k)] for k in range(m)],
            }
            for m, t in sorted(tables.items())
        }
        learning = learning_of(run)
        if learning:
            body["learning"] = learning
        pc = [{"name": k, "games": g, "wins": w, "fair": round(f, 3)} for k, (g, w, f) in pod.items()]
        pc.sort(key=lambda x: (-x["games"], x["name"]))
        body["pod_cards"] = pc[:400]
        try:
            sample = int(WIPES)
        except ValueError:
            sample = 0
        wp = wipes_of(multi, lambda rec, seat: resolve(rec["decks"][seat], rec.get("iter")), sample)
        if wp is not None:
            body["wipes"] = {
                "sampled_games": wp["sampled_games"],
                "cards": [
                    {
                        "name": x["name"],
                        "casts": x["casts"],
                        "opp_removed": x["opp_removed"],
                        "own_removed": x["own_removed"],
                        "opp_hit": x["opp_hit"],
                        **({"deck_id": did(x["ident"])} if did(x["ident"]) else {}),
                    }  # fmt: skip
                    for x in wp["cards"]
                ],
            }
    return body


def post(url, body):
    """POST with retries; None when it never got through. Refuses (None, logged) without a url."""
    if not url:
        log("no url in the stats config: nothing sent")
        return None
    data = json.dumps(body, separators=(",", ":")).encode()
    if len(data) > MAX_BYTES:
        raise ValueError(f"body {len(data)} bytes > {MAX_BYTES}")
    tok = _text(TOKEN).strip()
    req = urllib.request.Request(
        url,
        data=data,
        method="POST",
        headers={"Content-Type": "application/json", "X-Stats-Token": tok, "User-Agent": "bolt-farm-stats/1"},
    )
    for i, wait in enumerate((0, 5, 20, 60)):
        time.sleep(wait)
        try:
            with urllib.request.urlopen(req, timeout=20) as r:
                return r.status
        except Exception as e:
            log(f"POST attempt {i + 1} failed: {type(e).__name__}: {str(e)[:120]}")
    return None


PATH_ARGS = {  # --flag: the module global it overrides (each also has an env var, see the docstring)
    "farm_root": "REPO",
    "run": "RUN",
    "config": "CFG",
    "token_file": "TOKEN",
    "nl_decks": "NLMAP",
    "epochs": "EPOCHS",
    "ladder": "LADDER",
    "log": "LOG",
    "wipes": "WIPES",
}


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--dry-run", action="store_true", help="build once and send nothing (without --out: print the JSON)"
    )
    ap.add_argument("--out")
    ap.add_argument("--once", action="store_true")
    ap.add_argument("--watch", action="store_true")
    for k in PATH_ARGS:
        ap.add_argument("--" + k.replace("_", "-"))
    a = ap.parse_args(argv)
    for k, g in PATH_ARGS.items():
        if getattr(a, k) is not None:
            globals()[g] = os.path.expanduser(getattr(a, k))
    c = cfg()
    with contextlib.suppress(OSError):
        os.nice(19)
    if a.dry_run or a.once:
        body = build(c["run"])
        data = json.dumps(body, separators=(",", ":"))
        summary = f"iteration {body['iteration']} decks {len(body['decks'])} bytes {len(data)}"
        if a.out:
            with open(a.out, "w") as f:
                f.write(data)
            print(summary)
        elif a.dry_run:
            print(data)
            print(summary, file=sys.stderr)
        else:
            print(summary)
        if a.once and not a.dry_run:
            if not c.get("url"):
                print("POST skipped: no url in", CFG)
            else:
                print("POST status", post(c["url"], body) if c.get("send") else "skipped (send=false in config)")
        return
    if a.watch:
        path = os.path.join(REPO, f"logs/farm_{c['run']}.log")
        seen = None
        while True:
            try:
                with open(path) as f:
                    n = sum(1 for line in f if line.startswith('{"iter"'))
                if n != seen:
                    seen = n
                    c = cfg()
                    if c.get("send"):
                        body = build(c["run"])
                        st = post(c["url"], body)
                        log(f"iteration {body['iteration']}: POST {st}")
            except Exception as e:
                log(f"export failed (training unaffected): {type(e).__name__}: {str(e)[:200]}")
            time.sleep(30)


if __name__ == "__main__":
    main()
