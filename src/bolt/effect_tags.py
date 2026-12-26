"""Card-effect tags: a handful of flags per card (removal, board wipe, damage, draw, ramp, counterspell, tutor, and
whose permanents it targets), read by the play encoder as printed facts (bolt.play_encoding.STATIC).

The tags are frozen: `scripts/build_effect_tags.py` derives them once from the engine's card scripts
(`bolt_engine.card_effects`, the Debug strings of each card's effects and target filters) and writes
assets/<SET>_effect_tags.json with a version; the encoder only ever reads that file, so a script change never moves
a trained network's inputs. tests/test_effect_tags.py fails when a card's derived tags no longer match the file.

How a card is tagged: from its script when the engine supports it (each effect's variant name, CamelCase words,
against the rules below, plus the push-4 lane wrappers: LaneW4cMass sweeps, LaneW4cP3 edicts, effects nested in
Villainous/Offer, and W4cP2 granted abilities read from the card's Debug); from its oracle text (a few regexes) when
it doesn't. Flags only: no amounts, and a modal
card is tagged for every mode it has.
"""

import json
import re
from pathlib import Path

VERSION = 3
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


def _close(s: str, i: int) -> int:
    """Index of the bracket closing the one at s[i] (or the end of s)."""
    depth = 0
    for j in range(i, len(s)):
        if s[j] in "([{":
            depth += 1
        elif s[j] in ")]}":
            depth -= 1
            if depth == 0:
                return j
    return len(s)


def _lists(s: str, key: str) -> list[list[str]]:
    """The items of every `key: [..]` list in a Debug string, split at top-level commas."""
    out = []
    for m in re.finditer(rf"\b{key}: \[", s):
        body = s[m.end() : _close(s, m.end() - 1)]
        items, depth, start = [], 0, 0
        for j, ch in enumerate(body):
            if ch in "([{":
                depth += 1
            elif ch in ")]}":
                depth -= 1
            elif ch == "," and depth == 0:
                items.append(body[start:j].strip())
                start = j + 1
        if body[start:].strip():
            items.append(body[start:].strip())
        out.append(items)
    return out


# Push-4 lane variants whose names don't say what they do (the variant name, not the lane): their tags outright
_LANE_TAGS = {
    "FameOrFortune": {"draw", "ramp"},  # each opponent's fortune: you draw and make a Treasure
    "MayPutLandElseDraw": {"ramp", "draw"},
    "MillThenHit": {"damage"},
    "ExileItForNextNonland": {"damage"},  # exiles your own spell, then deals the mana-value difference
    "TradePowerWithSlot": {"removal", "damage"},  # bites a target creature, which bites back (a fight)
    "DoomsdayModes": {"removal"},  # its modes include "each player sacrifices a nonartifact creature"
    "ChooseDoctorsExileOthers": {"removal", "wipe"},  # exile every creature but up to three Doctors
    "SecretNumberGuess": {"draw"},  # a wrong guess: they lose life and you draw
    "CounterItUnlessPays": set(),  # a ward-style tax on spells targeting your creatures, not a counterspell
}
# LaneW4cMass `All { who, tests, acts }`: what an act does to each matching permanent
_MASS_REMOVE = re.compile(r"^(Destroy|Exile|ReturnToHand|LibraryBottom|Sacrifice|Damage|Pump\(-)")
_NONCREATURE = {"Artifact", "Enchantment", "Land", "BasicLand", "Planeswalker"}


def _mass_tags(e: str) -> set[str]:
    """Tags of a LaneW4cMass `All` sweep: a sweep over creatures (or all nonland permanents) that destroys,
    exiles, bounces, shrinks or damages them is a wipe; one keyed to a named permanent is targeted removal."""
    m = re.match(r"LaneW4cMass\(All \{ who: (\w+), tests: \[(.*)\], acts: \[(.*)\] \}\)$", e)
    if not m or m.group(1) == "You":
        return set()
    tests, acts = m.group(2), [a.strip() for a in re.split(r",\s*(?![^()]*\))", m.group(3))]
    tags = {"damage"} if any(a.startswith("Damage") for a in acts) else set()
    one_of = re.search(r"OneOf\(\[([^\]]*)\]\)", tests)
    kinds = {re.match(r"\w+", k.strip()).group(0) for k in one_of.group(1).split(",")} if one_of else set()
    if one_of and kinds <= _NONCREATURE:
        return tags
    if any(_MASS_REMOVE.match(a) for a in acts):
        tags |= {"removal"} if "NamedLikeSlot" in tests else {"removal", "wipe"}
    return tags


