"""pool-grow: append cards (and grown tokens) to a pool's extension region, the one ordering both lanes share.

    python scripts/pool_grow_append.py --names NAME [NAME ...] [--token KEY ...]

Cards: fetched from Scryfall's /cards/collection (fetch_oracle.fetch_named + flat, the format of
assets/CMD_oracle.json) and appended, in the order given, to assets/CMD_oracle_ext.json, with their
assets/CMD_card_info_ext.json row (as make_cmd_set.py writes them) and direct image links in
assets/CMD_card_images.json / CMD_back_images.json (existing entries untouched). Tokens: a {"token": KEY} row each,
after the cards; KEY must be in bolt-cards' scripts::GROWN_TOKENS. A name already in the pool (base or extension) is
refused. Scryfall is a data source: no links to it in any page.
"""

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from fetch_oracle import fetch_named, flat  # noqa: E402
from make_set_assets import card_types  # noqa: E402

ASSETS = ROOT / "assets"


def _load(name: str, default):
    p = ASSETS / name
    return json.loads(p.read_text()) if p.exists() else default


def _image(c: dict, back: bool = False) -> str | None:
    faces = c.get("card_faces") or []
    if back:
        return (faces[1].get("image_uris") or {}).get("normal") if len(faces) > 1 else None
    return (c.get("image_uris") or (faces[0] if faces else {}).get("image_uris") or {}).get("normal")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--names", nargs="*", default=[])
    ap.add_argument("--token", nargs="*", default=[])
    a = ap.parse_args()
    base = _load("CMD_oracle.json", [])
    ext = _load("CMD_oracle_ext.json", [])
    have = {r["name"] for r in base} | {r["name"] for r in ext if "token" not in r}
    taken = [n for n in a.names if n in have]
    if taken or len(set(a.names)) != len(a.names):
        raise SystemExit(f"already in the pool (or listed twice): {taken}")
    tokens_have = {r["token"] for r in ext if "token" in r}
    if any(t in tokens_have for t in a.token):
        raise SystemExit(f"token already grown: {[t for t in a.token if t in tokens_have]}")
    cards = fetch_named(a.names) if a.names else {}
    # Never Alchemy or other Arena-only cards (Adam 12-08): the A- prefix misses Alchemy Horizons cards such as
    # Lae'zel, Blessed Warrior (set_type "alchemy", games ["arena"]). Non-games rows (theme cards, art series) too.
    digital = [n for n in a.names if (lambda c: n.startswith("A-") or c.get("set_type") == "alchemy"
               or c.get("games") == ["arena"] or c.get("layout") in ("front_card", "art_series", "token",
               "double_faced_token", "emblem"))(cards.get(n) or cards[n.split(" // ")[0]])]  # fmt: skip
    if digital:
        raise SystemExit(f"Arena-only / Alchemy / non-game rows refused: {digital}")
    info = _load("CMD_card_info_ext.json", [])
    images, backs = _load("CMD_card_images.json", {}), _load("CMD_back_images.json", {})
    for n in a.names:
        c = cards.get(n) or cards[n.split(" // ")[0]]
        row = flat(c)
        row["name"] = n
        if c.get("layout") == "prepare" and len(c.get("card_faces", [])) > 1:
            # A prepare card (Naktamun Lorespinner // Wheel of Fortune): its spell half, kept for the
            # script (the engine's Oracle ignores the field).
            f = c["card_faces"][1]
            row["prepare"] = {k: f.get(k) for k in ("name", "mana_cost", "type_line", "oracle_text")}
        ext.append(row)
        basic = row["type_line"].startswith("Basic Land")  # as make_cmd_set.py
        colors = "".join(x for x in "WUBRG" if x in (row.get("colors") or []))
        info.append({"name": n, "color": colors, "rarity": "basic" if basic else row["rarity"],
                     "types": card_types(row["type_line"])})  # fmt: skip
        if n not in images:
            images[n] = _image(c)
        if row.get("back") and n not in backs:
            backs[n] = _image(c, back=True)
    ext += [{"token": t} for t in a.token]
    (ASSETS / "CMD_oracle_ext.json").write_text(json.dumps(ext, indent=1))
    (ASSETS / "CMD_card_info_ext.json").write_text(json.dumps(info, indent=1))
    (ASSETS / "CMD_card_images.json").write_text(json.dumps(images, indent=1))
    (ASSETS / "CMD_back_images.json").write_text(json.dumps(backs, indent=1))
    print(f"appended {len(a.names)} cards and {len(a.token)} tokens; the extension has {len(ext)} rows")


if __name__ == "__main__":
    main()
