"""Card facts the simulator and deck builder need: colors, rarity, which cards are basic lands."""

import json
from itertools import combinations

import numpy as np

from .data import ASSETS

COLORS = "WUBRG"
BASIC_OF = {"W": "Plains", "U": "Island", "B": "Swamp", "R": "Mountain", "G": "Forest"}
PAIRS = ["".join(p) for p in combinations(COLORS, 2)]


def oracle_rows(set_code: str) -> list[dict]:
    """assets/<set>_oracle.json, then the cards grown into the pool after its tokens (assets/<set>_oracle_ext.json,
    pool-grow; absent or empty for most sets; its {"token": key} rows are grown tokens, left out here). Rows in this
    order, not by card number: match them by name."""
    rows = json.loads((ASSETS / f"{set_code}_oracle.json").read_text())
    return rows + [r for r in _ext_rows(set_code) if "token" not in r]


def _ext_rows(set_code: str) -> list[dict]:
    ext = ASSETS / f"{set_code}_oracle_ext.json"
    return json.loads(ext.read_text()) if ext.exists() else []


def n_grown(set_code: str) -> int:
    """How many cards (not tokens) were grown into the pool after its tokens (pool-grow): 0 for most sets."""
    return sum("token" not in r for r in _ext_rows(set_code))


def card_info_rows(set_code: str, n_tokens: int | None = None) -> list[dict]:
    """assets/<set>_card_info.json by card number: the base cards, then (pool-grow) a placeholder row (name "",
    rarity "token") for each token number, and each grown card's row (assets/<set>_card_info_ext.json, by name) at
    its number. The extension region starts after all of the base's tokens (`n_tokens`, the engine's unless given),
    so nothing in it is a fixed number: rebased onto a base with more tokens, it moves up."""
    rows = json.loads((ASSETS / f"{set_code}_card_info.json").read_text())
    ext = _ext_rows(set_code)
    if not ext:
        return rows
    if n_tokens is None:
        import bolt_engine as be

        n_tokens = len(be.token_info(set_code)) - sum("token" in r for r in ext)
    info = {r["name"]: r for r in json.loads((ASSETS / f"{set_code}_card_info_ext.json").read_text())}
    blank = {"name": "", "color": "", "rarity": "token", "types": []}
    rows += [blank] * n_tokens
    for r in ext:
        rows.append(blank if "token" in r else info[r["name"]])
    return rows


class CardInfo:
    def __init__(self, set_code: str = "FDN", info: list[dict] | None = None):
        """Loads assets/<set>_card_info.json (with any grown cards, `card_info_rows`), or takes `info` directly
        (tests)."""
        self.info = info if info is not None else card_info_rows(set_code)
        self.names = [c["name"] for c in self.info]
        self.n = len(self.info)
        self.index = {n: i for i, n in enumerate(self.names)}
        self.colors = np.zeros((self.n, 5), bool)
        for i, c in enumerate(self.info):
            for ch in c["color"]:
                self.colors[i, COLORS.index(ch)] = True
        self.basic = np.array([c["rarity"] == "basic" for c in self.info])
        self.rare = np.array([c["rarity"] in ("rare", "mythic") for c in self.info])
        self.land = np.array(["Land" in " ".join(c["types"]) for c in self.info])
        self.basic_id = {col: self.index[name] for col, name in BASIC_OF.items()}

    def castable_in(self, pair: str) -> np.ndarray:
        """(n_cards,) spells a deck in these two colors can play: on-color or colorless. No lands."""
        allowed = np.zeros(5, bool)
        for ch in pair:
            allowed[COLORS.index(ch)] = True
        return ~self.land & ~(self.colors & ~allowed).any(1)

    def fixers_for(self, pair: str) -> np.ndarray:
        """(n_cards,) nonbasic lands that make this pair's colors: its dual lands, plus any-color
        lands like Evolving Wilds. Colorless utility lands are left out."""
        out = np.zeros(self.n, bool)
        for i, c in enumerate(self.info):
            makes = c.get("produces", "")
            if self.land[i] and not self.basic[i] and makes and (set(makes) <= set(pair) or len(makes) == 5):
                out[i] = True
        return out
