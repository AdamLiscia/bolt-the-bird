"""Per-deck results from a trainer's game log (results/games_<run>.jsonl, train_ppo_play.GameLog).

    PYTHONPATH=src python scripts/game_report.py results/games_cmd_play_1*.jsonl* [--phase self] [--min-casts 5]

For each deck (by its line in the deck file): games, win rate, average turn of its wins, and how its games ended;
then its 5 best and 5 worst cards by lift: the deck's win rate in games where it cast or played the card minus in
games where it didn't (at least --min-casts games each way), names from be.card_names(--set).

    PYTHONPATH=src python scripts/game_report.py results/games_cmd_play_1*.jsonl* --cards [--deck Chulane] [--json]

--cards: a table per deck, one row per card it drew or cast (from the seat playing that deck): games drawn, games
cast or played, drawn-but-not-cast %, stuck % (still in hand at the end), average turn first cast, and the deck's
win rate when cast vs not and when drawn vs not, each with its n. Sorted by drawn-but-not-cast % (--sort). Draw
columns count only games logged with cards_drawn (2026-11-30 on); older lines feed the cast columns only.
"""

import argparse
import collections
import json
from pathlib import Path


def load(paths, phases=None) -> list[dict]:
    """Game-log lines from one or more files (games_<run>.jsonl, or its daily .jsonl.gz archives)."""
    import gzip

    rows = []
    for path in [paths] if isinstance(paths, (str, Path)) else paths:
        path = Path(path)
        opener = gzip.open if path.suffix == ".gz" else open
        with opener(path, "rt") as f:
            rows += [json.loads(x) for x in f if x.strip()]
    return [r for r in rows if not phases or r["phase"] in phases]


def report(rows: list[dict], names: list[str], min_casts: int = 5) -> dict:
    """{deck key: {"name", "games", "win_rate", "avg_win_turn", "ends", "best", "worst"}}; best and worst are
    [(card name, games cast, win rate when cast, lift)], ranked by lift: win rate when cast minus when not."""
    decks: dict = {}
    for r in rows:
        winner = {"p0": 0, "p1": 1}.get(r["result"])
        for seat, side in ((0, "deck_a"), (1, "deck_b")):
            d = decks.setdefault(r[side]["key"], {"name": r[side].get("label") or r[side].get("commander"), "games": 0, "wins": 0.0,
                                                  "win_turns": [], "ends": collections.Counter(),
                                                  "cards": collections.defaultdict(lambda: [0, 0.0])})  # fmt: skip
            d["games"] += 1
            won = 1.0 if winner == seat else 0.5 if winner is None else 0.0
            d["wins"] += won
            if winner == seat:
                d["win_turns"].append(r["turn"])
            d["ends"][r.get("end_reason", "?")] += 1
            for c in {c for _t, c in (r.get("cards_played") or [[], []])[seat]}:
                d["cards"][c][0] += 1
                d["cards"][c][1] += won
    out = {}
    for k, d in sorted(decks.items()):
        # Baseline-corrected: the deck's win rate in games where it played the card minus in games where it didn't
        # ("lift"), so cards it plays nearly every game (lands) sit near 0 instead of at its own win rate.
        # Needs min_casts games on each side.
        rated = []
        for c, (n, w) in d["cards"].items():
            rest_n, rest_w = d["games"] - n, d["wins"] - w
            if n >= min_casts and rest_n >= min_casts:
                rated.append((names[c] if 0 <= c < len(names) else str(c), n, w / n, w / n - rest_w / rest_n))
        rated.sort(key=lambda x: (-x[3], -x[1], x[0]))
        out[k] = {"name": d["name"], "games": d["games"], "win_rate": d["wins"] / d["games"],
                  "avg_win_turn": sum(d["win_turns"]) / len(d["win_turns"]) if d["win_turns"] else None,
                  "ends": dict(d["ends"].most_common()), "best": rated[:5],
                  "worst": list(reversed(rated[-5:])) if len(rated) > 5 else []}  # fmt: skip
    return out


