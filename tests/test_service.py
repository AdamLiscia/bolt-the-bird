"""The Bolt service (docs/api.md), against the real models and engine."""

import pytest

pytest.importorskip("bolt_engine")
from fastapi.testclient import TestClient  # noqa: E402

from bolt.service import create_app, load_kit  # noqa: E402

KEY = {"X-Bolt-Key": "test-key"}


@pytest.fixture(scope="module")
def client():
    c = TestClient(create_app(load_kit(), key="test-key", max_games=3))
    c.cleanup = []
    return c


@pytest.fixture(scope="module")
def names(client):
    return [c["name"] for c in client.get("/v1/cards?set=FDN", headers=KEY).json()["cards"] if not c["token"]]


def test_every_call_needs_the_key(client):
    assert client.get("/v1/health").status_code == 401
    assert client.get("/v1/health", headers={"X-Bolt-Key": "wrong"}).status_code == 401
    h = client.get("/v1/health", headers=KEY).json()
    assert h["ok"] and h["sets"] == ["FDN"]
    assert {"frames", "tokens", "human_seats", "wait", "concede"} <= set(h["features"])


def test_the_card_list_is_the_286_fdn_cards(client, names):
    assert len(names) == 286 and "Savannah Lions" in names and "Plains" in names
    cards = client.get("/v1/cards?set=FDN", headers=KEY).json()["cards"]
    assert all(c["image"].startswith("https://cards.scryfall.io/normal/") for c in cards), "a Scryfall image for each"
    assert sorted(c["card_id"] for c in cards) == list(range(309)), "every card and token, numbered as in games"
    tokens = [c for c in cards if c["token"]]
    assert len(tokens) == 23 and all(c["rarity"] == "token" for c in tokens)
    cats = sorted((c["power"], c["toughness"], c["image"]) for c in tokens if c["name"] == "Cat")
    assert [x[:2] for x in cats] == [(1, 1), (2, 2)] and cats[0][2] != cats[1][2], "same name, different printing"


def test_batched_picks_return_a_name_from_each_seats_own_pack(client, names):
    seats = [{"seat": s, "pack": names[s * 14 : s * 14 + 14], "pool": names[200 : 200 + s], "pack_number": 1,
              "pick_number": 1 + s} for s in range(7)]  # fmt: skip
    for path in ("/v1/draft/picks", "/draft/picks"):
        r = client.post(path, headers=KEY, json={"set": "FDN", "bot": "bolt", "seats": seats})
        assert r.status_code == 200, r.text
        picks = r.json()["picks"]
        assert [p["seat"] for p in picks] == list(range(7))
        for p, s in zip(picks, seats, strict=True):
            assert p["name"] in s["pack"]


def test_a_single_pick_ranks_the_whole_pack(client, names):
    pack = names[:10] + names[:2]  # two duplicates
    r = client.post("/v1/draft/pick", headers=KEY,
                    json={"set": "FDN", "pack": pack, "pool": [], "pack_number": 1, "pick_number": 1, "bot": "human"})  # fmt: skip
    ranked = r.json()["ranked"]
    assert {x["name"] for x in ranked} == set(pack)
    assert abs(sum(x["score"] for x in ranked) - 1) < 1e-4
    assert sum(x["count"] for x in ranked) == len(pack)
    assert ranked == sorted(ranked, key=lambda x: -x["score"])


def test_unknown_names_are_named_never_dropped(client, names):
    seats = [{"seat": 2, "pack": [names[0], "Black Lotus"], "pool": ["Not A Card"], "pack_number": 1, "pick_number": 1}]
    r = client.post("/v1/draft/picks", headers=KEY, json={"set": "FDN", "bot": "bolt", "seats": seats})
    assert r.status_code == 422 and set(r.json()["unknown_names"]) == {"Black Lotus", "Not A Card"}
    r = client.post("/v1/draft/picks", headers=KEY, json={"set": "MKM", "bot": "bolt", "seats": seats})
    assert r.status_code == 422


def test_a_random_bot_draft_gives_42_picks_and_a_40_card_deck(client):
    a = client.post("/v1/deck/random", headers=KEY, json={"set": "FDN", "seed": 7}).json()
    b = client.post("/v1/deck/random", headers=KEY, json={"set": "FDN", "seed": 7}).json()
    assert a == b, "same seed, same draft"
    assert len(a["picks"]) == 42 and a["picks"][0] == {
        "pack_number": 1,
        "pick_number": 1,
        "name": a["picks"][0]["name"],
    }
    deck = a["deck"]
    assert sum(x["qty"] for x in deck["main"]) + sum(deck["lands"].values()) == deck["cards"] == 40
    assert set(deck["colors"]) <= set("WUBRG") and 1 <= len(deck["colors"]) <= 2
    pool = [p["name"] for p in a["picks"]]
    for x in deck["main"]:
        assert pool.count(x["name"]) >= x["qty"], "the deck only uses drafted cards (and basics)"


