//! Push 4 core, lane "search": the pieces of game/w4c_search.rs whose cards aren't scripted yet, and
//! its decision, on made-up cards. The rest is tested on real cards in bolt-cards/tests/w4_c_search.rs.

use std::sync::Arc;

use bolt_core::fuzz::{random_deck, random_game};
use bolt_core::rng::Rng;
use bolt_core::{
    Ability, Action, Activated, CardDef, Color, Decision, Effect, Filter, Game, Keywords, ManaCost, ObjId,
    Pending, SearchFor, SearchTo, Step, Target, Trigger, W4cSearchAsk, W4cSearchCount, W4cSearchEffect,
    W4cSearchSpec, W4cSearchTo, W4cSearchWhat, W4cSearchWho, When, Who, Zone,
};

const MOUNTAIN: usize = 0;
const KING: usize = 1; // 2/2, The Earth King's attack trigger
const BIG: usize = 2; // 4/4
const SMALL: usize = 3; // 3/3
const GATE: usize = 4; // 1/1 with Gate to the Afterlife's search as "{0}: ..."
const GIFT: usize = 5; // 1/1, the card the Gate searches for
const WATCH: usize = 6; // 1/1: whenever an opponent searches their library, you gain 1 life
const LOCK: usize = 7; // 1/1: your opponents can't search libraries
const CALL: usize = 8; // {R} sorcery: any number of Mountains on top in any order
const FAIR: usize = 9; // {R} sorcery: each player searches for a Mountain, to hand
const PLAIN: usize = 10; // {R} sorcery: the engine's own search, for a Mountain, to hand
const VAULT: usize = 11; // {R} sorcery: Lim-Dûl's Vault, two cards at a time for 1 life
const SIFT: usize = 12; // {R} sorcery: Portent
const TUCK: usize = 13; // {R} sorcery: Oblation, on a creature
const POTION: usize = 14; // 1/1 with Elixir of Immortality's shuffle as "{0}: ..."
const DEFS: usize = 15;

const MOUNTAINS: W4cSearchWhat = W4cSearchWhat::Card(SearchFor::BasicLand);
const KINGS: W4cSearchSpec = W4cSearchSpec {
    count: W4cSearchCount::Amount,
    ..W4cSearchSpec::one(MOUNTAINS, SearchTo::Battlefield { tapped: true })
};
const CALLS: W4cSearchSpec = W4cSearchSpec {
    count: W4cSearchCount::AnyNumber,
    to: W4cSearchTo::TopInAnyOrder,
    ..W4cSearchSpec::one(MOUNTAINS, SearchTo::Hand)
};
const FAIRS: W4cSearchSpec = W4cSearchSpec {
    who: W4cSearchWho::EachPlayer,
    ..W4cSearchSpec::one(MOUNTAINS, SearchTo::Hand)
};

