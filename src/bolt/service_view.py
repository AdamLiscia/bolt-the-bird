"""One seat's view of an engine game in the shape docs/api.md describes (the Bolt service's game state).

The engine's observation already hides the opponent's hand and library; this turns it into names,
stable object ids and readable move labels. No game logic here.
"""

import os
import re

import bolt_engine as be

# One card set per service process (BOLT_SET, default FDN; the Tarkir service runs with TDM).
SET = os.environ.get("BOLT_SET", "FDN").upper()
_NAMES = be.card_names() if SET == "FDN" else be.card_names(SET)
COLORS = ("White", "Blue", "Black", "Red", "Green")  # the engine's Mode index for ChooseColor (WUBRG)
LAND_TYPES = ("Plains", "Island", "Swamp", "Mountain", "Forest")  # the Mode index for ChooseBasicLandType
SACRIFICE_FOR_MANA = {"Treasure"}  # tokens whose mana ability sacrifices them
# Every 3+ seat game's view carries this (docs/api.md, Multiplayer): cards whose "opponent" wording the engine
# still reads as the one opponent of a 2-player game until phase 2 fixes them.
MP_NOTE = "Multiplayer preview."
ATTACK_PURPOSES = ("AttackTarget", "Attack", "attack")  # ChooseOpponent's purpose when it picks whom to attack


FACE_DOWN = -2  # the engine's card number for a face-down permanent the viewer can't see (manifest dread)


# `Action::CastFromGraveyardAs`'s number for Serra Paragon's permission: bolt-core game.rs
# `PARAGON_CAST` (pool-grow cast id registry: ~/bolt-handoff/merger/pool_grow/cast_ids.md).
PARAGON_CAST = 10
# ... and The Tomb of Aclazotz's (`TOMB_CAST`, same registry).
TOMB_CAST = 12
# ... and Rivaz of the Claw's (`RIVAZ_CAST`, same registry).
RIVAZ_CAST = 11


def name(card_index: int) -> str:
    if card_index == FACE_DOWN:
        return "Face-down creature"
    return _NAMES[card_index]


def _obj(pair) -> dict:
    i, c = pair[0], pair[1]
    return {"id": i, "name": name(c), "card_id": c}


def _label(kind: str, cards: list, nums: tuple, me: int, values: tuple) -> str:
    c = cards[0] if cards else ""
    c2 = cards[1] if len(cards) > 1 else ""
    a, b, _c = values
    simple = {"Keep": "Keep hand", "Mulligan": "Mulligan", "PassPriority": "Pass", "FinishAttacks": "Done attacking",
              "ResetBlocks": "Reset blocks", "FinishBlocks": "Done blocking", "Yes": "Yes", "No": "No"}  # fmt: skip
    if kind in simple:
        return simple[kind]
    if kind == "TargetPlayer":
        return "Target yourself" if a == me else "Target opponent"
    if kind == "ChoosePlayer":  # multiplayer: a seat, 0-based
        return "Choose yourself" if a == me else f"Choose player {a + 1}"
    if kind == "AttackPlayer":  # multiplayer combat: (creature, seat 0-based)
        return f"Attack player {b + 1} with {c}"
    if kind == "TapForMana":
        if b == 6:  # Liliana of the Dark Realms' emblem on a Swamp
            return f"Tap {c} for {{B}}{{B}}{{B}}{{B}}"
        sym = "WUBRGC"[b] if 0 <= b <= 5 else "C"
        verb = "Sacrifice" if c in SACRIFICE_FOR_MANA else "Tap"
        return f"{verb} {c} for {{{sym}}}"
    if kind == "Mode":
        return f"Choose mode {a + 1}"
    if kind == "Amount":
        return f"Choose {a}"
    if kind == "CastOmen" and " // " in c:  # an Omen's or a split card's second half, by its name
        return f"Cast {c.split(' // ', 1)[1]}"
    n = nums[0] if nums else None
    if kind == "AttackPlaneswalker" and c2 in BATTLES:  # a battle is attacked the way a planeswalker is
        return f"Attack the battle {c2} with {c}"
    if kind == "CastModal" and n == 1 and " // " in c:  # a modal double-faced card's back face
        return f"Cast {c.split(' // ', 1)[1]}"
    if kind == "CastAlternative" and (alt := alt_cost_label(c)):
        return alt
    if kind == "CastFromGraveyardAs" and n == 5:  # KARADOR_CAST: Karador's once-each-turn creature
        return f"Cast {c} from your graveyard (Karador)"
    if kind == "CastFromGraveyardAs" and n == 6:  # YAWGMOTH_CAST: Yawgmoth's Will's permission
        return f"Cast {c} from your graveyard (Yawgmoth's Will)"
    if kind == "CastFromGraveyardAs" and n == 7:  # DISSIDENT_CAST: from exile, removing counters
        return f"Cast {c} from exile (Dawnhand Dissident, removing three counters)"
    if kind == "CastFromGraveyardAs" and n == 8:  # DISTURB_CAST: its back face, for its disturb cost
        return f"Cast {c.split(' // ', 1)[-1]} from your graveyard with disturb"
    if kind == "CastFromGraveyardAs" and n == 9:  # KESS_CAST: Kess's once-each-turn instant or sorcery
        return f"Cast {c} from your graveyard (Kess, exiled after)"
    if kind == "CastFromGraveyardAs" and n == PARAGON_CAST:  # Serra Paragon's once-each-turn spell
        return f"Cast {c} from your graveyard (Serra Paragon)"
    if kind == "CastFromGraveyardAs" and n == TOMB_CAST:  # The Tomb of Aclazotz's creature spell
        return f"Cast {c} from your graveyard (The Tomb of Aclazotz, with a finality counter)"
    if kind == "CastFromGraveyardAs" and n == RIVAZ_CAST:  # Rivaz of the Claw's once-each-turn Dragon
        return f"Cast {c} from your graveyard (Rivaz of the Claw)"
    return {
        "Bottom": f"Put {c} on the bottom", "PlayLand": f"Play {c}", "Cast": f"Cast {c}",
        "CastKicked": f"Cast {c} (kicked)", "CastWith": f"Cast {c} using {c2}",
        "CastFlashback": f"Cast {c} with flashback", "CastModal": f"Cast {c} (mode {(n or 0) + 1})",
        "CastAlternative": f"Cast {c} (alternative cost)", "CastX": f"Cast {c} with X = {n}",
        "CastFromGraveyard": f"Cast {c} from your graveyard",
        "CastHarmonize": f"Cast {c} with harmonize, tapping {c2}",
        "CastOmen": f"Cast {c}'s Omen",
        "CastFromGraveyardAs": f"Cast {c} from your graveyard (option {(n or 0) + 1})",
        "Activate": f"Activate {c} (ability {(n or 0) + 1})",
        "ActivateWith": f"Activate {c} (ability {(n or 0) + 1}), using {cards[-1] if len(cards) > 1 else ''}",
        "ActivateX": f"Activate {c} with X = {(b % 256) if b >= 0 else 0}",
        "Loyalty": f"{c}: loyalty ability {(n or 0) + 1}", "Attack": f"Attack with {c}",
        "AttackPlaneswalker": f"Attack {c2} with {c}", "Block": f"Block {c2} with {c}",
        "Target": f"Target {c}", "Pick": f"Choose {c}", "Discard": f"Discard {c}",
    }.get(kind, kind)  # fmt: skip


def _oracle_rows() -> list:
    from pathlib import Path

    path = Path(__file__).resolve().parents[2] / "assets" / f"{SET}_oracle.json"
    try:
        from .cards import oracle_rows

        path.stat()
        return oracle_rows(SET)  # with grown cards (pool-grow)
    except (OSError, ValueError):
        return []


_ROWS = _oracle_rows()
ORACLE = {c["name"]: c.get("oracle_text") or "" for c in _ROWS}
BACKS = {c["name"]: c["back"]["name"] for c in _ROWS if c.get("back")}  # double-faced card -> back face name
BATTLES = {c["name"] for c in _ROWS if c.get("type_line", "").startswith("Battle")}  # attackable like a planeswalker


_ALT_COST = re.compile(r"^(Prototype|Warp|Morph|Cleave|Freerunning) ((?:\{[^}]+\})+)(?: \u2014 (\d+)/(\d+))?", re.M)


def alt_cost_label(card_name: str) -> str | None:
    """A CastAlternative label that names the cost (the page gets no oracle text): "Cast Cradle Clearcutter with
    its prototype cost ({2}{G}, 1/3)". " with" right after the name keeps the page's log pattern
    /^Cast (.+?)( with| \\(|$)/ finding the card. None for the rest (Phyrexian life): "(alternative cost)"."""
    m = _ALT_COST.search(ORACLE.get(card_name, ""))
    if not m:
        return None
    kw, cost, p, t = m.groups()
    if kw == "Prototype":
        size = f", {p}/{t}" if p else ""
        return f"Cast {card_name} with its prototype cost ({cost}{size})"
    if kw == "Morph":  # face down as a 2/2 for {3} (CR 702.37); the morph cost turns it face up later
        return f"Cast {card_name} with morph, face down for {{3}} (turn it up for {cost})"
    return f"Cast {card_name} with {kw.lower()} ({cost})"


