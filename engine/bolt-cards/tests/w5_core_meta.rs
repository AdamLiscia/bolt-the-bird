//! Push 5 core, lane meta1 (bolt-core game/w5c_meta.rs): the pieces, each on a small made-up card
//! appended to the CMD pool, and the guard that only lane meta1's cards use them. The cards
//! themselves (Esper Origins' return transformed among them) are tested in tests/w5_meta1.rs.
#![allow(dead_code, clippy::needless_range_loop)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;

use bolt_cards::set;
use bolt_core::effect::{Filter, RestrictedManaUse, SearchFor, SearchTo, StaticCondition};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, Color, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending,
    Recipient, Scope, Static, Step, Target, Trigger, W5cMetaEffect, W5cMetaStaticCond, W5cMetaWhen, When,
    Who, Zone,
};
use common::act;

// Made-up cards, appended to the pool in this order.
const WATCHER3: usize = 0; // creature: whenever an opponent casts a spell with mana value 3 or less, 1 damage to them
const WATCHER1: usize = 1; // the same, mana value 1 or less
const FETCH: usize = 2; // land: {T}, sacrifice: note, search a basic land tapped, untap what was found
const GAMBLE: usize = 3; // sorcery: you may discard two cards; when you do, X damage to each creature
const KEEPER: usize = 4; // creature 1/1: {0}: exile target card from a graveyard; +1/+1 with one type exiled
const FONT: usize = 5; // artifact: {T}: add three mana of any colors, only for instants and sorceries

fn extra_defs() -> Vec<CardDef> {
    let k = Keywords::NONE;
    let meta = Effect::LaneW5cMeta;
    let watcher = |name: &str, n: u8| {
        let mut d = CardDef::creature(name, "{R}", 1, 1, k);
        d.triggers.push(Trigger {
            when: When::LaneW5cMeta(W5cMetaWhen::OpponentCastsMvAtMost(n)),
            ability: Ability::new(
                vec![],
                vec![Effect::Damage {
                    amount: 1,
                    kicked: None,
                    to: Recipient::OpponentThatPlayer,
                }],
            ),
        });
        d
    };
    let mut fetch = CardDef::basic_land("Fetch", Color::Green);
    fetch.types.basic = false;
    fetch.mana = None;
    fetch.activated.push(bolt_core::card::Activated {
        tap: true,
        sacrifice_self: true,
        ability: Ability::new(
            vec![],
            vec![
                meta(W5cMetaEffect::NoteEvents),
                Effect::Search {
                    what: SearchFor::BasicLand,
                    to: SearchTo::Battlefield { tapped: true },
                    n: 1,
                    kicked_n: None,
                },
                meta(W5cMetaEffect::UntapLandsFoundSinceNote),
            ],
        ),
        ..Default::default()
    });
    let mut gamble = CardDef::creature("Gamble", "{R}", 0, 0, k);
    gamble.types.creature = false;
    gamble.types.sorcery = true;
    gamble.triggers.push(Trigger {
        when: When::Never,
        ability: Ability::new(vec![], vec![meta(W5cMetaEffect::DamageEachCreatureAmount)]),
    });
    gamble.spell = Some(Ability::new(
        vec![],
        vec![
            meta(W5cMetaEffect::MayIfHandAtLeast(2)),
            meta(W5cMetaEffect::NoteEvents),
            Effect::Discard { who: Who::You, n: 2 },
            meta(W5cMetaEffect::ReflexiveGreatestDiscardedMv(0)),
        ],
    ));
    let mut keeper = CardDef::creature("Keeper", "{G}", 1, 1, k);
    keeper.statics.push(Static {
        scope: Scope::This,
        your_turn_only: false,
        condition: Some(StaticCondition::W5cMeta(
            W5cMetaStaticCond::ExiledWithCardTypesAtLeast(1),
        )),
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        power: 1,
        toughness: 1,
        keywords: k,
        set_colors: None,
        becomes_land: false,
    });
    keeper.activated.push(bolt_core::card::Activated {
        ability: Ability::new(
            vec![Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                graveyard: Some(false),
                ..Filter::ANY
            }],
            vec![meta(W5cMetaEffect::ExileTargetCardWithSource(0))],
        ),
        ..Default::default()
    });
    let mut font = CardDef::creature("Font", "{1}", 0, 0, k);
    font.types.creature = false;
    font.types.artifact = true;
    font.activated.push(bolt_core::card::Activated {
        tap: true,
        ability: Ability::new(
            vec![],
            vec![Effect::AddRestrictedMana {
                n: 3,
                use_: RestrictedManaUse::W5cMetaInstantOrSorcerySpell,
            }],
        ),
        ..Default::default()
    });
    vec![
        watcher("Watcher Three", 3),
        watcher("Watcher One", 1),
        fetch,
        gamble,
        keeper,
        font,
    ]
}

