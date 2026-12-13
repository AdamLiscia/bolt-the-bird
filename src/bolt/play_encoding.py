"""An engine position and its legal moves as network input (Phase 4, P3a; docs/play/P3_DESIGN.md).

Objects: every card the player can see, as a token (card, zone, numbers): their own hand, both
battlefields, both graveyards, exile and the stack. The opponent's hand is a count only. One vector
of game numbers (turn, step, the pending decision, life totals, hand and library sizes, ...).
Moves: one token per legal move, with its kind, pointers to the objects it names (indices into the
object list, -1 when the object isn't visible or the slot is a number), the cards it names (so a
library search still says which card), its numbers, and which player it targets.

Multiplayer (3-6 seats, phase 3b; ~/bolt-handoff/merger/scoping_multiplayer_4p.md section 3): seats are relative
to `me` (0 = me, 1 = next in turn order, ...). Every opponent's objects use the `opp_*` zones and carry their
relative seat ("obj_seat"); the existing `opp_*` game numbers hold the next opponent still in the game, and
MP_GLOBAL_NAMES (per-opponent blocks padded to 5, seat counts, the new decisions) are appended. A 2-player
encoding is byte-identical to the one before multiplayer: no "obj_seat" key, no appended numbers (collate,
bolt.play_data and the network fill both in from the zones and with zeros).
"""

import functools
import os
from pathlib import Path

import torch

from bolt.effect_tags import TAGS
from bolt.effect_tags import rows as tag_rows

# Everything below is append-only: a trained network's rows for zones, features, globals and kinds keep
# their meaning, and bolt.play_net.load_checkpoint zero-pads the inputs it never saw (2026-11-27: Commander).
ZONE = {"my_hand": 0, "my_field": 1, "opp_field": 2, "my_grave": 3, "opp_grave": 4, "exile": 5,
        "my_stack": 6, "opp_stack": 7, "my_command": 8, "opp_command": 9}  # fmt: skip
# The per-object numbers the engine reports (the first 13), then Commander's (is it a commander, its tax),
# then the card's printed facts (STATIC, from assets/<SET>_oracle.json), so an unseen card still reads as
# a 3-mana 2/2 flier rather than as nothing.
DYNAMIC = ["tapped", "creature", "land", "power", "toughness", "damage", "counters", "loyalty", "attached",
           "sick", "attacking", "blocking", "blocked", "commander", "commander_tax"]  # fmt: skip
COLORS = "WUBRG"
TYPES = ["Creature", "Land", "Artifact", "Enchantment", "Planeswalker", "Instant", "Sorcery", "Legendary"]
KEYWORDS = ["Flying", "Trample", "Deathtouch", "Lifelink", "Haste", "Vigilance", "First strike", "Menace",
            "Hexproof", "Indestructible"]  # fmt: skip
# Then (2026-12-02) the card's effect tags (bolt.effect_tags: removal, wipe, draw, ...), frozen per set in
# assets/<SET>_effect_tags.json; zeros for a set without one.
STATIC = (["mana_value"] + [f"color_{c}" for c in COLORS] + [f"type_{t.lower()}" for t in TYPES]
          + ["base_power", "base_toughness"] + [f"kw_{k.lower().replace(' ', '_')}" for k in KEYWORDS]
          + ["printed"] + [f"tag_{t}" for t in TAGS])  # fmt: skip
# Last (2026-12-02): the object whose targets are being chosen (or damage divided), wherever it is listed (a
# permanent or command-zone object with an activated or triggered ability, or the spell on its way to the
# stack), and whether that is a spell being cast. Zero on every other object and at every other decision.
CHOICE = ["choosing_source", "choosing_spell"]
FEATS = DYNAMIC + STATIC + CHOICE
ROOT = Path(__file__).resolve().parents[2]
STEPS = ["PreGame", "Untap", "Upkeep", "Draw", "Main1", "BeginCombat", "DeclareAttackers", "DeclareBlockers",
         "FirstStrikeDamage", "CombatDamage", "EndCombat", "Main2", "End", "Cleanup"]  # fmt: skip
