//! The rollout pilot: guessing hidden cards (determinizing) and choosing moves by playing them out.

use std::collections::BTreeMap;

use bolt_cards::{fdn, supported_mask};
use bolt_core::fuzz::random_deck;
use bolt_core::rng::Rng;
use bolt_core::{baseline, rollout, Game, Pending, StackItem, StackKind, Zone};

fn decks(seed: u64) -> (Vec<usize>, Vec<usize>) {
    let defs = fdn();
    let mask = supported_mask();
    let lands: Vec<usize> = (0..mask.len())
        .filter(|&i| mask[i] && defs[i].types.land)
        .collect();
    let spells: Vec<usize> = (0..mask.len())
        .filter(|&i| mask[i] && !defs[i].types.land)
        .collect();
    let mut rng = Rng::new(seed);
    (
        random_deck(&lands, &spells, &mut rng),
        random_deck(&lands, &spells, &mut rng),
    )
}

/// A game a few turns in, both sides played by the baseline.
fn midgame(seed: u64) -> Game {
    let (a, b) = decks(seed);
    let mut g = Game::new(fdn(), [&a, &b], seed, 0);
    while g.result.is_none() && g.turn < 5 {
        let legal = g.legal_actions();
        g.apply(baseline::choose(&g, &legal)).expect("legal");
    }
    g
}

fn defs_in(g: &Game, ids: &[bolt_core::ObjId]) -> Vec<usize> {
    ids.iter().map(|&c| g.obj(c).def).collect()
}

fn multiset(v: impl IntoIterator<Item = usize>) -> BTreeMap<usize, usize> {
    let mut m = BTreeMap::new();
    for x in v {
        *m.entry(x).or_default() += 1;
    }
    m
}

#[test]
fn pending_names_the_player_to_act() {
    assert_eq!(Pending::Priority(1).player(), Some(1));
    assert_eq!(Pending::Bottom(0, 2).player(), Some(0));
    assert_eq!(Pending::GameOver.player(), None);
}

#[test]
fn determinizing_keeps_what_the_viewer_can_see() {
    let g = midgame(3);
    let (me, opp) = (0, 1);
    let mut h = g.clone();
    h.determinize(me, 42);
    // My hand, every battlefield and graveyard, and the zone sizes stay the same.
    assert_eq!(h.players[me].hand, g.players[me].hand);
    assert_eq!(defs_in(&h, &h.players[me].hand), defs_in(&g, &g.players[me].hand));
    for p in [me, opp] {
        assert_eq!(h.players[p].hand.len(), g.players[p].hand.len());
        assert_eq!(h.players[p].library.len(), g.players[p].library.len());
        assert_eq!(
            defs_in(&h, &h.players[p].graveyard),
            defs_in(&g, &g.players[p].graveyard)
        );
    }
    let battlefield = |g: &Game| -> Vec<(u32, usize)> {
        g.objects
            .iter()
            .filter(|o| o.zone == Zone::Battlefield)
            .map(|o| (o.id.0, o.def))
            .collect()
    };
    assert_eq!(battlefield(&h), battlefield(&g));
    // The opponent's hidden cards are the same cards, only redistributed.
    let hidden = |g: &Game, p: usize| {
        multiset(
            defs_in(g, &g.players[p].hand)
                .into_iter()
                .chain(defs_in(g, &g.players[p].library)),
        )
    };
    assert_eq!(hidden(&h, opp), hidden(&g, opp));
    assert_eq!(
        multiset(defs_in(&h, &h.players[me].library)),
        multiset(defs_in(&g, &g.players[me].library))
    );
    // Some seed actually changes the opponent's hand.
    let changed = (0..20).any(|s| {
        let mut h = g.clone();
        h.determinize(me, s);
        defs_in(&h, &h.players[opp].hand) != defs_in(&g, &g.players[opp].hand)
    });
    assert!(changed, "determinizing never changed the opponent's hand");
}

#[test]
fn determinizing_is_reproducible_from_its_seed() {
    let g = midgame(5);
    let (mut a, mut b) = (g.clone(), g.clone());
    a.determinize(0, 7);
    b.determinize(0, 7);
    assert_eq!(defs_in(&a, &a.players[1].hand), defs_in(&b, &b.players[1].hand));
    assert_eq!(
        defs_in(&a, &a.players[0].library),
        defs_in(&b, &b.players[0].library)
    );
}

