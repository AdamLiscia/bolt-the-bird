"""The Bolt service: draft against Bolt and play against it over HTTP (contract: docs/api.md).

    BOLT_KEY=... python -m bolt.service        # http://127.0.0.1:8766, one process

Foundations only. Every request needs the header X-Bolt-Key. Games live in memory. Nothing here talks
to Nerd Leagues or any database: NL calls this; this never calls NL.
"""

import hashlib
import json
import os
import re
import secrets
import threading
import time
from contextlib import asynccontextmanager, contextmanager, suppress
from dataclasses import dataclass, field
from importlib.metadata import version as pkg_version
from pathlib import Path
from typing import Any

import bolt_engine as be
import numpy as np
import torch
from fastapi import APIRouter, FastAPI, Request
from fastapi.responses import JSONResponse
from pydantic import BaseModel

from bolt import mp_zero_shot
from bolt.practice import PracticeDraft
from bolt.replay import Replays
from bolt.service_view import BACKS, SET, actions, back_image, chooser_of, secret_label, secret_masked, state

SETS = [SET]  # one set per process: BOLT_SET (default FDN); the Tarkir service runs on 8767 with TDM
MAX_TURNS, MAX_MOVES = 200, 20_000
IDLE_SECONDS = 6 * 3600
# A game counts as in play (GET /health games_active) if it isn't over and was used this recently. The
# guard (scripts/guard.sh) waits for none in play before recycling the service: on 2026-12-04 its 12-hour
# limit killed a practice game mid-turn.
ACTIVE_SECONDS = 30 * 60
# Every game that ends, is deleted or idles out leaves its whole log here, one JSON line per game
# (12-03: a practice game's log went with its DELETE and "what happened?" had no answer). Relative to
# the serve tree, which serve_set.sh runs from. GET /v1/game/{id}/archive and /v1/archive read it.
ARCHIVE = "logs/game_archive.jsonl"  # BOLT_GAME_ARCHIVE overrides it
# The smart pilot's time per decision in Commander, in ms: some 1v1 Commander positions took minutes to
# search in full. Past it, the pilot plays the best move scored so far. FDN and TDM search in full.
CASUAL_SIZE_SLACK = 2  # strict=False: decks of 98-102 cards are allowed, with a warning
CMD_SMART_MS = 750  # per smart-pilot decision in CMD games: uncapped, a Commander move can take minutes
BASIC_NAMES = {"W": "Plains", "U": "Island", "B": "Swamp", "R": "Mountain", "G": "Forest"}
MAX_SEATS = 6  # a Commander table of 2-6 seats (docs/api.md, Multiplayer)
# formats "standard" and "modern" (docs/api.md, Standard and Modern games): the same plain 1v1 game and deck rules
# (legality and bans are the caller's to check): a 60+ card main deck, at most 4 copies of a card across main and
# sideboard (basic lands and "A deck can have any number of cards named ..." exempt), and a sideboard of up to 15 that
# is checked but not played (Bo1: the engine never sees it).
STD_MIN_MAIN, STD_MAX_COPIES, STD_MAX_SIDEBOARD = 60, 4, 15
CONSTRUCTED_FORMATS = ("standard", "modern")