PENDING = ["Mulligan", "Bottom", "Priority", "DeclareAttackers", "DeclareBlockers", "Discard", "ChooseTarget",
           "Decide", "Divide", "RemoveCounters", "FreeCast", "GameOver"]  # fmt: skip
KINDS = [
    "Keep",
    "Mulligan",
    "Bottom",
    "PassPriority",
    "PlayLand",
    "Cast",
    "Activate",
    "ActivateWith",
    "CastKicked",
    "CastWith",
    "CastFlashback",
    "CastModal",
    "CastAlternative",
    "CastX",
    "AttackPlaneswalker",
    "Loyalty",
    "ActivateX",
    "TargetPlayer",
    "Target",
    "Yes",
    "No",
    "Pick",
    "Mode",
    "Attack",
    "FinishAttacks",
    "Block",
    "ResetBlocks",
    "FinishBlocks",
    "Discard",
    "Amount",
    "CastFromGraveyard",
    "CastFromGraveyardAs",
    "CastHarmonize",
    "CastOmen",
]  # fmt: skip (Tarkir kinds appended 2026-11-25; load_checkpoint pads)
GLOBAL_NAMES = (["turn", "my_turn"] + [f"step_{s}" for s in STEPS] + [f"pending_{p}" for p in PENDING]
                + ["my_life", "opp_life", "my_hand", "opp_hand", "my_library", "opp_library", "lands_played",
                   "pool", "stack"]
                + ["is_commander_game", "cmd_damage_taken", "cmd_damage_dealt", "my_cmd_tax", "opp_cmd_tax"])  # fmt: skip

# Multiplayer (appended; 2-player encodings never carry them). MAX_SEATS is the engine's.
MAX_SEATS = 6
# The decisions only a 3+ seat game asks: ChooseOpponent (its purpose "AttackTarget": whom this combat attacks,
# or a card's "target opponent"), and ChoosePlayer (may be yourself). The engine asks them as pending "Decide"
# (pending_Decide is set) with decision["kind"] naming them; these flags say which. Not in PENDING: that one-hot
# sits in the middle of GLOBAL_NAMES, so a new entry would move every number after it.
MP_PENDING = ["ChooseOpponent", "ChoosePlayer"]
ATTACK_PURPOSES = ("AttackTarget", "Attack", "attack")
# Multiplayer decisions added after the first multiplayer checkpoints (phase 1c): appended at the very end of
# MP_GLOBAL_NAMES, so those checkpoints' glob_mp columns keep their meaning (pad_state adds zero columns).
# MyriadCopy: "for each opponent other than the defending player, you may create a copy attacking them" (Yes/No per
# opponent; decision["player"] is that opponent, and the Yes move carries their relative seat).
MP_DECIDE_LATE = ["MyriadCopy"]
# One block per opponent, by relative seat 1..5 (zeros past the table's seats).
OPP_BLOCK = ["present", "in_game", "life", "hand", "library", "cmd_damage_taken_from", "cmd_damage_dealt_to",
             "cmd_tax", "poison", "monarch", "initiative"]  # fmt: skip
MP_GLOBAL_NAMES = (["n_players", "seats_in_game"] + [f"pending_{p}" for p in MP_PENDING] + ["choosing_attack_target"]
                   + ["my_poison", "my_monarch", "my_initiative"]
                   + [f"opp{k}_{n}" for k in range(1, MAX_SEATS) for n in OPP_BLOCK]
                   + [f"pending_{p}" for p in MP_DECIDE_LATE])  # fmt: skip