struct T {
    g: Game,
    base: usize,
}

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool plus the made-up cards, at player 0's first main
/// phase on turn 3, every player with three of each basic land.
fn game_n(n: usize) -> T {
    let mut defs: Vec<CardDef> = (*set("CMD").unwrap().defs).clone();
    let base = defs.len();
    defs.extend(extra_defs());
    let plains = vec![cid("Plains"); 60];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(Arc::new(defs), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    if n > 2 {
        g.multi_combat = true;
    }
    let mut t = T { g, base };
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..3 {
                t.put(p, land);
            }
        }
    }
    t.g.start_turn(3, 0);
    while t.g.step != Step::Main1 {
        act(&mut t.g, Action::PassPriority);
    }
    t
}

impl T {
    fn put(&mut self, p: usize, name: &str) -> ObjId {
        let id = self.g.add_card(p, cid(name), Zone::Battlefield);
        self.g.objects[id.0 as usize].since_turn = 0;
        id
    }
    fn put_x(&mut self, p: usize, x: usize) -> ObjId {
        let id = self.g.add_card(p, self.base + x, Zone::Battlefield);
        self.g.objects[id.0 as usize].since_turn = 0;
        id
    }
    fn hand(&mut self, p: usize, name: &str) -> ObjId {
        self.g.add_card(p, cid(name), Zone::Hand)
    }
    fn hand_x(&mut self, p: usize, x: usize) -> ObjId {
        self.g.add_card(p, self.base + x, Zone::Hand)
    }
    fn life(&self) -> Vec<i32> {
        (0..self.g.n_players()).map(|p| self.g.players[p].life).collect()
    }
    /// Resolves everything, answering with the first of `want` that's legal (else the first).
    fn run(&mut self, want: &[Action]) {
        let mut guard = 0;
        while !self.g.items.is_empty()
            || !self.g.triggered.is_empty()
            || matches!(self.g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
        {
            guard += 1;
            assert!(guard < 300, "stuck at {:?} {:?}", self.g.pending, self.g.decision);
            let a = match self.g.pending {
                Pending::ChooseTarget(_) | Pending::Decide(_) => {
                    let l = self.g.legal_actions();
                    want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
                }
                _ => Action::PassPriority,
            };
            act(&mut self.g, a);
        }
    }
    /// Seat `q`'s turn `turn`, at its first main phase with priority.
    fn turn_of(&mut self, turn: u32, q: usize) {
        let mut guard = 0;
        while !((self.g.turn, self.g.active, self.g.step) == (turn, q, Step::Main1)
            && self.g.items.is_empty()
            && self.g.pending == Pending::Priority(q))
        {
            guard += 1;
            assert!(
                guard < 2000 && self.g.turn <= turn,
                "stuck at {:?}",
                self.g.pending
            );
            let a = match self.g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => self.g.legal_actions()[0],
            };
            act(&mut self.g, a);
        }
    }
}

// ---- the cast trigger ----

#[test]
fn opponent_casts_mana_value_at_most_fires_for_each_n_that_allows_it() {
    let mut t = game_n(4);
    t.put_x(0, WATCHER3);
    t.put_x(0, WATCHER1);
    for _ in 0..4 {
        t.put(2, "Island"); // blue for all three spells
    }
    t.turn_of(5, 2); // seat 2, not adjacent to seat 0
    let opt = t.hand(2, "Opt"); // mana value 1: both
    act(&mut t.g, Action::Cast(opt));
    t.run(&[]);
    assert_eq!(t.life(), vec![40, 40, 38, 40]);
    let anticipate = t.hand(2, "Night's Whisper"); // mana value 2: only the 3-or-less one
    act(&mut t.g, Action::Cast(anticipate));
    t.run(&[]);
    assert_eq!(
        t.life(),
        vec![40, 40, 35, 40],
        "1 from the watcher, 2 from Night's Whisper itself"
    );
    let concentrate = t.hand(2, "Concentrate"); // mana value 4: neither
    act(&mut t.g, Action::Cast(concentrate));
    t.run(&[]);
    assert_eq!(t.life(), vec![40, 40, 35, 40]);
}