def _won(r: dict, seat: int) -> float:
    winner = {"p0": 0, "p1": 1}.get(r["result"])
    return 1.0 if winner == seat else 0.5 if winner is None else 0.0


def _rate(w: float, n: int):
    return w / n if n else None


def card_table(rows: list[dict], names: list[str], deck=None, sort: str = "dead", min_drawn: int = 1) -> dict:
    """{deck key: {"name", "games", "games_with_draws", "cards": [row, ...]}}: per card the deck drew or cast, from
    the seat playing it. A row: card, name, commander, drawn (games), cast (games), drawn_not_cast (share of the
    games it was drawn), stuck (share of those it was still in hand at the end), avg_cast_turn (first cast each
    game), and win rates as [rate, n]: when cast / not cast (all games), when drawn / not drawn (games with a draw
    record). Rates are None at n 0. `deck`: a key, or part of a commander's name (any case). Cards with fewer than
    min_drawn games drawn and none cast are left out; commanders are always in."""
    decks: dict = {}
    for r in rows:
        for seat, side in ((0, "deck_a"), (1, "deck_b")):
            info = r[side]
            if (
                deck is not None
                and str(deck) != str(info["key"])
                and str(deck).lower() not in str(info.get("commander") or "").lower()
                and str(deck).lower() not in str(info.get("label") or "").lower()
            ):
                continue
            d = decks.setdefault(info["key"], {"name": info.get("label") or info.get("commander"), "games": []})
            drawn = r.get("cards_drawn")
            hand = r.get("hand_at_end")
            first: dict = {}
            for t, c in (r.get("cards_played") or [[], []])[seat]:
                first.setdefault(c, t)
            d["games"].append({"won": _won(r, seat), "cast": first,
                               "drawn": {c for _t, c in drawn[seat]} if drawn else None,
                               "hand": set(hand[seat]) if hand else None,
                               "cmd": set((r.get("commander_cards") or [[], []])[seat])})  # fmt: skip
    out = {}
    for k, d in sorted(decks.items(), key=lambda x: str(x[0])):
        games = d["games"]
        with_draws = [g for g in games if g["drawn"] is not None]
        cmd = set().union(*(g["cmd"] for g in games)) if games else set()
        cards = set().union(*(set(g["cast"]) for g in games), *(g["drawn"] for g in with_draws), cmd)
        table = []
        for c in cards:
            cast = [g for g in games if c in g["cast"]]
            not_cast = [g for g in games if c not in g["cast"]]
            # commanders start in the command zone: never drawn, so no drawn / not drawn split
            dr = [g for g in with_draws if c in g["drawn"]]
            not_dr = [] if c in cmd else [g for g in with_draws if c not in g["drawn"]]
            dead = [g for g in dr if c not in g["cast"]]
            stuck_of = [g for g in dr if g["hand"] is not None]
            if c not in cmd and len(dr) < min_drawn and not cast:
                continue
            table.append({"card": c, "name": names[c] if 0 <= c < len(names) else str(c), "commander": c in cmd,
                          "drawn": len(dr), "cast": len(cast),
                          "drawn_not_cast": _rate(len(dead), len(dr)),
                          "stuck": _rate(sum(c in g["hand"] for g in stuck_of), len(stuck_of)),
                          "avg_cast_turn": _rate(sum(g["cast"][c] for g in cast), len(cast)),
                          "win_cast": [_rate(sum(g["won"] for g in cast), len(cast)), len(cast)],
                          "win_not_cast": [_rate(sum(g["won"] for g in not_cast), len(not_cast)), len(not_cast)],
                          "win_drawn": [_rate(sum(g["won"] for g in dr), len(dr)), len(dr)],
                          "win_not_drawn": [_rate(sum(g["won"] for g in not_dr), len(not_dr)), len(not_dr)]})  # fmt: skip

        def key(x, sort=sort):
            lo = -1.0  # None sorts last
            if sort == "drawn":
                return (-x["drawn"], -x["cast"], x["name"])
            if sort == "cast":
                return (-x["cast"], -x["drawn"], x["name"])
            if sort == "lift":
                a, b = x["win_cast"][0], x["win_not_cast"][0]
                return (-(a - b) if a is not None and b is not None else 2.0, x["name"])
            if sort == "name":
                return (x["name"],)
            dnc = x["drawn_not_cast"]
            return (-(dnc if dnc is not None else lo), -x["drawn"], x["name"])

        table.sort(key=key)
        out[k] = {"name": d["name"], "games": len(games), "games_with_draws": len(with_draws), "cards": table}
    return out