ALL_GLOBAL_NAMES = GLOBAL_NAMES + MP_GLOBAL_NAMES
# act_player: 0 no player, else 1 + the player's relative seat (1 me, 2 the next seat: in 2 players "the opponent",
# as before). obj_seat: the same numbering for an object's controller (or owner), 0 when unknown (exile).
ACT_PLAYERS = 1 + MAX_SEATS
# A 2-player encoding has no obj_seat: each zone says it (my_* = me, opp_* = the one opponent, exile unknown).
ZONE_SEAT = [0 if z == "exile" else 1 if z.startswith("my_") else 2 for z in ZONE]
# ChoosePlayer moves ("ChoosePlayer", seat, -1, -1) encode as TargetPlayer: a new kind would move the unknown-kind
# index (len(KINDS)), which 1v1 games use (TapForMana), and break the 2-player identity.
# Likewise AttackPlayer ("AttackPlayer", creature, seat, -1; multi_combat, 3+ seats) encodes as Attack, exactly as a
# 1v1 Attack (creature, -1, -1) does, plus the defending seat in act_player.
KIND_ALIAS = {"ChoosePlayer": "TargetPlayer", "AttackPlayer": "Attack"}
PLAYER_KINDS = ("TargetPlayer", "ChoosePlayer")
# Which slot of a move names a player (a seat), by the engine's kind.
PLAYER_SLOT = {"TargetPlayer": 0, "ChoosePlayer": 0, "AttackPlayer": 1}


def obj_seats(e: dict) -> list[int]:
    """An encoding's per-object seat numbers: its own (3+ seats), else from the zones (2 players)."""
    return e["obj_seat"] if "obj_seat" in e else [ZONE_SEAT[z] for z in e["zone"]]


CAP = 100.0


def _cap(v: float) -> float:
    return CAP if v > CAP else -CAP if v < -CAP else v


def _num(x) -> float:
    try:
        return float(x)
    except (TypeError, ValueError):  # "*", "1+*", None
        return 0.0


def static_rows(names: list[str], oracle: list[dict], tags: list[list[float]] | None = None) -> list[list[float]]:
    """One STATIC row per card number: its printed facts, matched by name (or front face), then its effect tags
    (`tags`, one row per card number; zeros when None). A name with no oracle entry (a token) gets zeros for the
    printed facts, "printed" included."""
    n_tags = len(TAGS)
    tags = tags or [[0.0] * n_tags] * len(names)
    return [r + list(t) for r, t in zip(_printed_rows(names, oracle), tags, strict=True)]


def _printed_rows(names: list[str], oracle: list[dict]) -> list[list[float]]:
    by_name = {}
    for o in oracle:
        by_name.setdefault(o["name"], o)
        by_name.setdefault(o["name"].split(" // ")[0], o)
    rows = []
    for n in names:
        o = by_name.get(n) or by_name.get(n.split(" // ")[0])
        if o is None:
            rows.append([0.0] * (len(STATIC) - len(TAGS)))
            continue
        tl = o.get("type_line", "").split(" // ")[0].split()
        kws = {k.lower() for k in o.get("keywords") or []}
        text = (o.get("oracle_text") or "").lower()
        row = [_num(o.get("cmc")) / 10]
        row += [float(c in (o.get("colors") or [])) for c in COLORS]
        row += [float(t in tl) for t in TYPES]
        row += [_num(o.get("power")) / 10, _num(o.get("toughness")) / 10]
        # Scryfall's keyword list misses some (granted keywords aside); the first line of rules text has them
        first = text.split("\n")[0]
        row += [float(k.lower() in kws or k.lower() in first.split(", ")) for k in KEYWORDS]
        rows.append(row + [1.0])
    return rows


@functools.cache
def card_table(set_name: str) -> tuple:
    """STATIC rows by card number for a set (the engine's card names against its oracle file); empty when
    either is missing, which makes every row zeros."""
    path = ROOT / "assets" / f"{set_name}_oracle.json"
    try:
        import bolt_engine as be

        from .cards import oracle_rows

        names = be.card_names() if set_name == "FDN" else be.card_names(set_name)
        path.stat()  # missing -> OSError -> empty table
        oracle = oracle_rows(set_name)  # with grown cards (pool-grow), matched by name
    except (ImportError, OSError, TypeError, ValueError):
        return ()
    return tuple(tuple(r) for r in static_rows(names, oracle, tag_rows(set_name, names)))


def _static(table, c: int) -> list[float]:
    return list(table[c]) if 0 <= c < len(table) else [0.0] * len(STATIC)


def _taxes(pl: dict) -> dict:
    """Commander id -> tax for one player's view (the observation's commander_tax, or the command zone)."""
    if "commander_tax" in pl:
        return dict(pl["commander_tax"])
    return {i: t for i, _c, t in pl.get("command") or []}


