//! Cards push 3, lane L6. Scripts in src/scripts/w3_l6.rs. Helpers copied from
//! tests/trc_tb.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
fn game_with(n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..k {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn game2() -> Game {
    game_n(2)
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
}

fn settle(g: &mut Game) {
    run(g, first);
}

/// The objects offered as targets now.
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
    });
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Passes to seat 0's declare-attackers step and attacks with `attackers`.
fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    while g.pending != Pending::DeclareAttackers(0) {
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

#[test]
fn every_lane_w3_l6_card_is_supported() {
    // Parked (each needs a bolt-core piece or a new token):
    // Goblin Welder (no simultaneous swap of an artifact and an artifact card), Clavileño (no
    // granted Demon type + dies trigger; token "4/3 white and black Vampire Demon, flying"), Aerith
    // (no hand-or-battlefield-instead return by life gained), Overcharged Amalgam (no exploit),
    // Terrasymbiosis (no +1/+1-only once-a-turn trigger carrying the amount), Flowerfoot Swordmaster
    // (no valiant: targeted by your spell or ability), Chiss-Goria (no exile-five cast-artifact
    // with affinity), Doubling Cube (no doubling of unspent mana), Alexios (no upkeep control
    // passing, can't be sacrificed, can't attack its owner), Combat Research (no granted
    // combat-damage draw, no legendary-only rider), Divine Intervention (no card-driven draw),
    // Thranduil's Decree (no counter-to-exile castable for free), Crackling Drake (no P/T scale over
    // graveyard and exile), TARDIS (no cascade/planeswalk), Killer Service (no end-step pay {2} and
    // sacrifice a token), Guardian Scalelord (no backup), Phabine (no parley tokens + pump),
    // Aboleth Spawn (no copy of an opponent's ETB trigger), Bitter Feud (no chosen-pair damage
    // doubling), Shifting Shadow (no granted upkeep destroy-and-reattach), Scourge of Fleets (no
    // bounce by toughness <= Islands), Healing Technique (no demonstrate), The Akroan War (no
    // saga-duration control, forced attack, self-damage), Smirking Spelljacker (no exile-a-spell
    // cast-later), Promise of Bunrei (no sacrifice-this-if-you-do gate: a second simultaneous death
    // would make tokens without the sacrifice), Mass Diminish (no target player's creatures base 1/1
    // until your next turn), Heartless Conscription (no exile-all playable with any mana), Sorin,
    // Lord of Innistrad (no -6 destroy-and-steal; token "1/1 black Vampire, lifelink" missing),
    // Dihada (no reveal-four legendary split + Treasures, no -11), Mirrorwing Dragon and Zada (no
    // instant/sorcery targets-only-this copy per creature; Feather's trigger is noncreature),
    // Prismari Pianist (token "1/1 blue and red Elemental"), Heron's Grace Champion (PumpSubtypeGrant
    // includes itself; needs "other Humans"), Titania (no granted melee), Wibbly-wobbly (no time
    // travel), Fathom Seer (morph cost isn't mana), The Binding of the Titans (no exile-two from
    // graveyards gaining per creature), The Fifth Doctor (no didn't-attack-or-enter counters),
    // Nightkin Ambusher (no unblockable while defender has rad), Sproutback Trudge (no cost less by
    // life gained, no end-step cast from graveyard), Emmara Tandris (no prevention for creature
    // tokens), Kurn (no X = opponents attacked), Dune Chanter (no Desert type grant + granted any
    // mana), Fiery Justice (divided damage spans every slot, so the opponent slot can't be separate),
    // Conversion Apparatus (no energy-paid mana ability), Caller of the Claw (Gadrak's count is every
    // player's nontoken deaths, not yours), Geist of Saint Traft (no attacking token exiled at end of
    // combat), Azor's Gateway (no distinct-mana-value exile tracking + transform), Sek'Kuar (token
    // "3/1 black and red Graveborn, haste"), Vengeful Rebirth (no damage by the returned card's
    // mana value), Grove of the Guardian (token "8/8 green and white Elemental, vigilance"), Read the
    // Runes (no discard-unless-sacrifice per card), Tomb Blade (no lose-life-unless-sacrifice),
    // Unquenchable Fury (no granted attack damage by hand size, no return-to-hand Aura), Flourishing
    // Defenses (no -1/-1-counter-put trigger), Rayami (no blood-counter exile replacement + keyword
    // borrowing), Faldorn (YouPlayCardFromExile misses lands put onto the battlefield from exile),
    // Neheb (no discard-any-number draw-and-add-R), Me, the Immortal (no counters kept across zones).
    for name in bolt_cards::scripts::W3_L6_SCRIPTED {
        supported(name);
    }
}

#[test]
fn welding_jar_regenerates_an_artifact() {
    let mut g = game2();
    let jar = put(&mut g, 0, "Welding Jar");
    let ring = put(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(jar, 0));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(jar).zone, Zone::Graveyard);
    assert_eq!(g.obj(ring).regen_shields.1, 1);
}