def _pick_tags(e: str) -> set[str]:
    """Tags of a LaneW4cP3 `Pick`: players other than you choose a creature (or nonland permanent) of theirs, or
    one you don't control, and it is sacrificed or destroyed (an edict); "destroy the others" is a wipe."""
    tags = set()
    for m in re.finditer(r"W4cP3Pick \{ who: (\w+)[^,]*, by_you: \w+, from: ([^,]+), may: \w+, distinct: \w+, "
                         r"then: (\w+)", e):  # fmt: skip
        who, src, then = m.groups()
        if who == "You" or not re.match(r"(Controls|NotYours|NotTheirs)\((\w*Creature|Nonland)|GreatestPower", src):
            continue
        if then.startswith(("Sacrifice", "Destroy", "Exile")):
            tags.add("removal")
            if then.startswith("Destroy") and "Other" in then:
                tags.add("wipe")
        if "Damage" in then:
            tags.add("damage")
    return tags


def _granted(debug: str, names: list[str]) -> set[str]:
    """Tags of the abilities a card grants (W4cP2 grants and gifts, which the engine keeps outside the card's own
    abilities): a granted mana ability is ramp; a granted trigger or activated ability is tagged by its effects."""
    tags = set()
    ext = re.search(r"\bw4c_p2: W4cP2Ext \{", debug)
    if not ext:
        return tags
    ext_s = debug[ext.start() : _close(debug, ext.end() - 1) + 1]
    gives = []
    for items in _lists(ext_s, "grants"):
        gives += [g[g.find("gives: ") + 7 :] for g in items if "gives: " in g]
    for items in _lists(ext_s, "gifts"):
        gives += [g.split(", ", 1)[1] for g in items if ", " in g]
    for g in gives:
        if g.startswith("Mana {"):
            tags.add("ramp")
            continue
        effects = [x for lst in _lists(g, "effects") for x in lst]
        targets = [x for lst in _lists(g, "targets") for x in lst]
        tags |= script_tags(effects, targets, "", names)
    return tags


def script_tags(effects: list[str], targets: list[str], debug: str, names: list[str]) -> set[str]:
    """Tags from a supported card's script (see the module docstring)."""
    tags = set()
    generic_targets_creature = any(
        re.search(r"\b(creatures|nonland_permanents|any_permanent): true", f) for f in targets
    )
    land = re.search(r"types: Types \{ land: true", debug) is not None
    for e in effects:
        v = variant(e)
        base = v.split("::")[-1]
        # wrappers that hold whole effects (Villainous a/b, Offer yes/no): tag the effects inside
        for key in ("a", "b", "yes", "no"):
            for inner in _lists(e, key):
                tags |= script_tags(inner, targets, "", names)
        if base in _LANE_TAGS:
            tags |= _LANE_TAGS[base]
            continue
        tags |= _mass_tags(e) | _pick_tags(e)
        if base == "Mana" and v != base and not land:  # a lane's mana ability (LaneW3cA::Mana)
            tags.add("ramp")
        if re.search(r"\bdamage: [1-9]", e):
            tags.add("damage")
        for m in re.finditer(r"\b(?:def|treasure): (\d+)|\bCreateToken\w*\((\d+)\)", e):
            d = int(m.group(1) or m.group(2))
            if d < len(names) and names[d] == "Treasure":
                tags.add("ramp")
        w = _words(base)
        ws = set(w)
        # removal and wipes: destroy / exile / bounce a creature (or "each"), edicts, fights
        if base in ("Destroy", "Exile", "Bounce", "DestroyNoRegen", "ExileLinked", "ExileUntilSourceLeaves",
                    "ExileControllerGainsPower", "Fight", "FightBetween", "BounceSpellOrPermanent", "ChaosWarp",
                    "ToLibrary", "SwapForTopCard"):  # fmt: skip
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
        if base.startswith("Sacrifice") and re.search(
            r"who: (EachOpponent|EachPlayer|Target|Opponent|NonActivePlayers)", e
        ):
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
        # counterspells ("Counters ..." puts counters on things)
        if re.match(r"Counter(?!s|Self|Of)", base) or base == "FlipGainControlOfSpellOrCounter":
            tags.add("counterspell")
    tags |= _granted(debug, names)
    # a nonland mana source (a mana rock or dork), or one sacrificed for mana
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