def encode(obs: dict, me: int, set_name: str | None = None) -> dict:
    """One decision point from `me`'s side. Lists, not tensors; `collate` batches them. `set_name` picks the
    printed-facts table (default BOLT_PLAY_SET, else FDN).

    Any seat count: with 3+ seats `opp` is the next opponent still in the game (the `opp_*` numbers), every
    opponent's objects are `opp_*` with their relative seat in "obj_seat", and MP_GLOBAL_NAMES are appended."""
    table = card_table((set_name or os.environ.get("BOLT_PLAY_SET") or "FDN").upper())
    p = obs["players"]
    n = len(p)
    multi = n > 2
    # opponents in turn order after me; opp = the first still in the game (in 2 players: 1 - me, as always)
    opps = [(me + k) % n for k in range(1, n)]
    opp = next((q for q in opps if not p[q].get("left")), opps[0])

    def rel(q) -> int:
        return (q - me) % n

    cmd_ids = {i for i, _ in obs.get("commanders") or []}
    tax = {}
    for pl in p:
        tax.update(_taxes(pl))
    combat = obs.get("combat") or {"attackers": [], "blocks": []}
    attacking = set(combat["attackers"])
    blocking = {b for b, _ in combat["blocks"]}
    blocked = {a for _, a in combat["blocks"]}
    obj_id, card, zone, feats, seat = [], [], [], [], []

    def add(i, c, z, f=None, who=None):
        obj_id.append(i)
        card.append(c + 1)
        zone.append(ZONE[z])
        seat.append(0 if who is None or not 0 <= who < n else 1 + rel(who))
        f = f or [0.0] * 13
        f += [float(i in cmd_ids), tax.get(i, 0) / 10]
        feats.append(f + _static(table, c) + [0.0] * len(CHOICE))

    for i, c in obs["players"][me]["hand"] or []:
        add(i, c, "my_hand", who=me)
    for e in obs["battlefield"]:
        f = [
            float(e["tapped"]), float(e["creature"]), float(e["land"]), e.get("power", 0) / 10,
            e.get("toughness", 0) / 10, e["damage"] / 10, e["counters"] / 5, (e["loyalty"] + e.get("defense", 0)) / 10,
            float(e["attached_to"] is not None),
            float(e["creature"] and e["entered_turn"] == obs["turn"]),
            float(e["id"] in attacking), float(e["id"] in blocking), float(e["id"] in blocked),
        ]  # fmt: skip
        add(e["id"], e["card"], "my_field" if e["controller"] == me else "opp_field", f, e["controller"])
    for i, c in obs["players"][me]["graveyard"]:
        add(i, c, "my_grave", who=me)
    for q in opps if multi else (opp,):
        for i, c in obs["players"][q]["graveyard"] or []:
            add(i, c, "opp_grave", who=q)
    for i, c in obs["exile"]:
        add(i, c, "exile")
    for i, c, ctrl in obs["stack"]:
        add(i, c, "my_stack" if ctrl == me else "opp_stack", who=ctrl)
    # The spell or ability whose targets are being chosen: on its way to the stack (the engine lists it
    # only once its targets are set). Without it a target choice can't tell a pump from removal.
    ch = obs.get("choosing")
    if ch and ch["id"] not in {x for x in obj_id}:
        add(ch["id"], ch["card"], "my_stack" if ch["controller"] == me else "opp_stack", who=ch["controller"])
    # Commander: each command zone (public). A commander on the stack with targets still to choose is the
    # `choosing` entry above, so it isn't listed twice.
    for who, z in ((me, "my_command"), *((q, "opp_command") for q in (opps if multi else (opp,)))):
        for i, c, _tax in p[who].get("command") or []:
            if i not in obj_id:
                add(i, c, z, who=who)

    if ch:  # the source, wherever it was listed (choosing.id is always in obj_id by now)
        src = feats[obj_id.index(ch["id"])]
        src[-2], src[-1] = 1.0, float(bool(ch.get("spell")))

    kind, _ = obs["pending"]
    # Life and library scale with the starting life (20 or 40), so a Commander game at 40 reads like a
    # 20-life game at 20; 20-life games encode exactly as before.
    is_cmd = bool(cmd_ids)
    start = obs.get("starting_life") or (40 if is_cmd else 20)
    k = start / 20
    g = [obs["turn"] / 30, float(obs["active"] == me)]
    g += [float(obs["step"] == s) for s in STEPS] + [float(kind == k) for k in PENDING]
    g += [p[me]["life"] / start, p[opp]["life"] / start, p[me]["hand_size"] / 10, p[opp]["hand_size"] / 10,
          p[me]["library"] / (40 * k), p[opp]["library"] / (40 * k), float(p[me]["lands_played"]),
          p[me]["pool"] / 10, len(obs["stack"]) / 5]  # fmt: skip
    # Commander damage: the most from any one commander (21 is lethal), taken by me and dealt by mine.
    taken = max((n for *_, n in p[me].get("commander_damage") or []), default=0)
    dealt = max((n for _i, _c, o, n in p[opp].get("commander_damage") or [] if o == me), default=0)
    owner = dict(obs.get("commanders") or [])
    my_tax = sum(t for i, t in tax.items() if owner.get(i) == me)
    opp_tax = sum(t for i, t in tax.items() if owner.get(i) == opp)
    g += [float(is_cmd), taken / 21, dealt / 21, my_tax / 10, opp_tax / 10]
    if multi:
        g += _mp_globals(obs, me, opps, start, k, owner, tax)

    where = {i: k for k, i in enumerate(obj_id)}
    act_kind, act_ptr, act_card, act_num, act_player = [], [], [], [], []
    dec = obs.get("decision") or {}
    # MyriadCopy (3+ seats): its Yes move means "a copy attacking decision['player']"
    myriad = dec.get("player") if multi and kind == "Decide" and dec.get("kind") == "MyriadCopy" else None
    for (raw, a, b, c), cards in zip(obs["legal_actions"], obs["legal_cards"], strict=True):
        k = KIND_ALIAS.get(raw, raw)
        act_kind.append(KINDS.index(k) if k in KINDS else len(KINDS))
        values = (a, b, c)
        slot = PLAYER_SLOT.get(raw)
        act_ptr.append([where.get(v, -1) if cards[s] >= 0 else -1 for s, v in enumerate(values)])
        act_card.append([cards[s] + 1 if cards[s] >= 0 else 0 for s in range(3)])
        # a player is not a number (TargetPlayer / ChoosePlayer: no numbers at all, as always; AttackPlayer: its seat)
        nums = [v for s, v in enumerate(values) if cards[s] < 0 and v >= 0 and k not in PLAYER_KINDS and s != slot]
        act_num.append([(nums[0] if nums else 0) / 10, (nums[1] if len(nums) > 1 else 0) / 10])
        # 1 + the target's relative seat: 1 me, 2 the next seat (in 2 players, the opponent: as always)
        who = values[slot] if slot is not None else myriad if raw == "Yes" else None
        act_player.append(1 + rel(who) if who is not None and 0 <= who < n else 0)
    # Every number capped at +-CAP (a power of 1,000+ from doubling, a life total in the thousands): inputs stay in
    # range for the network and for float16 storage, and acting and training see the same values.
    feats = [[_cap(v) for v in f] for f in feats]
    g = [_cap(v) for v in g]
    act_num = [[_cap(v) for v in nums] for nums in act_num]
    out = {
        "obj_id": obj_id, "card": card, "zone": zone, "feats": feats, "globals": g, "global_names": GLOBAL_NAMES,
        "act_kind": act_kind, "act_ptr": act_ptr, "act_card": act_card, "act_num": act_num, "act_player": act_player,
    }  # fmt: skip
    if multi:  # appended keys only with 3+ seats: a 2-player encoding is exactly what it was
        out["global_names"] = ALL_GLOBAL_NAMES
        out["obj_seat"] = seat
    return out


