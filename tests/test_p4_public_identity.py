"""Lane p4public: while a player chooses among revealed or milled cards (`Decision::LookPick` of core lane p4),
every seat's observation has them under decision["cards"] (CR 701.20a); cards that are only looked at stay with
the player looking. The network must not notice: in 1v1 games `play_encoding.encode` gives byte-identical output.

Run (needs this branch's engine built into the venv):

    pytest tests/test_p4_public_identity.py

These tests compare each observation with what the engine before this change gave, made by taking the new "cards"
out again. To compare with that engine itself (commit 9660f970, or this branch with its lib.rs change undone), let
each of the two engines write the digests of the same games, and compare the files:

    python tests/test_p4_public_identity.py old.json      # in the venv with the old engine
    python tests/test_p4_public_identity.py new.json      # in the venv with the new engine
    cmp old.json new.json                                 # must be the same bytes

A digest line covers, for one decision and both seats, the encoding and the whole observation without the new
"cards", so it also proves that nothing else in the 1v1 observation changed."""

import copy
import hashlib
import json
import sys
from pathlib import Path

import pytest

TESTS = Path(__file__).resolve().parent
sys.path.insert(0, str(TESTS))

be = pytest.importorskip("bolt_engine")
try:
    NAMES = be.card_names("CMD")
except TypeError:
    pytest.skip("this engine has no card sets", allow_module_level=True)

from mp_ref import play_encoding_2p as ref_enc  # noqa: E402

from bolt import play_encoding  # noqa: E402
from bolt.cmd_decks import read  # noqa: E402

IDX = {n: i for i, n in enumerate(NAMES)}
DECKS = TESTS.parent / "handoff" / "cmd" / "playable_decks.txt"
# kind: (the card that asks, its land, whether the cards are public)
CARDS = {
    "reveal": ("Green Sun's Twilight", "Forest", True),
    "mill": ("Town Greeter", "Forest", True),
    "look": ("Pulsar Squadron Ace", "Plains", False),
}
SEEDS = (3, 4, 5)


def look_game(kind: str, seed: int, seats: int = 2):
    """Every seat plays lands and the card that asks (and Town Greeters, so that Twilight finds creatures)."""
    name, land, _ = CARDS[kind]
    deck = [IDX[land]] * 60 + [IDX[name]] * 25 + [IDX["Town Greeter" if land == "Forest" else name]] * 14
    cmd = [IDX["Ragavan, Nimble Pilferer"]]
    if seats == 2:
        return be.Game.commander(deck, deck, cmd, cmd, seed, first=0, set="CMD")
    return be.Game.commander_seats([deck] * seats, [cmd] * seats, seed, first=0, set="CMD")


def move(g, kind: str) -> int:
    """The card that asks is cast whenever it can be (with the most X); otherwise the rules player's move."""
    want = {IDX[CARDS[kind][0]], IDX["Town Greeter"]}
    o = g.observation(g.to_act())
    casts = [
        (a[2] if a[0] == "CastX" else 1, i)
        for i, (a, cards) in enumerate(zip(o["legal_actions"], o["legal_cards"], strict=True))
        if a[0] in ("Cast", "CastX") and cards[0] in want and (a[0] == "Cast" or a[2] > 0)
    ]
    return max(casts)[1] if casts else g.baseline()


def decision(o: dict) -> dict:
    return o.get("decision") or {}


def is_look(o: dict) -> bool:
    return o["pending"][0] == "Decide" and decision(o).get("kind") == "LookPick"


def before_change(o: dict, seat: int) -> dict:
    """`o` as the engine gave it before this change: a LookPick's cards only for the player choosing."""
    if not (is_look(o) and o["pending"][1] != seat):
        return o
    o = copy.deepcopy(o)
    o["decision"].pop("cards", None)
    return o


def walk(g, pick, steps):
    """(to_act, one observation a seat) at each decision of a game."""
    for _ in range(steps):
        if g.is_over():
            return
        yield g.to_act(), [g.observation(s) for s in range(g.n_players)]
        g.step(pick(g))