def deck_of(client, seed):
    d = client.post("/v1/deck/random", headers=KEY, json={"set": "FDN", "seed": seed}).json()["deck"]
    basic = {"W": "Plains", "U": "Island", "B": "Swamp", "R": "Mountain", "G": "Forest"}
    return d["main"] + [{"name": basic[c], "qty": n} for c, n in d["lands"].items()]


ORDER = [
    "Keep",
    "PlayLand",
    "Cast",
    "CastX",
    "CastKicked",
    "Attack",
    "Block",
    "Target",
    "TargetPlayer",
    "Yes",
    "Bottom",
    "Discard",
    "Pick",
    "Mode",
    "Amount",
    "FinishAttacks",
    "FinishBlocks",
    "PassPriority",
    "No",
]


def choose(legal):
    """A plain stand-in for a person: play lands and spells, attack and block, then move on; never
    reset blocks or re-activate abilities (either can repeat forever)."""
    for kind in ORDER:
        for a in legal:
            if a["kind"] == kind:
                return a
    return next(
        (a for a in legal if a["kind"] not in ("ResetBlocks", "Activate", "ActivateX", "ActivateWith")), legal[0]
    )


def test_a_whole_game_against_the_bot(client):
    r = client.post("/v1/game", headers=KEY, json={"set": "FDN", "deck_a": deck_of(client, 1), "deck_b": deck_of(client, 2),
                                                   "human_seat": 0, "pilot": "network", "seed": 5, "first": 0})  # fmt: skip
    assert r.status_code == 200, r.text
    gid, s = r.json()["game_id"], r.json()["state"]
    client.cleanup.append(gid)
    seen = set()
    for _ in range(4000):
        if s["over"]:
            break
        assert s["to_act"] == 0 and s["legal_actions"], "the bot has acted up to our decision"
        assert s["view"]["players"][1]["hand"] is None
        seen.add(s["pending"]["kind"])
        pick = choose(s["legal_actions"])
        r = client.post(
            f"/v1/game/{gid}/act", headers=KEY, json={"seat": 0, "action_index": pick["index"], "version": s["version"]}
        )
        assert r.status_code == 200, r.text
        assert r.json()["version"] > s["version"]
        s = r.json()
    assert s["over"] and s["result"]["outcome"] in ("win", "draw", "timeout")
    assert "Priority" in seen and len(seen) >= 3
    log = client.get(f"/v1/game/{gid}/log", headers=KEY).json()
    ev = log["events"]
    assert ev and all(e["n"] == i for i, e in enumerate(ev))
    kinds = {e["kind"] for e in ev}
    assert {"Action", "TurnBegan", "Drew", "Moved", "Cast"} <= kinds and kinds & {"Damage", "LifeLost"}
    for e in ev:
        if e["kind"] == "Drew":
            assert ("name" in e) == (e["player"] == 0), "the bot's draws are hidden from the human"
        if e["kind"] == "Moved" and e.get("owner") == 1 and {e["from"], e["to"]} <= {"Library", "Hand"}:
            assert "name" not in e, "the bot's hidden card moves are masked"
    acts = [e for e in ev if e["kind"] == "Action"]
    assert all("objects" in e and len(e["objects"]) == len(e["cards"]) for e in acts)
    named = [e for e in acts if e["move"] in ("Target", "Attack", "Block", "Cast")]
    assert named and all(e["objects"] for e in named), "the exact objects a move names"
    for e in acts:
        if e["seat"] == 1 and e["move"] in ("Bottom", "Pick"):
            assert e["objects"] == [] and e["cards"] == []
    later = client.get(f"/v1/game/{gid}/log?since=5", headers=KEY).json()
    assert later["events"] == ev[5:] and later["next"] == len(ev)
    assert client.get(f"/v1/game/{gid}?seat=0", headers=KEY).json()["over"]
    assert client.delete(f"/v1/game/{gid}", headers=KEY).status_code == 200
    assert client.get(f"/v1/game/{gid}?seat=0", headers=KEY).status_code == 404