#[test]
#[ignore = "slow (full games with rollouts, 15 min in debug under load): the merger runs it with --include-ignored"]
fn the_rollout_pilot_plays_legal_moves_to_the_end() {
    let cfg = rollout::Config {
        rollouts: 2,
        max_candidates: 4,
        max_actions: 3_000,
        max_objects: 2_000,
        time_limit: None,
    };
    for seed in 0..3 {
        let (a, b) = decks(100 + seed);
        let mut g = Game::new(fdn(), [&a, &b], seed, 0);
        let mut n = 0u64;
        while g.result.is_none() {
            let legal = g.legal_actions();
            let action = if g.pending.player() == Some(0) {
                rollout::choose(&g, &legal, &cfg, seed * 100_000 + n)
            } else {
                baseline::choose(&g, &legal)
            };
            assert!(legal.contains(&action), "{action:?} is not legal");
            g.apply(action).expect("legal");
            n += 1;
            assert!(n < 50_000, "seed {seed}: no result");
        }
    }
}

#[test]
fn the_rollout_pilot_is_deterministic() {
    let g = midgame(9);
    let legal = g.legal_actions();
    let cfg = rollout::Config {
        rollouts: 3,
        max_candidates: 6,
        max_actions: 3_000,
        max_objects: 2_000,
        time_limit: None,
    };
    assert_eq!(
        rollout::choose(&g, &legal, &cfg, 1),
        rollout::choose(&g, &legal, &cfg, 1)
    );
}

/// A playout whose board grows past `max_objects` stops and counts as a draw, so a board that
/// doubles every turn (Homunculus Horde with an extra draw) can't stall one decision for minutes.
/// With a limit below the starting board, every playout is a draw and the baseline's pick stands.
#[test]
fn a_playout_past_the_object_limit_counts_as_a_draw() {
    let cfg = rollout::Config {
        rollouts: 3,
        max_candidates: 6,
        max_actions: 3_000,
        max_objects: 1,
        time_limit: None,
    };
    let mut searched = 0;
    for seed in 0..12 {
        let g = midgame(200 + seed);
        let legal = g.legal_actions();
        if legal.len() > 1 && matches!(g.pending, Pending::Priority(_)) {
            searched += 1;
        }
        assert_eq!(
            rollout::choose(&g, &legal, &cfg, seed),
            baseline::choose(&g, &legal),
            "seed {seed}"
        );
    }
    assert!(searched > 0, "no position had a real choice");
}

/// Regression: a trigger whose source card is in a hidden zone (shuffled or drawn since) kept
/// pointing at that card after determinizing, which then had no such trigger and panicked.
#[test]
fn determinizing_keeps_cards_the_stack_refers_to() {
    let mut g = midgame(3);
    let defs = fdn();
    let card = g.players[1]
        .library
        .iter()
        .copied()
        .find(|&c| !defs[g.obj(c).def].triggers.is_empty())
        .expect("a card with a trigger in the library");
    let def = g.obj(card).def;
    g.triggered.push(StackItem {
        source: card,
        controller: 1,
        kind: StackKind::Trigger(0),
        targets: Vec::new(),
        kicked: false,
        flashback: false,
        extra: None,
        mode: None,
        amount: 0,
        alt: false,
        x: 0,
        division: Vec::new(),
        source_zcc: None,
        about: None,
    });
    for seed in 0..20 {
        let mut h = g.clone();
        h.determinize(0, seed);
        assert_eq!(h.obj(card).def, def, "seed {seed}");
    }
}

// Face-down cards (CR 708.5, 406.3, 702.143a): a determinized world must not keep their identity.