#[test]
fn an_omen_half_and_an_x_spell_use_their_mana_value_on_the_stack() {
    let mut t = game_n(4);
    t.put_x(0, WATCHER3);
    for _ in 0..6 {
        t.put(2, "Island");
        t.put(2, "Forest");
    }
    t.turn_of(5, 2);
    // A mana value 6 creature's mana value 2 Omen half: it triggers.
    let dragon = t.hand(2, "Dirgur Island Dragon");
    act(&mut t.g, Action::CastOmen(dragon));
    t.run(&[]);
    assert_eq!(t.life(), vec![40, 40, 39, 40], "Omen half: mana value 2");
    // A mana value 2 creature's mana value 7 Adventure half: it doesn't.
    let familiar = t.hand(2, "Bramble Familiar // Fetch Quest");
    act(&mut t.g, Action::CastOmen(familiar));
    t.run(&[]);
    assert_eq!(t.life(), vec![40, 40, 39, 40], "Adventure half: mana value 7");
    // X counts on the stack: Mind Spring with X 1 is mana value 3, with X 2 mana value 4.
    let spring = t.hand(2, "Mind Spring");
    act(&mut t.g, Action::CastX(spring, 1));
    t.run(&[]);
    assert_eq!(t.life(), vec![40, 40, 38, 40], "X 1: mana value 3");
    let spring = t.hand(2, "Mind Spring");
    act(&mut t.g, Action::CastX(spring, 2));
    t.run(&[]);
    assert_eq!(t.life(), vec![40, 40, 38, 40], "X 2: mana value 4");
}

// ---- untap what was found ----

#[test]
fn untap_lands_found_since_note_untaps_only_the_found_land() {
    let mut t = game_n(2);
    let old = t.put(0, "Forest");
    t.g.objects[old.0 as usize].tapped = true;
    let fetch = t.put_x(0, FETCH);
    let before: Vec<ObjId> = t.g.permanents(0).collect();
    act(&mut t.g, Action::Activate(fetch, 0));
    let pick = t.g.players[0].library.last().copied().expect("a Plains on top");
    t.run(&[Action::Pick(pick)]);
    let found: Vec<ObjId> = t.g.permanents(0).filter(|x| !before.contains(x)).collect();
    assert_eq!(found.len(), 1);
    assert!(!t.g.obj(found[0]).tapped, "the found land");
    assert!(t.g.obj(old).tapped, "not an older tapped land");
    // Found nothing: nothing untaps.
    let fetch = t.put_x(0, FETCH);
    act(&mut t.g, Action::Activate(fetch, 0));
    t.run(&[Action::No]);
    assert!(t.g.obj(old).tapped);
}

// ---- may with N cards, the reflexive damage ----

#[test]
fn may_if_hand_at_least_skips_without_enough_cards() {
    let mut t = game_n(2);
    let bears = t.put(0, "Grizzly Bears");
    t.g.players[0].hand.clear();
    t.hand(0, "Concentrate");
    let gamble = t.hand_x(0, GAMBLE);
    act(&mut t.g, Action::Cast(gamble));
    let mut asked = false;
    let mut guard = 0;
    while !t.g.items.is_empty() || matches!(t.g.pending, Pending::Decide(_)) {
        guard += 1;
        assert!(guard < 50);
        asked |= matches!(t.g.decision, Some(Decision::May) | Some(Decision::Discard { .. }));
        let a = match t.g.pending {
            Pending::Decide(_) => t.g.legal_actions()[0],
            _ => Action::PassPriority,
        };
        act(&mut t.g, a);
    }
    assert!(!asked, "one card in hand: no discard of two offered");
    assert_eq!(t.g.players[0].hand.len(), 1);
    assert_eq!(t.g.obj(bears).damage, 0);
}