def test_stale_versions_and_bad_moves_are_refused(client):
    r = client.post("/v1/game", headers=KEY, json={"set": "FDN", "deck_a": deck_of(client, 3), "deck_b": deck_of(client, 4),
                                                   "human_seat": 1, "pilot": "rules", "seed": 6})  # fmt: skip
    gid, s = r.json()["game_id"], r.json()["state"]
    client.cleanup.append(gid)
    act = {"seat": 1, "action_index": 0, "version": s["version"]}
    assert client.post(f"/v1/game/{gid}/act", headers=KEY, json=act).status_code == 200
    again = client.post(f"/v1/game/{gid}/act", headers=KEY, json=act)
    assert again.status_code == 409 and "state" in again.json(), "a repeated click is refused, with the current state"
    cur = again.json()["state"]
    bad = client.post(
        f"/v1/game/{gid}/act", headers=KEY, json={"seat": 1, "action_index": 999, "version": cur["version"]}
    )
    assert bad.status_code == 422
    wrong_seat = client.post(
        f"/v1/game/{gid}/act", headers=KEY, json={"seat": 0, "action_index": 0, "version": cur["version"]}
    )
    assert wrong_seat.status_code == 409
    client.delete(f"/v1/game/{gid}", headers=KEY)


def test_bad_decks_and_the_game_limit(client, names):
    for g in client.cleanup:  # games other tests left behind if they failed
        client.delete(f"/v1/game/{g}", headers=KEY)
    short = [{"name": "Plains", "qty": 39}]
    r = client.post("/v1/game", headers=KEY, json={"set": "FDN", "deck_a": short, "deck_b": short, "human_seat": 0})
    assert r.status_code == 422
    r = client.post("/v1/game", headers=KEY, json={"set": "FDN", "deck_a": [{"name": "Black Lotus", "qty": 40}],
                                                   "deck_b": [{"name": "Plains", "qty": 40}], "human_seat": 0})  # fmt: skip
    assert r.status_code == 422 and r.json()["unknown_names"] == ["Black Lotus"]
    deck = [{"name": "Plains", "qty": 40}]
    ids = []
    for _ in range(3):
        r = client.post("/v1/game", headers=KEY, json={"set": "FDN", "deck_a": deck, "deck_b": deck, "human_seat": 0})
        assert r.status_code == 200
        ids.append(r.json()["game_id"])
    r = client.post("/v1/game", headers=KEY, json={"set": "FDN", "deck_a": deck, "deck_b": deck, "human_seat": 0})
    assert r.status_code == 429
    for g in ids:
        client.delete(f"/v1/game/{g}", headers=KEY)


def test_frames_show_the_board_between_decisions(client):
    r = client.post("/v1/game", headers=KEY, json={"set": "FDN", "deck_a": deck_of(client, 8), "deck_b": deck_of(client, 9),
                                                   "human_seat": 0, "pilot": "network", "seed": 12, "first": 0,
                                                   "frames": True})  # fmt: skip
    gid, s = r.json()["game_id"], r.json()["state"]
    client.cleanup.append(gid)
    assert "frames" in r.json()
    saw_frames = saw_damage = False
    for _ in range(400):
        if s["over"]:
            break
        r = client.post(f"/v1/game/{gid}/act", headers=KEY,
                        json={"seat": 0, "action_index": choose(s["legal_actions"])["index"], "version": s["version"],
                              "frames": True})  # fmt: skip
        body = r.json()
        frames = body.get("frames")
        assert frames is not None and len(frames) <= 40
        if frames:
            assert frames[0]["turn"] == s["turn"], "the first frame is right after your own move"
        lives = [[p["life"] for p in f["view"]["players"]] for f in frames]
        saw_damage |= any(a != b and a[0] > b[0] for a, b in zip(lives, lives[1:], strict=False))
        last_n = -1
        for f in frames:
            assert f["legal_actions"] == [] and f["view"]["players"][1]["hand"] is None
            assert f["event_n"] >= last_n
            last_n = f["event_n"]
        for a, b in zip(frames, frames[1:], strict=False):
            assert (a["view"], a["turn"]) != (b["view"], b["turn"]), "no repeated boards"
        saw_frames |= len(frames) > 1
        s = {k: v for k, v in body.items() if k != "frames"}
    assert saw_frames, "a bot turn shows up as several frames"
    assert saw_damage, "damage to you shows up between frames, not only on your next board"
    plain = client.post(f"/v1/game/{gid}/act", headers=KEY, json={"seat": 0, "action_index": 0, "version": -1}).json()
    assert "frames" not in plain.get("state", {}), "frames only when asked"
    client.delete(f"/v1/game/{gid}", headers=KEY)


