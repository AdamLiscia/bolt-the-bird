"""Card-effect tags: a handful of flags per card (removal, board wipe, damage, draw, ramp, counterspell, tutor, and
whose permanents it targets), read by the play encoder as printed facts (bolt.play_encoding.STATIC).

The tags are frozen: `scripts/build_effect_tags.py` derives them once from the engine's card scripts
(`bolt_engine.card_effects`, the Debug strings of each card's effects and target filters) and writes
assets/<SET>_effect_tags.json with a version; the encoder only ever reads that file, so a script change never moves
a trained network's inputs. tests/test_effect_tags.py fails when a card's derived tags no longer match the file.

How a card is tagged: from its script when the engine supports it (each effect's variant name, CamelCase words,
against the rules below); from its oracle text (a few regexes) when it doesn't. Flags only: no amounts, and a modal
card is tagged for every mode it has.
"""

import json
import re
from pathlib import Path

VERSION = 1
TAGS = ["removal", "wipe", "damage", "draw", "ramp", "counterspell", "tutor", "targets_yours", "targets_opponents"]
ROOT = Path(__file__).resolve().parents[2]


def path(set_name: str) -> Path:
    return ROOT / "assets" / f"{set_name.upper()}_effect_tags.json"


def _words(name: str) -> list[str]:
    return re.findall(r"[A-Z][a-z0-9]*|[a-z0-9]+", name)


def variant(effect: str) -> str:
    """An effect's variant name: `Damage` for `Damage { .. }`; lane wrappers as `LaneS13::AddLandType`."""
    ids = re.findall(r"[A-Za-z_]\w*", effect)
    head = ids[0]
    if (head.startswith("Lane") or head == "Subsystem") and len(ids) > 1:
        return f"{head}::{ids[1]}"
    return head


_REMOVE = {"Destroy", "Exile", "Bounce", "Fight", "Fights"}
# exile/bounce words that mean a card elsewhere (a graveyard, the top of a library, the source itself), not a creature
_NOT_REMOVE = {"Graveyard", "Graveyards", "Top", "Library", "Self", "Source", "Exiled", "Stash", "Hand", "Card",
               "Crewers", "Extra", "Random", "Imprint", "Lands", "Land", "Artifacts", "Enchantments", "Planeswalkers",
               "If", "Spell"}  # fmt: skip
_CREATURE = {"Creature", "Creatures", "Permanents", "Nonland", "Attackers", "Permanent"}
_LAND_SEARCH = re.compile(r"\b(BasicLand|Land|LandTypes|BasicLandOrGate|BasicLandSharingType|CreatureOrLand)\b")


def script_tags(effects: list[str], targets: list[str], debug: str, names: list[str]) -> set[str]:
    """Tags from a supported card's script (see the module docstring)."""
    tags = set()
    generic_targets_creature = any(
        re.search(r"\b(creatures|nonland_permanents|any_permanent): true", f) for f in targets
    )
    for e in effects:
        v = variant(e)
        base = v.split("::")[-1]
        w = _words(base)
        ws = set(w)
        # removal and wipes: destroy / exile / bounce a creature (or "each"), edicts, fights
        if base in ("Destroy", "Exile", "Bounce", "DestroyNoRegen", "ExileLinked", "ExileUntilSourceLeaves",
                    "ExileControllerGainsPower", "Fight", "FightBetween", "BounceSpellOrPermanent", "ChaosWarp",
                    "ToLibrary"):  # fmt: skip
            if generic_targets_creature:
                tags.add("removal")
        elif ws & _REMOVE and not ws & _NOT_REMOVE and w[0] not in ("May", "Copies", "Copy", "Cast"):
            tags.add("removal")
        if (
            ("Sacrifice" in ws or "Sacrifices" in ws)
            and ws & {"Opponent", "Opponents", "Target", "Each"}
            and (ws & {"Creature", "Creatures"})
        ):
            tags.add("removal")
        if base.startswith("Sacrifice") and re.search(r"who: (EachOpponent|EachPlayer|Target|Opponent)", e):
            tags.add("removal")
        if ws & {"Minus", "Shrink"} and ws & {"All", "Each"} and ws & {"Creatures", "Creature"}:
            tags.update(("wipe", "removal"))
        mass = ws & {"Destroy", "Exile", "Bounce", "Sacrifice"} and ws & {"All", "Each", "Opponents"}
        if (
            mass
            and ws & _CREATURE
            and (not ws & {"Lands", "Artifacts", "Graveyards", "Top"} or ws & {"Creatures", "Creature"})
        ):
            tags.update(("wipe", "removal"))
        if (
            w[:2] == ["Damage", "Each"]
            and ws & {"Creature"}
            or re.search(r"to: (EachCreature|EachCreatureAndPlaneswalker|FliersAndEachPlayer)\b", e)
        ):
            tags.update(("wipe", "removal", "damage"))
        # damage
        if ws & {"Damage", "Damages", "Deals", "Fight", "Fights"} and not ws & {
            "Prevent", "Trigger", "Monarch", "No", "Assigns", "Next", "Taken"
        }:  # fmt: skip
            tags.add("damage")
        # draw
        if ws & {"Draw", "Draws"} and base != "NextDrawDealsDamage":
            tags.add("draw")
        # ramp: mana, treasure, extra lands, land searches
        if (("Add" in ws and ("Mana" in ws or w[0] == "Add")) or ws & {"Treasure", "Treasures"}
                or base in ("ExtraLandThisTurn", "ExtraLandsThisTurnX", "CumulativeUpkeepAddMana")
                or (w[0] in ("May", "Land", "Lands", "Basic") and ws & {"Land", "Lands"} and "Hand" in ws)):  # fmt: skip
            tags.add("ramp")
        # library searches: lands are ramp, anything else a tutor
        if "Search" in ws or "Searches" in ws:
            if _LAND_SEARCH.search(e) or ws & {"Basics", "Land", "Forest"}:
                tags.add("ramp")
            elif "Opponent" not in ws:
                tags.add("tutor")
        if base == "CreateToken":
            m = re.search(r"def: (\d+)", e)
            if m and int(m.group(1)) < len(names) and names[int(m.group(1))] == "Treasure":
                tags.add("ramp")
        # counterspells ("Counters ..." puts counters on things)
        if re.match(r"Counter(?!s|Self|Of)", base) or base == "FlipGainControlOfSpellOrCounter":
            tags.add("counterspell")
    # a nonland mana source (a mana rock or dork), or one sacrificed for mana
    land = re.search(r"types: Types \{ land: true", debug) is not None
    mana = re.search(r"\bmana: Some\(|\bsac_for_mana: true|\b(mana_\w+|vivid_mana|any_color_for_\w+): true", debug)
    if not land and mana:
        tags.add("ramp")
    for f in targets:
        if "graveyard: Some" in f:  # a graveyard's owner, not "you control"
            continue
        if "controller: You" in f:
            tags.add("targets_yours")
        if "controller: Opponent" in f:
            tags.add("targets_opponents")
    return tags


