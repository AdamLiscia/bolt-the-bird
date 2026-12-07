"""Multiplayer phase 3b's 2-player gate: on real 1v1 Commander positions, today's encode() is byte-identical to the
encoder frozen before multiplayer (tests/mp_ref/play_encoding_2p.py, a verbatim copy of mp-1a 09617690's), and the
1v1 farm's final checkpoint gives bit-identical logits and values through today's network and the frozen one.

The positions come from seeded rules-player games on the real engine, both seats, every decision with more than
one legal move. The checkpoint is ~/bolt-handoff/merger/mp/cmd_play_1_iter_3918.pt (BOLT_MP_CKPT to override);
the test skips without it."""

import hashlib
import json
import os
import sys
from pathlib import Path

import pytest
import torch

be = pytest.importorskip("bolt_engine")
try:
    be.card_names("CMD")
except TypeError:
    pytest.skip("this engine has no card sets", allow_module_level=True)

TESTS = Path(__file__).resolve().parent
sys.path.insert(0, str(TESTS))

from mp_ref import play_encoding_2p as ref_enc  # noqa: E402
from mp_ref import play_net_2p as ref_net  # noqa: E402

from bolt import play_encoding  # noqa: E402
from bolt.cmd_decks import read  # noqa: E402
from bolt.play_net import load_checkpoint  # noqa: E402

DECKS = TESTS.parent / "handoff" / "cmd" / "playable_decks.txt"
CKPT = Path(os.environ.get("BOLT_MP_CKPT", str(Path.home() / "bolt-handoff/merger/mp/cmd_play_1_iter_3918.pt")))


def positions(games=6, per_game=400):
    """(observation, seat) at every multi-choice decision of a few seeded 1v1 Commander games (rules players)."""
    decks = read(DECKS)
    out = []
    for s in range(games):
        (ca, da), (cb, db) = decks[(7 * s) % len(decks)], decks[(7 * s + 3) % len(decks)]
        g = be.Game.commander(da, db, ca, cb, 100 + s, first=s % 2, set="CMD")
        for _ in range(per_game):
            if g.is_over():
                break
            who = g.to_act()
            o = g.observation(who)
            if len(o["legal_actions"]) > 1:
                out.append((o, who))
            g.step(g.baseline())
    return out


@pytest.fixture(scope="module")
def pos():
    return positions()


def digest(encs) -> str:
    return hashlib.sha256(json.dumps(encs, sort_keys=True).encode()).hexdigest()


def test_two_player_encoding_is_byte_identical(pos):
    assert len(pos) > 300
    new = [play_encoding.encode(o, me, "CMD") for o, me in pos]
    old = [ref_enc.encode(o, me, "CMD") for o, me in pos]
    assert all("obj_seat" not in e for e in new)
    assert digest(new) == digest(old)


def test_two_player_collate_matches_the_old_one(pos):
    encs = [play_encoding.encode(o, me, "CMD") for o, me in pos[:64]]
    new, old = play_encoding.collate(encs), ref_enc.collate(encs)
    assert set(new) - set(old) == {"obj_seat"}
    for k in old:
        assert torch.equal(new[k], old[k]), k
    # the seat numbers a 2-player batch gets from its zones: my_* 1, opp_* 2, exile 0
    name = {i: z for z, i in play_encoding.ZONE.items()}
    for e, row in zip(encs, new["obj_seat"], strict=False):
        for zone, s in zip(e["zone"], row.tolist(), strict=False):
            assert s == (0 if name[zone] == "exile" else 1 if name[zone].startswith("my_") else 2)


@pytest.mark.skipif(not CKPT.exists(), reason=f"no farm checkpoint at {CKPT}")
def test_farm_checkpoint_logits_and_values_are_identical(pos):
    c = torch.load(CKPT, map_location="cpu", weights_only=False)
    after = load_checkpoint(c, set_name="CMD").eval()
    before = ref_net.load_checkpoint(c, set_name="CMD").eval()
    encs = [play_encoding.encode(o, me, "CMD") for o, me in pos]
    with torch.no_grad():
        for i in range(0, len(encs), 64):
            chunk = encs[i : i + 64]
            la, va = before(ref_enc.collate(chunk))
            lb, vb = after(play_encoding.collate(chunk))
            assert torch.equal(la, lb) and torch.equal(va, vb)