fn defs() -> Vec<CardDef> {
    let k = Keywords::NONE;
    let go = Effect::LaneW4cSearch;
    let sorcery = |name: &str, e: Effect| CardDef::spell(name, "{R}", false, Ability::new(vec![], vec![e]));
    let mut king = CardDef::creature("King", "{R}", 2, 2, k);
    king.triggers.push(Trigger {
        when: When::W4cSearchYouAttackWithPowerAtLeast(4),
        ability: Ability::new(vec![], vec![go(W4cSearchEffect::Search(&KINGS))]),
    });
    let mut gate = CardDef::creature("Gate", "{R}", 1, 1, k);
    gate.activated.push(Activated {
        mana: ManaCost::default(),
        ability: Ability::new(vec![], vec![go(W4cSearchEffect::FromZones(&["Gift"]))]),
        once: true,
        ..Activated::default()
    });
    let mut watch = CardDef::creature("Watch", "{R}", 1, 1, k);
    watch.triggers.push(Trigger {
        when: When::OpponentSearchesLibrary,
        ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]),
    });
    let mut lock = CardDef::creature("Lock", "{R}", 1, 1, k);
    lock.gr_pc.opponents_cant_search = true;
    let mut sift = CardDef::spell(
        "Sift",
        "{R}",
        false,
        Ability::new(
            vec![Filter::PLAYER],
            vec![
                go(W4cSearchEffect::LookAtTopReorder { slot: 0, n: 3 }),
                go(W4cSearchEffect::MayHaveShuffle(0)),
                go(W4cSearchEffect::AtNextTurnsUpkeep { trigger: 0 }),
            ],
        ),
    );
    sift.triggers.push(Trigger {
        when: When::Never,
        ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]),
    });
    let out = W4cSearchEffect::OwnerShufflesInThenDraws { slot: 0, draw: 2 };
    let tuck = Ability::new(vec![Filter::CREATURE], vec![go(out)]);
    let mut potion = CardDef::creature("Potion", "{R}", 1, 1, k);
    potion.activated.push(Activated {
        mana: ManaCost::default(),
        ability: Ability::new(vec![], vec![go(W4cSearchEffect::ShuffleSourceAndGraveyardIn)]),
        once: true,
        ..Activated::default()
    });
    let v = vec![
        CardDef::basic_land("Mountain", Color::Red),
        king,
        CardDef::creature("Big", "{1}{R}", 4, 4, k),
        CardDef::creature("Small", "{R}", 3, 3, k),
        gate,
        CardDef::creature("Gift", "{R}", 1, 1, k),
        watch,
        lock,
        sorcery("Call", go(W4cSearchEffect::Search(&CALLS))),
        sorcery("Fair", go(W4cSearchEffect::Search(&FAIRS))),
        sorcery(
            "Plain",
            Effect::Search {
                what: SearchFor::BasicLand,
                to: SearchTo::Hand,
                n: 1,
                kicked_n: None,
            },
        ),
        sorcery("Vault", go(W4cSearchEffect::LookPayLifeRepeat { n: 2, life: 1 })),
        sift,
        CardDef::spell("Tuck", "{R}", false, tuck),
        potion,
    ];
    assert_eq!(v.len(), DEFS);
    assert_eq!(
        (v[TUCK].name.as_str(), v[POTION].name.as_str()),
        ("Tuck", "Potion")
    );
    v
}

fn act(g: &mut Game, a: Action) {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Player 0's main phase, turn 3, with ten Mountains each.
fn game() -> Game {
    let mut g = Game::empty(Arc::new(defs()), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..40 {
            g.add_card(p, MOUNTAIN, Zone::Library);
        }
        for _ in 0..10 {
            put(&mut g, p, MOUNTAIN);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

/// Resolves the stack, answering decisions with `f`. Each one has a legal answer, of a kind the
/// bots know.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    for _ in 0..500 {
        let a = match g.pending {
            Pending::Decide(_) => {
                let legal = g.legal_actions();
                assert!(!legal.is_empty(), "{:?}", g.decision);
                let known = |a: &Action| matches!(a, Action::Yes | Action::No | Action::Pick(_));
                assert!(legal.iter().all(known), "{legal:?}");
                f(g)
            }
            _ if g.items.is_empty() && g.triggered.is_empty() => return,
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    panic!("stuck: {:?} {:?}", g.pending, g.decision);
}

fn cast(g: &mut Game, def: usize) {
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
}

fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(c),
            _ => None,
        })
        .collect()
}

fn ask(g: &Game) -> Option<&W4cSearchAsk> {
    match &g.decision {
        Some(Decision::LaneW4cSearch { ask, .. }) => Some(ask.as_ref()),
        _ => None,
    }
}

// ---- The Earth King: "one or more creatures you control with power 4 or greater attack" ----

/// Player 0 attacks with `attackers`; whatever triggers is on the stack or about to be.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &c in attackers {
        act(g, Action::Attack(c));
    }
    act(g, Action::FinishAttacks);
}

#[test]
fn the_attack_trigger_searches_for_up_to_that_many() {
    for (bigs, stops_at) in [(2usize, 2usize), (2, 1), (3, 3)] {
        let mut g = game();
        put(&mut g, 0, KING);
        put(&mut g, 1, KING); // not its controller's attack
        let mut attackers: Vec<ObjId> = (0..bigs).map(|_| put(&mut g, 0, BIG)).collect();
        attackers.push(put(&mut g, 0, SMALL));
        put(&mut g, 0, BIG); // stays home
        attack(&mut g, &attackers);
        assert_eq!(g.items.len() + g.triggered.len(), 1, "once, however many attack");
        // "That many" is how many attacked, whatever happens to them since.
        g.objects[attackers[0].0 as usize].counters = -1;
        let lands = g.permanents(0).count();
        let mut asked = 0;
        run(&mut g, |g| {
            asked += 1;
            if asked > stops_at {
                Action::No
            } else {
                Action::Pick(picks(g)[0])
            }
        });
        assert_eq!(asked, bigs.min(stops_at + 1));
        let new: Vec<ObjId> = g.permanents(0).skip(lands).collect();
        assert_eq!(new.len(), stops_at);
        assert!(new.iter().all(|&c| g.obj(c).tapped));
    }
}