/// FDN with ten spells given morph and ten given foretell, and a midgame whose decks hold six of
/// each: (game, morph defs, foretell defs).
fn hidden_kinds_midgame(seed: u64) -> (Game, Vec<usize>, Vec<usize>) {
    let mut defs: Vec<_> = (*fdn()).clone();
    let mask = supported_mask();
    let spells: Vec<usize> = (0..mask.len())
        .filter(|&i| mask[i] && !defs[i].types.land)
        .collect();
    let (morphs, foretells) = (spells[..10].to_vec(), spells[10..20].to_vec());
    let cost = defs[spells[0]].cost;
    for &m in &morphs {
        defs[m].morph = Some(cost);
    }
    for &f in &foretells {
        defs[f].mana_ext.foretell = Some(cost);
    }
    let defs = std::sync::Arc::new(defs);
    let (mut a, mut b) = decks(seed);
    for deck in [&mut a, &mut b] {
        let at: Vec<usize> = (0..deck.len())
            .filter(|&i| !defs[deck[i]].types.land)
            .take(12)
            .collect();
        for (k, &i) in at.iter().enumerate() {
            deck[i] = if k < 6 { morphs[k] } else { foretells[k - 6] };
        }
    }
    let mut g = Game::new(defs, [&a, &b], seed, 0);
    while g.result.is_none() && g.turn < 5 {
        let legal = g.legal_actions();
        g.apply(baseline::choose(&g, &legal)).expect("legal");
    }
    assert!(g.result.is_none(), "seed {seed}: the game ended before turn 5");
    (g, morphs, foretells)
}

fn face_down(g: &mut Game, owner: usize, def: usize, zone: Zone) -> bolt_core::ObjId {
    let c = g.add_card(owner, def, zone);
    g.objects[c.0 as usize].face_down = true;
    c
}

/// Each owner's cards that are hidden or face down, as a multiset of defs.
fn owners_cards(g: &Game, p: usize, extra: &[bolt_core::ObjId]) -> BTreeMap<usize, usize> {
    multiset(
        defs_in(g, &g.players[p].hand)
            .into_iter()
            .chain(defs_in(g, &g.players[p].library))
            .chain(defs_in(g, extra)),
    )
}

#[test]
fn an_opponents_morph_is_redealt_as_some_morph_card() {
    let (mut g, morphs, _) = hidden_kinds_midgame(11);
    let slot = face_down(&mut g, 1, morphs[0], Zone::Battlefield);
    let mut seen = std::collections::BTreeSet::new();
    for s in 0..40 {
        let mut h = g.clone();
        h.determinize(0, s);
        let d = h.obj(slot).def;
        assert!(
            morphs.contains(&d),
            "seed {s}: a face-down morph became {d}, which has no morph"
        );
        assert!(h.obj(slot).face_down);
        assert_eq!(
            owners_cards(&h, 1, &[slot]),
            owners_cards(&g, 1, &[slot]),
            "seed {s}"
        );
        seen.insert(d);
    }
    assert!(
        seen.len() > 1,
        "the morph kept its identity in every world: {seen:?}"
    );
}

#[test]
fn a_manifested_card_and_a_face_down_exiled_card_may_be_any_card() {
    let (mut g, morphs, foretells) = hidden_kinds_midgame(12);
    let plain = (0..g.defs.len())
        .find(|&d| !g.defs[d].types.land && !morphs.contains(&d) && !foretells.contains(&d))
        .expect("a plain spell");
    let manifest = face_down(&mut g, 1, plain, Zone::Battlefield);
    let exiled = face_down(&mut g, 1, plain, Zone::Exile);
    let (mut m, mut e) = (false, false);
    for s in 0..40 {
        let mut h = g.clone();
        h.determinize(0, s);
        m |= h.obj(manifest).def != plain;
        e |= h.obj(exiled).def != plain;
        assert_eq!(
            owners_cards(&h, 1, &[manifest, exiled]),
            owners_cards(&g, 1, &[manifest, exiled]),
            "seed {s}"
        );
    }
    assert!(m, "the manifested card kept its identity in every world");
    assert!(e, "the face-down exiled card kept its identity in every world");
}

#[test]
fn an_opponents_foretold_card_is_redealt_as_some_foretell_card() {
    let (mut g, _, foretells) = hidden_kinds_midgame(13);
    let c = g.add_card(1, foretells[0], Zone::Exile);
    let zcc = g.obj(c).zcc;
    g.foretold.push((c, zcc));
    let mut seen = std::collections::BTreeSet::new();
    for s in 0..40 {
        let mut h = g.clone();
        h.determinize(0, s);
        let d = h.obj(c).def;
        assert!(
            foretells.contains(&d),
            "seed {s}: a foretold card became {d}, which has no foretell"
        );
        seen.insert(d);
    }
    assert!(
        seen.len() > 1,
        "the foretold card kept its identity in every world: {seen:?}"
    );
    // Its owner foretold it, so knows it.
    for s in 0..10 {
        let mut h = g.clone();
        h.determinize(1, s);
        assert_eq!(h.obj(c).def, foretells[0], "seed {s}");
    }
}