def mode_text(card_name: str, m: int) -> str | None:
    """The rules text of a modal spell's mode `m` (0-based): its m-th "•" line, for a plain "Choose one —"
    card, so a player can tell "Exile all creatures" from the other modes. None where the engine's modes
    may not follow the bullets (choose two or more, entwine, escalate, spree, split and double-faced cards)."""
    text = ORACLE.get(card_name, "")
    if " // " in card_name or "Choose one —" not in text:
        return None
    if any(w in text for w in ("Entwine", "Escalate", "Spree", "choose both", "choose one or more")):
        return None
    after = text.split("Choose one —", 1)[1].split("\n")
    bullets = []
    for line in after[1:] if after and not after[0].strip() else after:
        if not line.startswith("•"):
            break
        bullets.append(line.lstrip("• ").strip())
    return bullets[m] if 0 <= m < len(bullets) else None


def _back_images() -> dict:
    """assets/{SET}_back_images.json (scripts/cmd_card_images.py): each double-faced card's direct back-face image."""
    import json
    from pathlib import Path

    try:
        return json.loads((Path(__file__).resolve().parents[2] / "assets" / f"{SET}_back_images.json").read_text())
    except (OSError, ValueError):
        return {}


BACK_IMAGES = _back_images()


def back_image(card_name: str) -> str:
    """Scryfall's image of a double-faced card's back face: the direct cards.scryfall.io link from BACK_IMAGES, else
    the by-name API link with face=back (a rate-limited API call and a redirect per image)."""
    if card_name in BACK_IMAGES:
        return BACK_IMAGES[card_name]
    import urllib.parse

    q = urllib.parse.urlencode({"exact": card_name, "format": "image", "version": "normal", "face": "back"})
    return f"https://api.scryfall.com/cards/named?{q}"


def _ref(pair) -> dict:
    """An engine (object id, card number) pair as {id, name, card_id}."""
    return {"id": pair[0], "name": name(pair[1]), "card_id": pair[1]}


def _subject(dec: dict) -> tuple[int | None, str]:
    """The card a decision is about (the one being looked at, tucked or protected), else ""."""
    if dec.get("cards"):
        c = dec["cards"][0]
        return c[0], name(c[1])
    if dec.get("card"):
        return dec["card"][0], name(dec["card"][1])
    return None, ""


def _source_name(dec: dict) -> str:
    if dec.get("source"):
        return name(dec["source"][1])
    return name(dec["card"][1]) if dec.get("card") else ""


