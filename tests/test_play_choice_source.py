"""Inputs appended 2026-12-02: the source of the current target choice (wherever it is listed) and whether it is a
spell, and each card's frozen effect tags (bolt.effect_tags) after its printed facts. A network saved before them
must play exactly as before."""

import torch
from test_play_commander import obs
from torch import nn

from bolt.effect_tags import TAGS
from bolt.play_encoding import CHOICE, FEATS, STATIC, collate, encode
from bolt.play_net import PlayNet, load_checkpoint, pad_state

OLD_STATIC = STATIC.index("printed") + 1
OLD_FEATS = 15 + OLD_STATIC  # Commander's 15 dynamic features, then the printed facts
TABLE = [[0.1 * (k + 1)] * len(STATIC) for k in range(8)]


def test_new_inputs_are_appended():
    assert STATIC[OLD_STATIC:] == [f"tag_{t}" for t in TAGS]
    assert FEATS[OLD_FEATS:] == [f"tag_{t}" for t in TAGS] + CHOICE
    assert FEATS[-2:] == ["choosing_source", "choosing_spell"]


def choosing(o, src, spell, card=4):
    return {**o, "pending": ("ChooseTarget", 0),
            "choosing": {"id": src, "card": card, "controller": 0, "spell": spell, "targets_chosen": 0}}  # fmt: skip


def flags(e):
    return [(i, f[-2], f[-1]) for i, f in zip(e["obj_id"], e["feats"], strict=True) if f[-2] or f[-1]]


def test_an_ability_of_a_permanent_marks_that_permanent(monkeypatch):
    """70% of target choices (a 40-game sample): an activated or triggered ability of a permanent already listed,
    which before had nothing saying it was the one asking."""
    monkeypatch.setattr("bolt.play_encoding.card_table", lambda s: TABLE)
    plain = encode(obs(), 0)
    e = encode(choosing(obs(), 20, False), 0)
    assert e["obj_id"] == plain["obj_id"], "no extra token: it is the battlefield one"
    assert flags(e) == [(20, 1.0, 0.0)]


def test_a_command_zone_object_is_marked_too(monkeypatch):
    monkeypatch.setattr("bolt.play_encoding.card_table", lambda s: TABLE)
    e = encode(choosing(obs(commander=True), 30, False, card=5), 0)
    assert e["obj_id"].count(30) == 1 and flags(e) == [(30, 1.0, 0.0)]


def test_a_spell_being_cast_is_the_added_stack_token(monkeypatch):
    monkeypatch.setattr("bolt.play_encoding.card_table", lambda s: TABLE)
    e = encode(choosing(obs(), 999, True), 0)
    assert e["obj_id"][-1] == 999 and flags(e) == [(999, 1.0, 1.0)]


def test_no_choice_no_flags(monkeypatch):
    monkeypatch.setattr("bolt.play_encoding.card_table", lambda s: TABLE)
    assert flags(encode(obs(), 0)) == []


def test_a_net_saved_before_the_new_inputs_plays_exactly_as_before(monkeypatch):
    monkeypatch.setattr("bolt.play_encoding.card_table", lambda s: TABLE)
    torch.manual_seed(0)
    full = PlayNet(n_cards=8, dim=16, layers=1, heads=2)
    state = {**full.state_dict(), "feats.weight": full.state_dict()["feats.weight"][:, :OLD_FEATS]}
    before = PlayNet(n_cards=8, dim=16, layers=1, heads=2)
    before.feats = nn.Linear(OLD_FEATS, 16)
    before.load_state_dict(state)
    before.eval()
    after = load_checkpoint({"config": full.config, "model": state}).eval()
    x = collate([encode(choosing(obs(), 999, True), 0), encode(choosing(obs(commander=True), 20, False), 1)])
    assert x["feats"][..., OLD_FEATS:].abs().sum() > 0, "the new inputs are there, and ignored"
    with torch.no_grad():
        (la, va), (lb, vb) = before({**x, "feats": x["feats"][..., :OLD_FEATS]}), after(x)
    assert torch.allclose(la, lb, rtol=0, atol=1e-6) and torch.allclose(va, vb, rtol=0, atol=1e-6)
    assert (after.feats.weight[:, OLD_FEATS:] == 0).all()
    assert torch.equal(pad_state(after.state_dict())["feats.weight"], after.feats.weight)
