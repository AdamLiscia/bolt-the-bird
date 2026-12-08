"""The Commander training decks: every playgroup deck the engine fully supports, as a deck file (bolt.cmd_decks).

    PYTHONPATH=src python scripts/make_cmd_decks.py [--out handoff/cmd/playable_decks.txt]

Reads ~/bolt-handoff/playgroup_all.json (the playgroup's 31, plus EXTRA) and lowgame_all.json (the idea decks), the same
lists (decks_qty with quantities, commanders_by_deck) and support test as scripts/debug/soak_cmd.py, plus the
engine's Commander deck rules (be.commander_deck_problems) apart from size, and 98-102 cards with the commander. Safe to re-run whenever more cards become
playable: the file is rewritten whole (write then rename), in the source files' order, so the same engine
gives the same file. The network's card table is the whole CMD pool already, so new decks need no re-padding.
"""

import argparse
import json
import re
import sys
from pathlib import Path

import bolt_engine as be

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

from bolt.cmd_decks import format_line  # noqa: E402

HAND = Path.home() / "bolt-handoff"
SOURCES = [("playgroup_all.json", 31), ("lowgame_all.json", None)]
# Decks past a source's cap that are in anyway, by deck_id: Adam's Chulane (2026-11-30, his pick once Prime Speaker
# Zegana and Progenitor Mimic were done).
# DonSpider's Mimeoplasm (49) and Galadriel (470) (2026-12-02, Adam, each with demo swaps) are in too.
# 2026-12-04 (Adam, with the Light-Paws engine ff43113): Spr3adsh33t's Light-Paws (160), RuricMo's Saskia (18) and
# Selvala (378). Then Grande's Kokusho (12, 2026-12-04, Adam), and Adam's Kynaios and Tiro (84, unparked
# 2026-12-04 once Bribery and Selvala's Stampede were scripted, lane K).
# 2026-12-06 (Adam via nerd-leagues-ae, "do everything", with the lp-next engine): the 18 decks today's lanes
# completed, ten of them past playgroup_all's cap; Cloud Strife (398) added to playgroup_all.json with its commander.
# Then Adam's Hazel (3546, 2026-12-06, Adam via nerd-leagues-ae; lane HZ).
# Then Adam's Gears of Urza (5, 2026-12-07, Adam via nerd-leagues-ae; lane GU; Mindslaver/Lattice swapped out).
EXTRA = {
    "playgroup_all.json": (91, 49, 470, 160, 18, 378, 12, 84, 130, 608, 225, 99, 305, 65, 100, 102, 96, 398, 3546, 5)
}
# Decks written after every source's decks, so the lines already in the file keep their places (a line's place is
# its deck key in the game logs): decks added once training on the file has started, in the order added.
AT_END = (49, 470, 160, 18, 378, 12, 84,
          2293, 1367, 427, 130, 608, 1602, 475, 103, 2346, 225, 99, 305, 65, 100, 102, 96, 101, 398, 3546, 5, 515)  # fmt: skip
# A line's label where the default ("Owner: commander up to its first comma") isn't the one the exporters key on.
LABELS = {
    18: "RuricMo: Saskia",
    84: "Adam: Kynaios and Tiro",
    102: "Adam: Atraxa Counter Proliferation",
    130: "RuricMo: Polukranos",
}


def chosen(d: dict, fname: str, cap: int | None) -> list[dict]:
    """The decks of source `fname` (loaded as `d`) to use: the first `cap` in deck_order, then any EXTRA past it,
    side-format decks and the source's excluded_decks (Adam's picks, e.g. Zurgo 1062) left out."""
    extra = EXTRA.get(fname, ())
    picked = d["deck_order"][:cap] + [x for x in d["deck_order"][cap:] if cap is not None and x.get("deck_id") in extra]
    excluded = {e["deck_id"] for e in d.get("excluded_decks", [])}
    return [x for x in picked if not side_format(x) and x.get("deck_id") not in excluded]


def side_format(x: dict) -> bool:
    """A deck for a side format, not Commander: Adam's "Limited EDH" decks are named "Limited - ..." (2026-11-30,
    Adam: 542 Niv-Mizzet and 545 Neriv out of the training pool, and any later import named that way)."""
    return str(x.get("deck_name") or "").strip().lower().startswith("limited")


def expand(entries) -> list[str]:
    """A deck list as one name per copy. The export gives either names (a repeated name is another copy), a
    {name: quantity} map, or [name, quantity] / {"name", "qty" or "quantity" or "count"} entries."""
    if isinstance(entries, dict):
        entries = list(entries.items())
    out = []
    for e in entries:
        if isinstance(e, str):
            out.append(e)
        elif isinstance(e, dict):
            n = next((e[k] for k in ("qty", "quantity", "count") if k in e), 1)
            out += [e["name"]] * int(n)
        else:
            name, n = e
            out += [name] * int(n)
    return out


SIZES = (98, 102)  # a deck's cards with its commanders: real lists run a card or two either way of 100