#[test]
fn pinnacle_monk_returns_an_instant_and_has_prowess() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let m = hand(&mut g, 0, "Pinnacle Monk // Mystic Peak");
    cast_with(&mut g, m, pick(vec![Target::Object(bolt)]));
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    assert_eq!(g.power(m), 3, "prowess");
}

#[test]
fn eiganjo_channels_four_damage_to_an_attacker() {
    let mut g = game2();
    let lions = put(&mut g, 0, "Savannah Lions");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Eiganjo, Seat of the Empire");
    attack_with(&mut g, &[lions]);
    act(&mut g, Action::Activate(e, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&lions));
    assert!(!offered.contains(&bears), "not in combat");
    run(&mut g, pick(vec![Target::Object(lions)]));
    assert_eq!(g.obj(lions).zone, Zone::Graveyard);
    assert_eq!(g.obj(e).zone, Zone::Graveyard, "discarded");
}

#[test]
fn axgard_armory_fetches_an_aura_and_an_equipment() {
    let mut g = game2();
    let a = put(&mut g, 0, "Axgard Armory");
    let rancor = g.add_card(0, cid("Rancor"), Zone::Library);
    let boots = g.add_card(0, cid("Swiftfoot Boots"), Zone::Library);
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [rancor, boots]
            .iter()
            .flat_map(|&x| [Action::Target(Target::Object(x)), Action::Pick(x)])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(rancor).zone, Zone::Hand);
    assert_eq!(g.obj(boots).zone, Zone::Hand);
}

#[test]
fn crack_open_destroys_an_artifact_and_makes_a_treasure() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Crack Open");
    cast_with(&mut g, c, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn duskshell_crawler_counters_a_creature_which_gets_trample() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Duskshell Crawler");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 3);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    assert!(!g.keywords(c).has(Keywords::TRAMPLE), "no counter on it");
}

#[test]
fn ainok_bond_kin_outlasts_into_first_strike() {
    let mut g = game2();
    let a = put(&mut g, 0, "Ainok Bond-Kin");
    assert!(!g.keywords(a).has(Keywords::FIRST_STRIKE));
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(g.power(a), 3);
    assert!(g.keywords(a).has(Keywords::FIRST_STRIKE));
}

#[test]
fn seraph_of_the_masses_counts_your_creatures() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Savannah Lions");
    put(&mut g, 1, "Grizzly Bears");
    let s = put(&mut g, 0, "Seraph of the Masses");
    assert_eq!((g.power(s), g.toughness(s)), (3, 3));
}

#[test]
fn orochi_hatchery_makes_a_snake_per_charge_counter() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Orochi Hatchery");
    act(&mut g, Action::CastX(h, 2));
    settle(&mut g);
    assert_eq!(g.obj(h).kind_counters, 2);
    g.objects[h.0 as usize].since_turn = 0;
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Snake").len(), 2);
}

#[test]
fn altered_ego_copies_a_creature_with_x_counters() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let e = hand(&mut g, 0, "Altered Ego");
    act(&mut g, Action::CastX(e, 2));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bears)) {
            Action::Pick(bears)
        } else {
            l[0]
        }
    });
    assert_eq!(g.def_of(e).name, "Grizzly Bears");
    assert_eq!(g.obj(e).counters, 2);
    assert_eq!(g.power(e), 4);
}