def scaled(budget: int, seats: int) -> int:
    """A per-game budget (idle time, turns, moves) for `seats` players: max(today's, today's * seats / 2), so a
    1v1 keeps exactly today's."""
    return max(budget, budget * seats // 2)


def seats_game(decks: list[list[int]], commanders: list[list[int]], seed: int, first: int, **kw):
    """A Commander game of 3-6 seats (the engine's `Game.commander_seats`). The one seam multiplayer
    tests replace with a fake game."""
    if not hasattr(be.Game, "commander_seats"):
        raise ApiError(422, "this engine has no multiplayer yet (bolt_engine.Game.commander_seats)")
    return be.Game.commander_seats(decks, commanders, seed, first=first, set=SET, **kw)


def engine_multi_combat() -> bool:
    """Whether the installed engine has per-attacker combat for 3+ seats (`commander_seats(multi_combat=)`)."""
    f = getattr(be.Game, "commander_seats", None)
    return f is not None and "multi_combat" in (getattr(f, "__text_signature__", None) or f.__doc__ or "")


def rules_pilot(g, seat: int, seed: int, **_) -> int:
    """The rules player's move for whichever seat is to act."""
    return g.baseline()


# Who plays a non-human seat of a 3+ seat game: pilot(game, seat, seed, kit=, model_lock=) -> index into the
# legal actions. The game may be a clone (the service thinks without holding the game's lock). "bolt" is the
# zero-shot network seeing all opponents as one (bolt.mp_zero_shot); it needs a play network (the kit's, or the
# checkpoint named by BOLT_MP_NET), and a request naming it is refused while there is none. "net" is a network
# trained on 3+ seat games playing the table as it is (bolt.mp_zero_shot.net_pilot, checkpoint BOLT_MP_PLAY_NET),
# offered only while that checkpoint loads.
MP_PILOTS: dict[str, Any] = {"rules": rules_pilot, "bolt": mp_zero_shot.bolt_pilot, "net": mp_zero_shot.net_pilot}
NEEDS_NET = {"bolt", "net"}


def pilot_ready(p: str, kit) -> bool:
    """Whether 3+ seat pilot `p` can play now: those in NEEDS_NET only while their network loads."""
    if p == "bolt":
        return mp_zero_shot.net_for(kit) is not None
    if p == "net":
        return mp_zero_shot.play_net() is not None
    return p in MP_PILOTS


class ApiError(Exception):
    def __init__(self, status: int, error: str, **extra):
        self.status, self.body = status, {"error": error, **extra}


@dataclass
class Kit:
    """What the service needs; `load_kit` builds the real one."""

    info: Any  # bolt.cards.CardInfo (card numbering = the engine's)
    bolt: Any  # DraftTransformer, the trained drafter
    human: Any  # DraftTransformer, the human-imitation drafter
    judge: Any  # DeckJudge, for the deck builder
    packs: Any  # (n, 15) real FDN opening packs, ids + 1
    net: Any  # PlayNet, the trained player
    models: dict = field(default_factory=dict)
    images: dict = field(default_factory=dict)  # card name -> Scryfall "normal" image URL (hotlinked by NL)
    tokens: list = field(default_factory=list)  # assets/FDN_token_images.json: the engine's tokens


def engine_game(a: list[int], b: list[int], seed: int, first: int = 0):
    """A game of this process's set (FDN keeps the engine's original call)."""
    if SET == "FDN":
        return be.Game(a, b, seed=seed, first=first)
    return be.Game(a, b, seed=seed, first=first, set=SET)


def load_cmd_kit() -> Kit:
    """The Commander pool (every scripted card across sets): no drafting, no bot, no judge."""
    import json

    from bolt.cards import CardInfo
    from bolt.data import ASSETS

    images = json.loads((ASSETS / "CMD_card_images.json").read_text())
    tokens = token_rows("CMD")
    return Kit(info=CardInfo("CMD"), bolt=None, human=None, judge=None, packs=None, net=None,
               models={"drafter": None, "human_drafter": None, "player": None}, images=images, tokens=tokens)  # fmt: skip


def token_rows(code: str) -> list:
    """The set's engine tokens, each with a Scryfall token image (assets/token_images.json, matched on name and
    power/toughness, then name alone; None when Scryfall has no such token)."""
    import json

    from bolt.data import ASSETS

    path = ASSETS / "token_images.json"
    imgs = json.loads(path.read_text()) if path.exists() else {"by_key": {}, "by_name": {}}

    def image(n, pw, t, ty):
        key = f"{n}|{pw}|{t}" if "Creature" in ty else f"{n}||"
        return imgs["by_key"].get(key) or imgs["by_name"].get(n)

    return [{"card_id": i, "name": n, "power": pw, "toughness": t, "colors": c, "types": ty,
             "image": image(n, pw, t, ty)} for i, n, pw, t, c, ty in be.token_info(code)]  # fmt: skip


def load_set_kit(code: str) -> Kit:
    """A set without a trained player or deck judge (Tarkir): one drafter, trained on 17lands human picks,
    plays both drafting roles; decks are built by a simple rule (`simple_build`)."""
    import json

    from bolt.cards import CardInfo
    from bolt.data import ASSETS, ROOT
    from bolt.models import DraftTransformer

    info = CardInfo(code)
    drafter = DraftTransformer(info.n)
    name = f"{code}_transformer.pt"
    drafter.load_state_dict(torch.load(ROOT / "checkpoints" / name, map_location="cpu"))
    drafter.eval()
    images = json.loads((ASSETS / f"{code}_card_images.json").read_text())
    tokens = token_rows(code)
    return Kit(info=info, bolt=drafter, human=drafter, judge=None, packs=np.load(ASSETS / f"{code}_sample_packs.npy"),
               net=None, models={"drafter": name, "human_drafter": name, "player": None}, images=images,
               tokens=tokens)  # fmt: skip


def simple_build(info, pool: list[int]) -> dict:
    """A 40-card deck from a pool without a deck judge: the two colors with the most playable cards,
    up to 23 spells (rares first, then by mana value), on-color nonbasic lands, basics split by pips."""
    from itertools import combinations

    cards = [info.info[c] for c in pool]
    nonbasic = [i for i, c in enumerate(cards) if c["rarity"] != "basic"]

    def fits(c, pair):
        return set(c["color"]) <= set(pair)

    def spells_of(pair):
        return [i for i in nonbasic if fits(cards[i], pair) and "Land" not in " ".join(cards[i]["types"])]

    pairs = ["".join(p) for p in combinations("WUBRG", 2)]
    best = max(pairs, key=lambda pr: (len(spells_of(pr)), sum(len(cards[i]["color"]) for i in spells_of(pr))))
    order = {"mythic": 0, "rare": 1, "uncommon": 2, "common": 3}
    spells = sorted(spells_of(best), key=lambda i: (order.get(cards[i]["rarity"], 4), len(cards[i]["color"]) == 0))
    spells = spells[:23]
    lands = [i for i in nonbasic if "Land" in " ".join(cards[i]["types"]) and fits(cards[i], best)][:3]
    n_basics = 40 - len(spells) - len(lands)
    pips = {col: sum(cards[i]["color"].count(col) for i in spells) for col in best}
    total = sum(pips.values()) or 1
    split = {col: round(n_basics * pips[col] / total) for col in best}
    split[best[0]] += n_basics - sum(split.values())
    main: dict[str, int] = {}
    for i in spells + lands:
        main[cards[i]["name"]] = main.get(cards[i]["name"], 0) + 1
    return {"main": [{"name": n, "qty": q} for n, q in main.items()],
            "lands": {col: n for col, n in split.items() if n > 0},  # keyed by colour, like FDN
            "colors": best, "cards": 40, "judged_win_rate": None}  # fmt: skip


def load_kit() -> Kit:
    if SET == "CMD":
        return load_cmd_kit()
    if SET != "FDN":
        return load_set_kit(SET)
    from bolt.cards import CardInfo
    from bolt.data import ASSETS, ROOT
    from bolt.judge import DeckJudge
    from bolt.models import DraftTransformer

    info = CardInfo()
    ck = ROOT / "checkpoints"

    def load(cls, f):
        m = cls(info.n)
        m.load_state_dict(torch.load(ck / f, map_location="cpu"))
        return m.eval()

    import json

    images = json.loads((ROOT / "practice" / "fdn_images.json").read_text())
    tokens = json.loads((ASSETS / "FDN_token_images.json").read_text())
    c = torch.load(ck / "play" / "play_v3_ppo4_i170.pt", map_location="cpu", weights_only=False)
    from bolt.play_net import load_checkpoint

    net = load_checkpoint(c, set_name="FDN")  # FDN tokens added since it was trained get rows
    return Kit(info=info, bolt=load(DraftTransformer, "bot_ppo.pt"), human=load(DraftTransformer, "human_model.pt"),
               judge=load(DeckJudge, "judge_b.pt"), packs=np.load(ASSETS / "FDN_sample_packs.npy"), net=net.eval(),
               models={"drafter": "bot_ppo.pt", "human_drafter": "human_model.pt",
                       "player": "play_v3_ppo4_i170.pt"}, images=images, tokens=tokens)  # fmt: skip


# ---- request bodies -------------------------------------------------------------------------------


class Seat(BaseModel):
    seat: int
    pack: list[str]
    pool: list[str] = []
    pack_number: int
    pick_number: int


class PicksBody(BaseModel):
    set: str
    bot: str = "bolt"
    seats: list[Seat]


class PickBody(BaseModel):
    set: str
    pack: list[str]
    pool: list[str] = []
    pack_number: int
    pick_number: int
    bot: str = "bolt"


class BuildBody(BaseModel):
    set: str
    pool: list[str]


class RandomBody(BaseModel):
    set: str
    seed: int | None = None
    seat: int | str = 0  # 0-7, or "random"
    drafters: str = "human"  # the other 7 seats
    drafter: str = "bolt"  # seat 0: "bolt" (strongest; leans green-white) or "human" (varied, like people)
    colors: list[str] | None = None  # a soft preference: the deck among the 8 that best matches


class DraftBody(BaseModel):
    set: str
    seed: int | None = None
    human_seat: int = 0
    bots: str = "mix"  # "human", "bolt", or "mix" (one Bolt, six human-style)


class DraftPickBody(BaseModel):
    version: int
    card_id: int | None = None
    id: int | None = None  # the card's position in the pack, instead of card_id


class TableBody(BaseModel):
    set: str
    seed: int | None = None
    drafters: str = "mix"  # "human", "bolt", or "mix" (seat 0 Bolt, seven human-style)


class Mix:
    """Bot seats for a mixed table: the first row (seat 1) is Bolt, the rest are the human model."""

    def __init__(self, bolt, human):
        self.bolt, self.human = bolt, human

    def __call__(self, pool, pack, pn, pk):
        out = self.human(pool, pack, pn, pk)
        out[:1] = self.bolt(pool[:1], pack[:1], pn[:1], pk[:1])
        return out


RARITY = {"mythic": 0, "rare": 1, "uncommon": 2, "common": 3}
MAX_DRAFTS = 50


class Card(BaseModel):
    name: str
    qty: int = 1


class SeatDeck(BaseModel):
    """One seat's deck in a game of `seats` players (docs/api.md, Multiplayer)."""

    deck: list[Card]
    commander: str | list[str] | None = None  # a name, or two for partners
    name: str | None = None  # for the game archive only
    key: str | None = None  # NL's stable deck key (lane LS: loop keys and loop-found events)
    sideboard: list[Card] | None = None  # formats "standard"/"modern": checked, not played


class GameBody(BaseModel):
    set: str
    deck_a: list[Card] | None = None  # required unless `decks` is given
    deck_b: list[Card] | None = None
    human_seat: int = 0
    pilot: str = "network"
    seed: int | None = None
    first: int | None = None
    frames: bool = False
    human_seats: list[int] | None = None  # [0, 1]: two people, no bot seat
    manual_mana_seats: list[int] = []  # human seats that tap their own mana (TapForMana moves)
    format: str | None = None  # "commander" (docs/api.md, Commander games), "standard" or "modern" (constructed)
    commander_a: str | list[str] | None = None  # a name, or two for partners
    commander_b: str | list[str] | None = None
    sideboard_a: list[Card] | None = None  # "standard"/"modern": checked (at most 15), not handed to the engine
    sideboard_b: list[Card] | None = None
    deck_name_a: str | None = None  # for the game archive only
    deck_name_b: str | None = None
    deck_key_a: str | None = None  # NL's stable deck keys (lane LS: loop keys and loop-found events)
    deck_key_b: str | None = None
    starting_life: int = 40
    auto_command_zone: list[bool] = [False, False]  # per seat: always move the commander there
    strict: bool = True  # False (casual tables): a deck within 2 of 100 cards is a warning, not a problem
    seats: int = 2  # 2-6; 3+ is a Commander table (docs/api.md, Multiplayer)
    decks: list[SeatDeck] | None = None  # one per seat, instead of deck_a/deck_b and commander_a/commander_b
    pilots: list[str | None] | None = None  # 3+ seats: per seat, null for a person, else "rules" (the default)
    multi_combat: bool = False  # 3+ seats: each attacker picks the player it attacks (else combat-lite)


class ValidateBody(BaseModel):
    format: str = "commander"  # or "standard" / "modern"
    commander: str | list[str] | None = None  # required for "commander"
    deck: list[Card]
    sideboard: list[Card] = []  # "standard" / "modern" only
    strict: bool = True  # False (casual tables): a deck within 2 of 100 cards is a warning, not a problem


class ManaBody(BaseModel):
    seat: int
    manual: bool


class ConcedeBody(BaseModel):
    seat: int


class ActBody(BaseModel):
    seat: int
    action_index: int
    version: int
    frames: bool = False


class LoopRepeatBody(BaseModel):
    """Lane LS: repeat a loop the view offers (`state.loops.offers`)."""

    seat: int
    version: int
    loop_id: str  # "L3"
    n: int | str  # 1-1000, "max_safe" or "until_dead"
    frames: bool = False


class LoopRecordBody(BaseModel):
    seat: int
    version: int
    op: str  # start, done or cancel
    frames: bool = False


class LoopActivateBody(BaseModel):
    seat: int
    version: int
    action_index: int  # one of state.loops.activate_n
    n: int | str  # 1-1000 or "max_safe"
    frames: bool = False


LOOPS_LOG = "logs/loops_found.jsonl"  # BOLT_LOOPS_LOG overrides it
LOOPS_FOUND_IN_VIEW = 20  # state["loops_found"] keeps the latest this many


def loop_key(key_names: str, deck_key: str | None) -> tuple[str, str]:
    """The stable loop key (lane LS api_shape.md): the cycle's sorted card names, `|`-joined, `#`, the deck key;
    and its first 16 hex of sha1."""
    text = f"{key_names}#{deck_key or ''}"
    return hashlib.sha1(text.encode()).hexdigest()[:16], text


def seat_word(q: int | None, viewer: int) -> str | None:
    """A seat as `viewer` reads it, the way the view's labels name players: "you" or "player N"."""
    if q is None:
        return None
    return "you" if q == viewer else f"player {q + 1}"


MAX_FRAMES = 40
SEAT_FRAMES = 300  # boards kept per human seat for GET /frames


# ---- the service ----------------------------------------------------------------------------------


def smart(g, rollouts: int, candidates: int, seed: int) -> int:
    """The smart pilot's move; Commander's search is capped at CMD_SMART_MS."""
    if SET == "CMD":
        return g.smart(rollouts, candidates, seed, ms=CMD_SMART_MS)
    return g.smart(rollouts, candidates, seed)


def bot_move(rec, kit: Kit, model_lock: threading.Lock) -> int:
    """The bot seat's move (index into the legal actions). The engine releases Python's lock while the
    smart pilot searches, so other games and requests carry on meanwhile. When Bolt controls another
    seat's turn (CR 722, Cruel Entertainment), every pilot plays the rules player's minimal line for
    that seat (the engine's `baseline()` answers for `chooser()`)."""
    g, pilot = rec["game"], rec["pilot"]
    seed = (rec["seed"] * 1_000_003 + rec["moves"]) % 2**64
    if chooser_of(g) != g.to_act():
        # Bolt controls another seat's turn (CR 722.2, Cruel Entertainment): the rules player's minimal
        # line for that seat (pass, no attacks or blocks, decline), never the network. Known
        # simplification: revisit a learned adversarial policy if Bolt trains on Chaos.
        return g.baseline()
    if pilot == "rules":
        return g.baseline()
    if pilot == "smart":
        return smart(g, 1, 2, seed)
    if pilot == "smart_strong":
        return smart(g, 4, 6, seed)
    if g.observation(g.to_act())["pending"][0] == "ChooseTarget":
        # The network can't see the spell it's targeting for (the engine's view shows it only after
        # targets are chosen), so it aims pumps at the opponent's creatures 65% of the time. Until it's
        # retrained with that input, the smart player chooses its targets (it never made that mistake).
        return smart(g, 1, 2, seed)
    from bolt.play_encoding import collate, encode

    who = g.to_act()
    with model_lock, torch.no_grad():
        return int(kit.net(collate([encode(g.observation(who), who)]))[0][0].argmax())


def create_app(
    kit: Kit,
    key: str,
    max_games: int = 20,
    archive: str | None = None,
    loops: bool | None = None,
    loops_log: str | None = None,
) -> FastAPI:
    if not key:
        raise ValueError("a non-empty key is required (BOLT_KEY)")
    # Lane LS: loop shortcuts (CR 732) for human seats, passive loop detection for bot seats. Off unless
    # BOLT_LOOPS=1 (or loops=True): then nothing about games changes.
    loops_on = os.environ.get("BOLT_LOOPS") == "1" if loops is None else loops

    @asynccontextmanager
    async def lifespan(_app):
        yield
        # Stopping (SIGTERM from the guard or launchd): archive every game still in memory, so a restart
        # leaves a record of it (why "shutdown").
        for gid, rec in list(games.items()):
            archive(rec, gid, "shutdown")

    app = FastAPI(title="Bolt service", version="v1", lifespan=lifespan)
    # Locks: `lock` for the models and drafts (one request at a time); `games_lock` only for the games
    # dict (create, delete, purge, look up); each game's own `rec["lock"]` while it's read or played, so a
    # bot thinking in one game never holds up another game, /health or /deck/validate.
    lock = threading.Lock()
    games_lock = threading.Lock()
    games: dict[str, dict] = {}
    names = kit.info.names
    names_all = be.card_names() if SET == "FDN" else be.card_names(SET)  # the engine's objects, tokens included

    @app.exception_handler(ApiError)
    async def api_error(_request: Request, e: ApiError):
        return JSONResponse(e.body, status_code=e.status)

    @app.middleware("http")
    async def auth(request: Request, call_next):
        if not secrets.compare_digest(request.headers.get("x-bolt-key", ""), key):
            return JSONResponse({"error": "unauthorized"}, status_code=401)
        return await call_next(request)

    def check_set(s: str):
        if s.upper() not in SETS:
            raise ApiError(422, f"unsupported set {s!r}; supported: {SETS}")

    def ids_of(card_names: list[str]) -> list[int]:
        unknown = sorted({n for n in card_names if n not in kit.info.index})
        if unknown:
            raise ApiError(422, "unknown card names", unknown_names=unknown)
        return [kit.info.index[n] for n in card_names]

    def packs():
        if kit.packs is None:
            raise ApiError(422, f"no drafting for {SET}")
        return kit.packs

    def model(bot: str):
        if kit.bolt is None:
            raise ApiError(422, f"no drafting for {SET}")
        if bot not in ("bolt", "human"):
            raise ApiError(422, "bot must be 'bolt' or 'human'")
        return kit.bolt if bot == "bolt" else kit.human

    def rank(m, rows: list[tuple[list[int], list[int], int, int]]) -> list[list[dict]]:
        """rows: (pack ids, pool ids, pack_number 1-3, pick_number 1-14). Probabilities per pack card."""
        for pack, pool, pn, pk in rows:
            if not pack or len(pack) > 15 or len(pool) > 42 or not 1 <= pn <= 3 or not 1 <= pk <= 15:
                raise ApiError(422, "pack must hold 1-15 cards, pool at most 42; pack_number 1-3, pick_number 1-15")
        b = len(rows)
        pack_t = torch.zeros(b, 15, dtype=torch.long)
        pool_t = torch.zeros(b, 42, dtype=torch.long)
        for i, (pack, pool, _, _) in enumerate(rows):
            pack_t[i, : len(pack)] = torch.tensor(pack) + 1
            if pool:
                pool_t[i, : len(pool)] = torch.tensor(pool) + 1
        pn = torch.tensor([min(r[2], 3) - 1 for r in rows], dtype=torch.int8)
        pk = torch.tensor([min(r[3], 14) - 1 for r in rows], dtype=torch.int8)
        with torch.no_grad():
            probs = torch.softmax(m(pool_t, pack_t, pn, pk), 1)
        out = []
        for i, (pack, _, _, _) in enumerate(rows):
            counts: dict[int, int] = {}
            for c in pack:
                counts[c] = counts.get(c, 0) + 1
            ranked = [{"name": names[c], "score": float(probs[i, c]), "count": n} for c, n in counts.items()]
            out.append(sorted(ranked, key=lambda x: -x["score"]))
        return out

    def build_many(pools: list[list[int]]) -> list[dict]:
        if kit.judge is None:
            return [simple_build(kit.info, pool) for pool in pools]
        from bolt.deckbuild import build_decks

        counts = np.zeros((len(pools), kit.info.n))
        for i, pool in enumerate(pools):
            for c in pool:
                counts[i, c] += 1
        with torch.no_grad():
            decks, scores, labels = build_decks(counts, kit.judge, kit.info, torch.device("cpu"))
        basics = {kit.info.basic_id[col]: col for col in BASIC_NAMES}
        out = []
        for i in range(len(pools)):
            deck = np.asarray(decks[i]).astype(int)
            main = [{"name": names[c], "qty": int(n)} for c, n in enumerate(deck) if n and c not in basics]
            lands = {basics[c]: int(deck[c]) for c in basics if deck[c]}
            out.append({"main": main, "lands": lands, "colors": str(labels[i]).split()[0], "cards": int(deck.sum()),
                        "judged_win_rate": float(np.asarray(scores).reshape(-1)[i])})  # fmt: skip
        return out

    def build(pool: list[int]) -> dict:
        return build_many([pool])[0]

    router = APIRouter()

    @router.get("/health")
    def health():
        probe = engine_game([0] * 40, [0] * 40, seed=0).observation(0)  # what the installed engine reports
        features = ["frames", "tokens", "card_id", "human_seats", "wait", "concede", "replays"]
        if "decision" in probe:
            features.append("decision_details")
        if hasattr(be.Game, "commander_seats"):
            features.append("seats")
        if engine_multi_combat():
            features.append("multi_combat")
        if loops_on:
            features.append("loops")
        return {"ok": True, "api": "v1", "sets": SETS, "models": kit.models, "features": features,
                "engine": f"bolt-engine {pkg_version('bolt-engine')}", "games_live": len(games),
                "games_active": active_games(), "games_limit": max_games, "mp_pilots": available_pilots()}  # fmt: skip

    @router.get("/cards")
    def cards(set: str = "FDN"):  # noqa: A002 (the API's parameter name)
        check_set(set)
        cards_ = [{"card_id": i, "name": c["name"], "rarity": c["rarity"], "colors": c["color"], "types": c["types"],
                   "image": kit.images.get(c["name"]) or None, "token": False} for i, c in enumerate(kit.info.info) if c["name"]]  # fmt: skip
        cards_ += [{"card_id": t["card_id"], "name": t["name"], "rarity": "token", "colors": t["colors"],
                    "types": t["types"], "image": t["image"], "token": True, "power": t["power"],
                    "toughness": t["toughness"]} for t in kit.tokens]  # fmt: skip
        for c in cards_:  # double-faced cards: the back face too (docs/api.md)
            if not c["token"] and c["name"] in BACKS:
                c["back_name"] = BACKS[c["name"]]
                c["back_image"] = back_image(c["name"])
        return {"cards": cards_}

    @router.post("/draft/picks")
    def draft_picks(body: PicksBody):
        check_set(body.set)
        m = model(body.bot)
        unknown = sorted({n for s in body.seats for n in s.pack + s.pool if n not in kit.info.index})
        if unknown:
            raise ApiError(422, "unknown card names", unknown_names=unknown)
        if not body.seats:
            return {"picks": [], "model": kit.models["drafter" if body.bot == "bolt" else "human_drafter"]}
        rows = [(ids_of(s.pack), ids_of(s.pool), s.pack_number, s.pick_number) for s in body.seats]
        with lock:
            ranked = rank(m, rows)
        picks = []
        for s, r in zip(body.seats, ranked, strict=True):
            top = r[0]["name"]
            picks.append({"seat": s.seat, "name": next(n for n in s.pack if n == top), "ranked": r})
        return {"picks": picks, "model": kit.models["drafter" if body.bot == "bolt" else "human_drafter"]}

    @router.post("/draft/pick")
    def draft_pick(body: PickBody):
        check_set(body.set)
        m = model(body.bot)
        row = (ids_of(body.pack), ids_of(body.pool), body.pack_number, body.pick_number)
        with lock:
            return {"ranked": rank(m, [row])[0]}

    @router.post("/deck/build")
    def deck_build(body: BuildBody):
        check_set(body.set)
        pool = ids_of(body.pool)
        with lock:
            return build(pool)

    @router.post("/deck/random")
    def deck_random(body: RandomBody):
        check_set(body.set)
        if body.drafters not in ("human", "bolt") or body.drafter not in ("human", "bolt"):
            raise ApiError(422, "drafter and drafters must be 'human' or 'bolt'")
        if body.seat != "random" and body.seat not in range(8):
            raise ApiError(422, "seat must be 0-7 or 'random'")
        wanted = {c.upper() for c in body.colors or []}
        if not wanted <= set("WUBRG"):
            raise ApiError(422, "colors are W, U, B, R, G")
        seed = body.seed if body.seed is not None else secrets.randbelow(2**31)
        rng = np.random.default_rng(seed)
        with lock:
            others = kit.human if body.drafters == "human" else kit.bolt
            mine = kit.bolt if body.drafter == "bolt" else kit.human
            d = PracticeDraft(packs(), others, mine, kit.info.n, seed)
            while not d.done:
                probs = np.asarray(d.coach(), dtype=float)
                # Bolt takes its best card; the human model samples, the way people's picks vary
                i = (
                    int(np.argmax(probs))
                    if body.drafter == "bolt"
                    else int(rng.choice(len(probs), p=probs / probs.sum()))
                )
                d.pick(i)
            pools = d.pools()
            seats = list(range(8)) if body.seat == "random" or wanted else [int(body.seat)]
            decks = build_many([pools[s] for s in seats]) if len(seats) > 1 else [build(pools[seats[0]])]
            if wanted:
                score = [len(wanted & set(x["colors"])) for x in decks]
                best = [k for k, v in enumerate(score) if v == max(score)]
                k = 0 if 0 in best and body.seat != "random" else int(rng.choice(best))
            elif body.seat == "random":
                k = int(rng.integers(8))
            else:
                k = 0
            seat, deck = seats[k], decks[k]
        picks = [{"pack_number": pos // 14 + 1, "pick_number": pos % 14 + 1, "name": names[c]}
                 for pos, c in enumerate(pools[seat])]  # fmt: skip
        drafter = body.drafter if seat == 0 else body.drafters
        return {"seed": seed, "seat": seat, "drafter": drafter, "picks": picks, "deck": deck,
                "colors_matched": bool(wanted & set(deck["colors"])) if wanted else None}  # fmt: skip

    # ---- games --------------------------------------------------------------------------------

    supported = be.supported_mask(SET) if SET != "FDN" else None

    def commander_names(c) -> list[str]:
        names_ = [c] if isinstance(c, str) else list(c or [])
        if not 1 <= len(names_) <= 2:
            raise ApiError(422, "a commander is one name, or two for partners")
        return names_

    # Some deck lists truncate long double-faced names ("Etali, Primal Conqueror // Etali, Primal Sick"), and
    # the pool carries those as separate unscripted rows. Such a name means the one full name it begins.
    full_name: dict[str, str] = {}
    if supported is not None:
        names = list(kit.info.index)
        for n in names:
            if " // " in n and not supported[kit.info.index[n]]:
                longer = [m for m in names if m != n and m.startswith(n) and supported[kit.info.index[m]]]
                if len(longer) == 1:
                    full_name[n] = longer[0]

    def canon(n: str) -> str:
        n = full_name.get(n, n)
        # A deck list may name a two-part card in full ("Purging Stormbrood // Absorb Essence", an Omen or
        # Adventure) while the pool row and its script carry the front name only: use the front then.
        if n not in kit.info.index and " // " in n and n.split(" // ")[0] in kit.info.index:
            return n.split(" // ")[0]
        return n

    def check_commander_deck(
        commanders: list[str], cards_: list[Card], strict: bool = True
    ) -> tuple[list[int], list[int], dict]:
        """Ids for the commanders and the rest of the deck (a listed commander is taken out once),
        plus what's wrong: names outside the pool, cards not scripted yet, and deck problems."""
        commanders = [canon(n) for n in commanders]
        listed = []
        for c in cards_:
            listed += [canon(c.name)] * max(c.qty, 0)
        for n in commanders:
            if n in listed:
                listed.remove(n)
        unknown = sorted({n for n in listed + commanders if n not in kit.info.index})
        known = [n for n in listed if n in kit.info.index]
        cmd_ids = [kit.info.index[n] for n in commanders if n in kit.info.index]
        missing = sorted({n for n in known + [n for n in commanders if n in kit.info.index]
                          if supported is not None and not supported[kit.info.index[n]]})  # fmt: skip
        ids = [kit.info.index[n] for n in known]
        problems = [f"not a card in the pool: {n}" for n in unknown]
        if len(cmd_ids) == len(commanders):
            problems += be.commander_deck_problems(cmd_ids, ids, set=SET)
        warnings = []
        if not strict:  # casual tables: a slightly-off card count is the owner's to fix, not a block
            for p in list(problems):
                m = re.fullmatch(r"(\d+) cards with the commander, not 100", p)
                if m and abs(int(m.group(1)) - 100) <= CASUAL_SIZE_SLACK:
                    problems.remove(p)
                    warnings.append(p)
        # A name outside the pool is also a card still to script (and fetch): list it in both.
        return cmd_ids, ids, {"problems": problems, "warnings": warnings,
                              "missing": sorted(set(missing) | set(unknown))}  # fmt: skip

    # Standard's copy rule needs the printed text: basic lands (any number) and the cards that say how many a
    # deck can have ("any number", or "up to seven/nine").
    copy_limit: dict[str, int | None] = {}
    with suppress(OSError, ValueError):
        from bolt.cards import oracle_rows

        words = {"seven": 7, "nine": 9}
        for row in oracle_rows(SET):
            text = row.get("oracle_text") or ""
            if (
                "Basic" in (row.get("type_line") or "").split("—")[0]
                or "A deck can have any number of cards named" in text
            ):
                copy_limit[row["name"]] = None
            elif m := re.search(r"A deck can have up to (\w+) cards named", text):
                copy_limit[row["name"]] = words.get(m.group(1), STD_MAX_COPIES)

    def check_constructed_deck(cards_: list[Card], sideboard: list[Card] | None) -> tuple[list[int], dict]:
        """formats "standard" and "modern": ids for the main deck, plus what's wrong (check_commander_deck's keys).
        Main-deck names outside the pool or not scripted yet are `missing` and block the game; the same in the
        sideboard is only a warning, since a Bo1 game never plays it."""
        main, side = [], []
        for src, out in ((cards_, main), (sideboard or [], side)):
            for c in src:
                if c.qty < 0:
                    raise ApiError(422, f"qty must be at least 0 ({c.name})")
                out += [canon(c.name)] * c.qty
        unknown = sorted({n for n in main if n not in kit.info.index})
        missing = sorted({n for n in main if n in kit.info.index and supported is not None
                          and not supported[kit.info.index[n]]})  # fmt: skip
        problems = [f"not a card in the pool: {n}" for n in unknown]
        if len(main) < STD_MIN_MAIN:
            problems.append(f"{len(main)} cards in the main deck, at least {STD_MIN_MAIN}")
        if len(side) > STD_MAX_SIDEBOARD:
            problems.append(f"{len(side)} cards in the sideboard, at most {STD_MAX_SIDEBOARD}")
        counts: dict[str, int] = {}
        for n in main + side:
            counts[n] = counts.get(n, 0) + 1
        for n, k in counts.items():
            limit = copy_limit.get(n, STD_MAX_COPIES)
            if limit is not None and k > limit:
                problems.append(f"{k} copies of {n}, at most {limit}")
        warnings = [
            f"sideboard card not in the pool: {n}" for n in sorted({n for n in side if n not in kit.info.index})
        ]
        warnings += [f"sideboard card the engine doesn't play yet: {n}"
                     for n in sorted({n for n in side if n in kit.info.index and supported is not None
                                      and not supported[kit.info.index[n]]})]  # fmt: skip
        ids = [kit.info.index[n] for n in main if n in kit.info.index]
        return ids, {"problems": problems, "warnings": warnings, "missing": sorted(set(missing) | set(unknown))}

    @router.post("/deck/validate")
    def deck_validate(body: ValidateBody):
        if body.format in CONSTRUCTED_FORMATS:
            _, found = check_constructed_deck(body.deck, body.sideboard)
            return {"ok": not found["problems"] and not found["missing"], **found}
        if body.format != "commander":
            raise ApiError(422, "format must be 'commander', 'standard' or 'modern'")
        if body.commander is None:
            raise ApiError(422, "commander is required for format 'commander'")
        _, _, found = check_commander_deck(commander_names(body.commander), body.deck, body.strict)
        return {"ok": not found["problems"] and not found["missing"], **found}

    def deck_ids(cards_: list[Card]) -> list[int]:
        unknown = sorted({c.name for c in cards_ if c.name not in kit.info.index})
        if unknown:
            raise ApiError(422, "unknown card names", unknown_names=unknown)
        out = []
        for c in cards_:
            if c.qty < 1:
                raise ApiError(422, f"qty must be at least 1 ({c.name})")
            out += [kit.info.index[c.name]] * c.qty
        if not 40 <= len(out) <= 250:
            raise ApiError(422, f"a deck needs 40 to 250 cards, got {len(out)}")
        return out

    def active_games() -> int:
        now = time.time()
        return sum(1 for r in list(games.values()) if not r.get("archived") and now - r["used"] < ACTIVE_SECONDS)

    def purge():  # under games_lock
        now = time.time()
        for gid in [g for g, r in games.items() if now - r["used"] > scaled(IDLE_SECONDS, r.get("seats", 2))]:
            archive(games.pop(gid), gid, "idle")

    public = {"Battlefield", "Graveyard", "Stack", "Exile", "Gone"}
    hidden_moves = {"Bottom": "Puts a card on the bottom", "Pick": "Chooses a card"}

    def engine_events(rec, turn: int):
        """The engine's events since the last call, named. Hidden details are marked per seat
        (`_hide`: the seats that may not see the card) and masked when a seat reads the log."""
        g = rec["game"]
        for e in g.events(rec["engine_n"]):
            rec["engine_n"] += 1
            kind = e["kind"]
            if kind == "TurnBegan":
                rec["turn"] = e["turn"]
            out = {"n": len(rec["events"]), "turn": rec.get("turn", turn), "kind": kind}
            # SecretChoiceRevealed (lane MD): `choice` (a word), `chosen_player` or `number`; an object goes as target.
            for k in ("player", "amount", "from", "to", "owner", "target_player", "choice", "chosen_player", "number"):
                if k in e:
                    out[k] = e[k]
            hide = []
            seats = range(rec.get("seats", 2))
            if kind == "Drew":
                hide = [s for s in seats if s != e["player"]]
            elif kind == "Moved" and not ({e["from"], e["to"]} & public):
                hide = [s for s in seats if s != e["owner"]]
            if "id" in e:
                out["id"], out["name"], out["_hide"] = e["id"], names_all[e["card"]], hide
            if "target" in e:
                out["target"], out["target_name"] = e["target"], names_all[e["target_card"]]
            rec["events"].append(out)

    def seat_event(e: dict, seat: int) -> dict:
        """One log entry as `seat` may see it."""
        out = {k: v for k, v in e.items() if not k.startswith("_")}
        if seat in e.get("_hide", []):
            out.pop("id", None)
            out.pop("name", None)
        if e["kind"] == "Action" and e["seat"] != seat and e["move"] in hidden_moves:
            out["label"] = hidden_moves[e["move"]]
            out["objects"], out["cards"] = [], []  # which card stays hidden
        return secret_masked(out, e, seat)

    def snapshot(rec, gid: str, frames: list | None, seat: int):
        """Add `seat`'s current view to `frames` if anything visible to it changed."""
        if frames is None:
            return
        f = state(rec["game"], seat, version=rec["version"], game_id=gid)
        f["legal_actions"] = []
        f["event_n"] = len(rec["events"])
        if frames and (frames[-1]["view"], frames[-1]["turn"]) == (f["view"], f["turn"]):
            return  # nothing visible changed (a step change alone doesn't make a frame)
        frames.append(f)

    def remember(rec, gid: str):
        """Every human seat's frames since its last look, for GET /frames (a waiting player's boards)."""
        for seat in rec["humans"]:
            snapshot(rec, gid, rec["seat_frames"][seat], seat)
            del rec["seat_frames"][seat][:-SEAT_FRAMES]

    def apply(rec, i: int, gid: str = ""):
        g = rec["game"]
        who = g.to_act()
        by = chooser_of(g)
        obs = g.observation(who)
        a = actions(obs, who)[i]
        secret = secret_label(obs, who)  # a secret choice (lane MD): hidden from the other seats until revealed
        waiting = loop_batch(rec)  # lane LS: a loop batch waiting on this seat's window (CR 732.2)
        g.step(i)
        rec["moves"] += 1
        rec["version"] += 1
        entry = {"n": len(rec["events"]), "turn": obs["turn"], "kind": "Action", "seat": who, "move": a["kind"],
                 "label": a["label"], "objects": a["objects"], "cards": a["cards"]}  # fmt: skip
        if by != who:
            entry["by"] = by  # chosen by the player controlling `who`'s turn (CR 722.2)
        if "player" in a:
            entry["player"] = a["player"]
        if secret:
            entry["_secret"] = secret
        rec["events"].append(entry)
        engine_events(rec, obs["turn"])
        if waiting is not None and waiting.get("waiting_on") == who:
            loop_logged(rec, waiting["seat"], json.loads(g.loop_last_result(waiting["seat"]) or "null"))
        loops_collect(rec, gid)
        remember(rec, gid)

    # ---- Lane LS: loop shortcuts (CR 732), "activate N times", loop-found events ----------------------
    loops_log_path = Path(loops_log or os.environ.get("BOLT_LOOPS_LOG") or LOOPS_LOG)
    loops_lock = threading.Lock()
    loop_events: list[dict] = []  # every loop-found event this service has written, seq ascending
    if loops_on and loops_log_path.exists():
        for line in loops_log_path.read_text().splitlines():
            with suppress(ValueError):
                loop_events.append(json.loads(line))

    def loops_enable(rec, n: int, deck_keys: list[str | None]):
        """Switch loops on for a new game (BOLT_LOOPS): offers for the people, detection for the bots."""
        if not loops_on:
            return
        bots = [s for s in range(n) if s not in rec["humans"]]
        rec["game"].enable_loops(sorted(rec["humans"]), bots)
        rec.update(loops=True, deck_keys=deck_keys, loop_found_n=0, loops_found=[], loop_last={}, loop_rec_since={})

    def loop_batch(rec) -> dict | None:
        if not rec.get("loops"):
            return None
        b = rec["game"].loop_batch()
        return None if b is None else json.loads(b)

    def loop_logged(rec, seat: int, result: dict | None):
        """Keep `seat`'s batch result for its view, and log a finished batch."""
        if result is None:
            return
        rec["loop_last"][seat] = result
        if result["status"] == "waiting":
            return
        what = "Activated an ability" if result.get("source") == "activation" else "Repeated a loop"
        label = f"{what} \u00d7{result['done']}"
        if result.get("total_text") and result["done"]:
            label += f" ({result['total_text']})"
        if result.get("stopped"):
            label += f": {result['stopped']['text']}"
        rec["events"].append({"n": len(rec["events"]), "turn": rec.get("turn", 0), "kind": "Loop", "seat": seat,
                              "label": label, "loop_id": result.get("loop_id"), "done": result["done"],
                              "stopped": result.get("stopped")})  # fmt: skip

    def loops_collect(rec, gid: str):
        """New loop-found events from the engine: into the game's view, the JSONL and GET /loops."""
        if not rec.get("loops"):
            return
        g = rec["game"]
        new = g.loop_found(rec["loop_found_n"])
        if not new:
            return
        rec["loop_found_n"] += len(new)
        for seat, js in new:
            f = json.loads(js)
            deck_key = rec["deck_keys"][seat] if seat < len(rec["deck_keys"]) else None
            k, text = loop_key(f["key_names"], deck_key)
            decks = rec.get("decks") or []
            ev = {"time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "game_id": gid, "seat": seat,
                  "pilot": "human" if seat in rec["humans"] else "bolt", "deck_key": deck_key,
                  "deck_label": decks[seat].get("name") if seat < len(decks) else None,
                  "key": k, "key_text": text, "source": f["source"], "cards": f["cards"], "delta": f["delta"],
                  "delta_text": f["delta_text"], "unbounded": f["unbounded"], "turn": f["turn"]}  # fmt: skip
            with loops_lock:
                ev = {"seq": (loop_events[-1]["seq"] + 1) if loop_events else 1, **ev}
                loop_events.append(ev)
                try:
                    loops_log_path.parent.mkdir(parents=True, exist_ok=True)
                    with loops_log_path.open("a") as fh:
                        fh.write(json.dumps(ev) + "\n")
                except OSError as e:  # losing a log line must never fail a game request
                    print(f"loops log: {e}", flush=True)
            rec["loops_found"].append(ev)

    def offer_view(rec, seat: int, o: dict) -> dict:
        k, text = loop_key(o.pop("key_names"), rec["deck_keys"][seat] if seat < len(rec["deck_keys"]) else None)
        o.pop("seat", None)
        return {"loop_id": o.pop("loop_id"), "key": k, "key_text": text, **o}

    def loops_view(rec, s: dict, seat: int, since_seq: int | None = None):
        """`state["loops"]` (human seats) and `state["loops_found"]` (lane LS api_shape.md)."""
        if not rec.get("loops"):
            return
        g = rec["game"]
        found = rec["loops_found"]
        if since_seq is not None:
            found = [e for e in found if e["seq"] > since_seq]
        s["loops_found"] = found[-LOOPS_FOUND_IN_VIEW:]
        if seat not in rec["humans"]:
            return
        mine = not s.get("over") and s.get("to_act") == seat
        b = loop_batch(rec)
        offers = [offer_view(rec, seat, o) for o in json.loads(g.loop_offers(seat))] if mine else []
        n_rec = g.loop_recording(seat)
        out = {
            "offers": offers,
            "activate_n": list(g.loop_activatable(seat)) if mine else [],
            "recording": None if n_rec is None else {"since_version": rec["loop_rec_since"].get(seat), "steps": n_rec},
            "batch": None,
            "proposal": None,
            "last_result": rec["loop_last"].get(seat),
        }
        if b is not None:
            if b["seat"] == seat:
                out["batch"] = {**b, "waiting_on_view": seat_word(b["waiting_on"], seat)}
            if b.get("waiting_on") == seat:
                asked = b["asked"] if isinstance(b["asked"], int) else b["asked"].replace("_", " ")
                out["proposal"] = {
                    "by": b["seat"], "by_view": seat_word(b["seat"], seat), "loop_id": b["loop_id"], "asked": b["asked"],
                    "delta_text": b["delta_text"],
                    "text": f"Player {b['seat'] + 1} proposes to repeat a loop ({asked}): pass to accept, or respond",
                }  # fmt: skip
        s["loops"] = out

    def trim(frames: list) -> list:
        half = MAX_FRAMES // 2
        return frames if len(frames) <= MAX_FRAMES else frames[:half] + frames[-half:]

    def out_seats(g) -> set[int]:
        """The seats that have left a 3+ seat game (lost or conceded)."""
        return {p for p, pl in enumerate(g.observation(0)["players"]) if pl.get("left")}

    def placements(g) -> list:
        """Per seat: 1 = the winner, None while still in the game (3+ seats)."""
        if hasattr(g, "placements"):
            return [p or None for p in g.placements()]
        return [pl.get("placement") for pl in g.observation(0)["players"]]

    def available_pilots() -> list[str]:
        """The pilots a 3+ seat request may name: "bolt" and "net" only while their networks load."""
        return sorted(p for p in MP_PILOTS if pilot_ready(p, kit))

    def think(rec, who: int) -> int | None:
        """A 3+ seat game's bot move for `who`, worked out on a clone with the game's lock released, so the
        table's views and the other seats' requests aren't held up. None if the game moved meanwhile."""
        g, v = rec["game"], rec["version"]
        seed = (rec["seed"] * 1_000_003 + rec["moves"]) % 2**64
        pilot = MP_PILOTS[rec["pilots"][who]]
        if not hasattr(g, "clone"):
            return pilot(g, who, seed, kit=kit, model_lock=lock)
        copy = g.clone()
        rec["lock"].release()
        try:
            i = pilot(copy, who, seed, kit=kit, model_lock=lock)
        finally:
            rec["lock"].acquire()
        if rec["version"] != v or finished(rec) is not None or g.is_over():
            return None
        return i

    def advance_seats(rec, gid: str, frames: list | None, seat: int):
        """`advance` for 3+ seats: every non-human seat plays on its own turn to act. Stops when a person
        must decide, the game ends, or every person has left (the bots don't play it out)."""
        g, n = rec["game"], rec["seats"]
        while not g.is_over() and finished(rec) is None:
            if g.turn > scaled(MAX_TURNS, n) or rec["moves"] >= scaled(MAX_MOVES, n):
                rec["ended"] = {"winner": None, "outcome": "timeout", "placements": placements(g)}
                return
            if not rec["humans"] - out_seats(g):
                rec["ended"] = {"winner": None, "outcome": "eliminated", "placements": placements(g)}
                return
            who = g.to_act()
            legal = g.legal_actions()
            if who in rec["humans"]:
                real = [i for i, a in enumerate(legal) if a[0] != "TapForMana"]
                if len(real) > 1:
                    return
                apply(rec, real[0], gid)
            elif len(legal) == 1:
                apply(rec, 0, gid)
            else:
                i = think(rec, who)
                if i is None:
                    continue
                apply(rec, i, gid)
            snapshot(rec, gid, frames, seat)

    def advance(rec, gid: str = "", frames: list | None = None, seat: int = 0):
        """Bot moves and forced moves until a human seat must decide, or the game ends."""
        if rec.get("seats", 2) > 2:
            return advance_seats(rec, gid, frames, seat)
        g = rec["game"]
        while not g.is_over() and rec.get("conceded") is None:
            if g.turn > MAX_TURNS or rec["moves"] >= MAX_MOVES:
                rec["timeout"] = True
                return
            who = chooser_of(g)  # who answers (CR 722.2: a controlled turn's controller)
            legal = g.legal_actions()
            n = len(legal)
            if who in rec["humans"]:
                # Tapping mana isn't a reason to stop: with nothing else to do, the pass is forced.
                real = [i for i, a in enumerate(legal) if a[0] != "TapForMana"]
                if len(real) > 1:
                    return
                apply(rec, real[0], gid)
            else:
                apply(rec, 0 if n == 1 else bot_move(rec, kit, lock), gid)
            snapshot(rec, gid, frames, seat)

    archive_path = Path(archive or os.environ.get("BOLT_GAME_ARCHIVE") or ARCHIVE)
    archive_lock = threading.Lock()

    def archive(rec, gid: str, why: str):
        """Append `rec`'s game to the archive once: both decks, the result, final life and poison, and the
        whole event log as the service kept it (both seats, nothing masked: the archive is read with the
        service key, after the game). `why`: over, deleted, idle or shutdown. Never fails the request."""
        if rec.get("archived"):
            return
        rec["archived"] = why
        try:
            g = rec["game"]
            obs = g.observation(0)
            end = finished(rec)
            out = {
                "game_id": gid, "why": why, "time": time.strftime("%Y-%m-%dT%H:%M:%S%z"), "set": SET,
                "seed": rec["seed"], "humans": sorted(rec["humans"]), "pilot": rec["pilot"], "turn": g.turn,
                "moves": rec["moves"], "over": bool(g.is_over() or end), "result": end or g.result(),
                "end_reason": g.end_reason, "life": [p["life"] for p in obs["players"]],
                "poison": [g.poison(p) for p in range(rec.get("seats", 2))], "decks": rec.get("decks"),
                "events": [{k: v for k, v in e.items() if not k.startswith("_")} for e in rec["events"]],
            }  # fmt: skip
            if rec.get("seats", 2) > 2:
                out |= {"seats": rec["seats"], "pilots": rec["pilot_list"], "placements": placements(g)}
            if rec.get("format"):
                out["format"] = rec["format"]
            line = json.dumps(out, default=str)
            with archive_lock:
                archive_path.parent.mkdir(parents=True, exist_ok=True)
                with archive_path.open("a") as f:
                    f.write(line + "\n")
        except Exception as e:  # noqa: BLE001 - losing an archive line must never fail a game request
            print(f"archive {gid}: {type(e).__name__}: {e}", flush=True)

    def archive_if_over(rec, gid: str):
        if rec["game"].is_over() or finished(rec) is not None:
            archive(rec, gid, "over")

    def finished(rec) -> dict | None:
        if rec.get("ended") is not None:  # 3+ seats: the service ended it (concede, eliminated, timeout)
            return rec["ended"]
        if rec.get("conceded") is not None:
            return {"winner": 1 - rec["conceded"], "outcome": "concede", "conceded": rec["conceded"]}
        if rec.get("timeout"):
            return {"winner": None, "outcome": "timeout"}
        return None

    def view(rec, gid: str, seat: int | None = None, spectate: bool = False, since_seq: int | None = None) -> dict:
        seat = rec["human"] if seat is None else seat
        s = state(rec["game"], seat, version=rec["version"], game_id=gid, spectate=spectate)
        if seat in rec["humans"] and s.get("to_act") in rec["humans"] and s["to_act"] != seat:
            s["legal_actions"] = []  # the other player's decision
        end = finished(rec)
        if end:
            s.update(over=True, to_act=None, legal_actions=[], result=end)
        if rec.get("loops") and not spectate:
            loops_view(rec, s, seat, since_seq)
        return s

    def get(gid: str) -> dict:
        with games_lock:
            purge()
            if gid not in games:
                raise ApiError(404, "no such game")
            rec = games[gid]
            rec["used"] = time.time()
            return rec

    @contextmanager
    def locked(gid: str):
        """The game `gid`, held for this request alone."""
        rec = get(gid)
        with rec["lock"]:
            yield rec

    def seat_of(rec, seat: int | None) -> int:
        seat = rec["human"] if seat is None else seat
        if seat not in rec["humans"]:
            raise ApiError(422, f"seat {seat} isn't a human seat in this game ({sorted(rec['humans'])})")
        return seat

    @router.post("/game")
    def new_game(body: GameBody):
        check_set(body.set)
        if not 2 <= body.seats <= MAX_SEATS:
            raise ApiError(422, f"seats must be 2-{MAX_SEATS}")
        if body.seats > 2:
            return new_seats_game(body)
        if body.multi_combat:
            raise ApiError(422, "multi_combat is for 3 or more seats (a 1v1 has one defending player)")
        if body.decks is not None:  # a 1v1 given as `decks`: the same as deck_a/deck_b
            if len(body.decks) != 2:
                raise ApiError(422, "decks: one per seat (2)")
            a_, b_ = body.decks
            body = body.model_copy(update={"deck_a": a_.deck, "deck_b": b_.deck, "commander_a": a_.commander,
                                           "commander_b": b_.commander, "deck_name_a": a_.name,
                                           "deck_name_b": b_.name, "decks": None})  # fmt: skip
            if body.format in CONSTRUCTED_FORMATS:
                body = body.model_copy(update={"sideboard_a": a_.sideboard, "sideboard_b": b_.sideboard})
        if body.deck_a is None or body.deck_b is None:
            raise ApiError(422, "deck_a and deck_b are required (or decks, one per seat)")
        if body.multi_combat and not engine_multi_combat():
            raise ApiError(422, "this engine has no multi_combat yet (commander_seats(multi_combat=))")
        humans = body.human_seats if body.human_seats is not None else [body.human_seat]
        if not humans or not set(humans) <= {0, 1} or len(set(humans)) != len(humans):
            raise ApiError(422, "human_seats must be [0], [1] or [0, 1] (or human_seat 0 or 1)")
        if len(humans) == 1 and kit.net is None and body.pilot == "network":
            # No trained network for this set (CMD): the smart and rules pilots don't need one.
            raise ApiError(422, f"{SET} has no trained network yet: use pilot smart, smart_strong or rules")
        if len(humans) == 1 and body.pilot not in ("network", "smart", "smart_strong", "rules"):
            raise ApiError(422, "pilot must be network, smart, smart_strong or rules")
        commander = body.format == "commander"
        if commander:
            if len(body.auto_command_zone) != 2:
                raise ApiError(422, "auto_command_zone is two booleans, one per seat")
            sides = []
            for seat, (c, deck) in enumerate([(body.commander_a, body.deck_a), (body.commander_b, body.deck_b)]):
                ids_c, ids, found = check_commander_deck(commander_names(c), deck, body.strict)
                if found["missing"]:
                    raise ApiError(422, "cards the engine doesn't play yet", seat=seat, missing=found["missing"])
                if found["problems"]:
                    raise ApiError(422, "invalid_deck", seat=seat, problems=found["problems"])
                sides.append((ids_c, ids))
            (ca, a), (cb, b) = sides
        elif body.format in CONSTRUCTED_FORMATS:  # the plain 1v1 game (20 life, no command zone), constructed rules
            sides = []
            for seat, (deck, side) in enumerate([(body.deck_a, body.sideboard_a), (body.deck_b, body.sideboard_b)]):
                ids, found = check_constructed_deck(deck, side)
                if found["missing"]:
                    raise ApiError(422, "cards the engine doesn't play yet", seat=seat, missing=found["missing"])
                if found["problems"]:
                    raise ApiError(422, "invalid_deck", seat=seat, problems=found["problems"])
                sides.append(ids)
            a, b = sides
        elif body.format is not None:
            raise ApiError(422, "format must be 'commander', 'standard' or 'modern' (or left out for a 40-card game)")
        else:
            a, b = deck_ids(body.deck_a), deck_ids(body.deck_b)
        seed = body.seed if body.seed is not None else secrets.randbelow(2**31)
        first = body.first if body.first in (0, 1) else seed % 2
        with games_lock:
            purge()
            if len(games) >= max_games:
                raise ApiError(429, "too many games", limit=max_games)
        gid = "g_" + secrets.token_hex(6)
        game_lock = threading.Lock()
        with game_lock:
            if commander:
                game = be.Game.commander(a, b, ca, cb, seed, first=first, set=SET,
                                         starting_life=body.starting_life,
                                         auto_command_zone=tuple(body.auto_command_zone))  # fmt: skip
            else:
                game = engine_game(a, b, seed=seed, first=first)
            game.auto_pass = False  # forced passes go through `advance`, so frames can catch every moment
            game.smart_pay = True  # keep the colors the hand still needs (both seats)
            for s in body.manual_mana_seats:
                if s not in humans:
                    raise ApiError(422, f"manual_mana_seats: seat {s} isn't a human seat")
                game.set_manual_mana(s, True)
            rec = {"game": game, "human": humans[0], "humans": set(humans),
                   "pilot": body.pilot if len(humans) == 1 else None, "seed": seed, "version": 0, "moves": 0,
                   "events": [], "engine_n": 0, "used": time.time(), "seat_frames": {s: [] for s in humans},
                   "lock": game_lock, "decks": [
                       {"name": body.deck_name_a, "commanders": commander_names(body.commander_a) if commander else [],
                        "cards": [[c.name, c.qty] for c in body.deck_a]},
                       {"name": body.deck_name_b, "commanders": commander_names(body.commander_b) if commander else [],
                        "cards": [[c.name, c.qty] for c in body.deck_b]}]}  # fmt: skip
            # archive: the format and each sideboard (kept for Bo3, never played)
            if body.format in CONSTRUCTED_FORMATS:
                rec["format"] = body.format
                for d, side in zip(rec["decks"], (body.sideboard_a, body.sideboard_b), strict=True):
                    d["sideboard"] = [[c.name, c.qty] for c in side or []]
            loops_enable(rec, 2, [body.deck_key_a, body.deck_key_b])
            with games_lock:
                if len(games) >= max_games:  # another game was made meanwhile
                    raise ApiError(429, "too many games", limit=max_games)
                games[gid] = rec
            frames = [] if body.frames else None
            advance(rec, gid, frames, humans[0])
            archive_if_over(rec, gid)
            out = {"game_id": gid, "human_seats": sorted(humans), "state": view(rec, gid)}
            if frames is not None:
                out["frames"] = trim(frames)
            return out

    def new_seats_game(body: GameBody):
        """A Commander table of 3-6 seats: any seats are people, the rest bots (docs/api.md, Multiplayer)."""
        n = body.seats
        if body.format != "commander":
            raise ApiError(422, "a game of 3 or more seats is Commander: format must be 'commander'")
        if body.decks is None or len(body.decks) != n:
            raise ApiError(422, f"decks: one per seat ({n})")
        if body.multi_combat and not engine_multi_combat():
            raise ApiError(422, "this engine has no multi_combat yet (commander_seats(multi_combat=))")
        humans = body.human_seats if body.human_seats is not None else [body.human_seat]
        if not humans or not set(humans) <= set(range(n)) or len(set(humans)) != len(humans):
            raise ApiError(422, f"human_seats must be one or more different seats 0-{n - 1}")
        wanted = body.pilots if body.pilots is not None else [None] * n
        if len(wanted) != n:
            raise ApiError(422, f"pilots: one per seat ({n}), null for a person")
        pilots: list[str] = []
        for s, p in enumerate(wanted):
            if s in humans:
                if p not in (None, "human"):
                    raise ApiError(422, f"pilots: seat {s} is a person (null or 'human')")
                pilots.append("human")
            elif (p or "rules") not in MP_PILOTS or not pilot_ready(p or "rules", kit):
                raise ApiError(422, f"pilots: seat {s}: {p!r} isn't available for 3+ seats yet",
                               available=available_pilots())  # fmt: skip
            else:
                pilots.append(p or "rules")
        auto = list(body.auto_command_zone)
        if auto == [False, False]:  # the 1v1 default, left out
            auto = [False] * n
        if len(auto) != n:
            raise ApiError(422, f"auto_command_zone is {n} booleans, one per seat")
        sides = []
        for seat, sd in enumerate(body.decks):
            if sd.commander is None:
                raise ApiError(422, "a commander is one name, or two for partners", seat=seat)
            ids_c, ids, found = check_commander_deck(commander_names(sd.commander), sd.deck, body.strict)
            if found["missing"]:
                raise ApiError(422, "cards the engine doesn't play yet", seat=seat, missing=found["missing"])
            if found["problems"]:
                raise ApiError(422, "invalid_deck", seat=seat, problems=found["problems"])
            sides.append((ids_c, ids))
        for s in body.manual_mana_seats:
            if s not in humans:
                raise ApiError(422, f"manual_mana_seats: seat {s} isn't a human seat")
        seed = body.seed if body.seed is not None else secrets.randbelow(2**31)
        first = body.first if body.first in range(n) else seed % n
        with games_lock:
            purge()
            if len(games) >= max_games:
                raise ApiError(429, "too many games", limit=max_games)
        kw: dict[str, Any] = {}
        if body.starting_life != 40:
            kw["starting_life"] = body.starting_life
        if any(auto):
            kw["auto_command_zone"] = tuple(auto)
        if body.multi_combat:
            kw["multi_combat"] = True
        game = seats_game([ids for _, ids in sides], [c for c, _ in sides], seed, first, **kw)
        game.auto_pass = False
        game.smart_pay = True
        for s in body.manual_mana_seats:
            game.set_manual_mana(s, True)
        gid = "g_" + secrets.token_hex(6)
        game_lock = threading.Lock()
        with game_lock:
            rec = {"game": game, "human": humans[0], "humans": set(humans), "pilot": None, "seats": n,
                   "pilots": dict(enumerate(pilots)), "pilot_list": pilots, "seed": seed, "version": 0, "moves": 0,
                   "events": [], "engine_n": 0, "used": time.time(), "seat_frames": {s: [] for s in humans},
                   "lock": game_lock, "decks": [
                       {"name": sd.name, "commanders": commander_names(sd.commander),
                        "cards": [[c.name, c.qty] for c in sd.deck]} for sd in body.decks]}  # fmt: skip
            loops_enable(rec, n, [sd.key for sd in body.decks])
            with games_lock:
                if len(games) >= max_games:
                    raise ApiError(429, "too many games", limit=max_games)
                games[gid] = rec
            frames = [] if body.frames else None
            advance(rec, gid, frames, humans[0])
            archive_if_over(rec, gid)
            out = {"game_id": gid, "human_seats": sorted(humans), "seats": n, "pilots": pilots,
                   "state": view(rec, gid)}  # fmt: skip
            if body.multi_combat:
                out["multi_combat"] = True
            if frames is not None:
                out["frames"] = trim(frames)
            return out

    @router.get("/game/{gid}")
    def show(gid: str, seat: int | None = None, spectate: bool = False, since_seq: int | None = None):
        with locked(gid) as rec:
            if not spectate:
                return view(rec, gid, seat_of(rec, seat), since_seq=since_seq)
            # Read-only view of any seat, the bot's included (a streamer showing Bolt's hand). The caller
            # holds the service key and decides who may see it; nothing here can act for that seat.
            n = rec.get("seats", 2)
            if seat not in range(n):
                raise ApiError(422, "spectate needs seat 0 or 1" if n == 2 else f"spectate needs a seat 0-{n - 1}")
            s = view(rec, gid, seat, spectate=True)
            s["legal_actions"] = []
            s["spectate"] = True
            return s

    @router.post("/game/{gid}/mana")
    def set_mana(gid: str, body: ManaBody):
        """Switch a human seat between Auto (the engine pays) and Manual (TapForMana moves)."""
        with locked(gid) as rec:
            if body.seat not in rec["humans"]:
                raise ApiError(409, "not a human seat in this game", state=view(rec, gid))
            rec["game"].set_manual_mana(body.seat, body.manual)
            rec["version"] += 1
            advance(rec, gid, None, body.seat)
            archive_if_over(rec, gid)
            return view(rec, gid, body.seat)

    @router.post("/game/{gid}/act")
    def act(gid: str, body: ActBody):
        with locked(gid) as rec:
            if body.seat not in rec["humans"]:  # e.g. the bot's seat: not yours to play (409, as for a wrong turn)
                raise ApiError(409, "not a human seat in this game", state=view(rec, gid))
            seat = body.seat
            cur = view(rec, gid, seat)
            if cur["over"] or cur["to_act"] != seat or body.version != rec["version"]:
                raise ApiError(409, "stale version, game over, or not that seat's turn", state=cur)
            if not 0 <= body.action_index < len(cur["legal_actions"]):
                raise ApiError(422, f"action_index must be 0-{len(cur['legal_actions']) - 1}")
            frames = [] if body.frames else None
            apply(rec, body.action_index, gid)
            snapshot(rec, gid, frames, seat)  # your own move, resolved as far as it goes (lands tapped, spell cast)
            advance(rec, gid, frames, seat)
            archive_if_over(rec, gid)
            out = view(rec, gid, seat)
            if frames is not None:
                out["frames"] = trim(frames)
            return out

    def loops_off():
        return JSONResponse({"loops": "off"}, status_code=404)

    def loop_request(rec, gid: str, seat: int, version: int, need_turn: bool = True) -> dict:
        """Checks a loop request like /act does; returns the seat's current view."""
        if seat not in rec["humans"]:
            raise ApiError(409, "not a human seat in this game", state=view(rec, gid))
        cur = view(rec, gid, seat)
        if cur["over"] or version != rec["version"] or (need_turn and cur["to_act"] != seat):
            raise ApiError(409, "stale version, game over, or not that seat's turn", state=cur)
        return cur

    def loop_after(rec, gid: str, seat: int, frames: list | None, result: dict | None) -> dict:
        """After a batch or record call: log it, let bots (an opponent's window) move, answer with the view."""
        rec["version"] += 1
        engine_events(rec, rec.get("turn", 0))
        loop_logged(rec, seat, result)
        loops_collect(rec, gid)
        remember(rec, gid)
        snapshot(rec, gid, frames, seat)
        advance(rec, gid, frames, seat)
        archive_if_over(rec, gid)
        out = view(rec, gid, seat)
        if result is not None and result.get("status") == "waiting":  # the window may have closed meanwhile
            last = rec["game"].loop_last_result(seat)
            result = json.loads(last) if last else result
        out["loop_result"] = result
        if frames is not None:
            out["frames"] = trim(frames)
        return out

    def batch_n(n: int | str):
        if isinstance(n, int) or (isinstance(n, str) and n.isdigit()):
            k = int(n)
            if not 1 <= k <= 1000:
                raise ApiError(422, "n must be 1-1000, max_safe or until_dead")
            return k
        if n not in ("max_safe", "until_dead"):
            raise ApiError(422, "n must be 1-1000, max_safe or until_dead")
        return n

    @router.post("/game/{gid}/loop/repeat")
    def loop_repeat(gid: str, body: LoopRepeatBody):
        if not loops_on:
            return loops_off()
        with locked(gid) as rec:
            if not rec.get("loops"):
                return loops_off()
            loop_request(rec, gid, body.seat, body.version)
            if not re.fullmatch(r"L\d+", body.loop_id):
                raise ApiError(422, "loop_id is like L3 (from state.loops.offers)")
            try:
                r = rec["game"].loop_repeat(body.seat, int(body.loop_id[1:]), batch_n(body.n))
            except ValueError as e:
                raise ApiError(422, str(e), state=view(rec, gid, body.seat)) from None
            return loop_after(rec, gid, body.seat, [] if body.frames else None, json.loads(r))

    @router.post("/game/{gid}/loop/activate")
    def loop_activate(gid: str, body: LoopActivateBody):
        if not loops_on:
            return loops_off()
        with locked(gid) as rec:
            if not rec.get("loops"):
                return loops_off()
            cur = loop_request(rec, gid, body.seat, body.version)
            if body.action_index not in cur["loops"]["activate_n"]:
                raise ApiError(422, "action_index must be one of state.loops.activate_n", state=cur)
            n = batch_n(body.n)
            if n == "until_dead":
                raise ApiError(422, "activate N takes a number or max_safe", state=cur)
            try:
                r = json.loads(rec["game"].loop_activate(body.seat, body.action_index, n))
            except ValueError as e:
                raise ApiError(422, str(e), state=cur) from None
            r["source"] = "activation"
            return loop_after(rec, gid, body.seat, [] if body.frames else None, r)

    @router.post("/game/{gid}/loop/record")
    def loop_record(gid: str, body: LoopRecordBody):
        if not loops_on:
            return loops_off()
        with locked(gid) as rec:
            if not rec.get("loops"):
                return loops_off()
            if body.op not in ("start", "done", "cancel"):
                raise ApiError(422, "op must be start, done or cancel")
            loop_request(rec, gid, body.seat, body.version, need_turn=body.op != "cancel")
            r = json.loads(rec["game"].loop_record(body.seat, body.op))
            if body.op == "start" and r["ok"]:
                rec["loop_rec_since"][body.seat] = rec["version"]
            if r.get("offer"):
                r["offer"] = offer_view(rec, body.seat, r["offer"])
            rec["version"] += 1
            loops_collect(rec, gid)
            out = view(rec, gid, body.seat)
            out["loop_result"] = r
            return out

    @router.get("/loops")
    def loops_found(since: int = 0):
        """Loop-found events with seq > `since`, oldest first (lane LS)."""
        if not loops_on:
            return loops_off()
        with loops_lock:
            new = [e for e in loop_events if e["seq"] > since]
        return {"events": new, "next": new[-1]["seq"] if new else since}

    @router.get("/game/{gid}/frames")
    def seat_frames(gid: str, seat: int | None = None, since: int = 0):
        """`seat`'s boards after `since` (a version), for a player who was waiting."""
        with locked(gid) as rec:
            seat = seat_of(rec, seat)
            fr = [f for f in rec["seat_frames"][seat] if f["version"] > since]
            return {"frames": trim(fr), "version": rec["version"]}

    @router.get("/game/{gid}/version")
    def version(gid: str):
        with locked(gid) as rec:
            v = view(rec, gid)
            return {"version": rec["version"], "to_act": v["to_act"], "over": v["over"]}

    @router.get("/game/{gid}/wait")
    async def wait(gid: str, version: int, seat: int | None = None, timeout: float = 25.0):
        """Long-poll: returns as soon as the game's version differs from `version`, or after `timeout`."""
        import asyncio

        end = time.time() + max(0.0, min(timeout, 30.0))
        while True:
            rec = games.get(gid)
            if rec is None:
                raise ApiError(404, "no such game")
            over = rec["game"].is_over() or finished(rec) is not None
            if rec["version"] != version or over or time.time() >= end:
                to_act = None if over else chooser_of(rec["game"])
                return {"version": rec["version"], "to_act": to_act, "over": over, "changed": rec["version"] != version}
            await asyncio.sleep(0.2)

    def concede_seats(rec, gid: str, seat: int):
        """3+ seats: the seat leaves the game. The last person still in ends it (the bots don't play it out);
        otherwise the engine removes the seat and the others play on."""
        g = rec["game"]
        gone = out_seats(g)
        if finished(rec) is not None or g.is_over() or seat in gone:
            return
        others = rec["humans"] - gone - {seat}
        if others and not hasattr(g, "concede"):
            raise ApiError(409, "this engine can't remove a player yet (Game.concede)", state=view(rec, gid, seat))
        rec["version"] += 1
        rec["events"].append({"n": len(rec["events"]), "turn": g.turn, "kind": "Conceded", "player": seat})
        if not others:
            places = placements(g)
            places[seat] = rec["seats"] - len(gone)  # last of those still in
            rec["ended"] = {"winner": None, "outcome": "concede", "conceded": seat, "placements": places}
        else:
            g.concede(seat)
            engine_events(rec, g.turn)
            remember(rec, gid)
            advance(rec, gid, None, seat)
        archive_if_over(rec, gid)

    @router.post("/game/{gid}/concede")
    def concede(gid: str, body: ConcedeBody):
        with locked(gid) as rec:
            seat = seat_of(rec, body.seat)
            if rec.get("seats", 2) > 2:
                concede_seats(rec, gid, seat)
                return view(rec, gid, seat)
            if finished(rec) is None and not rec["game"].is_over():
                rec["conceded"] = seat
                rec["version"] += 1
                rec["events"].append({"n": len(rec["events"]), "turn": rec["game"].turn, "kind": "Conceded",
                                      "player": seat})  # fmt: skip
                archive_if_over(rec, gid)
            return view(rec, gid, seat)

    @router.get("/game/{gid}/log")
    def log(gid: str, since: int = 0, seat: int | None = None):
        with locked(gid) as rec:
            seat = seat_of(rec, seat)
            ev = [seat_event(e, seat) for e in rec["events"][max(0, since) :]]
            return {"events": ev, "next": len(rec["events"])}

    @router.delete("/game/{gid}")
    def end(gid: str):
        with locked(gid) as rec:
            archive(rec, gid, "deleted")
        with games_lock:
            games.pop(gid, None)
        return {"ok": True}

    def archived_games():
        """The archive's records, oldest first (a missing file: none)."""
        if not archive_path.exists():
            return []
        with archive_lock, archive_path.open() as f:
            return [json.loads(x) for x in f if x.strip()]

    @router.get("/game/{gid}/archive")
    def game_archive(gid: str):
        """A finished, deleted or idled-out game's archived record (its last one), events included."""
        hits = [r for r in archived_games() if r["game_id"] == gid]
        if not hits:
            raise ApiError(404, "no archived game with that id")
        return hits[-1]

    @router.get("/archive")
    def recent_archive(n: int = 10):
        """The `n` most recent archived games, newest first, without their event logs."""
        recs = archived_games()[-max(1, min(n, 200)) :][::-1]
        return {"games": [{k: v for k, v in r.items() if k != "events"} | {"events": len(r["events"])} for r in recs]}

    # ---- replays of finished games, for the stream (bolt.replay) --------------------------------

    replays = Replays()

    def replay_or_404(got, rid: str):
        if got is None:
            raise ApiError(404, "no replay with that id", rid=rid)
        return got

    @router.get("/replays")
    def replay_list():
        """Every baked replay: its decks, result, number of shown frames and playback length."""
        return {"replays": replays.list()}

    @router.post("/replay/{rid}/start")
    def replay_start(rid: str, speed: float = 1.0):
        """Start (or restart) `rid`'s shared playback clock now; `speed` 0.5-2 (0.5: every hold twice as long)."""
        r, sch = replay_or_404(replays.load(rid), rid)
        replays.start(rid, speed)
        return replays.meta(r, sch) | {"started": True}

    @router.get("/replay/{rid}")
    def replay_show(rid: str, seat: int | None = None):
        """The frame `rid`'s clock is on, as GET /game/{gid}?spectate=true shows a live game (seat: whose hand,
        default the winner's), plus a `replay` block (title, decks, position, elapsed_s, remaining_s, ended)."""
        return replay_or_404(replays.frame(rid, seat), rid)

    @router.get("/replay/{rid}/wait")
    async def replay_wait(rid: str, version: int, timeout: float = 25.0):
        """Long-poll like /game/{gid}/wait: returns when the replay's frame differs from `version`, or after
        `timeout`."""
        import asyncio

        end = time.time() + max(0.0, min(timeout, 30.0))
        while True:
            v = replay_or_404(replays.version(rid), rid)
            if v["version"] != version or v["ended"] or time.time() >= end:
                return v | {"changed": v["version"] != version}
            await asyncio.sleep(0.2)

    @router.get("/replay/{rid}/log")
    def replay_log(rid: str, since: int = 0, seat: int | None = None):
        """The event log up to the current frame, as /game/{gid}/log gives it to `seat` (default the winner)."""
        return replay_or_404(replays.log(rid, since, seat), rid)

    # ---- drafting against bots, and whole bot tables ------------------------------------------

    drafts: dict[str, dict] = {}

    def bot_models(kind: str):
        if kind not in ("human", "bolt", "mix"):
            raise ApiError(422, "bots / drafters must be 'human', 'bolt' or 'mix'")
        return {"human": kit.human, "bolt": kit.bolt, "mix": Mix(kit.bolt, kit.human)}[kind]

    def card(c: int) -> dict:
        return {"name": names[c], "card_id": c}

    def highlights(deck: dict, order: list[int]) -> list[str]:
        """The deck's three standouts: rarest first, then the earliest picked."""
        first = {}
        for pos, c in enumerate(order):
            first.setdefault(names[c], pos)
        main = [x["name"] for x in deck["main"]]
        rank = sorted(main, key=lambda n: (RARITY.get(kit.info.info[kit.info.index[n]]["rarity"], 4), first.get(n, 99)))
        return rank[:3]

    def draft_state(did: str) -> dict:
        rec = drafts[did]
        d = rec["draft"]
        out = {"draft_id": did, "version": len(d.log), "done": d.done, "picks_left": 42 - len(d.log),
               "pool": [card(c) for c in d.pools()[0]], "pack_number": None, "pick_number": None, "pack": []}  # fmt: skip
        if not d.done:
            out.update(pack_number=d.round + 1, pick_number=d.pick_number + 1,
                       pack=[{"id": i, **card(c)} for i, c in enumerate(d.human_pack())])  # fmt: skip
        return out

    def get_draft(did: str) -> dict:
        now = time.time()
        for k in [k for k, r in drafts.items() if now - r["used"] > IDLE_SECONDS]:
            drafts.pop(k, None)
        if did not in drafts:
            raise ApiError(404, "no such draft")
        drafts[did]["used"] = now
        return drafts[did]

    @router.post("/draft")
    def new_draft(body: DraftBody):
        check_set(body.set)
        if body.human_seat != 0:
            raise ApiError(422, "human_seat must be 0 (the other seats are bots)")
        bots = bot_models(body.bots)
        seed = body.seed if body.seed is not None else secrets.randbelow(2**31)
        with lock:
            if len(drafts) >= MAX_DRAFTS:
                drafts.pop(min(drafts, key=lambda k: drafts[k]["used"]))
            did = "d_" + secrets.token_hex(6)
            drafts[did] = {"draft": PracticeDraft(packs(), bots, kit.bolt, kit.info.n, seed), "bots": body.bots,
                           "seed": seed, "used": time.time()}  # fmt: skip
            return {"draft_id": did, "seed": seed, "state": draft_state(did)}

    @router.get("/draft/{did}")
    def show_draft(did: str):
        with lock:
            get_draft(did)
            return draft_state(did)

    @router.post("/draft/{did}/pick")
    def draft_pick_card(did: str, body: DraftPickBody):
        with lock:
            d = get_draft(did)["draft"]
            if d.done or body.version != len(d.log):
                raise ApiError(409, "stale version, or the draft is over", state=draft_state(did))
            pack = d.human_pack()
            if body.id is not None:
                i = body.id
            elif body.card_id is not None and body.card_id in pack:
                i = pack.index(body.card_id)
            else:
                raise ApiError(422, "pick a card in your pack: card_id, or id (its position)")
            if not 0 <= i < len(pack):
                raise ApiError(422, f"id must be 0-{len(pack) - 1}")
            d.pick(i)
            return draft_state(did)

    @router.get("/draft/{did}/table")
    def draft_table(did: str):
        """After the draft: what the 7 bots took, and their built decks (to choose an opponent)."""
        with lock:
            rec = get_draft(did)
            d = rec["draft"]
            if not d.done:
                raise ApiError(409, "the table is shown once the draft is done", state=draft_state(did))
            if "table" not in rec:
                pools = d.pools()
                decks = build_many(pools[1:])
                kind = rec["bots"]
                rec["table"] = [{"seat": s, "drafter": ("bolt" if kind == "mix" and s == 1 else
                                 "human" if kind == "mix" else kind), "picks": [card(c) for c in pools[s]],
                                 "deck": decks[s - 1], "colors": decks[s - 1]["colors"],
                                 "highlights": highlights(decks[s - 1], pools[s])} for s in range(1, 8)]  # fmt: skip
            return {"seats": rec["table"]}

    @router.post("/draft/table")
    def whole_table(body: TableBody):
        """A whole table drafted by bots: all 8 seats' decks, to choose from."""
        check_set(body.set)
        if body.drafters not in ("human", "bolt", "mix"):
            raise ApiError(422, "drafters must be 'human', 'bolt' or 'mix'")
        seed = body.seed if body.seed is not None else secrets.randbelow(2**31)
        rng = np.random.default_rng(seed)
        first = "human" if body.drafters == "human" else "bolt"
        with lock:
            others = kit.bolt if body.drafters == "bolt" else kit.human
            d = PracticeDraft(packs(), others, kit.bolt if first == "bolt" else kit.human, kit.info.n, seed)
            while not d.done:
                probs = np.asarray(d.coach(), dtype=float)
                i = int(np.argmax(probs)) if first == "bolt" else int(rng.choice(len(probs), p=probs / probs.sum()))
                d.pick(i)
            pools = d.pools()
            decks = build_many(pools)
        seats = []
        for s in range(8):
            drafter = first if s == 0 else ("bolt" if body.drafters == "bolt" else "human")
            seats.append({"seat": s, "drafter": drafter, "colors": decks[s]["colors"], "cards": decks[s]["cards"],
                          "deck": decks[s], "picks": [card(c) for c in pools[s]],
                          "highlights": highlights(decks[s], pools[s])})  # fmt: skip
        return {"seed": seed, "seats": seats}

    app.include_router(router, prefix="/v1")
    app.include_router(router)
    return app


def main():
    import uvicorn

    key = os.environ.get("BOLT_KEY", "")
    if not key:
        raise SystemExit("set BOLT_KEY (the shared secret Nerd Leagues sends as X-Bolt-Key)")
    torch.set_num_threads(int(os.environ.get("BOLT_THREADS", "2")))
    torch.set_grad_enabled(False)  # the service only runs models forward (process-wide, so not in load_kit)
    uvicorn.run(create_app(load_kit(), key=key), host="127.0.0.1", port=int(os.environ.get("BOLT_PORT", "8766")))


if __name__ == "__main__":
    main()