#[test]
fn the_viewers_own_face_down_cards_keep_their_identity() {
    let (mut g, morphs, _) = hidden_kinds_midgame(14);
    let mine = face_down(&mut g, 0, morphs[1], Zone::Battlefield);
    // A card the viewer exiled face down from the opponent's library and may play: they know it.
    let theirs = face_down(&mut g, 1, morphs[2], Zone::Exile);
    g.objects[theirs.0 as usize].playable = Some((0, u32::MAX));
    assert!(g.hidden_face_down(0).is_empty());
    for s in 0..20 {
        let mut h = g.clone();
        h.determinize(0, s);
        assert_eq!(h.obj(mine).def, morphs[1], "seed {s}");
        assert_eq!(h.obj(theirs).def, morphs[2], "seed {s}");
    }
}

fn spell_item(source: bolt_core::ObjId, kind: StackKind) -> StackItem {
    StackItem {
        source,
        controller: 1,
        kind,
        targets: Vec::new(),
        kicked: false,
        flashback: false,
        extra: None,
        mode: None,
        amount: 0,
        alt: true,
        x: 0,
        division: Vec::new(),
        source_zcc: None,
        about: None,
    }
}

#[test]
fn a_face_down_spell_is_redealt_but_a_trigger_pins_its_source() {
    let (mut g, morphs, _) = hidden_kinds_midgame(15);
    let spell = face_down(&mut g, 1, morphs[0], Zone::Stack);
    g.items.push(spell_item(spell, StackKind::Spell));
    let changed = (0..40).any(|s| {
        let mut h = g.clone();
        h.determinize(0, s);
        assert!(morphs.contains(&h.obj(spell).def), "seed {s}");
        h.obj(spell).def != morphs[0]
    });
    assert!(changed, "the face-down spell kept its identity in every world");
    // A face-down permanent whose trigger is waiting is known to the rules: it stays.
    let (mut g, morphs, _) = hidden_kinds_midgame(15);
    let perm = face_down(&mut g, 1, morphs[0], Zone::Battlefield);
    g.triggered.push(spell_item(perm, StackKind::Trigger(0)));
    for s in 0..20 {
        let mut h = g.clone();
        h.determinize(0, s);
        assert_eq!(h.obj(perm).def, morphs[0], "seed {s}");
    }
}

#[test]
fn determinizing_face_down_cards_is_reproducible_from_its_seed() {
    let (mut g, morphs, _) = hidden_kinds_midgame(16);
    let slot = face_down(&mut g, 1, morphs[0], Zone::Battlefield);
    for s in 0..10 {
        let (mut a, mut b) = (g.clone(), g.clone());
        a.determinize(0, s);
        b.determinize(0, s);
        assert_eq!(a.obj(slot).def, b.obj(slot).def);
        assert_eq!(defs_in(&a, &a.players[1].hand), defs_in(&b, &b.players[1].hand));
    }
}

#[test]
fn a_player_choosing_among_hidden_cards_keeps_every_option_in_every_world() {
    // Searching a library (a fetch land, a tutor) shows the player which cards they may pick: a
    // world where another card became pickable, or a pickable one stopped being, is a world they
    // know they aren't in.
    use bolt_core::Action;
    let mut found = 0;
    for seed in 0..60 {
        let (a, b) = decks(500 + seed);
        let mut g = Game::new(fdn(), [&a, &b], seed, 0);
        while g.result.is_none() && g.turn < 12 && found < 25 {
            let legal = g.legal_actions();
            let hidden_pick = legal.iter().any(
                |&x| matches!(x, Action::Pick(c) if matches!(g.obj(c).zone, Zone::Library | Zone::Hand)),
            );
            if let (Pending::Decide(v), true) = (g.pending, hidden_pick) {
                found += 1;
                for s in 0..10 {
                    let mut h = g.clone();
                    h.determinize(v, s);
                    assert_eq!(h.legal_actions(), legal, "seed {seed} world {s}");
                }
            }
            g.apply(baseline::choose(&g, &legal)).expect("legal");
        }
        if found >= 25 {
            break;
        }
    }
    assert!(found > 0, "no game reached a choice among hidden cards");
}