def duels():
    """The observations of the 1v1 games: this lane's cards, then ordinary Commander decks."""
    for kind in CARDS:
        for seed in SEEDS:
            yield from walk(look_game(kind, seed), lambda g, kind=kind: move(g, kind), 250)
    decks = read(DECKS)
    for s in range(4):
        (ca, da), (cb, db) = decks[(7 * s) % len(decks)], decks[(7 * s + 3) % len(decks)]
        g = be.Game.commander(da, db, ca, cb, 100 + s, first=s % 2, set="CMD")
        yield from walk(g, lambda g: g.baseline(), 250)


def sha(x) -> str:
    return hashlib.sha256(json.dumps(x, sort_keys=True, default=repr).encode()).hexdigest()


def digests() -> list[list]:
    out = []
    for who, obs in duels():
        for seat, o in enumerate(obs):
            out.append([who, seat, sha(play_encoding.encode(o, seat, "CMD")), sha(before_change(o, seat))])
    return out


def looks(kind: str, seats: int):
    """The observations (one a seat) at the questions of the `kind` card, with the player asked."""
    found = []
    for seed in SEEDS:
        for who, obs in walk(look_game(kind, seed, seats), lambda g: move(g, kind), 250 * seats):
            source = decision(obs[who]).get("source") if is_look(obs[who]) else None
            if source and source[1] == IDX[CARDS[kind][0]]:
                found.append((who, obs))
    return found


@pytest.mark.parametrize("seats", [2, 4])
@pytest.mark.parametrize("kind", list(CARDS))
def test_who_sees_the_cards(kind, seats):
    found = looks(kind, seats)
    assert found, "the card was never cast: these tests would show nothing"
    for who, obs in found:
        cards = decision(obs[who])["cards"]
        assert cards and all(c >= 0 for _, c in cards)
        for seat, o in enumerate(obs):
            if seat == who:
                continue
            assert is_look(o)
            if CARDS[kind][2]:
                assert decision(o)["cards"] == cards, "public: every seat sees the same"
            else:
                assert "cards" not in decision(o), "only the player looking sees them"


@pytest.mark.parametrize("kind", list(CARDS))
def test_the_1v1_encoding_is_byte_identical(kind):
    """At every such question, both seats: as if the cards weren't there, and as the encoder frozen before
    multiplayer reads it."""
    found = looks(kind, 2)
    assert found
    for _, obs in found:
        for seat, o in enumerate(obs):
            new = sha(play_encoding.encode(o, seat, "CMD"))
            assert new == sha(play_encoding.encode(before_change(o, seat), seat, "CMD"))
            assert new == sha(ref_enc.encode(o, seat, "CMD"))


class Unread(dict):
    """A decision whose "cards" may not be read, nor the whole of it walked through."""

    def _no(self, *a):
        raise AssertionError('the encoder reads decision["cards"]')

    def __getitem__(self, k):
        return self._no() if k == "cards" else super().__getitem__(k)

    def get(self, k, default=None):
        return self._no() if k == "cards" else super().get(k, default)

    def __contains__(self, k):
        return self._no() if k == "cards" else super().__contains__(k)

    __iter__ = keys = values = items = _no


@pytest.mark.parametrize("seats", [2, 4])
@pytest.mark.parametrize("kind", list(CARDS))
def test_the_encoder_never_reads_the_cards(kind, seats):
    for _, obs in looks(kind, seats):
        for seat, o in enumerate(obs):
            guarded = dict(o, decision=Unread(o["decision"]))
            assert sha(play_encoding.encode(guarded, seat, "CMD")) == sha(play_encoding.encode(o, seat, "CMD"))


def test_ordinary_duels_encode_as_before():
    """Whole games: every decision, both seats, whatever it is about."""
    n = 0
    for _, obs in duels():
        for seat, o in enumerate(obs):
            n += 1
            assert sha(play_encoding.encode(o, seat, "CMD")) == sha(
                play_encoding.encode(before_change(o, seat), seat, "CMD")
            )
    assert n > 1000


if __name__ == "__main__":
    Path(sys.argv[1]).write_text("\n".join(json.dumps(d) for d in digests()) + "\n")