_TEXT = [
    ("removal", r"(destroy|exile) (up to \w+ )?target (\w+ )*?(creature|permanent)|return (up to \w+ )?target "
                r"(\w+ )*?(creature|permanent)[^.]*to (its|their) owner's hand|sacrifices? an? (\w+ )*?creature"),
    ("wipe", r"(destroy|exile) all (\w+ )*?(creatures|permanents)|return all (\w+ )*?(creatures|permanents)[^.]*"
             r"owners' hands|deals \w+ damage to each creature"),
    ("damage", r"deals? (\w+ )*?damage"),
    ("draw", r"\bdraws? (a|an|\w+) cards?|\bdraw cards"),
    ("ramp", r"\badd \{|\badd (one|two|three|x) mana|search your library for (up to \w+ )?(a |two )?(basic )?"
             r"(land|forest|plains|island|swamp|mountain)|treasure token|put a land card from your hand"),
    ("counterspell", r"counter target (\w+ )*?(spell|ability)"),
    ("tutor", r"search your library for (?!(up to \w+ )?(a |two )?(basic )?(land|forest|plains|island|swamp|mountain))"),
    ("targets_yours", r"target (\w+ )*?you control"),
    ("targets_opponents", r"target (\w+ )*?an opponent controls|target (\w+ )*?your opponents control"),
]  # fmt: skip


def text_tags(oracle_text: str) -> set[str]:
    """Tags from oracle text alone, for cards the engine has no script for."""
    t = (oracle_text or "").lower()
    tags = {tag for tag, rx in _TEXT if re.search(rx, t)}
    if "wipe" in tags:
        tags.add("removal")
    return tags


# Pinned rows (2026-12-08): cards in the farm's 68-deck pool whose scripts the phase-2 multiplayer lanes rewrote, so
# their derived tags moved. The running multiplayer run (cmd_mp_2) was trained on these frozen tags, so they stay
# until a deliberate tag-version bump (VERSION + rebuilt file), which is on the Thursday pool-batch list.
# The new derivations, for that bump: Breena [draw]; It That Betrays []; Kediss [damage, targets_yours];
# Stalking Leonin [targets_opponents].
PINNED: dict[str, dict[str, list[str]]] = {
    "CMD": {
        "Breena, the Demagogue": [],
        "It That Betrays": ["removal"],
        "Kediss, Emberclaw Familiar": [],
        "Stalking Leonin": ["removal", "targets_opponents"],
    },
}


def derive(set_name: str) -> list[dict]:
    """Each card's tags by card number (cards, then tokens): {"name", "source", "tags"}; source "script",
    "text" (unsupported card, oracle regexes) or "none" (a token with no effects)."""
    import bolt_engine as be

    s = set_name.upper()
    names = list(be.card_names(s))
    from .cards import oracle_rows

    oracle = oracle_rows(s)  # with grown cards (pool-grow); matched by name
    text = {o["name"]: o.get("oracle_text") or "" for o in oracle}
    out = []
    for i, (name, supported, effects, targets, debug) in enumerate(be.card_effects(s)):
        if supported or i >= len(oracle):
            tags = script_tags(effects, targets, debug, names)
            source = "script"
        else:
            tags = text_tags(text.get(name, ""))
            source = "text"
        if name in PINNED.get(s, {}):
            tags = set(PINNED[s][name])
        out.append({"name": name, "source": source, "tags": sorted(tags, key=TAGS.index)})
    return out


def load(set_name: str) -> dict | None:
    """The frozen file for a set, or None when there is none."""
    try:
        return json.loads(path(set_name).read_text())
    except (OSError, ValueError):
        return None


def rows(set_name: str, names: list[str]) -> list[list[float]]:
    """One row of len(TAGS) flags per card number of `names`, from the frozen file: matched by card number when
    the name there agrees, else by name (first card of that name); zeros for a card the file lacks, or for every
    card when the set has no file."""
    f = load(set_name)
    if f is None:
        return [[0.0] * len(TAGS) for _ in names]
    cards = f["cards"]
    by_name = {}
    for c in cards:
        by_name.setdefault(c["name"], c)
    out = []
    for i, n in enumerate(names):
        c = cards[i] if i < len(cards) and cards[i]["name"] == n else by_name.get(n)
        have = set(c["tags"]) if c else set()
        out.append([float(t in have) for t in TAGS])
    return out