#[test]
fn reflexive_damage_is_the_greatest_discarded_mana_value() {
    let mut t = game_n(2);
    let big = t.put(1, "Colossal Dreadmaw");
    t.g.players[0].hand.clear();
    let a = t.hand(0, "Opt");
    let b = t.hand(0, "Divination");
    let gamble = t.hand_x(0, GAMBLE);
    act(&mut t.g, Action::Cast(gamble));
    t.run(&[Action::Yes, Action::Discard(a), Action::Discard(b)]);
    assert_eq!(t.g.obj(big).damage, 3, "Divination's mana value");
}

// ---- cards exiled with it ----

#[test]
fn exiled_with_counts_only_this_objects_cards_still_in_exile() {
    let mut t = game_n(2);
    let keeper = t.put_x(0, KEEPER);
    let other = t.put_x(0, KEEPER);
    let card = t.g.add_card(1, cid("Opt"), Zone::Graveyard);
    assert_eq!(t.g.power(keeper), 1);
    act(&mut t.g, Action::Activate(keeper, 0));
    act(&mut t.g, Action::Target(Target::Object(card)));
    t.run(&[]);
    assert_eq!(t.g.obj(card).zone, Zone::Exile);
    assert_eq!(t.g.power(keeper), 2, "one card type exiled with it");
    assert_eq!(t.g.power(other), 1, "not exiled with the other one");
}

// ---- instant-or-sorcery mana ----

#[test]
fn instant_or_sorcery_mana_pays_for_a_sorcery_not_a_creature() {
    let mut t = game_n(2);
    for l in t.g.permanents(0).collect::<Vec<_>>() {
        t.g.objects[l.0 as usize].tapped = true;
    }
    let font = t.put_x(0, FONT);
    let div = t.hand(0, "Divination");
    let bears = t.hand(0, "Grizzly Bears");
    let omen = t.hand(0, "Disruptive Stormbrood"); // creature {4}{B}; Omen {1}{B} sorcery
    t.put(1, "Grizzly Bears");
    act(&mut t.g, Action::Activate(font, 0));
    let l = t.g.legal_actions();
    assert!(!l.contains(&Action::Cast(bears)), "not a creature spell");
    assert!(!l.contains(&Action::Cast(omen)), "not the creature half");
    assert!(l.contains(&Action::Cast(div)), "a sorcery");
    assert!(l.contains(&Action::CastOmen(omen)), "an Omen's sorcery half");
}

// ---- off by default, and only lane meta1's cards ----

#[test]
fn the_gate_stays_off_without_the_lanes_trigger() {
    let mut t = game_n(2);
    t.put(0, "Grizzly Bears");
    assert!(!t.g.w5cm.on, "no card with the cast trigger");
    t.put_x(0, WATCHER3);
    assert!(t.g.w5cm.on);
}

/// Every card in the pool that uses a lane meta1 piece (any `W5cMeta` variant, on either face) is
/// one of lane meta1's cards.
#[test]
fn only_lane_meta1_cards_use_the_pieces() {
    let cmd = set("CMD").unwrap();
    let lane = bolt_cards::scripts::W5_META1_SCRIPTED;
    let mut users = Vec::new();
    let mut buf = String::new();
    for d in cmd.defs.iter() {
        buf.clear();
        let _ = write!(buf, "{d:?}");
        // "W5cMeta" not followed by a digit: lanes meta2..meta6 (W5cMeta2..) have their own guards.
        let uses = buf
            .match_indices("W5cMeta")
            .any(|(i, m)| !buf[i + m.len()..].starts_with(|c: char| c.is_ascii_digit()));
        if uses {
            users.push(d.name.clone());
        }
    }
    for name in &users {
        assert!(lane.contains(&name.as_str()), "{name} uses a lane meta1 piece");
    }
    for name in [
        "Elven Passage",
        "Great Hall of the Biblioplex",
        "Esper Origins // Summon: Esper Maduin",
        "Scalding Viper // Steam Clean",
        "Keen-Eyed Curator",
        "Ill-Timed Explosion",
    ] {
        assert!(users.iter().any(|u| u == name), "{name} uses one");
    }
}