def _decision_label(dec: dict, kind: str, value: int, card_name: str) -> str | None:
    """A readable label for a move inside a resolving decision, or None to keep the generic one."""
    d = dec.get("kind")
    src = _source_name(dec)
    _, subject = _subject(dec)
    card = name(dec["card"][1]) if dec.get("card") else ""
    if kind == "Amount":
        if d == "ChooseCastX":
            return f"Cast {card} with X = {value}" if card else f"X = {value}"
        if d == "ChooseLoyaltyX":
            return f"{src}: \u2212X with X = {value}" if src else f"X = {value}"
        if d == "PayXDamage":
            return "Don't pay" if value == 0 else f"Pay {{{value}}}: {value} damage" + (f" ({src})" if src else "")
        if d == "PayXDrawX":
            if value == 0:
                return "Don't pay"
            word = "card" if value == 1 else "cards"
            return f"Pay {{{value}}}: draw {value} {word}" + (f" ({src})" if src else "")
        if d == "ChooseDelve":
            word = "card" if value == 1 else "cards"
            return f"Delve: exile {value} {word} from your graveyard" + (f" ({card})" if card else "")
        if d == "GitrogLandCount":
            if value == 0:
                return "Put no lands onto the battlefield"
            word = "land" if value == 1 else "lands"
            return f"Put {value} {word} from your hand onto the battlefield tapped"
        if d == "ChooseNumber":
            return f"{card}: choose {value}" if card else f"Choose {value}"
        if d == "ChooseKickCount":
            times = "once" if value == 1 else f"{value} times"
            return f"Kick {card} {times}" if card else f"Kick {times}"
        if d == "LpEcPipsAsLife":  # lane EC: K'rrik's {B} or Phyrexian pips, mana or 2 life each
            pip = "Phyrexian" if dec.get("phyrexian") else "{B}"
            if value == 0:
                return f"Pay every {pip} pip with mana" + (f" ({card})" if card else "")
            word = "pip" if value == 1 else "pips"
            return f"Pay {2 * value} life for {value} {pip} {word}" + (f" ({card})" if card else "")
        if d == "PayAnyAmountForTokens":
            return f"Pay {value} mana ({value} Squirrels)" if value else "Pay nothing"
        return None
    kinds = ("+1/+1", "-1/-1", "stun", "incubation", "soul", "revival", "fellowship", "bait")
    kinds += ("quest", "its own kind of", "slime", "time", "shield", "loyalty", "lore")
    if d in ("ChooseCounterKind", "MoveCounterKind") and kind == "Mode":
        verb = "Another" if d == "ChooseCounterKind" else "Move a"
        return f"{verb} {kinds[value]} counter" if 0 <= value < len(kinds) else None
    if d == "LandFromHandElseDraw" and kind == "No":
        return "Don't put a land: draw a card"
    if d == "LpPaReselectAttack" and kind == "ChoosePlayer":  # Portal Mage (lane PA), seats 0-based
        return f"{card}: attack player {value + 1} instead" if card else f"Attack player {value + 1} instead"
    if d == "LpPbAsk" and kind == "ChoosePlayer" and dec.get("why") == "SecretVotePlayer":
        return f"Vote for player {value + 1}"  # secret council (Círdan the Shipwright, lane PD)
    if d == "LpPdVerdantPlace" and kind == "ChoosePlayer":  # Verdant Mastery (lane PD), seats 0-based
        return f"Give {card} to player {value + 1}" if card else f"Give it to player {value + 1}"
    if d == "LpPbAsk" and kind == "ChoosePlayer" and dec.get("why") in _GLUNTCH:  # Gluntch (pool-grow PD)
        return f"Player {value + 1} {_GLUNTCH[dec['why']]}"
    if d == "MaMyriadAttack" and kind == "ChoosePlayer":  # lane MA: the player, not a planeswalker
        return (
            f"{src}: the myriad copy attacks player {value + 1}"
            if src
            else f"The myriad copy attacks player {value + 1}"
        )
    if d == "MaNotionThief" and kind == "ChoosePlayer":  # lane MA: whose Notion Thief draws instead
        return f"Player {value + 1}'s Notion Thief draws instead"
    if d == "LpPbAsk" and kind == "ChoosePlayer":  # assist (Game Plan): the helper
        return f"Ask player {value + 1} to help pay (assist)"
    if d in ("ChooseOpponent", "ChoosePlayer") and kind == "ChoosePlayer":  # multiplayer, seats 0-based
        if dec.get("purpose") == "AttackTarget":
            return f"Attack player {value + 1}"
        return f"{src}: choose player {value + 1}" if src else f"Choose player {value + 1}"

    if d == "RemoveCountersForCast" and kind == "Mode":
        opts = dec.get("options", [])
        if not 0 <= value < len(opts):
            return None
        (_, cid), k = opts[value]
        what = kinds[k] if 0 <= k < len(kinds) else "a"
        return f"Remove a {what} counter from {name(cid)} (to cast {card})"
    if d == "PayWithObjects" and dec.get("waterbend") and kind in ("Yes", "No"):  # the Unagi's ward
        return "Pay the rest with mana" if kind == "Yes" else "Don't pay (it's countered)"
    if d == "AdNauseamAgain" and kind in ("Yes", "No"):
        return "Reveal another card (Ad Nauseam)" if kind == "Yes" else "Stop (Ad Nauseam)"
    if d == "Proliferate":
        if kind == "Pick":
            return f"Proliferate: {card_name}"
        if kind == "Mode":
            return "Proliferate: player " + str(value + 1)
        if kind == "Yes":
            return "Done choosing (proliferate)"
    if kind == "Mode":
        if d == "LpPbAsk" and dec.get("why") == "G5Pick":  # Patriarch's Bidding (pool-grow r5)
            opts = dec.get("options", [])
            return f"Choose {opts[value]} (Patriarch's Bidding)" if 0 <= value < len(opts) else None
        if d == "LpPbAsk" and dec.get("why") == "G13Pick":  # pool-grow r13
            if dec.get("g13") == "PayLife":  # Plague of Vermin
                return f"Pay {value} life (Plague of Vermin)" if value else "Pay no life (Plague of Vermin)"
            opts = dec.get("options", [])
            if not 0 <= value < len(opts):
                return None
            t = f"Choose {opts[value]}" if opts[value] else "Choose a type no creature has"
            return t + " (Kindred Dominance)"
        if d == "LpJnTokensInstead" and 0 <= value < 3:  # Jinnie Fay, Jetmir's Second (lane JN)
            n = dec.get("n", 0)
            s = "" if n == 1 else "s"
            return (
                f"Keep the {n} token{s}",
                f"Create {n} 2/2 green Cat token{s} with haste instead",
                f"Create {n} 3/1 green Dog token{s} with vigilance instead",
            )[value]
        if d == "VividColor" and 0 <= value < 5:
            return f"It counts as {COLORS[value]} (Sanar)"
        if d == "ChooseColor" and 0 <= value < 5:
            return f"{src}: choose {COLORS[value]}"
        if d == "ChooseBasicLandType" and 0 <= value < 5:
            return f"{src}: choose {LAND_TYPES[value]}"
        if d == "ChooseCreatureType" and 0 <= value < len(dec.get("options", [])):
            return f"{src}: choose {dec['options'][value]}"
        if d == "LpVPactCreatureType" and 0 <= value < len(dec.get("options", [])):
            return f"Pact of the Serpent: choose {dec['options'][value]}"
        if d == "ReanimateAllOfType" and 0 <= value < len(dec.get("options", [])):
            return f"Return all {dec['options'][value]} creature cards from your graveyard"
        if d == "KindredSummonsType" and 0 <= value < len(dec.get("options", [])):
            return f"Kindred Summons: choose {dec['options'][value]}"
        if d == "ChooseDamageRoll" and value in (0, 1) and len(dec.get("rolls", [])) == 2:
            r = dec["rolls"]
            return f"{r[value]} damage to each creature, {r[1 - value]} tokens"
        if d == "ChooseLandFace" and value in (0, 1):
            faces = (src or "").split(" // ")
            face = faces[value] if len(faces) == 2 else ("its front", "its back")[value]
            return f"Play it as {face}"
        if d == "ManaOfOneColor" and 0 <= value < 5:
            return f"Add {dec.get('n', 1)} {COLORS[value].lower()} mana"
        if d == "ManaOfOneColorForBigSpells" and 0 <= value < 5:
            return f"Add {dec.get('n', 1)} {COLORS[value].lower()} mana (only for spells with mana value {dec.get('min_mv', 4)}+)"
        if d == "ProtectionColor" and 0 <= value < 5 and src == "Skrelv, Defector Mite":
            return f"Hexproof from {COLORS[value].lower()}, unblockable by {COLORS[value].lower()}"
        if d == "ProtectionColor" and 0 <= value < 5:
            return f"Protection from {COLORS[value].lower()}"
        if d == "ProtectionColorOrColorless" and 0 <= value < 6:
            return "Protection from " + (COLORS[value].lower() if value < 5 else "colorless")
        if d == "ChooseCardType" and 0 <= value < 7:
            kinds = ("artifacts", "creatures", "enchantments", "instants", "lands", "planeswalkers", "sorceries")
            return f"{src or 'It'}: protection from {kinds[value]}"
        if d == "ProtectionCardType" and 0 <= value < 7:
            kinds = ("artifacts", "creatures", "enchantments", "instants", "lands", "planeswalkers", "sorceries")
            return f"Protection from {kinds[value]}"
        if d == "ChooseEnterMode" and src == "Saskia the Unyielding" and value in (0, 1):
            return "Saskia: choose " + ("your opponent" if value == 0 else "yourself")

        if d == "PumpOrShrink" and value in (0, 1):
            sign = "+" if value == 0 else "\u2212"
            n = dec.get("n", "X")
            return f"{card or 'It'} gets {sign}{n}/{sign}{n} until end of turn"
        if d == "Riot" and value in (0, 1):
            return f"{card or 'It'}: riot, " + ("a +1/+1 counter" if value == 0 else "haste")
        if d == "TargetToSource":
            return f"Change target {value + 1} to {src or 'this creature'}"
        if d == "ChooseDungeon" and 0 <= value < len(dec.get("options", [])):
            return f"Venture into {dec['options'][value]}"
        if d == "ChooseRoom" and 0 <= value < len(dec.get("options", [])):
            return f"Venture into the room {dec['options'][value]}"
        return None
    if kind == "Cast" and d == "Search":  # Panglacial Wurm, cast from the library mid-search
        return f"Cast {card_name}"
    if kind == "Pick" and d == "SacrificeAnotherGainDraw":
        return f"Sacrifice {card_name} (gain life and draw equal to its power)"
    if kind == "Pick" and d == "ReturnLandOrSacrifice":
        return f"Return {card_name} to your hand"
    if kind == "No" and d == "ExileYoursUntilLeaves":
        return "Exile no more permanents"
    if kind == "No" and d == "UntapLandsUpTo":
        return "Untap no more lands"
    if kind == "No" and d == "ReturnLandOrSacrifice":
        return f"Sacrifice {src} instead" if src else "Sacrifice it instead"
    if kind == "Pick" and d == "LpAReturnUntappedOrSacrifice":  # Karoo (lane A)
        return f"Return {card_name} to your hand"
    if kind == "No" and d == "LpAReturnUntappedOrSacrifice":
        return f"Sacrifice {src} instead" if src else "Sacrifice it instead"
    if kind == "No" and d == "LpOPutTwoCounters":  # Agitator Ant, Orzhov Advokist (lane O)
        return "Don't put counters on a creature"
    if d == "LpTaxPhyrexianPip" and kind in ("Yes", "No"):  # Norn's Annex (lane TAX)
        who = f" to attack with {name(dec['attacker'][1])}" if dec.get("attacker") else ""
        return f"Pay 2 life for {{W/P}}{who}" if kind == "Yes" else f"Pay {{W}} for {{W/P}}{who}"
    if kind == "Pick":
        verb = {"SacrificeCreatures": "Sacrifice", "SacrificeAnother": "Sacrifice", "Search": "Take",
                "LookPick": "Take", "KeepOfType": "Keep", "ScryOrder": "Put on top:", "GenesisPick": "Put onto the battlefield:", "PutPicksOntoBattlefield": "Put onto the battlefield:", "LandFromHandTapped": "Put onto the battlefield tapped:",
                "DistributeCounters": "Put a +1/+1 counter on", "ManifestDread": "Manifest", "TurnFaceUp": "Turn face up:",
                "PickVoidCard": "Play free this turn:", "ReturnOwnCreatureOfColor": "Return to its owner's hand:", "CacheGrabPick": "Put into your hand:", "MoveCounterFrom": "Move a +1/+1 counter onto", "ExpropriatePick": "Gain control of", "LandFromHand": "Put onto the battlefield:",
                "PickDiscard": "Make them discard", "EnterAsCopy": f"{card or 'It'} enters as a copy of"}.get(d)  # fmt: skip
        verb = verb or {"CreaturesFromHandUpTo": "Put onto the battlefield:", "PermanentsFromHandUpTo": "Put onto the battlefield:", "ReturnOwnPermanent": "Return", "SearchToGraveyardCounter": "Put into your graveyard:"}.get(d)  # fmt: skip
        verb = verb or {"KeepNonlandOfType": "Keep", "HandToBottom": "Put on the bottom:", "SacrificeAnyNumber": "Sacrifice", "SacrificeCreatureOrPlaneswalkerEach": "Sacrifice", "ReturnAnotherPermanentCard": "Return to your hand:", "BasicsTappedUpTo": "Put onto the battlefield tapped:", "SignalTheClans": "Reveal", "BraidsSacrifice": "Sacrifice", "BraidsOpponent": "Sacrifice"}.get(d)  # fmt: skip
        verb = verb or {"ConniveDiscard": "Discard (connive):"}.get(d)
        verb = verb or {"LandOrCreatureFromHandTapped": "Put onto the battlefield tapped:"}.get(d)
        verb = verb or {"ExiledWithToGraveyard": "Put into its owner's graveyard:"}.get(d)
        verb = verb or {"ExiledWithToBattlefieldFinality": "Put onto the battlefield (finality, haste):"}.get(d)
        verb = verb or {"VowCreature": "Put a vow counter on (sacrifice the rest):", "DiscardOrLoseLife": "Discard"}.get(d)  # fmt: skip
        verb = verb or {"SacrificeOfType": "Sacrifice", "RevealedCreatureOnto": "Put onto the battlefield:"}.get(d)  # fmt: skip
        verb = verb or {"SacrificeAnotherPermanent": "Sacrifice", "TakeMilledCard": "Put into your hand:"}.get(d)
        verb = verb or {"ReturnSharingType": "Return to its owner's hand:", "ExileOwnPermanent": "Exile"}.get(d)
        verb = verb or {"UntapOwnCreature": "Untap"}.get(d)
        verb = verb or {"LandFromHandElseDraw": "Put onto the battlefield (or draw):"}.get(d)

        verb = verb or {"UntapOwnCreature": "Untap", "UntapLandsUpTo": "Untap"}.get(d)
        verb = verb or {"ChooseTwoCreatures": "Choose (Spry and Mighty):"}.get(d)
        verb = verb or {"ExileYoursUntilLeaves": "Exile (until it leaves the battlefield):"}.get(d)
        verb = verb or {"PutFromOpponentsTop": "Put onto the battlefield under your control:"}.get(d)
        verb = verb or {"ExileUntilYourNextUpkeep": "Exile until your next upkeep:"}.get(d)
        verb = verb or {"CastFromGraveyardThisTurn": "You may cast this turn (then exile it):"}.get(d)
        verb = verb or {"TakeTwoBottomRest": "Put into your hand:"}.get(d)
        verb = verb or {"SacrificeDiscardOrLoseLife": "Sacrifice (or discard, from your hand):"}.get(d)
        verb = verb or {"ReanimateTotalManaValue": "Put onto the battlefield under your control:"}.get(d)
        verb = verb or {"SacrificeNontokenCreatureEach": "Sacrifice"}.get(d)
        verb = verb or {"SacrificeNontokenCreatureOrPlaneswalker": "Sacrifice"}.get(d)
        verb = verb or {"VividExile": "Exile (you may cast it this turn):"}.get(d)
        verb = verb or {"EscapeExile": "Exile (for its escape cost):"}.get(d)
        verb = verb or {"DiscardCardsForCost": "Discard (for its cost):"}.get(d)
        verb = verb or {"SacrificeNontokenArtifact": "Sacrifice", "ExileThreeForFood": "Exile (three for a Food):"}.get(d)  # fmt: skip
        verb = verb or {"SylvanPick": "Choose (pay 4 life or put it back):"}.get(d)
        verb = verb or {"CrewTap": "Also tap (to crew or saddle):"}.get(d)
        verb = verb or {"Dredge": "Dredge instead of drawing:"}.get(d)
        verb = verb or {"ReturnCreatureInsteadOfDraw": "Return to the battlefield instead of drawing:"}.get(d)
        verb = verb or {"GemstoneCaverns": "Exile from your hand:"}.get(d)
        verb = verb or {"ExchangeCreaturesPick": "Exchange control of:"}.get(d)
        verb = verb or {"SacrificeSaddler": "Sacrifice (it saddled the Mount):"}.get(d)
        verb = verb or {"ChooseCreatureForTrigger": f"{src or 'It'}: choose"}.get(d)
        verb = verb or {"CopyOneFromGraveyardBatch": "Create a token copy of"}.get(d)
        verb = verb or {"GitrogLandPick": "Put onto the battlefield tapped:"}.get(d)
        verb = verb or {"RemoveCountersFromOthers": "Remove a counter from"}.get(d)
        verb = verb or {"ImprintNonartifactNonland": "Exile (imprint):", "DiscardLandOrGraveyard": "Discard (it stays):"}.get(d)  # fmt: skip
        verb = verb or {"SacrificeCreaturesForCost": "Sacrifice (for the cost):"}.get(d)
        verb = verb or {"GrowSacrificeArtifactsForCost": "Sacrifice (for the cost):"}.get(d)  # pool-grow
        verb = verb or {"GrowUntapOneNonbasic": "Untap (the one nonbasic land):"}.get(d)  # Winter Moon
        verb = verb or {"TapNamedForCost": "Tap (for the cost):"}.get(d)
        if d == "PayWithObjects" and dec.get("waterbend"):
            verb = "Tap (waterbend, pays {1}):"
        verb = verb or {"PayWithObjects": "Choose (for the cost):"}.get(d)
        verb = verb or {"SacrificeLandToCopy": "Sacrifice (and copy the spell):"}.get(d)
        verb = verb or {"ExhumePick": "Put onto the battlefield:"}.get(d)
        verb = verb or {"SacrificeNontokenEnchantment": "Sacrifice"}.get(d)
        if d == "KeepOne":
            verb = "Keep (the rest return to hand):" if dec.get("bounce") else "Keep (sacrifice the rest):"
        verb = verb or {"SearchDifferentNames": "Find (a different name):"}.get(d)
        if d == "SplitFoundCards":
            verb = "Put into their hand:" if dec.get("to_hand") else "Put into their graveyard:"
        if d == "IterationPick":
            verb = "Put into your hand:" if dec.get("to_hand") else "Put on the bottom:"
        verb = verb or {"ChooseRingBearer": "Choose as your Ring-bearer:"}.get(d)
        verb = verb or {"AttachAura": "Attach"}.get(d)
        verb = verb or {"AuraEntersAttachedTo": "Attach the Aura to"}.get(d)
        verb = verb or {"ExiledAuraEntersAttachedTo": "Attach the Aura to"}.get(d)
        verb = verb or {"GraveyardAuraEntersAttachedTo": "Attach the Aura to"}.get(d)
        verb = verb or {"SearchOpponentLibraryCreature": "Put onto the battlefield under your control:"}.get(d)
        verb = verb or {"LpPGraveyardPick": "Put onto the battlefield under your control:"}.get(d)
        verb = verb or {"LpHAppreciationSearch": "Find (a different name):"}.get(d)
        verb = verb or {"LpHAppreciationOpponentChooses": "Shuffle into their library:"}.get(d)
        verb = verb or {"LpHGenesisPick": "Put onto the battlefield:"}.get(d)
        verb = verb or {"LpHRescuerPick": "Return to the battlefield:"}.get(d)
        verb = verb or {"ExileBlueCardsForCost": "Exile for {2} less:"}.get(d)
        verb = verb or {"LpGRealmsSearch": "Find (a different name):"}.get(d)
        verb = verb or {"LpGRealmsOpponentChooses": "Put into their graveyard:"}.get(d)
        verb = verb or {"LpUBolster": "Bolster (put the counters on):"}.get(d)
        verb = verb or {"LpUScionSearch": "Put into your graveyard (and copy it):"}.get(d)
        verb = verb or {"DiscardThenIfInstantOrSorcery": "Discard"}.get(d)
        verb = verb or {"CreatureFromHandAttackingMaxMv": "Put onto the battlefield attacking:"}.get(d)
        verb = verb or {"PermanentFromHandMaxMv": "Put onto the battlefield:"}.get(d)
        verb = verb or {"PermanentFromHandMvAtMost": "Put onto the battlefield:"}.get(d)
        verb = verb or {"ExileCardFromHand": "Exile from your hand:"}.get(d)
        verb = verb or {"SacrificeLands": "Sacrifice"}.get(d)
        verb = verb or {"SacrificeTwoUntappedLands": "Sacrifice (for Scorched Ruins):"}.get(d)
        verb = verb or {"ExploreVastlands": "Reveal and put into your hand:"}.get(d)
        verb = verb or {"SacrificeLandsDraw": "Sacrifice (draw a card)"}.get(d)
        verb = verb or {"SacrificeGreatestMv": "Sacrifice"}.get(d)
        verb = verb or {"EachSacrificesCreatureOrPlaneswalker": "Sacrifice"}.get(d)
        verb = verb or {"EachSacrificesXCreatures": "Sacrifice"}.get(d)
        verb = verb or {"KeepNonlandOfTypeFor": "Keep", "OpponentSacrificesOfKind": "Sacrifice"}.get(d)
        verb = verb or {"SecretlyChooseCreature": "Secretly choose (to be sacrificed):"}.get(d)
        verb = verb or {"SacrificeOfSubtype": "Sacrifice"}.get(d)
        verb = verb or {"MaySacrificeLand": "Sacrifice", "MaySacrificeArtifactOrCreature": "Sacrifice"}.get(d)  # fmt: skip
        verb = verb or {"NameCardInLibrary": "Name"}.get(d)
        verb = verb or {"ChooseExiledToPlay": "You may play until the end of your next turn:"}.get(d)
        verb = verb or {"SacrificeNontokenCreatureOrLoseLife": "Sacrifice"}.get(d)
        verb = verb or {"SearchLibraryOrGraveyardInstantOrSorcery": "Put into your hand:"}.get(d)
        if d == "DiscardMayCastFree":
            verb = "Discard (you may cast it free)" if dec.get("free") else "Discard"
        verb = verb or {"MoveAuraTo": "Attach the Aura to"}.get(d)
        verb = verb or {"CreatureFromHandAttacking": "Put onto the battlefield attacking:"}.get(d)
        verb = verb or {"PatronOfChaosSacrifice": "Sacrifice (one of two):"}.get(d)
        verb = verb or {"ExileFromHandUntilSourceLeaves": "Exile until it leaves:"}.get(d)
        verb = verb or {"BlightCreature": f"Blight {dec.get('n', 1)} (-1/-1 counters on):"}.get(d)
        verb = verb or {"UpkeepGainLandsOrSacrifice": "Gain control of (cumulative upkeep):"}.get(d)
        verb = verb or {"Devour": "Devour (sacrifice):"}.get(d)
        verb = verb or {"LpWSacrificeMoreCreatures": "Also sacrifice (one more copy):"}.get(d)
        verb = verb or {"LpRCountersLifelinkUpToOne": "Two +1/+1 counters and lifelink on"}.get(d)
        verb = verb or {"LpRReturnCreatureCardsUpTo": "Return to your hand:"}.get(d)
        verb = verb or {"LpRPutExiledCreature": "Put onto the battlefield under your control:"}.get(d)
        verb = verb or {"LpRSacrificeSwamp": "Sacrifice (for Lake of the Dead):"}.get(d)
        verb = verb or {"LpFUnattach": "Unattach (tap its creature, indestructible):"}.get(d)
        verb = verb or {"LpFAttachAnyNumber": "Attach", "LpFAttachEach": "Attach it to"}.get(d)
        verb = verb or {"LpFEquipmentFromHand": "Put onto the battlefield:"}.get(d)
        verb = verb or {
            "LpAReclaimerTheirs": "Choose (Dawnbreak Reclaimer):",
            "LpAReclaimerYours": "Choose (Dawnbreak Reclaimer):",
        }.get(d)
        verb = verb or {"LpOPutTwoCounters": "Put two +1/+1 counters on"}.get(d)
        verb = verb or {"LpOChoosePermanentForDamage": "Deal this turn's damage to you and yours to"}.get(d)
        verb = verb or {"LpClAttachEquipment": "Attach to Yuffie:"}.get(d)
        verb = verb or {"LpNsFeatherCopies": "Copy the spell (pay {2}) targeting"}.get(d)
        verb = verb or {"LpGuRevealArtifacts": "Reveal (adds {C}{C}):", "LpGuTapMyr": "Tap (Myr Battlesphere):"}.get(d)
        verb = verb or {"LpGuArtifactFromHand": "Put onto the battlefield:"}.get(d)
        verb = verb or {"LpPbPlayerOrPlaneswalker": "Deal the damage to"}.get(d)  # Vial Smasher
        verb = verb or {"LpPaReselectAttack": "Attack instead:"}.get(d)
        if d == "LpPdVerdantPlace":  # Verdant Mastery (lane PD)
            verb = {0: "Put onto the battlefield tapped under an opponent's control:"}.get(
                dec.get("stage"), "Put onto the battlefield tapped under your control:"
            )
        verb = verb or {"MaMyriadAttack": "The myriad copy attacks"}.get(d)  # lane MA: a planeswalker
        if d == "LpPbAsk":  # Mogis: the creature to sacrifice; cipher: the creature to encode on
            verb = {
                "CipherOnto": "Encode the card on",
                "TapToDraw": "Tap (draw a card):",
                "KeeneGate": "Put onto the battlefield:",
                "GrowTalentSacrifice": "Sacrifice (Scavenger's Talent):",
                "GrowTalentReturn": "Return (with a finality counter):",
                "GrowCounterOnto": "Put a +1/+1 counter on",
                "W4Legend": "Keep (legend rule):",  # core-w4-legend: the legend you keep, not one you sacrifice
                "G5Pick": {  # pool-grow round 5: what the pick is for (`g5`)
                    "LibraryToBattlefield": "Put onto the battlefield:",
                    "HandToBattlefield": "Put onto the battlefield:",
                    "ShowAndTell": "Put onto the battlefield:",
                    "BounceOne": "Return to its owner's hand:",
                    "IntuitionSearch": "Reveal (Intuition):",
                    "IntuitionGive": "Give to them (the rest go to the graveyard):",
                    "InquisitorExile": "Exile (you may play it for {1} more):",
                }.get(dec.get("g5"), "Choose:"),
                "G13Pick": {  # pool-grow round 13: what the pick is for (`g13`)
                    "GraveyardToHand": "Return to your hand:",
                    "LibraryToHandRestBottom": "Reveal and put into your hand:",
                    "LibraryToHand": "Put into your hand:",
                    "LibraryToBattlefield": "Put onto the battlefield:",
                    "HandToBattlefield": "Put onto the battlefield:",
                    "SpelunkingLand": "Put onto the battlefield:",
                    "RecruitDiscard": "Discard (recruit):",
                    "JaceToken": "Put the loyalty counters on",
                }.get(dec.get("g13"), "Choose:"),
            }.get(dec.get("why"), "Sacrifice")

        if d == "LoseUnless":
            verb = "Sacrifice" if dec.get("sacrifice") else "Discard"
        return f"{verb} {card_name}" if verb else None
    yes = kind == "Yes"
    if d == "LpPdColorsOfChoice" and 0 <= dec.get("x", -1) < 5:  # Scuttlemutt (lane PD), WUBRG
        color = COLORS[dec["x"]]
        who = card or "It"
        return f"{who} becomes {color}" if yes else f"{who} isn't {color}"
    labels = {
        "Surveil": (f"Put {subject} into your graveyard", f"Keep {subject} on top"),
        "Scry": (f"Put {subject} on the bottom", f"Keep {subject} on top"),
        "Endure": (
            f"{src}: put {dec.get('x', 0)} +1/+1 counters on it",
            f"{src}: create a {dec.get('x', 0)}/{dec.get('x', 0)} Spirit token",
        ),
        "Tuck": (f"Put {subject} on top of your library", f"Put {subject} on the bottom"),
        "May": (f"{src}: yes", f"{src}: no"),
        "AcceptTemptingOffer": (f"Accept the tempting offer ({src})", f"Decline the tempting offer ({src})"),
        "MyriadCopy": (
            f"{src}: myriad copy attacking player {dec.get('player', 0) + 1}",
            f"{src}: no copy for player {dec.get('player', 0) + 1}",
        ),
        "LpPaReselectAttack": ("", f"{subject}: keep attacking as it is" if subject else "Keep the attack as it is"),
        "MayPay": (f"Pay {dec.get('cost', '')} ({src})", "Don't pay"),
        "MayPayCopyAttachedElseToken": (
            f"Pay {dec.get('cost', '')}: copy {subject}",
            "Don't pay (create a 1/1 Insect)",
        ),
        "PayOrLoseGame": (
            f"Pay {dec.get('cost', '')} ({src})" if src else f"Pay {dec.get('cost', '')}",
            "Don't pay (you lose the game)",
        ),
        "PayWard": (f"Pay ward {dec.get('cost', '')} for {subject}", f"Don't pay ({subject} is countered)"),
        "PayWardLife": (f"Pay {dec.get('life', 0)} life for ward ({subject})", f"Don't pay ({subject} is countered)"),
        "PayOrCountered": (f"Pay {dec.get('cost', '')} ({subject} resolves)", f"Don't pay ({subject} is countered)"),
        "SplitPiles": (
            (f"Put {subject} in the face-up pile", f"Put {subject} in the face-down pile")
            if dec.get("face_down")
            else (f"Put {subject} in pile A", f"Put {subject} in pile B")
        ),
        "ShockLand": (f"Pay {dec.get('life', 2)} life: {subject} enters untapped", f"{subject} enters tapped"),
        "CommanderToCommandZone": (f"Move {subject} to the command zone", f"Leave {subject} there"),
        "AssignAsThoughUnblocked": (
            f"{subject} assigns its combat damage as though it weren't blocked",
            f"{subject} deals its combat damage to its blockers",
        ),
        "ChoosePile": (
            ("Choose the face-up pile", "Choose the face-down pile")
            if dec.get("face_down")
            else ("Choose pile A", "Choose pile B")
        ),
        "CreaturePiles": (f"Put {subject} in pile A", f"Put {subject} in pile B"),
        "SacrificePile": ("They sacrifice pile A", "They sacrifice pile B"),
        "ParadigmCast": (f"Cast a copy of {subject} (paradigm, free)", "Don't cast it"),
        "PayToStop": (f"Pay {dec.get('cost', '')}", "Don't pay"),
        "MayDrawGainOne": ("Draw a card and gain 1 life", "Don't draw"),
        "SylvanDraw": ("Draw two additional cards", "Don't draw"),
        "CrewTap": ("Tap the chosen creatures", "Don't tap them"),
        "Dredge": ("Dredge", "Draw a card"),
        "MirrormindCopies": ("Make copies of the equipped creature instead", "Make the tokens"),
        "GemstoneCaverns": (
            f"Begin the game with {subject} on the battlefield (a luck counter)",
            f"Keep {subject} in your hand",
        ),  # fmt: skip
        "SacrificeSaddler": ("Sacrifice a creature that saddled it", "Don't sacrifice"),
        "RemoveCountersFromOthers": ("Remove a counter", "Don't activate it"),
        "ImprintNonartifactNonland": ("Exile a card", "Don't exile a card"),
        "SacrificeCreaturesForCost": ("Sacrifice it", "Don't activate it"),
        "GrowSacrificeArtifactsForCost": ("Sacrifice it", "Don't activate it"),  # Ruthless Technomancer
        "TapNamedForCost": ("Tap it", "Don't activate it"),
        "PayWithObjects": ("Choose it", "Don't pay it"),
        "UpkeepAddManaOrSacrifice": (
            f"Add {dec.get('n', 1)} mana (keep {subject or 'it'})",
            f"Sacrifice {subject or 'it'}",
        ),
        "UpkeepGainLandsOrSacrifice": ("Gain control of a land", f"Sacrifice {src or 'it'}"),
        "Devour": ("Devour", "Done devouring"),
        "DiscardLandOrGraveyard": ("Discard a land", f"Don't discard ({subject or 'it'} goes to the graveyard)"),
        "SylvanPayOrTop": (f"Pay 4 life to keep {subject or 'it'}", f"Put {subject or 'it'} on top of your library"),
        "ExpropriateVote": ("Vote time (an extra turn)", "Vote money (a permanent)"),
        "WildOrFreeVote": ("Vote wild (a creature from the library)", "Vote free (a permanent from hand)"),
        "LpAReclaimerReturn": ("Return the chosen cards to the battlefield", "Don't return them"),
        "LpAShepherdToBattlefield": (
            f"Put {subject or 'it'} onto the battlefield",
            f"Put {subject or 'it'} into your hand",
        ),
        "LpOSilenceOrSnitch": ("Choose silence (4 damage)", "Choose snitch (8 damage)"),
        "LpNsMiracleReveal": (f"Reveal {subject or 'it'} (miracle)", f"Keep {subject or 'it'} hidden"),
        "LpNsFeatherCopies": (
            f"Pay {{{2 * len(dec.get('chosen') or [])}}}: copy the spell for each chosen creature",
            "Don't copy the spell",
        ),
        "LpGuRevealArtifacts": ("Reveal the chosen cards", "Reveal none"),
        "LpGuTapMyr": ("Tap the chosen Myr", "Don't tap any Myr"),
        "LpWSacrificeMoreCreatures": ("Done sacrificing: cast it", "Done sacrificing: cast it"),
        "PayUpkeep": (f"Pay the upkeep {dec.get('cost', '')}", f"Don't pay (sacrifice {subject or src})"),
        "LpGPayLifeUpkeep": (
            f"Pay the upkeep: {dec.get('life', 0)} life",
            f"Don't pay (sacrifice {subject or src or 'it'})",
        ),
        "MayShuffle": ("Shuffle your library", "Don't shuffle"),
        "MayTapElseOpponentToken": (f"Tap {subject}", f"Don't tap {subject} (they create a token)"),
        "MayDrawCard": (f"Draw a card ({src})", "Don't draw"),
        "TaintedPact": ("Put it into your hand", "Exile the next card"),
        "MayPayLife": (
            f"Pay {dec.get('life', 0)} life ({src})" if src else f"Pay {dec.get('life', 0)} life",
            "Don't pay",
        ),
        "MayPayManaAndLife": (f"Pay {dec.get('cost', '')} and {dec.get('life', 0)} life", "Don't pay"),
        "Fabricate": (
            f"{src or 'Fabricate'}: put {dec.get('x', 0)} +1/+1 counters on it",
            f"{src or 'Fabricate'}: create {dec.get('x', 0)} 1/1 Servo tokens",
        ),
        "LetDrawOrMill": (
            "Let them draw a card",
            f"Make them mill {dec.get('x', 0)} (you lose life equal to the total mana value)",
        ),
    }
    if d in ("CreaturesFromHandUpTo", "PermanentsFromHandUpTo", "SearchToGraveyardCounter") and not yes:
        return "Find nothing" if d == "SearchToGraveyardCounter" else "Done choosing"
    if d == "PutPicksOntoBattlefield" and not yes:
        return "Done choosing"
    if d == "PutFromOpponentsTop" and not yes:
        return "Put none onto the battlefield"
    if d == "ExileUntilYourNextUpkeep" and not yes:
        return "Done exiling"
    if d == "AttachAura" and not yes:
        return "Done attaching Auras"
    if d == "PatronOfChaosSacrifice" and not yes:
        return "Don't sacrifice (they draw two cards)"
    if d == "BlightCreature" and not yes:
        return "Don't blight"
    if d == "ExileFromHandUntilSourceLeaves" and not yes:
        return "Exile nothing"
    if d == "MayPutExiledLandOntoBattlefield":
        return "Put the land onto the battlefield" if yes else "Leave it in exile"
    d3_no = {"SacrificeAnyNumber": "Done sacrificing", "ReturnAnotherPermanentCard": "Return nothing", "BasicsTappedUpTo": "Find nothing", "SignalTheClans": "Done revealing", "BraidsSacrifice": "Don't sacrifice", "BraidsOpponent": "Don't sacrifice (lose 2 life)"}  # fmt: skip
    d3_no["ReturnSharingType"] = "Return nothing"
    d3_no["ReanimateTotalManaValue"] = "Done choosing"
    d3_no["ExileThreeForFood"] = "Don't exile (no more Food)"
    d3_no["ExchangeCreaturesPick"] = "Done choosing (match as many of theirs)"
    d3_no["SacrificeLandToCopy"] = "Don't sacrifice (no copy)"
    d3_no["SearchDifferentNames"] = "Done searching"
    d3_no["SearchOpponentLibraryCreature"] = "Find nothing"
    d3_no["LpHAppreciationSearch"] = "Done searching"
    d3_no["LpHGenesisPick"] = "Put nothing onto the battlefield"
    d3_no["LpHRescuerPick"] = "Done choosing"
    d3_no["ExileBlueCardsForCost"] = "Done exiling blue cards"
    d3_no["LpRCountersLifelinkUpToOne"] = "No creature"
    d3_no["LpRReturnCreatureCardsUpTo"] = "Done returning"
    d3_no["LpGRealmsSearch"] = "Done searching"
    d3_no["LpFUnattach"] = "Don't unattach"
    d3_no["LpFAttachAnyNumber"] = "Done attaching"
    d3_no["LpFAttachEach"] = "Don't attach it"
    d3_no["LpFEquipmentFromHand"] = "Put nothing onto the battlefield"
    d3_no["LpUScionSearch"] = "Find nothing"
    d3_no["LpClAttachEquipment"] = "Don't attach an Equipment"
    d3_no["LpGuArtifactFromHand"] = "Put nothing onto the battlefield"
    d3_no["LpPbPlayerOrPlaneswalker"] = "Deal the damage to the player"  # Vial Smasher
    if d == "LpPbAsk":  # lane PB: Khorvath's Fury, Sycorax Commander, Mogis
        why, seat = dec.get("why"), dec.get("player")
        who = f"player {seat + 1}" if isinstance(seat, int) else "that player"
        if why == "FriendOrFoe":
            return f"{who.capitalize()} is a friend" if yes else f"{who.capitalize()} is a foe"
        if why == "VillainousChoice":
            return "Discard your hand and draw one fewer" if yes else "Take damage equal to your hand size"
        if why == "TapToDraw" and not yes:
            return "Done tapping Gates"
        if why == "SearchLibraryToo":  # Sanctum of All
            return "Search your library and graveyard (then shuffle)" if yes else "Search only your graveyard"
        if why == "KeeneGate" and not yes:
            return "Put no Gate onto the battlefield"
        if why == "CipherOnto" and not yes:
            return "Don't encode it (cipher)"
        if why == "AssistWho" and not yes:
            return "Pay it all yourself (no assist)"
        if why == "SacrificeOrDamage" and not yes:
            return "Don't sacrifice (take 2 damage)"
        if why == "VoteRedhornOrMoria":  # council's dilemma (Travel Through Caradhras, lane PD)
            return "Vote Redhorn Pass" if yes else "Vote Mines of Moria"
        if why == "LeftOrRight":  # Order of Succession (lane PC)
            return "Left (next seat)" if yes else "Right"
        if why == "GrowArtifactOrEnchantment":  # Season of Gathering (pool-grow)
            return "Destroy all artifacts" if yes else "Destroy all enchantments"
        if why == "GrowTalentSacrifice" and not yes:  # Scavenger's Talent (pool-grow)
            return "Don't sacrifice (return nothing)"
        grpd = {  # pool-grow round 3 (lane PD)
            "GrPdMayDraw": ("Draw a card", "Don't draw"),  # Heartwood Storyteller
            "GrPdMoney": ("Choose money (you and they each create a Treasure)", "Don't choose money"),
            "GrPdFriends": (
                "Choose friends (you and they each create a Citizen)",
                "Choose secrets (you and they each draw)",
            ),  # fmt: skip
            "GrPdEvidence": ("Vote evidence (a Clue)", "Vote bribery (a Treasure)"),  # Tivit
            "GrPdVoteAgain": ("Vote an additional time", "Don't vote again"),
            "GrPdElspethPick": (None, "Put nothing onto the battlefield"),  # Elspeth Resplendent
            "GrPdTransmuteSearch": (None, "Find nothing"),  # Transmute Artifact
            "GrPdTransmutePay": (
                "Pay the difference (put it onto the battlefield)",
                "Don't pay (it goes to the graveyard)",
            ),  # fmt: skip
            # pool-grow round 8 (lane PD)
            "GrPdAttachAura": ("Attach the Aura to the Cat", "Leave the Aura where it is"),  # Ajani's Chosen
            "GrPdDuneblastKeep": (None, "Keep no creature (destroy them all)"),  # Duneblast
            "GrPdKarnExiled": (None, "Put nothing into your hand"),  # Karn, the Great Creator
            "GrPdVivienSacrifice": (None, "Don't sacrifice (no search)"),  # Vivien on the Hunt
            "GrPdVivienMilled": (None, "Done (leave the rest in the graveyard)"),
            # pool-grow round 12 (lane PD)
            "GrPdBarrowMill": ("Mill that many cards", "Don't mill"),  # Barrowgoyf
            "GrPdBarrowTake": (None, "Take no creature card"),
            "GrPdKillingWave": ("Pay the life (keep this creature)", "Sacrifice this creature"),
            "GrPdMasteryCopy": ("Copy the countered spell", "Don't copy it"),  # Psychic Rebuttal
            "GrPdThoughtLash": ("Pay the upkeep (exile the top cards)", "Don't pay (sacrifice it, exile your library)"),
            "GrPdCourtDiscard": (None, "Don't discard (lose the life)"),  # Court of Ambition
        }
        if why in grpd and grpd[why][0 if yes else 1]:
            return grpd[why][0 if yes else 1]
        if why == "G5Pick":  # pool-grow round 5
            g5 = dec.get("g5")
            if g5 == "TopOrBottom":  # Aetherspouts
                return f"Put {subject} on top of its owner's library" if yes else f"Put {subject} on the bottom"
            if g5 == "WarOrPeace":  # Archangel of Strife
                return "Choose war (+3/+0)" if yes else "Choose peace (+0/+3)"
            if not yes:
                return "Done choosing"
        if why == "G13Pick" and not yes:  # pool-grow round 13
            return {
                "RecruitDiscard": "Don't discard (no token)",
                "SpelunkingLand": "Put no land onto the battlefield",
            }.get(dec.get("g13"), "Done choosing")
    if not yes and d in d3_no:
        return d3_no[d]
    if d in ("DiscardOrLoseLife", "LoseUnless") and not yes:
        life = f"lose {dec['life']} life" if "life" in dec else "lose the life"
        return f"Don't {'sacrifice' if dec.get('sacrifice') else 'discard'} ({life})"
    if d == "SearchLibraryOrGraveyardInstantOrSorcery" and not yes:
        return "Find nothing"
    if d == "SacrificeNontokenCreatureOrLoseLife" and not yes:
        return f"Don't sacrifice (lose {dec.get('life', 0)} life)"
    if d == "SacrificeDiscardOrLoseLife" and not yes:
        return f"Don't sacrifice or discard (lose {dec.get('life', 3)} life)"
    if d in labels:
        return labels[d][0 if yes else 1]
    if not yes:
        return {"Discard": "Don't discard", "PayWardDiscard": "Don't discard (it's countered)", "LoseOrDiscard": f"Lose {dec.get('life', 0)} life instead",
                "SacrificeAnother": "Don't sacrifice", "Search": "Find nothing", "LookPick": "Take nothing",
                "GenesisPick": "Done choosing", "EnterAsCopy": "Don't copy anything",
                "MaySacrificeLand": "Don't sacrifice", "MaySacrificeArtifactOrCreature": "Don't sacrifice",
                "NameCardInLibrary": "Name a card that isn't in your library",
                "VividExile": "Exile nothing more (shuffle)", "EscapeExile": "Don't cast it", "DiscardCardsForCost": "Don't cast it",
                "ExploreVastlands": "Take nothing more (the rest go to the bottom)",
                "RemoveCountersForCast": "Don't cast it"}.get(d)  # fmt: skip
    return None