def test_two_people_at_one_game(client):
    r = client.post("/v1/game", headers=KEY, json={"set": "FDN", "deck_a": deck_of(client, 21), "deck_b": deck_of(client, 22),
                                                   "human_seats": [0, 1], "seed": 31, "first": 0})  # fmt: skip
    assert r.status_code == 200, r.text
    gid = r.json()["game_id"]
    client.cleanup.append(gid)
    assert r.json()["human_seats"] == [0, 1]
    acted = {0: 0, 1: 0}
    for _ in range(600):
        v = client.get(f"/v1/game/{gid}/version", headers=KEY).json()
        if v["over"]:
            break
        me = v["to_act"]
        s = client.get(f"/v1/game/{gid}?seat={me}", headers=KEY).json()
        other = client.get(f"/v1/game/{gid}?seat={1 - me}", headers=KEY).json()
        assert s["legal_actions"] and other["legal_actions"] == [], "only the deciding seat gets moves"
        assert s["view"]["players"][1 - me]["hand"] is None and other["view"]["players"][me]["hand"] is None
        wrong = client.post(
            f"/v1/game/{gid}/act", headers=KEY, json={"seat": 1 - me, "action_index": 0, "version": s["version"]}
        )
        assert wrong.status_code == 409 and wrong.json()["state"]["seat"] == 1 - me
        r = client.post(f"/v1/game/{gid}/act", headers=KEY,
                        json={"seat": me, "action_index": choose(s["legal_actions"])["index"], "version": s["version"]})  # fmt: skip
        assert r.status_code == 200, r.text
        acted[me] += 1
        if acted[0] > 3 and acted[1] > 3:
            break
    assert acted[0] and acted[1], "both people played"
    # the waiting player's boards since an earlier version
    fr = client.get(f"/v1/game/{gid}/frames?seat=1&since=0", headers=KEY).json()
    assert fr["frames"] and all(f["seat"] == 1 and f["view"]["players"][0]["hand"] is None for f in fr["frames"])
    assert client.get(f"/v1/game/{gid}/frames?seat=1&since={fr['version']}", headers=KEY).json()["frames"] == []
    # each seat's log masks the other's draws
    for seat in (0, 1):
        for e in client.get(f"/v1/game/{gid}/log?seat={seat}", headers=KEY).json()["events"]:
            if e["kind"] == "Drew":
                assert ("name" in e) == (e["player"] == seat)
    # long-poll: returns at once if the version already moved, else after the timeout
    v = client.get(f"/v1/game/{gid}/version", headers=KEY).json()
    assert client.get(f"/v1/game/{gid}/wait?version={v['version'] - 1}&timeout=5", headers=KEY).json()["changed"]
    t = client.get(f"/v1/game/{gid}/wait?version={v['version']}&timeout=0.3", headers=KEY).json()
    assert not t["changed"] and t["version"] == v["version"]
    # concede
    end = client.post(f"/v1/game/{gid}/concede", headers=KEY, json={"seat": 1}).json()
    assert end["over"] and end["result"] == {"winner": 0, "outcome": "concede", "conceded": 1}
    assert client.get(f"/v1/game/{gid}?seat=0", headers=KEY).json()["result"]["outcome"] == "concede"
    log = client.get(f"/v1/game/{gid}/log?seat=0", headers=KEY).json()["events"]
    assert log[-1]["kind"] == "Conceded" and log[-1]["player"] == 1
    client.delete(f"/v1/game/{gid}", headers=KEY)


def test_random_decks_can_be_human_style_any_seat_or_a_color(client):
    a = client.post("/v1/deck/random", headers=KEY, json={"set": "FDN", "seed": 3, "drafter": "human"}).json()
    b = client.post("/v1/deck/random", headers=KEY, json={"set": "FDN", "seed": 3, "drafter": "human"}).json()
    assert a == b and a["drafter"] == "human" and len(a["picks"]) == 42 and a["deck"]["cards"] == 40
    r = client.post("/v1/deck/random", headers=KEY, json={"set": "FDN", "seed": 4, "seat": "random"}).json()
    assert 0 <= r["seat"] < 8 and len(r["picks"]) == 42
    assert r["drafter"] == ("bolt" if r["seat"] == 0 else "human")
    for col in ("U", "B", "R"):
        c = client.post("/v1/deck/random", headers=KEY, json={"set": "FDN", "seed": 5, "colors": [col]}).json()
        if c["colors_matched"]:
            assert col in c["deck"]["colors"]
        pool = [p["name"] for p in c["picks"]]
        assert all(pool.count(x["name"]) >= x["qty"] for x in c["deck"]["main"]), "that seat's own picks"
    bad = client.post("/v1/deck/random", headers=KEY, json={"set": "FDN", "seat": 9})
    assert bad.status_code == 422