def deck_cards(d: dict, x: dict) -> tuple[list[str], list[str]]:
    """(commanders, the other cards, one name per copy) of deck-order entry `x` in export `d`. The export's
    decks_qty (main zone with quantities) and commanders_by_deck (command zone) when it has them; otherwise
    the older one-name-per-card list, which starts with the commanders."""
    k = str(x["deck_id"])
    if "decks_qty" in d and k in d["decks_qty"]:
        cmd = list(d.get("commanders_by_deck", {}).get(k) or [])
        if not cmd:
            cmd = [x["commander"]] + ([x["partner"]] if x.get("partner") else [])
        return cmd, expand(d["decks_qty"][k])
    cmd = [x["commander"]] + ([x["partner"]] if x.get("partner") else [])
    cards = expand(d["decks"][k])
    for c in cmd:  # take each commander out once
        if c in cards:
            cards.remove(c)
    return cmd, cards


SIZE = re.compile(r"^\d+ cards with the commanders?, not 100$")


def rule_problems(cmd: list[int], deck: list[int], set_name: str) -> list[str]:
    """The deck's Commander rule problems (commanders, singleton, color identity), its size aside: several of
    the playgroup's lists are 99 or 101 cards, and size doesn't matter for training. An engine without the
    check reports none."""
    check = getattr(be, "commander_deck_problems", None)
    if check is None:
        return []
    return [p for p in check(cmd, deck, set=set_name) if not SIZE.match(p)]


def playable(set_name: str = "CMD", hand: Path = HAND) -> tuple[list[tuple[list[int], list[int], str]], list[str]]:
    """(playable decks as (commanders, cards, name), the names of the decks left out and why)."""
    names = be.card_names(set_name)
    supported = be.supported_mask(set_name)
    index: dict[str, int] = {}
    front: dict[str, int] = {}
    for i, n in enumerate(names):
        index.setdefault(n, i)
        front.setdefault(n.split(" // ")[0], i)

    def card_id(n: str) -> int | None:
        return index[n] if n in index else front.get(n.split(" // ")[0])

    out, late, skipped = [], [], []
    for fname, cap in SOURCES:
        d = json.loads((hand / fname).read_text())
        # Recorded exceptions to the size window, by deck_id, at the exact size Adam approved (a changed list
        # falls back to the window): 2026-11-30 Chulane at 107, "play all 107; use per-card stats to choose cuts".
        size_ok = {e["deck_id"]: e["cards_with_commander"] for e in d.get("deck_size_exceptions", [])}
        for x in chosen(d, fname, cap):
            cmd, cards = deck_cards(d, x)
            # An entry's "label" names its line when the default would repeat another deck's (two Kenriths,
            # three Atraxas): the desktop's exporter keys decks by this label (2026-12-01).
            name = x.get("label") or LABELS.get(x["deck_id"]) or f"{x['owner']}: {cmd[0].split(',')[0]}"
            size = len(cmd) + len(cards)
            if not SIZES[0] <= size <= SIZES[1] and size_ok.get(x.get("deck_id")) != size:
                skipped.append(f"{name}: {size} cards with the commander (outside {SIZES[0]}-{SIZES[1]})")
                continue
            ids_c = [card_id(c) for c in cmd]
            ids = [card_id(c) for c in cards]
            unknown = [n for n, i in zip(cmd + cards, ids_c + ids, strict=True) if i is None]
            if unknown:
                skipped.append(f"{name}: {len(unknown)} cards not in {set_name} ({unknown[0]}, ...)")
                continue
            missing = sorted({names[i] for i in ids_c + ids if not (i < len(supported) and supported[i])})
            if missing:
                skipped.append(f"{name}: {len(missing)} unsupported ({', '.join(missing[:3])}, ...)")
                continue
            problems = rule_problems(ids_c, ids, set_name)
            if problems:
                skipped.append(f"{name}: {'; '.join(problems)[:120]}")
                continue
            if x.get("deck_id") in AT_END:
                late.append((AT_END.index(x["deck_id"]), (ids_c, ids, name)))
            else:
                out.append((ids_c, ids, name))
    return out + [d for _, d in sorted(late, key=lambda t: t[0])], skipped


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", default="CMD")
    ap.add_argument("--out", default=str(ROOT / "handoff" / "cmd" / "playable_decks.txt"))
    a = ap.parse_args()
    decks, skipped = playable(a.set)
    if not decks:
        sys.exit("no playable decks: the deck file is left as it was")
    out = Path(a.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    tmp = out.with_suffix(".tmp")
    tmp.write_text("".join(format_line(c, d, n) + "\n" for c, d, n in decks))
    tmp.replace(out)
    print(f"{len(decks)} playable decks -> {out}")
    for n in [n for *_, n in decks]:
        print("  +", n)
    print(f"{len(skipped)} left out:")
    for s in skipped:
        print("  -", s)


if __name__ == "__main__":
    main()