def _choose_player_label(dec: dict, a: int, me: int) -> str:
    """ChooseOpponent's ChoosePlayer moves (3+ seats only): attack target, or "choose an opponent"."""
    who = "yourself" if a == me else f"player {a + 1}"
    if dec.get("purpose") in ATTACK_PURPOSES:
        return f"Attack {who}"
    src = _source_name(dec)
    return f"{src}: choose {who}" if src else f"Choose {who}"


# Gluntch, the Bestower: what each ChoosePlayer gives (pool-grow round 3, lane PD).
_GLUNTCH = {
    "GrPdGluntchCounters": "puts two +1/+1 counters on a creature they control",
    "GrPdGluntchDraw": "draws a card",
    "GrPdGluntchTreasures": "creates two Treasure tokens",
}


def _viewer_side(label: str, kind: str, a: int, me: int, viewer: int) -> str:
    """A label written for seat `me`, rewritten for `viewer`, who answers for `me` during a turn it controls
    (CR 722.2): "your" becomes "their", and players are named from the viewer's side."""

    def who(q: int) -> str:
        return "yourself" if q == viewer else f"player {q + 1}"

    label = re.sub(r"\byourself\b", f"player {me + 1}", label)
    label = re.sub(r"\byour\b", "their", re.sub(r"\bYour\b", "Their", label))
    if kind == "TargetPlayer":
        if label.startswith("Change the target of "):
            return re.sub(r" to [^ ].*$", f" to {who(a)}", label)
        return f"Target {who(a)}"
    if kind == "ChoosePlayer":
        return re.sub(rf"\bplayer {a + 1}\b", who(a), label)
    return label