def test_a_person_drafts_with_seven_bots(client):
    r = client.post("/v1/draft", headers=KEY, json={"set": "FDN", "seed": 8, "bots": "mix"})
    assert r.status_code == 200, r.text
    did, s = r.json()["draft_id"], r.json()["state"]
    assert (s["pack_number"], s["pick_number"], s["picks_left"], s["done"]) == (1, 1, 42, False)
    assert len(s["pack"]) >= 14 and all({"id", "name", "card_id"} <= set(c) for c in s["pack"])
    assert client.get(f"/v1/draft/{did}/table", headers=KEY).status_code == 409, "the table only after the draft"
    first = s["pack"][0]
    for _ in range(42):
        c = s["pack"][0]
        r = client.post(f"/v1/draft/{did}/pick", headers=KEY, json={"card_id": c["card_id"], "version": s["version"]})
        assert r.status_code == 200, r.text
        again = client.post(
            f"/v1/draft/{did}/pick", headers=KEY, json={"card_id": c["card_id"], "version": s["version"]}
        )
        assert again.status_code == 409, "a repeated click is refused"
        s = r.json()
    assert s["done"] and len(s["pool"]) == 42 and s["pool"][0]["name"] == first["name"]
    deck = client.post(
        "/v1/deck/build", headers=KEY, json={"set": "FDN", "pool": [c["name"] for c in s["pool"]]}
    ).json()
    assert deck["cards"] == 40
    t = client.get(f"/v1/draft/{did}/table", headers=KEY).json()["seats"]
    assert [x["seat"] for x in t] == list(range(1, 8)) and all(
        len(x["picks"]) == 42 and x["deck"]["cards"] == 40 for x in t
    )
    assert [x["drafter"] for x in t] == ["bolt"] + ["human"] * 6, "mix: one Bolt, six human-style"


def test_choose_a_deck_from_a_whole_table(client):
    r = client.post("/v1/draft/table", headers=KEY, json={"set": "FDN", "seed": 9, "drafters": "mix"})
    assert r.status_code == 200, r.text
    seats = r.json()["seats"]
    assert [x["seat"] for x in seats] == list(range(8)) and seats[0]["drafter"] == "bolt"
    for x in seats:
        assert x["deck"]["cards"] == 40 and x["colors"] == x["deck"]["colors"] and 0 < x["deck"]["judged_win_rate"] < 1
        assert 1 <= len(x["highlights"]) <= 3 and all(h in [p["name"] for p in x["picks"]] for h in x["highlights"])
    assert (
        client.post("/v1/draft/table", headers=KEY, json={"set": "FDN", "seed": 9, "drafters": "mix"}).json()
        == r.json()
    )


def test_the_network_pilot_never_pumps_the_opponents_creatures():
    """2026-11-23: the network couldn't see the spell it was targeting for and aimed Giant Growth and
    friends at the opponent's creatures; the service now has the smart player choose its targets."""
    import json
    import re

    from bolt.service import create_app, load_kit

    app = create_app(load_kit(), key="k")
    with open("assets/FDN_oracle.json") as f:
        oracle = {c["name"]: c.get("oracle_text") or "" for c in json.load(f)}
    good = {
        n for n, t in oracle.items() if re.search(r"[Tt]arget creature gets \+\d+/\+\d+|Enchanted creature gets \+", t)
    }
    c = TestClient(app)
    deck = [{"name": n, "qty": 2} for n in ("Giant Growth", "Blanchwood Armor", "Sure Strike", "Fleeting Flight")]
    deck += [{"name": "Llanowar Elves", "qty": 4}, {"name": "Savannah Lions", "qty": 4}, {"name": "Forest", "qty": 12},
             {"name": "Mountain", "qty": 4}, {"name": "Plains", "qty": 4}, {"name": "Island", "qty": 4}]  # fmt: skip
    wrong = right = 0
    for seed in range(6):
        g = c.post("/v1/game", headers={"X-Bolt-Key": "k"}, json={"set": "FDN", "deck_a": deck, "deck_b": deck,
                   "human_seat": 0, "pilot": "network", "seed": seed}).json()  # fmt: skip
        gid, s = g["game_id"], g["state"]
        for _ in range(500):
            if s["over"]:
                break
            pick = next((a for a in s["legal_actions"] if a["kind"] == "PassPriority"), s["legal_actions"][0])
            s = c.post(f"/v1/game/{gid}/act", headers={"X-Bolt-Key": "k"},
                       json={"seat": 0, "action_index": pick["index"], "version": s["version"]}).json()  # fmt: skip
            if "game_id" not in s:
                break
        log = c.get(f"/v1/game/{gid}/log", headers={"X-Bolt-Key": "k"}).json()["events"]
        cast = None
        for e in log:
            if e["kind"] == "Action" and e["seat"] == 1:
                if e["move"].startswith("Cast"):
                    cast = e["cards"][0] if e["cards"] else None
                elif e["move"] == "Target" and cast in good and e["objects"]:
                    owner = next((x.get("owner") for x in log if x.get("id") == e["objects"][0] and "owner" in x), None)
                    if owner is not None:
                        wrong += owner == 0
                        right += owner == 1
        c.delete(f"/v1/game/{gid}", headers={"X-Bolt-Key": "k"})
    assert right > 0, "the test saw Bolt aim some pumps"
    assert wrong == 0, f"pumped the opponent's creature {wrong} times ({right} its own)"