# Pinned rows: none. Version 2 (2026-12-08, Adam: unpin at the next farm switch) dropped the four pins the phase-2
# multiplayer lanes needed (Breena, It That Betrays, Kediss, Stalking Leonin), so their rows now follow their scripts.
# Push 5 lane core-meta1: Rockface Village is frozen as text ["ramp"]; its script would add targets_yours (the pump's
# "Lizard, Mouse, Otter, or Raccoon you control"), so it's pinned to keep the frozen inputs.
PINNED: dict[str, dict[str, list[str]]] = {
    "CMD": {
        "Ox Drover": ["draw"],
        "Fable of the Mirror-Breaker // Reflection of Kiki-Jiki": ["ramp"],
        "Rockface Village": ["ramp"],
        # Push 5 train 10, lane mod1: frozen rows kept as they were.
        "Sanctifier en-Vec": [],
        "Surgical Extraction": [],
        "Test of Talents": [],
        "Dragon's Rage Channeler": [],
        "Field of Ruin": ["ramp", "targets_opponents"],
        "Practiced Offense": [],
        "Waterlogged Teachings // Inundated Archive": ["tutor"],
        "Void Mirror": [],
        "Lithomantic Barrage": [],
        "Vendilion Clique": ["draw"],
        "Silvergill Mentor": [],
        "Salvage Titan": [],
        "Moonshadow": [],
        "Way of the Paradox": ["draw"],
        "Ovalchase Daredevil": [],
        "Kozilek's Return": ["removal", "wipe", "damage"],
        "Wasteland Strangler": [],
        "Irencrag Feat": [],
        "Murktide Regent": [],
        "Elderscale Wurm": [],
        # Push 5 train 10, lane mod2: frozen rows kept as they were.
        "Obsidian Charmaw": [],
        "Harbinger of the Seas": [],
        "Ashiok, Dream Render": [],
        "End of the Hunt": [],
        "Kaheera, the Orphanguard": [],
        "Nightpack Ambusher": [],
        "Archive Trap": [],
        "Shadow of Doubt": [],
        "Nishoba Brawler": [],
        "Murderous Rider // Swift End": [],
        "Elixir of Immortality": [],
        "Emrakul, the Aeons Torn": [],
        "Searing Blood": [],
        "Goblin Guide": [],
        "Undercity Informer": ["removal"],
        "Dosan the Falling Leaf": [],
        "Tezzeret the Seeker": ["tutor"],
        "Vengevine": [],
        "Floodpits Drowner": ["targets_opponents"],
        "Roiling Vortex": ["damage"],
        "Mistcaller": [],
        "Unlicensed Hearse": [],
        "Static Prison": ["removal", "targets_opponents"],
        "Molten Collapse": ["removal"],
        "Sorin, Imperious Bloodlord": ["damage", "targets_yours"],
        "Callous Sell-Sword // Burn Together": [],
        "Thief of Existence": ["draw"],
        "Chancellor of the Tangle": [],
        "Chancellor of the Dross": [],
        "Dredger's Insight": [],
        "Bloodsoaked Insight // Sanguine Morass": [],
        "Ghost Vacuum": [],
        # Push 5 train 10, lane mod3: frozen rows kept as they were.
        "Damping Sphere": [],
        "Soul Spike": [],
        "Nourishing Shoal": [],
        "Skullcrack": ["damage"],
        "Liliana, the Last Hope": [],
        "Break the Ice": [],
        "Hurkyl's Recall": [],
        "Molten Rain": [],
        "Fanged Flames": [],
        "Whispers of Emrakul": [],
        "Lantern of Insight": [],
        "Path of Peril": [],
        "Cantankerous Keepers": [],
        "Hall of Storm Giants": ["ramp", "targets_opponents"],
        "Shape Anew": [],
        "Captain James T. Kirk": ["draw"],
        "Artist's Talent": ["damage", "draw"],
        "Lunarch Veteran // Luminous Phantom": [],
        "Tunnel Ignus": ["damage"],
        "Creeping Chill": [],
        "Gonti's Machinations": [],
        "Enhanced Surveillance": [],
        "Cosi's Trickster": [],
        # Push 5 train 10, lane stdm2: frozen rows kept as they were.
        "Gastal Thrillroller": [],
        "Balustrade Wurm": [],
        "Stoic Sphinx": [],
        "Essence Channeler": ["targets_yours"],
        "Eddymurk Crab": [],
        "Horned Loch-Whale // Lagoon Breach": [],
        "Wolverine, Fierce Fighter": [],
        "Amalia Benavides Aguirre": ["removal", "wipe"],
        "Settle the Wreckage": ["removal", "wipe"],
        "Perilous Snare": ["removal", "targets_yours", "targets_opponents"],
        "Sunderflock": [],
        "Tragic Trajectory": [],
        "Elegy Acolyte": ["damage", "draw"],
        "Preacher of the Schism": ["draw"],
        "Leatherhead, Swamp Stalker": ["damage"],
        "Spider-Sense": ["counterspell"],
        "Thor, God of Thunder": ["damage"],
        "Seasoned Cryomancer": ["draw"],
        "Dreadmaw's Ire": ["damage"],
        "Full Bore": ["targets_yours"],
        "Nighthowl Pursuer": [],
        "Brightglass Gearhulk": ["tutor"],
        "Lightning, Army of One": ["damage"],
        "Secret Identity": ["targets_yours"],
        "Solitary Cell": ["removal", "draw", "targets_opponents"],
        "Hemosymbic Mite": ["targets_yours"],
        "Lost in the Maze": [],
        "Scarlet Spider, Ben Reilly": [],
        "Sunfire Torch": [],
        # Push 5 train 10, lane scope: frozen rows kept as they were.
        "Bastion Protector": [],
        "Guardian Augmenter": [],
        "Bloodsworn Steward": [],
        "Creakwood Liege": [],
        "Murkfiend Liege": [],
        "Balefire Liege": ["damage"],
        "Deathbringer Liege": ["removal"],
        "Glen Elendra Liege": [],
        "Thraben Watcher": [],
        "Always Watching": [],
        "Bad Moon": [],
        "Celestial Crusader": [],
        "Field Marshal": ["damage"],
        "Lord of the Undead": [],
        "Elvish Champion": [],
        "Goblin King": [],
        "Death Baron": [],
        "Spider-Ham, Peter Porker": [],
        "Ultron, Machine Overlord": [],
        "Crossway Troublemakers": ["draw"],
        "Blight Mound": [],
        "Feral Appetite": [],
        "Elderfang Venom": [],
        "The Seriema": ["tutor"],
        "Marwyn, the Preserver": [],
        "Fountain Watch": [],
        "Shimmer Myr": [],
        "Raff Capashen, Ship's Mage": [],
        "Quick Sliver": [],
        "Hypersonic Dragon": [],
        "Wizards of Thay": [],
        "Rattlechains": [],
        "Singer of Swift Rivers": ["targets_yours"],
        "Giggling Skitterspike": ["damage"],
        "Fleecemane Lion": [],
        "Alpha Deathclaw": ["removal"],
        "Stormbreath Dragon": ["damage"],
        "Arbor Colossus": ["removal", "targets_opponents"],
        "Maester Seymour": ["targets_yours"],
        "Ant-Man, Elusive Avenger": ["damage", "ramp"],
        "Prehistoric Pet": ["targets_yours"],
        "Altar of the Goyf": [],
        "Vampire Cutthroat": [],
        "Behind the Scenes": [],
        "Falthis, Shadowcat Familiar": [],
        "Muscle Sliver": [],
        "Heart Sliver": [],
        "Battering Sliver": [],
        "Horned Sliver": [],
        "Shadow Sliver": [],
        "Spinneret Sliver": [],
        # Push 5 train 10, lane attack: frozen rows kept as they were.
        "Hanna, Ship's Navigator": [],
        "Argivian Find": [],
        "White Widow, Free Agent": [],
        "Cavalier of Dawn": ["removal"],
        "Treasury Thrull": [],
        "Emergency Weld": [],
        "Ragamuffin Raptor": [],
        "Repair and Recharge": ["ramp"],
        "Harnessed Snubhorn": ["damage"],
        "Seedship Broodtender": [],
        "The Eldest Reborn": ["removal"],
        "Archenemy's Charm": ["removal", "targets_yours"],
        "Groundskeeper": [],
        "Brotherhood Outcast": [],
        "Kirri, Talented Sprout": [],
        "Tomb Fortress": ["ramp"],
        "Needle Drop": ["damage", "draw"],
        "Swift Demise": ["damage"],
        "Namazu Trader": ["ramp"],
        "Beetle-Headed Merchants": ["draw"],
        "Swarm Culler": ["draw"],
        "Comet Crawler": [],
        "Automated Warfare System": ["draw"],
        "Killer Service": [],
        "Cerebral Download": ["draw"],
        "Spider-Man Noir": [],
        "Lydia Frye": [],
        "Ohran Viper": ["damage", "draw"],
        "Idolized": [],
    }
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