def actions(obs: dict, me: int, viewer: int | None = None) -> list[dict]:
    """`me`'s moves, labelled for `me`; for `viewer` instead when it answers for `me` (a controlled turn)."""
    dec = obs.get("decision") or {}
    many = len(obs.get("players", ())) > 2  # a 3+ seat game: name which player a player move means
    out = []
    for k, ((kind, a, b, c), cards) in enumerate(zip(obs["legal_actions"], obs["legal_cards"], strict=True)):
        values = (a, b, c)
        objects = [values[s] for s in range(3) if cards[s] != -1]
        names = [name(cards[s]) for s in range(3) if cards[s] != -1]
        nums = tuple(values[s] for s in range(3) if cards[s] == -1 and values[s] >= 0)
        if kind in ("Mode", "Amount", "TargetPlayer", "TapForMana", "ChoosePlayer"):
            nums = ()
        label = _label(kind, names, nums, me, values)
        if kind == "ChoosePlayer":
            label = _choose_player_label(dec, a, me)
        elif kind == "TargetPlayer" and many and a != me:
            label = f"Target player {a + 1}"
        if dec.get("kind") in ("ChooseNewTarget", "ChangeTheTarget") and kind in ("Target", "TargetPlayer", "No"):
            what = name(dec["card"][1]) if dec.get("card") else "it"
            if kind == "No":
                label = "Keep the targets"
            elif kind == "TargetPlayer":
                other = f"player {a + 1}" if many else "your opponent"
                label = f"Change the target of {what} to {'yourself' if a == me else other}"
            else:
                label = f"Change the target of {what} to {names[0] if names else ''}"
        if dec and kind in ("Mode", "Pick", "Yes", "No", "Amount"):  # ChoosePlayer: _choose_player_label (knows `me`)
            label = _decision_label(dec, kind, a, names[0] if names else "") or label
            if kind in ("Yes", "No") and not objects:
                oid, subject = _subject(dec)  # the card the yes/no is about (surveil, tuck, ward)
                if oid is not None and dec.get("kind") in (
                    "Surveil",
                    "Scry",
                    "Tuck",
                    "PayWard",
                    "PayWardLife",
                    "PayWardDiscard",
                    "ShockLand",
                    "CommanderToCommandZone",
                    "AssignAsThoughUnblocked",
                    "PayOrCountered",
                    "SplitPiles",
                ):
                    objects, names = [oid], [subject]
        mode = mode_text(names[0], nums[0] if nums else 0) if kind == "CastModal" and names else None
        if mode:
            label = f"Cast {names[0]}: {mode}"
        if viewer is not None and viewer != me:
            label = _viewer_side(label, kind, a, me, viewer)
        act = {"index": k, "kind": kind, "label": label, "objects": objects, "cards": names}
        if mode:
            act["mode_text"] = mode
        if kind in ("TargetPlayer", "ChoosePlayer"):  # the seat chosen, 0-based
            act["player"] = a
        elif kind == "AttackPlayer":  # multi_combat: (creature, the seat it attacks)
            act["player"] = b
        elif kind == "TapForMana":
            act["color"] = "WUBRGC"[b] if 0 <= b <= 5 else "B" if b == 6 else "C"
        elif kind in ("Mode", "Amount"):
            act["number"] = a
        elif kind == "ActivateX":
            act["number"] = b % 256
        elif nums:
            act["number"] = nums[0]
        out.append(act)
    return out