def _mp_globals(obs: dict, me: int, opps: list, start: float, k: float, owner: dict, tax: dict) -> list[float]:
    """MP_GLOBAL_NAMES for a 3+ seat position (capped like the rest). Poison and initiative are read from the
    observation when it has them (zeros otherwise)."""
    p = obs["players"]
    n = len(p)
    dec = obs.get("decision") or {}
    # the engine asks these as a "Decide" pending whose decision names them ({kind, purpose, source})
    kind = dec.get("kind") if obs["pending"][0] == "Decide" and dec.get("kind") in MP_PENDING else obs["pending"][0]
    monarch, initiative = obs.get("monarch"), obs.get("initiative")
    g = [n / MAX_SEATS, sum(not pl.get("left") for pl in p) / MAX_SEATS]
    g += [float(kind == x) for x in MP_PENDING]
    g += [float(kind == "ChooseOpponent" and dec.get("purpose") in ATTACK_PURPOSES)]
    g += [
        (p[me].get("poison") or 0) / 10,
        float(monarch is not None and monarch == me),
        float(initiative is not None and initiative == me),
    ]
    mine = p[me].get("commander_damage") or []
    for slot in range(1, MAX_SEATS):
        if slot > len(opps):
            g += [0.0] * len(OPP_BLOCK)
            continue
        q = opps[slot - 1]
        pl = p[q]
        taken = max((x for _i, _c, o, x in mine if o == q), default=0)
        dealt = max((x for _i, _c, o, x in pl.get("commander_damage") or [] if o == me), default=0)
        g += [1.0, float(not pl.get("left")), pl["life"] / start, pl["hand_size"] / 10, pl["library"] / (40 * k),
              taken / 21, dealt / 21, sum(t for i, t in tax.items() if owner.get(i) == q) / 10,
              (pl.get("poison") or 0) / 10, float(monarch == q), float(initiative == q)]  # fmt: skip
    decide = dec.get("kind") if obs["pending"][0] == "Decide" else None
    g += [float(decide == x) for x in MP_DECIDE_LATE]
    return g