def test_spectating_shows_the_bots_hand_read_only():
    from bolt.service import create_app, load_kit

    c = TestClient(create_app(load_kit(), key="k"))
    h = {"X-Bolt-Key": "k"}
    deck = [{"name": "Savannah Lions", "qty": 17}, {"name": "Plains", "qty": 17}, {"name": "Llanowar Elves", "qty": 6}]
    g = c.post("/v1/game", headers=h, json={"set": "FDN", "deck_a": deck, "deck_b": deck, "human_seat": 0,
                                           "pilot": "rules", "seed": 3}).json()  # fmt: skip
    gid = g["game_id"]
    assert c.get(f"/v1/game/{gid}?seat=1", headers=h).status_code == 422, "still not a seat you play"
    s = c.get(f"/v1/game/{gid}?seat=1&spectate=1", headers=h).json()
    bot = s["view"]["players"][1]
    assert s["spectate"] is True and s["legal_actions"] == [] and s["seat"] == 1
    assert bot["hand"] is not None and len(bot["hand"]) == bot["hand_size"]
    assert all({"id", "name", "card_id"} <= set(x) for x in bot["hand"])
    assert s["view"]["players"][0]["hand"] is None, "the other side stays hidden"
    assert c.get(f"/v1/game/{gid}?seat=1&spectate=1").status_code in (401, 403), "needs the key"
    assert c.get(f"/v1/game/{gid}?seat=2&spectate=1", headers=h).status_code == 422


def test_manual_mana_taps_a_land_into_the_pool_and_can_be_switched_off():
    from bolt.service import create_app, load_kit

    c = TestClient(create_app(load_kit(), key="k"))
    h = {"X-Bolt-Key": "k"}
    deck = [{"name": "Forest", "qty": 20}, {"name": "Llanowar Elves", "qty": 20}]
    base = {"set": "FDN", "deck_a": deck, "deck_b": deck, "human_seat": 0, "pilot": "rules", "seed": 5}
    assert c.post("/v1/game", headers=h, json={**base, "manual_mana_seats": [1]}).status_code == 422
    g = c.post("/v1/game", headers=h, json={**base, "manual_mana_seats": [0]}).json()
    gid, s = g["game_id"], g["state"]
    tap = None
    for _ in range(300):
        moves = s["legal_actions"]
        tap = next((m for m in moves if m["kind"] == "TapForMana"), None)
        if tap:
            break
        pick = next((m for m in moves if m["kind"] in ("Keep", "PlayLand")), None)
        pick = pick or next(m for m in moves if m["kind"] == "PassPriority")
        s = c.post(f"/v1/game/{gid}/act", headers=h,
                   json={"seat": 0, "action_index": pick["index"], "version": s["version"]}).json()  # fmt: skip
    assert tap, "a Forest to tap"
    assert tap["label"] == "Tap Forest for {G}" and tap["color"] == "G" and tap["cards"] == ["Forest"]
    s = c.post(f"/v1/game/{gid}/act", headers=h,
               json={"seat": 0, "action_index": tap["index"], "version": s["version"]}).json()  # fmt: skip
    me = s["view"]["players"][0]
    assert me["pool"] == 1 and me["pool_colors"]["G"] == 1
    assert any(m["kind"] == "Cast" for m in s["legal_actions"]), "the floating {G} casts Llanowar Elves"
    off = c.post(f"/v1/game/{gid}/mana", headers=h, json={"seat": 0, "manual": False}).json()
    assert off["version"] > s["version"]
    assert not any(m["kind"] == "TapForMana" for m in off["legal_actions"])
    assert c.post(f"/v1/game/{gid}/mana", headers=h, json={"seat": 1, "manual": True}).status_code == 409


