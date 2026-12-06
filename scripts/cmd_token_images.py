"""Writes assets/token_images.json: a Scryfall token image for each token name (and name + power/toughness),
so Commander and Tarkir tokens show art on the board. The engine's tokens have no colours, so each name and
power/toughness takes its most common colour's newest printing. Keyed by name, not card number, so tokens
renumbered by a pool merge, or added later, still match. Run with Scryfall's token search results
(`t:token game:paper`, unique=art, each card's name/power/toughness/colors/type_line/image/released):

    python scripts/cmd_token_images.py scryfall_tokens.json
"""

import collections
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# Engine token names Scryfall spells differently: engine name -> Scryfall key ("name|power|toughness").
ALIASES = {"God Horror|4|4": "The Atropal|4|4", "Wicked Role": "Wicked // Cursed", "Phyrexian Insect|1|1": "Insect|1|1"}


def _pick(cards):
    top = collections.Counter(c["colors"] for c in cards).most_common(1)[0][0]
    return max((c for c in cards if c["colors"] == top), key=lambda c: c.get("released") or "")["image"]


def main():
    cards = [c for c in json.loads(Path(sys.argv[1]).read_text()) if "Emblem" not in c["type_line"]]
    by_key, by_name = collections.defaultdict(list), collections.defaultdict(list)
    for c in cards:
        by_key[f"{c['name']}|{c['power'] or ''}|{c['toughness'] or ''}"].append(c)
        by_name[c["name"]].append(c)
    out = {"by_key": {k: _pick(v) for k, v in sorted(by_key.items())},
           "by_name": {k: _pick(v) for k, v in sorted(by_name.items())}}  # fmt: skip
    for alias, target in ALIASES.items():
        out["by_key" if "|" in alias else "by_name"][alias] = out["by_key" if "|" in target else "by_name"][target]
    (ROOT / "assets" / "token_images.json").write_text(json.dumps(out, indent=0) + "\n")
    print(f"{len(out['by_key'])} name/size keys, {len(out['by_name'])} names")


if __name__ == "__main__":
    main()