def _pending(kind: str, who: int, dec: dict | None, choosing: dict | None = None, bottom_left=None) -> dict:
    """pending, plus what a "Decide" is about: choice (May, Surveil, Tuck, ChooseColor, MayPay, ...),
    source (the asking card) with its rules text, the card or cards involved (looked-at cards only
    reach the decider's view), and any options, cost, life or count."""
    out = {"kind": kind, "player": who}
    if kind == "Bottom" and bottom_left is not None:  # London mulligan: cards still to put on the bottom
        out["left"] = bottom_left
    if choosing and kind in ("ChooseTarget", "Divide"):  # what the targets are for
        out["source"] = _ref((choosing["id"], choosing["card"]))
        out["source_text"] = ORACLE.get(out["source"]["name"], "")
        out["spell"] = bool(choosing.get("spell"))
    if not dec:
        return out
    out["choice"] = dec.get("kind")
    if dec.get("source"):
        out["source"] = _ref(dec["source"])
        out["source_text"] = ORACLE.get(out["source"]["name"], "")
    if dec.get("card"):
        out["card"] = _ref(dec["card"])
    if dec.get("cards"):
        out["cards"] = [_ref(c) for c in dec["cards"]]
    for k in ("a", "b"):
        if k in dec:
            out[f"pile_{k}"] = [_ref(c) for c in dec[k]]
    for k in ("options", "cost", "life", "left", "optional", "x", "what"):
        if k in dec:
            out[k] = dec[k]
    if kind == "ChooseOpponent" and "purpose" in dec:  # 3+ seats: "AttackTarget", or what the opponent is for
        out["purpose"] = dec["purpose"]
    if dec.get("kind") == "MyriadCopy" and isinstance(dec.get("player"), int):  # the seat the copy would attack
        out["target_player"] = dec["player"]
    return out