def test_a_bot_thinking_in_one_game_holds_up_nothing_else(monkeypatch):
    """2026-11-27, before the Commander demo: one global lock meant a bot's move in one game (minutes, for
    some Commander positions) stalled /health and every other table. Now each game has its own lock."""
    import threading
    import time

    import bolt.service as service

    c = TestClient(create_app(load_kit(), key="k"))
    h = {"X-Bolt-Key": "k"}
    deck = [{"name": "Forest", "qty": 20}, {"name": "Llanowar Elves", "qty": 20}]
    base = {"set": "FDN", "deck_a": deck, "deck_b": deck, "pilot": "rules", "seed": 5, "first": 0}
    other = c.post("/v1/game", headers=h, json={**base, "human_seat": 0}).json()["game_id"]

    thinking, done = threading.Event(), threading.Event()
    real = service.bot_move

    def slow(rec, kit, model_lock):  # a pilot that thinks until the test lets it go
        thinking.set()
        done.wait(30)
        return real(rec, kit, model_lock)

    monkeypatch.setattr(service, "bot_move", slow)
    out = []
    t = threading.Thread(target=lambda: out.append(c.post("/v1/game", headers=h, json={**base, "human_seat": 1})))
    t.start()  # the bot plays first (seat 0), so creating this game waits on its move
    try:
        assert thinking.wait(30), "the bot started its move"
        t0 = time.time()
        health = c.get("/v1/health", headers=h)
        shown = c.get(f"/v1/game/{other}?seat=0", headers=h)
        valid = c.post("/v1/deck/validate", headers=h, json={"commander": "Nobody", "deck": []})
        took = time.time() - t0
        assert health.status_code == 200 and health.json()["games_live"] == 2
        assert shown.status_code == 200 and valid.status_code in (200, 422)
        assert took < 5, f"{took:.1f}s while another game's bot was thinking"
        assert t.is_alive(), "the slow move was still going"
    finally:
        done.set()
        t.join(60)
    assert out and out[0].status_code == 200, out
    for gid in (other, out[0].json()["game_id"]):
        c.delete(f"/v1/game/{gid}", headers=h)


def test_the_smart_pilot_lets_python_run_while_it_thinks():
    """The engine releases Python's lock during the smart search, and `ms` caps the search's time."""
    import threading
    import time

    import bolt_engine as be

    deck = [be.card_names().index(n) for n in ["Forest"] * 17 + ["Llanowar Elves"] * 23]
    g = be.Game(deck, deck, 3)
    while g.pending() != "Priority" or len(g.legal_actions()) < 2:
        g.step(g.baseline())
    try:
        g.smart(1, 2, 0, ms=1)
    except TypeError:
        pytest.skip("the installed engine predates smart(..., ms=)")
    gaps, stop = [], threading.Event()

    def tick():  # Python work on another thread: stalls if the search holds the lock
        last = time.perf_counter()
        while not stop.is_set():
            time.sleep(0.005)
            now = time.perf_counter()
            gaps.append(now - last)
            last = now

    t = threading.Thread(target=tick)
    t.start()
    t0 = time.perf_counter()
    try:
        i = g.smart(1000, 8, 1, ms=600)
    finally:
        stop.set()
        t.join()
    took = time.perf_counter() - t0
    assert 0 <= i < len(g.legal_actions())
    assert took < 5, f"a 600 ms search took {took:.1f}s"
    assert gaps and max(gaps) < 0.3, f"Python stalled {max(gaps):.2f}s during the search"