def collate(batch: list[dict]) -> dict:
    """Pad a list of encodings into tensors. Masks are True where a slot is padding."""
    b = len(batch)
    t = max(1, max(len(e["card"]) for e in batch))
    a = max(len(e["act_kind"]) for e in batch)
    # 2-player encodings are narrower (no MP_GLOBAL_NAMES): zeros, when a batch mixes seat counts
    width = max(len(e["globals"]) for e in batch)
    out = {
        "card": torch.zeros(b, t, dtype=torch.long),
        "zone": torch.zeros(b, t, dtype=torch.long),
        "obj_seat": torch.zeros(b, t, dtype=torch.long),
        "feats": torch.zeros(b, t, len(FEATS)),
        "obj_pad": torch.ones(b, t, dtype=torch.bool),
        "globals": torch.tensor(
            [e["globals"] + [0.0] * (width - len(e["globals"])) for e in batch], dtype=torch.float32
        ),
        "act_kind": torch.zeros(b, a, dtype=torch.long),
        "act_ptr": torch.full((b, a, 3), -1, dtype=torch.long),
        "act_card": torch.zeros(b, a, 3, dtype=torch.long),
        "act_num": torch.zeros(b, a, 2),
        "act_player": torch.zeros(b, a, dtype=torch.long),
        "act_pad": torch.ones(b, a, dtype=torch.bool),
    }
    for i, e in enumerate(batch):
        n, m = len(e["card"]), len(e["act_kind"])
        if n:
            out["card"][i, :n] = torch.tensor(e["card"])
            out["zone"][i, :n] = torch.tensor(e["zone"])
            out["obj_seat"][i, :n] = torch.tensor(obj_seats(e))
            out["feats"][i, :n] = torch.tensor(e["feats"])
            out["obj_pad"][i, :n] = False
        out["act_kind"][i, :m] = torch.tensor(e["act_kind"])
        out["act_ptr"][i, :m] = torch.tensor(e["act_ptr"])
        out["act_card"][i, :m] = torch.tensor(e["act_card"])
        out["act_num"][i, :m] = torch.tensor(e["act_num"])
        out["act_player"][i, :m] = torch.tensor(e["act_player"])
        out["act_pad"][i, :m] = False
    return out