def _emblems(game, p: int) -> list[dict]:
    """Player `p`'s emblems (CR 114, public): what made each, the engine's kind, and the emblem's text from
    that card's rules text ("... an emblem with \"...\""), or None. Empty on an engine without them."""
    if not hasattr(game, "emblems"):
        return []
    out = []
    for card, kind in game.emblems(p):
        n = name(card)
        m = re.search(r'emblem with "(.*)"', ORACLE.get(n, ""))
        out.append({"source": n, "card_id": card, "kind": kind, "text": m.group(1) if m else None})
    return out


def chooser_of(game) -> int | None:
    """Who answers now: the engine's `chooser()` (CR 722.2: the controller, during a turn one player
    controls for another; Cruel Entertainment), else the seat the choice belongs to."""
    return game.chooser() if hasattr(game, "chooser") else game.to_act()


# Secret choices (lane MD, engine game/mp_md.rs): the secret council cards vote; the rest choose.
SECRET_COUNCIL = {"Mob Verdict", "Círdan the Shipwright"}


def secret_label(obs: dict, who: int) -> str | None:
    """The log label the other seats get for `who`'s move, when it is a secret choice (the observation's
    `vote` is open and `who` is still to choose), else None."""
    v = obs.get("vote")
    if not v or who not in v["waiting"] or obs["pending"][0] != "Decide":
        return None
    return "Votes secretly" if name(v["source"][1]) in SECRET_COUNCIL else "Chooses secretly"


