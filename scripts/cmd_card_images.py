"""Writes assets/CMD_card_images.json and assets/CMD_back_images.json: a direct cards.scryfall.io image for every card
in the CMD pool, and for each double-faced card's back face, from ONE Scryfall bulk file (oracle_cards: one printing
per card, the one /cards/named returns without a set). Direct URLs load without the API's per-image call, redirect
and rate limit, so a full board shows every image. Keys are the pool's card names (assets/CMD_oracle.json), so the
files are drop-ins; a name the bulk file lacks keeps its existing entry, else the by-name API form.

    curl -s https://api.scryfall.com/bulk-data   # oracle_cards' jsonl_download_uri
    python scripts/cmd_card_images.py oracle-cards-YYYYMMDDHHMMSS.jsonl.gz
"""

import gzip
import json
import sys
import urllib.parse
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "assets"


def oracle_rows(set_code: str) -> list:
    """assets/<set>_oracle.json, then the grown cards (assets/<set>_oracle_ext.json, pool-grow); as bolt.cards."""
    ext = ASSETS / f"{set_code}_oracle_ext.json"
    base = json.loads((ASSETS / f"{set_code}_oracle.json").read_text())
    return base + [r for r in (json.loads(ext.read_text()) if ext.exists() else []) if "token" not in r]


def by_name_api(name: str, face: str | None = None) -> str:
    """The by-name API image link: the fallback for a card the bulk file lacks."""
    q = {"exact": name, "format": "image", "version": "normal"} | ({"face": face} if face else {})
    return f"https://api.scryfall.com/cards/named?{urllib.parse.urlencode(q)}"


def load_bulk(path: str) -> dict[str, dict]:
    """Bulk cards by lower-cased name, and by each face's name (a double-faced card is found by its front)."""
    out: dict[str, dict] = {}
    with gzip.open(path, "rt") as f:
        for line in f:
            line = line.strip().rstrip(",")
            if not line or line in ("[", "]"):
                continue
            c = json.loads(line)
            for n in [c["name"]] + [x["name"] for x in c.get("card_faces", [])]:
                out.setdefault(n.lower(), c)
    return out


def front(c: dict) -> str | None:
    return (c.get("image_uris") or (c.get("card_faces") or [{}])[0].get("image_uris") or {}).get("normal")


def back(c: dict) -> str | None:
    faces = c.get("card_faces") or []
    return (faces[1].get("image_uris") or {}).get("normal") if len(faces) > 1 else None


def find(bulk: dict, name: str) -> dict | None:
    # Some pool names are cut short mid-back-face ("Etali, Primal Conqueror // Etali, Primal Sick"): try the front.
    return bulk.get(name.lower()) or bulk.get(name.split(" // ")[0].lower())


def main():
    bulk = load_bulk(sys.argv[1])
    rows = oracle_rows("CMD")  # with the grown cards (pool-grow)
    images_path, backs_path = ASSETS / "CMD_card_images.json", ASSETS / "CMD_back_images.json"
    have = json.loads(images_path.read_text()) if images_path.exists() else {}
    have_backs = json.loads(backs_path.read_text()) if backs_path.exists() else {}
    images, backs, missing = {}, {}, []
    for r in rows:
        n = r["name"]
        c = find(bulk, n)
        images[n] = (c and front(c)) or have.get(n) or by_name_api(n)
        if r.get("back"):
            backs[n] = (c and back(c)) or have_backs.get(n) or by_name_api(n, "back")
        if c is None:
            missing.append(n)
    images_path.write_text(json.dumps(images, indent=1))
    backs_path.write_text(json.dumps(backs, indent=1))
    api = sum("api.scryfall.com" in u for u in [*images.values(), *backs.values()])
    print(
        f"{len(images)} card images, {len(backs)} back faces; {api} still by-name API links; not in the bulk file: {missing}"
    )


if __name__ == "__main__":
    main()