def format_cards(tables: dict) -> str:
    """card_table as plain text: one block per deck."""

    def pct(x):
        return "   -" if x is None else f"{100 * x:3.0f}%"

    def wr(x):
        return f"{'  -  ' if x[0] is None else f'{x[0]:.3f}'} ({x[1]})"

    lines = []
    for k, d in tables.items():
        lines.append(f"\n[{k}] {d['name']}: {d['games']} games, {d['games_with_draws']} with a draw record")
        shown = [x["name"][:33] + (" (cmdr)" if x["commander"] else "") for x in d["cards"]]
        w = max([len(n) for n in shown] + [4]) + 2
        lines.append(f"{'card':<{w}} drawn  cast  d-n-c  stuck  turn  {'win cast':<14}{'win not cast':<14}"
                     f"{'win drawn':<14}win not drawn")  # fmt: skip
        for x, name in zip(d["cards"], shown, strict=True):
            turn = "   -" if x["avg_cast_turn"] is None else f"{x['avg_cast_turn']:4.1f}"
            lines.append(f"{name:<{w}} {x['drawn']:5d} {x['cast']:5d}  {pct(x['drawn_not_cast'])}  {pct(x['stuck'])}  "
                         f"{turn}  {wr(x['win_cast']):<14}{wr(x['win_not_cast']):<14}{wr(x['win_drawn']):<14}"
                         f"{wr(x['win_not_drawn']):<14}".rstrip())  # fmt: skip
    return "\n".join(lines)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("games", nargs="+", help="games_<run>.jsonl and/or its daily .jsonl.gz archives")
    ap.add_argument("--phase", nargs="*", help="self, opp, eval_rules, eval_smart (default: all)")
    ap.add_argument("--min-casts", type=int, default=5)
    ap.add_argument("--set", default="CMD")
    ap.add_argument("--cards", action="store_true", help="the per-card table (draws, casts, win rates) per deck")
    ap.add_argument("--deck", help="--cards for one deck: its key, or part of its commander's name")
    ap.add_argument("--sort", default="dead", choices=("dead", "drawn", "cast", "lift", "name"),
                    help="dead: drawn-but-not-cast %% first (default)")  # fmt: skip
    ap.add_argument(
        "--min-drawn", type=int, default=1, help="--cards: leave out cards drawn in fewer games, never cast"
    )
    ap.add_argument("--json", action="store_true", help="--cards as JSON")
    a = ap.parse_args()
    import bolt_engine as be

    names = list(be.card_names(a.set))
    rows = load(a.games, a.phase)
    if a.cards:
        tables = card_table(rows, names, a.deck, a.sort, a.min_drawn)
        if a.json:
            print(json.dumps({str(k): v for k, v in tables.items()}, indent=1))
        else:
            print(f"{len(rows)} games")
            print(format_cards(tables))
        return
    print(f"{len(rows)} games")
    for k, d in report(rows, names, a.min_casts).items():
        turn = f"{d['avg_win_turn']:.1f}" if d["avg_win_turn"] is not None else "-"
        print(f"\n[{k}] {d['name']}: {d['games']} games, win rate {d['win_rate']:.3f}, average win turn {turn}")
        print("   ends: " + ", ".join(f"{e} {n}" for e, n in d["ends"].items()))
        for label, cards in (("best", d["best"]), ("worst", d["worst"])):
            if cards:
                print(f"   {label}: " + "; ".join(f"{n} {lift:+.2f} ({w:.2f} in {g})" for n, g, w, lift in cards))


if __name__ == "__main__":
    main()