def secret_masked(out: dict, e: dict, seat: int) -> dict:
    """A log entry `out` (made from `e`) as `seat` sees it: another seat's secret choice shows only that they
    chose (`_secret`'s label); what they chose comes in the SecretChoiceRevealed entries after the last one."""
    if e.get("_secret") and seat not in (e.get("seat"), e.get("by")):
        out["label"], out["move"] = e["_secret"], "Secret"  # the raw answer (Yes/No, a seat) stays off the wire
        out["objects"], out["cards"] = [], []
        for k in ("player", "number", "mode_text", "color"):
            out.pop(k, None)
    return out


def _vote_view(obs: dict) -> dict | None:
    """`view.vote` while a secret choice is open: the card, who has chosen and who is still to (never what)."""
    v = obs.get("vote")
    if not v:
        return None
    return {"card": name(v["source"][1]), "kind": v["kind"], "voted": list(v["voted"]), "waiting": list(v["waiting"])}


def _controlling(game, seat: int, n: int) -> int | None:
    """The seat whose turn `seat` controls right now (CR 722), or None."""
    if not hasattr(game, "controlled_by"):
        return None
    return next((q for q in range(n) if q != seat and game.controlled_by(q) == seat), None)


def state(game, seat: int, version: int, game_id: str, spectate: bool = False) -> dict:
    """`seat`'s view. While `seat` controls another seat's turn (CR 722, Cruel Entertainment) it also
    sees that seat's hand and answers its choices: `view.controlling` = {seat, until: "end of turn",
    acting}, `acting` true while the pending choice is the controlled seat's. A spectator's view
    (`spectate`) never gets it: a controlled human's hand stays hidden there."""
    obs = game.observation(seat)
    over = game.is_over()
    n = len(obs["players"])
    players = []
    # Poison counters come from their own accessor, not the observation (the network doesn't see them);
    # a player is corrupted while an opponent has three or more.
    poison = [game.poison(q) if hasattr(game, "poison") else 0 for q in range(n)]
    for p, pl in enumerate(obs["players"]):
        players.append({
            "seat": p, "life": pl["life"], "poison": poison[p],
            "corrupted": any(poison[q] >= 3 for q in range(n) if q != p), "hand_size": pl["hand_size"], "library": pl["library"],
            "lands_played": pl["lands_played"], "pool": pl["pool"], "pool_colors": pl.get("pool_colors"),
            "hand": None if pl["hand"] is None else [_obj(x) for x in pl["hand"]],
            "graveyard": [_obj(x) for x in pl["graveyard"]], "emblems": _emblems(game, p),
        })  # fmt: skip
        if n > 2:  # 3+ seats (the engine reports these only then): out of the game, and in what place
            players[-1]["left"] = bool(pl.get("left"))
            players[-1]["placement"] = pl.get("placement")
    battlefield = []
    for e in obs["battlefield"]:
        battlefield.append({
            "id": e["id"], "name": name(e["card"]), "card_id": e["card"], "controller": e["controller"],
            "owner": e["owner"],
            "tapped": e["tapped"], "creature": e["creature"], "land": e["land"], "power": e.get("power"),
            "toughness": e.get("toughness"), "damage": e["damage"], "counters": e["counters"],
            "loyalty": e["loyalty"], "attached_to": e["attached_to"], "entered_turn": e["entered_turn"],
            "battle": bool(e.get("battle")), "defense": e.get("defense", 0), "protector": e.get("protector"),
            "entered_this_turn": e["entered_turn"] == obs["turn"],
            "transformed": bool(e.get("transformed")),
            "face_down": bool(e.get("face_down")),
        })  # fmt: skip
        if battlefield[-1]["card_id"] == FACE_DOWN:
            battlefield[-1]["card_id"] = None
    combat = obs.get("combat")
    result = None
    if over:
        r = game.result()
        won = isinstance(r, str) and r[:1] == "p" and r[1:].isdigit() and int(r[1:]) < n  # "p0".."p5"
        result = {"winner": int(r[1:]) if won else None, "outcome": "win" if won else "draw"}
        if n > 2:
            result["placements"] = list(game.placements())
    controlled = None if over or spectate else _controlling(game, seat, len(obs["players"]))
    chooser = None if over else chooser_of(game)
    owner = None if over else game.to_act()
    acting = controlled is not None and chooser == seat and owner == controlled
    # Opposition Agent: `seat` answers another seat's search of their own library (CR 722.2): from that
    # seat's view of the choice, as a controlled turn's, but their hand stays hidden.
    searching = controlled is None and not over and chooser == seat and owner is not None and owner != seat
    # The controller decides from the controlled seat's own view of the choice (CR 722.2), as Bolt does.
    act_obs = game.observation(controlled) if controlled is not None else obs
    if controlled is not None:
        players[controlled]["hand"] = [_obj(x) for x in act_obs["players"][controlled]["hand"]]
    dec_obs = act_obs if acting else game.observation(owner) if searching else obs
    kind, who = obs["pending"]
    out = {
        "game_id": game_id, "version": version, "seat": seat, "turn": obs["turn"], "step": obs["step"],
        "monarch": obs.get("monarch"),
        "active": obs["active"], "to_act": chooser,
        "pending": _pending(kind, who, dec_obs.get("decision"), dec_obs.get("choosing"), dec_obs.get("bottom_left")), "over": over, "result": result,
        "view": {
            "players": players, "battlefield": battlefield,
            "stack": [{"id": i, "name": name(c), "card_id": c, "controller": ctl} for i, c, ctl in obs["stack"]],
            "exile": [_obj(x) for x in obs["exile"]],
            "combat": None if not combat else {"attackers": list(combat["attackers"]),
                                               "blocks": [list(x) for x in combat["blocks"]],
                                               # 3+ seats only (absent at 2): who is attacked
                                               **({"defender": combat["defender"],
                                                   "attacked": [list(x) for x in combat["attacked"]]}
                                                  if "defender" in combat else {})},
        },
        "legal_actions": [] if seat != chooser or over else actions(dec_obs, owner, viewer=seat),
    }  # fmt: skip
    vote = _vote_view(obs)
    if vote is not None:
        out["view"]["vote"] = vote
    if controlled is not None:
        out["view"]["controlling"] = {"seat": controlled, "until": "end of turn", "acting": acting}
    if searching:
        out["view"]["controlling_search"] = {"seat": owner}
    controller = None if over or not hasattr(game, "controlled_by") else game.controlled_by(seat)
    if controller is not None:  # this seat's turn is controlled (spectate too: no hand comes with it)
        out["view"]["controlled_by"] = {"seat": controller, "until": "end of turn"}
    if n > 2:
        out["seats"] = n
        out["mp_note"] = MP_NOTE
    _commander_view(out, obs)
    _faces(out)
    return out


def _faces(out: dict) -> None:
    """Double-faced cards (docs/api.md): `face` ("front"/"back": back only for a transformed permanent)
    and `back` {name, image} on every such object the view shows."""
    view = out["view"]
    zones = [view["battlefield"], view["stack"], view["exile"]]
    zones += [pl["graveyard"] for pl in view["players"]] + [pl["hand"] or [] for pl in view["players"]]
    zones += [pl.get("command", []) for pl in view["players"]]
    for zone in zones:
        for o in zone:
            transformed = o.pop("transformed", False)
            if o["name"] in BACKS:
                o["face"] = "back" if transformed else "front"
                o["back"] = {"name": BACKS[o["name"]], "image": back_image(o["name"])}


def _commander_view(out: dict, obs: dict) -> None:
    """Commander games only (docs/api.md): each player's command zone and commander damage taken, and
    `commander: true` plus `owner` on every commander object the view shows."""
    owners = dict(obs.get("commanders") or [])
    if not owners:
        return
    view = out["view"]
    for p, (pl, raw) in enumerate(zip(view["players"], obs["players"], strict=True)):
        pl["command"] = [{"id": i, "name": name(c), "card_id": c, "tax": tax, "commander": True, "owner": p}
                         for i, c, tax in raw.get("command", [])]  # fmt: skip
        pl["commander_damage"] = [{"id": i, "name": name(c), "card_id": c, "owner": o, "damage": n}
                                  for i, c, o, n in raw.get("commander_damage", [])]  # fmt: skip
    zones = [view["battlefield"], view["stack"], view["exile"]]
    zones += [pl["graveyard"] for pl in view["players"]] + [pl["hand"] or [] for pl in view["players"]]
    for zone in zones:
        for o in zone:
            if o["id"] in owners:
                o["commander"] = True
                o["owner"] = owners[o["id"]]