def test_finished_and_deleted_games_are_archived_with_their_logs(tmp_path):
    """12-03 (g_30e15a46c0bb): a deleted game's log was gone for good. Every game that ends or is deleted
    leaves one archive record: decks, result, final life and poison, and the whole event log."""
    path = tmp_path / "archive.jsonl"
    c = TestClient(create_app(load_kit(), key="test-key", max_games=3, archive=str(path)))
    h = KEY
    body = {"set": "FDN", "deck_a": deck_of(c, 1), "deck_b": deck_of(c, 2), "human_seat": 0, "pilot": "rules",
            "seed": 5, "first": 0, "deck_name_a": "Mine", "deck_name_b": "Bolt's"}  # fmt: skip
    over = c.post("/v1/game", headers=h, json=body).json()["game_id"]
    c.post(f"/v1/game/{over}/concede", headers=h, json={"seat": 0})
    left = c.post("/v1/game", headers=h, json=body | {"seed": 6}).json()["game_id"]
    log = c.get(f"/v1/game/{left}/log?seat=0", headers=h).json()["events"]
    assert c.get(f"/v1/game/{left}/archive", headers=h).status_code == 404, "still being played"
    for gid in (over, left):
        assert c.delete(f"/v1/game/{gid}", headers=h).status_code == 200
    a = c.get(f"/v1/game/{over}/archive", headers=h).json()
    assert a["why"] == "over" and a["result"]["outcome"] == "concede" and a["over"]
    assert [d["name"] for d in a["decks"]] == ["Mine", "Bolt's"] and a["decks"][0]["cards"]
    assert len(a["life"]) == 2 and a["poison"] == [0, 0]
    b = c.get(f"/v1/game/{left}/archive", headers=h).json()
    assert b["why"] == "deleted" and not b["over"]
    assert len(b["events"]) >= len(log) and [e["n"] for e in b["events"]] == list(range(len(b["events"])))
    assert all(not k.startswith("_") for e in b["events"] for k in e)
    recent = c.get("/v1/archive", headers=h).json()["games"]
    assert [r["game_id"] for r in recent] == [left, over], "newest first, each once"
    assert isinstance(recent[0]["events"], int)
    assert c.get("/v1/game/g_000000000000/archive", headers=h).status_code == 404


def test_games_in_play_hold_off_a_restart_and_a_shutdown_archives_them(tmp_path):
    """12-04 (g_62505f691bab): the guard's 12-hour restart killed a practice game mid-turn and left no
    record. /health counts the games still in play (the guard waits for none), and stopping the service
    archives every game it holds."""
    path = tmp_path / "archive.jsonl"
    app = create_app(load_kit(), key="test-key", max_games=3, archive=str(path))
    with TestClient(app) as c:
        assert c.get("/v1/health", headers=KEY).json()["games_active"] == 0
        body = {"set": "FDN", "deck_a": deck_of(c, 1), "deck_b": deck_of(c, 2), "human_seat": 0, "pilot": "rules",
                "seed": 7, "first": 0}  # fmt: skip
        live = c.post("/v1/game", headers=KEY, json=body).json()["game_id"]
        over = c.post("/v1/game", headers=KEY, json=body | {"seed": 8}).json()["game_id"]
        c.post(f"/v1/game/{over}/concede", headers=KEY, json={"seat": 0})
        h = c.get("/v1/health", headers=KEY).json()
        assert h["games_live"] == 2 and h["games_active"] == 1, "a finished game doesn't hold off a restart"
    import json

    rows = {r["game_id"]: r for r in map(json.loads, path.read_text().splitlines())}
    assert rows[live]["why"] == "shutdown" and not rows[live]["over"]
    assert rows[over]["why"] == "over", "archived once, when it ended"


def test_a_modal_spell_says_what_each_mode_does(monkeypatch):
    """12-04: Adam couldn't tell which of Merciless Eviction's "mode 1-4" exiled creatures."""
    from bolt import service_view as sv

    text = "Choose one —\n• Exile all artifacts.\n• Exile all creatures.\n• Exile all enchantments."
    monkeypatch.setitem(sv.ORACLE, "Test Eviction", text)
    monkeypatch.setitem(sv.ORACLE, "Test Entwine", text + "\nEntwine {2}")
    assert [sv.mode_text("Test Eviction", m) for m in range(4)] == [
        "Exile all artifacts.",
        "Exile all creatures.",
        "Exile all enchantments.",
        None,
    ]
    assert sv.mode_text("Test Entwine", 0) is None, "entwine's last mode is all of them: no bullet to show"
    monkeypatch.setattr(sv, "name", lambda c: "Test Eviction")
    obs = {"legal_actions": [("CastModal", 9, 1, -1)], "legal_cards": [(42, -1, -1)]}
    (a,) = sv.actions(obs, 0)
    assert a["label"] == "Cast Test Eviction: Exile all creatures." and a["mode_text"] == "Exile all creatures."