#[test]
fn the_attack_trigger_needs_a_big_enough_attacker() {
    let mut g = game();
    let king = put(&mut g, 0, KING);
    let small = put(&mut g, 0, SMALL);
    put(&mut g, 0, BIG);
    attack(&mut g, &[king, small]);
    assert!(g.items.is_empty() && g.triggered.is_empty());
}

// ---- Gate to the Afterlife: "your graveyard, hand, and/or library" ----

/// Player 0 has the Gate and a Gift in each of `zones`; player 1 watches for searches.
fn gate(zones: &[Zone]) -> (Game, ObjId, Vec<ObjId>) {
    let mut g = game();
    let gate = put(&mut g, 0, GATE);
    put(&mut g, 1, WATCH);
    let gifts = zones.iter().map(|&z| g.add_card(0, GIFT, z)).collect();
    (g, gate, gifts)
}

const ALL: [Zone; 3] = [Zone::Graveyard, Zone::Hand, Zone::Library];

#[test]
fn searching_the_library_too_offers_all_three_and_shuffles() {
    for want in 0..4 {
        let (mut g, gate, gifts) = gate(&ALL);
        g.add_card(1, GIFT, Zone::Graveyard); // an opponent's isn't in your graveyard
        let mut order = g.players[0].library.clone();
        act(&mut g, Action::Activate(gate, 0));
        run(&mut g, |g| match ask(g) {
            Some(W4cSearchAsk::Find { .. }) => {
                assert_eq!(picks(g), gifts);
                gifts.get(want).map_or(Action::No, |&c| Action::Pick(c))
            }
            _ => Action::Yes,
        });
        for (k, &c) in gifts.iter().enumerate() {
            let zone = if k == want { Zone::Battlefield } else { ALL[k] };
            assert_eq!(g.obj(c).zone, zone, "{want}");
        }
        order.retain(|&c| g.obj(c).zone == Zone::Library);
        assert_ne!(g.players[0].library, order, "shuffled, found or not");
        assert_eq!(g.players[1].life, 21, "an opponent searched");
    }
}

#[test]
fn without_the_library_nothing_is_shuffled_or_seen() {
    let (mut g, gate_, gifts) = gate(&ALL);
    let order = g.players[0].library.clone();
    act(&mut g, Action::Activate(gate_, 0));
    run(&mut g, |g| match ask(g) {
        Some(W4cSearchAsk::Find { .. }) => {
            assert_eq!(picks(g), gifts[..2]);
            Action::Pick(gifts[1])
        }
        _ => Action::No,
    });
    assert_eq!(g.obj(gifts[1]).zone, Zone::Battlefield);
    assert_eq!((g.players[0].library.clone(), g.players[1].life), (order, 20));

    // None there: only the one question.
    let (mut g, gate_, _) = gate(&[Zone::Library]);
    act(&mut g, Action::Activate(gate_, 0));
    let mut asked = 0;
    run(&mut g, |_| {
        asked += 1;
        Action::No
    });
    assert_eq!(asked, 1);
}

#[test]
fn a_player_who_cant_search_libraries_still_has_the_other_zones() {
    let (mut g, gate, gifts) = gate(&ALL);
    put(&mut g, 1, LOCK);
    let order = g.players[0].library.clone();
    act(&mut g, Action::Activate(gate, 0));
    run(&mut g, |g| match ask(g) {
        Some(W4cSearchAsk::Find { .. }) => {
            assert_eq!(picks(g), gifts[..2]);
            Action::Pick(gifts[0])
        }
        _ => Action::Yes,
    });
    assert_eq!(g.obj(gifts[0]).zone, Zone::Battlefield);
    assert_eq!(
        g.players[0].library, order,
        "\"if you search your library this way\""
    );
    assert_eq!(g.players[1].life, 20);
}

// ---- One search, one shuffle, one trigger ----

#[test]
fn each_way_of_searching_is_one_search() {
    for (def, who) in [(CALL, 1), (FAIR, 2), (PLAIN, 1)] {
        let mut g = game();
        put(&mut g, 0, WATCH);
        put(&mut g, 1, WATCH);
        cast(&mut g, def);
        let mut asked = 0;
        run(&mut g, |g| {
            asked += 1;
            if asked <= 2 {
                Action::Pick(picks(g)[0])
            } else {
                g.legal_actions().last().copied().unwrap()
            }
        });
        let seen = g.players[0].life + g.players[1].life - 40;
        assert_eq!(seen, who, "{def}");
    }
}

