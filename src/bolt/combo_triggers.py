"""When training with lookahead must search (train_ppo_play --search-force, 2026-12-03, Adam): the moments a
sure-looking network is most likely wrong, so --search-skip-prior and the --search-frac coin are bypassed.

- "counter": an opponent's spell or ability is on the stack and the player to act can cast a counterspell or
  an instant-speed interaction card (oracle "counter target", or an instant / flash card that targets);
- "own_combo": the player can cast or activate a piece of one of its own deck's combos whose every other piece is
  already in its hand, on its battlefield or in its command zone (the move that completes it);
- "opp_combo": an opponent's spell on the stack is a piece of one of their deck's combos whose every other piece
  they have on the battlefield or in the command zone.
12-04: own_combo fired on any castable piece at first (a commander that is a piece fires all game): 6,300 of
6,625 forced searches in one iteration and 4% timeouts; now completing moves only.

Combos: handoff/cmd/combos.json (Commander Spellbook's complete combos in the playgroup decks); a deck's own are
those whose every piece is in it (commanders included). Stack entries are (id, card, controller); an ability's id is
its source's, which is on the battlefield."""

import json
import os
from functools import lru_cache
from pathlib import Path

import bolt_engine as be

ROOT = Path(os.environ.get("BOLT_ROOT", Path(__file__).resolve().parents[2]))
CAST_OR_ACTIVATE = ("Cast", "Activate")
TRIGGERS = ("counter", "own_combo", "opp_combo")


@lru_cache(maxsize=1)
def _data():
    names = be.card_names("CMD")
    idx: dict[str, int] = {}
    for i, n in enumerate(names):
        idx.setdefault(n, i)
        idx.setdefault(n.split(" // ")[0], i)
    combos = []
    p = ROOT / "handoff/cmd/combos.json"
    for c in json.loads(p.read_text())["combos"] if p.exists() else []:
        ids = [idx.get(x) for x in c["pieces"]]
        if None not in ids:
            combos.append(frozenset(ids))
    inter = set()
    o = ROOT / "assets/CMD_oracle.json"
    for card in json.loads(o.read_text()) if o.exists() else []:
        t = (card.get("oracle_text") or "").lower()
        tl = card.get("type_line") or ""
        flash = "Instant" in tl or "flash" in (card.get("keywords") or []) or "Flash" in (card.get("keywords") or [])
        if "counter target" in t or (flash and "target" in t):
            i = idx.get(card["name"])
            if i is not None:
                inter.add(i)
    return combos, frozenset(inter)


@lru_cache(maxsize=4096)
def _combos(deck: tuple) -> tuple:
    combos, _ = _data()
    have = set(deck)
    return tuple(c for c in combos if c <= have)


def deck_combos(deck) -> tuple:
    """`deck`'s own combos, each a frozenset of card numbers (a Commander deck: (commanders, cards))."""
    if len(deck) == 2 and isinstance(deck[0], list):
        return _combos(tuple(sorted(set(deck[0]) | set(deck[1]))))
    return _combos(tuple(sorted(set(deck))))


def deck_pieces(deck) -> frozenset:
    """The card numbers that are pieces of `deck`'s own combos."""
    return frozenset(i for c in deck_combos(deck) for i in c)


def _completes(combos: tuple, card, have: set) -> bool:
    return any(card in c and c - {card} <= have for c in combos)


def fired(obs: dict, me: int, own: tuple, opp: tuple) -> list[str]:
    """Which triggers hold for `me` (to act) at `obs` (its observation); `own` and `opp` are deck_combos."""
    _, inter = _data()
    on_field = {x["id"] for x in obs["battlefield"]}
    theirs = [t for t in obs["stack"] if t[2] != me]
    pl = obs["players"]
    mine = {t[1] for t in pl[me]["hand"] or []} | {t[1] for t in pl[me]["command"]}
    mine |= {x["card"] for x in obs["battlefield"] if x["controller"] == me}
    them = {x["card"] for x in obs["battlefield"] if x["controller"] != me} | {t[1] for t in pl[1 - me]["command"]}
    acts = [
        (a[0], next((c for c in cs if c >= 0), None))
        for a, cs in zip(obs["legal_actions"], obs["legal_cards"], strict=True)
    ]
    out = []
    if theirs and any(k.startswith(CAST_OR_ACTIVATE) and c in inter for k, c in acts):
        out.append("counter")
    if own and any(k.startswith(CAST_OR_ACTIVATE) and _completes(own, c, mine) for k, c in acts):
        out.append("own_combo")
    if opp and any(t[0] not in on_field and _completes(opp, t[1], them) for t in theirs):
        out.append("opp_combo")
    return out