// ---- PayLifeLookAgain, MayHaveShuffle ----

#[test]
fn looking_again_is_asked_each_time_and_shown_to_one_player() {
    let mut g = game();
    let a = g.add_card(0, SMALL, Zone::Library);
    let b = g.add_card(0, BIG, Zone::Library);
    let size = g.players[0].library.len();
    cast(&mut g, VAULT);
    let mut looks = Vec::new();
    run(&mut g, |g| match ask(g) {
        Some(W4cSearchAsk::PayLifeLookAgain { cards, n: 2, life: 1 }) => {
            assert_eq!(g.pending, Pending::Decide(0));
            assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
            assert_eq!(g.w4csearch_looked_at(0), cards);
            assert!(g.w4csearch_looked_at(1).is_empty());
            looks.push(cards.clone());
            if looks.len() < 3 {
                Action::Yes
            } else {
                Action::No
            }
        }
        // The first picked goes under the library first, so the other ends at the very bottom.
        Some(other) => panic!("{other:?}"),
        None => Action::Pick(picks(g)[0]),
    });
    assert_eq!(looks.len(), 3);
    assert_eq!(looks[0], [b, a]);
    assert_eq!(g.players[0].life, 18);
    let lib = &g.players[0].library;
    assert_eq!(lib.len(), size);
    assert_eq!(
        [lib[size - 1], lib[size - 2]],
        looks[2][..],
        "the last two, as ordered"
    );
}

#[test]
fn may_have_shuffle_is_the_casters_choice_about_the_other_library() {
    for shuffle in [false, true] {
        let mut g = game();
        for def in [SMALL, BIG, KING] {
            g.add_card(1, def, Zone::Library);
        }
        let mine = g.players[0].library.clone();
        cast(&mut g, SIFT);
        act(&mut g, Action::Target(Target::Player(1)));
        let mut ordered = Vec::new();
        let mut asked = 0;
        run(&mut g, |g| {
            assert_eq!(g.pending, Pending::Decide(0));
            match ask(g) {
                Some(W4cSearchAsk::MayHaveShuffle { player: 1 }) => {
                    asked += 1;
                    ordered = g.players[1].library.clone();
                    if shuffle {
                        Action::Yes
                    } else {
                        Action::No
                    }
                }
                Some(other) => panic!("{other:?}"),
                None => Action::Pick(picks(g)[0]),
            }
        });
        assert_eq!(asked, 1);
        assert_eq!(g.players[1].library != ordered, shuffle);
        assert_eq!(g.players[0].library, mine);
    }
}

// ---- Existing cards ----

#[test]
fn a_card_with_the_attack_trigger_changes_nothing_until_it_triggers() {
    // The same games with the hook off and on: here nothing's power is ever 1000.
    let mut plain = defs();
    let mut hooked = defs();
    plain[KING].triggers.clear();
    hooked[KING].triggers[0].when = When::W4cSearchYouAttackWithPowerAtLeast(1000);
    let (plain, hooked) = (Arc::new(plain), Arc::new(hooked));
    let spells: Vec<usize> = (KING..DEFS).collect();
    for seed in 0..40 {
        let mut rng = Rng::new(seed);
        let mut a = random_deck(&[MOUNTAIN], &spells, &mut rng);
        a[39] = KING;
        let b = random_deck(&[MOUNTAIN], &spells, &mut rng);
        let run = |d: &Arc<Vec<CardDef>>| {
            let r = random_game(d.clone(), [&a, &b], seed, true).unwrap_or_else(|e| panic!("{e}"));
            (r.outcome, r.turns, r.actions, r.capped)
        };
        assert_eq!(run(&plain), run(&hooked), "seed {seed}");
    }
}

#[test]
fn random_games_with_every_piece_finish() {
    let defs = Arc::new(defs());
    let spells: Vec<usize> = (KING..DEFS).collect();
    for seed in 0..60 {
        let mut rng = Rng::new(seed);
        let a = random_deck(&[MOUNTAIN], &spells, &mut rng);
        let b = random_deck(&[MOUNTAIN], &spells, &mut rng);
        random_game(defs.clone(), [&a, &b], seed, true).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
    }
}
