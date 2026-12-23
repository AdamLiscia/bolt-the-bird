//! Cards push 3, desktop lane D3. Scripts in src/scripts/w3_d3.rs. Helpers copied from
//! tests/w2_l8.rs.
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Attacks with `who` (and nothing else), then resolves what triggers, answering with `f`.
fn attack_with(g: &mut Game, who: &[ObjId], f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in who {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

#[test]
fn every_lane_w3_d3_card_is_supported() {
    // Parked, each with what it's missing:
    // Dack Fayden, Helping Hand: no reveal-until-X-creatures onto the battlefield goaded for good, each then given to a different opponent.
    // Loot Dispute: no "attack the player who has the initiative" trigger.
    // Winter, Cynical Opportunist: no exile-any-number-from-your-graveyard with four card types, then one of them onto the battlefield.
    // Captain Kirk, Boldly Going: no Spacecraft-creatures scope and no library-and/or-graveyard search for a basic land or a named card.
    // Ruhan of the Fomori: no random opponent that a creature must attack this combat.
    // Ginger, Queen of Sweets: no "if you're the monarch" condition; token "Gingerbrute, a {1} 1/1 colorless Food Golem artifact creature with haste, '{1}: This token can't be blocked this turn except by creatures with haste' and '{2}, {T}, Sacrifice this token: You gain 3 life.'".
    // Skemfar Shadowsage: no drain or life gain by the greatest number of your creatures sharing a type (only damage to one target).
    // Chaos Defiler: no choose-a-permanent-per-opponent, then destroy one at random.
    // Colossal Plow: no mana of a colour other than red that lasts until end of turn.
    // Banquet Guests: no enters with twice X +1/+1 counters.
    // Jhoira, Weatherlight Corsair: no reveal-until-historic-permanent from an opponent's library, put under your control.
    // Maddening Hex: no die roll dealing its result as damage, and no Aura moving to a random opponent.
    // Revival Experiment: no up-to-one-card-of-each-permanent-type return from the graveyard with 3 life lost for each.
    // Magus of the Abyss: no target chosen by the active player ("of their choice") for your triggered ability.
    // Clot Sliver: no "All Slivers have" for a non-mana activated ability (only your own creatures of a subtype, or every other creature).
    // Noble Quarry: no "all creatures able to block it do so".
    // Gandalf, Westward Voyager: no each-opponent reveal compared with the cast spell's card types.
    // Unholy Heat: no spell damage that changes with delirium.
    // Bebop, Skull & Crossbones: no draw X and lose X by the number of counters on the source.
    // Final-Word Phantom: no flash grant limited to opponents' end steps.
    // Varchild, Betrayer of Kjeldor: no tokens for the damaged player equal to the damage, no Survivor block/attack limits; token "Survivor, 1/1 red creature".
    // Special Move: no "damage equal to its power to any other target" (the two targets can overlap), then sacrifice it.
    // Industrial Advancement: no look at the top X cards by the sacrificed creature's mana value, putting a creature onto the battlefield.
    // Fall from Favor: no "doesn't untap during its controller's untap step unless that player is the monarch".
    // Sarkhan the Masterless: no "each Dragon you control deals 1 damage to the attacking creature", and no "your planeswalkers become 4/4 Dragons".
    // We Ride at Dawn: no convoke grant to legendary creature spells; token "Mercenary, 1/1 red creature with '{T}: Target creature you control gets +1/+0 until end of turn. Activate only as a sorcery.'".
    // Contaminated Drink: no rad counters equal to half X, rounded up.
    // Inversion Behemoth: no switching a creature's power and toughness.
    // Heroic Sacrifice: no redirect of all damage to you and your creatures to one creature, nor its death moving its counters.
    // The Goose Mother: no Food tokens equal to half X, rounded up.
    // Paladin Danse, Steel Maverick: no "exile this permanent" granting to your artifact-or-Human creatures.
    // PARKS-END
    for name in bolt_cards::scripts::W3_D3_SCRIPTED {
        supported(name);
    }
}

#[test]
fn inquisitor_greyfax_leads_the_others_and_taps_an_opposing_creature() {
    let mut g = game2();
    let i = put(&mut g, 0, "Inquisitor Greyfax");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(mine), g.toughness(mine)), (3, 2));
    assert!(g.keywords(mine).has(Keywords::VIGILANCE));
    assert_eq!(g.power(i), 3, "other creatures only");
    assert_eq!(g.power(theirs), 2);
    assert!(!g.keywords(theirs).has(Keywords::VIGILANCE));
    act(&mut g, Action::Activate(i, 0));
    assert_eq!(object_targets(&g), vec![theirs]);
    run(&mut g, first);
    assert!(g.obj(theirs).tapped && g.obj(i).tapped);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn whitewater_naiads_make_a_creature_unblockable_for_each_enchantment() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let n = hand(&mut g, 0, "Whitewater Naiads");
    cast_with(&mut g, n, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::UNBLOCKABLE), "it triggers for itself");
    assert!(!g.keywords(n).has(Keywords::UNBLOCKABLE));
    let other = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, other, first);
    assert!(!g.keywords(n).has(Keywords::UNBLOCKABLE), "not an enchantment");
    let m = hand(&mut g, 0, "Mass Hysteria");
    cast_with(&mut g, m, pick(vec![Target::Object(n)]));
    assert!(g.keywords(n).has(Keywords::UNBLOCKABLE));
    advance(&mut g, |g| g.active == 1);
    assert!(!g.keywords(b).has(Keywords::UNBLOCKABLE), "this turn only");
}

#[test]
fn virtue_of_persistence_scorns_a_creature_then_reanimates_each_upkeep() {
    let mut g = game2();
    let x = put(&mut g, 1, "Serra Angel"); // 4/4
    let bears = put(&mut g, 1, "Grizzly Bears");
    let v = hand(&mut g, 0, "Virtue of Persistence // Locthwain Scorn");
    act(&mut g, Action::CastOmen(v));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!((g.power(x), g.toughness(x)), (4, 4));
    assert_eq!(life(&g), vec![42, 40]);
    assert_eq!(g.obj(v).zone, Zone::Exile, "on an adventure");
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Cast(v));
    settle(&mut g);
    assert_eq!(g.obj(v).zone, Zone::Battlefield);
    turn_of(&mut g, 6, 1);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "not in an opponent's upkeep");
    turn_of(&mut g, 7, 0);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).controller, 0, "under your control");
}

#[test]
fn gingerbread_cabin_bakes_a_food_only_when_it_enters_untapped() {
    let mut g = game_with(2, 2); // two Forests
    let l = hand(&mut g, 0, "Gingerbread Cabin");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert!(tokens(&g, 0, "Food").is_empty());
    let mut g = game_with(2, 3);
    let l = hand(&mut g, 0, "Gingerbread Cabin");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(!g.obj(l).tapped, "three other Forests");
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn road_of_return_returns_a_permanent_card_or_your_commander_or_both() {
    let commander = |g: &Game| {
        g.players[0]
            .hand
            .iter()
            .any(|&c| g.def_of(c).name == "Bello, Bard of the Brambles")
    };
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let m = graveyard(&mut g, 0, "Murder");
    let r = hand(&mut g, 0, "Road of Return");
    act(&mut g, Action::CastModal(r, 0));
    assert_eq!(object_targets(&g), vec![b], "permanent cards only");
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert!(!commander(&g));
    let mut g = game2();
    let r = hand(&mut g, 0, "Road of Return");
    act(&mut g, Action::CastModal(r, 1));
    settle(&mut g);
    assert!(commander(&g));
    let mut g = game2();
    let b2 = graveyard(&mut g, 0, "Grizzly Bears");
    let r = hand(&mut g, 0, "Road of Return");
    act(&mut g, Action::CastModal(r, 2));
    settle(&mut g);
    assert!(commander(&g) && g.obj(b2).zone == Zone::Hand);
    let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    assert_eq!(tapped, 4, "{{G}}{{G}} and entwine {{2}}");
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
}

#[test]
fn scuttling_doom_engine_slips_past_small_creatures_and_deals_six_as_it_dies() {
    let mut g = game2();
    let e = put(&mut g, 0, "Scuttling Doom Engine");
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Serra Angel");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(e));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Block {
        blocker: small,
        attacker: e
    }));
    assert!(l.contains(&Action::Block {
        blocker: big,
        attacker: e
    }));
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 34]);
    let k = hand(&mut g, 0, "Murder");
    cast_with(&mut g, k, pick(vec![Target::Object(e), Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 28]);
}

#[test]
fn charred_graverobber_returns_an_outlaw_and_escapes_with_a_counter() {
    let mut g = game2();
    let pirate = graveyard(&mut g, 0, "Corsair Captain");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Corsair Captain");
    let c = hand(&mut g, 0, "Charred Graverobber");
    act(&mut g, Action::Cast(c));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(
        object_targets(&g),
        vec![pirate],
        "outlaw cards in your graveyard only"
    );
    settle(&mut g);
    assert_eq!(g.obj(pirate).zone, Zone::Hand);
    assert_eq!(g.obj(c).counters, 0, "cast from hand");
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Charred Graverobber");
    for _ in 0..3 {
        graveyard(&mut g, 0, "Plains");
    }
    assert!(
        !g.legal_actions().contains(&Action::CastAlternative(c)),
        "only three others"
    );
    graveyard(&mut g, 0, "Plains");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(g.obj(c).counters, 1);
    assert_eq!(g.players[0].graveyard.len(), 0, "four other cards exiled");
}

#[test]
fn ur_golems_eye_taps_for_two_colorless() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Ur-Golem's Eye");
    let two = hand(&mut g, 0, "Mind Stone");
    let three = hand(&mut g, 0, "Manalith");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(two)), "{{2}} from one artifact");
    assert!(!l.contains(&Action::Cast(three)));
    assert!(!l.contains(&Action::Cast(bears)), "no green");
}

#[test]
fn biogenic_upgrade_distributes_three_counters_then_doubles_them() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = put(&mut g, 0, "Grizzly Bears");
    g.objects[a.0 as usize].counters = 1;
    g.objects[c.0 as usize].counters = 1;
    let u = hand(&mut g, 0, "Biogenic Upgrade");
    act(&mut g, Action::Cast(u));
    assert!(!g.legal_actions().contains(&Action::No), "at least one target");
    act(&mut g, Action::Target(Target::Object(a)));
    assert!(
        !object_targets(&g).contains(&a),
        "one creature can't be chosen twice"
    );
    act(&mut g, Action::Target(Target::Object(b)));
    act(&mut g, Action::No);
    assert!(matches!(g.pending, Pending::Divide(_)));
    act(&mut g, Action::Amount(2));
    settle(&mut g);
    assert_eq!(g.obj(a).counters, 6, "(1 + 2) doubled");
    assert_eq!(g.obj(b).counters, 2, "1 doubled");
    assert_eq!(g.obj(c).counters, 1, "not a target");
}

#[test]
fn frogtosser_banneret_discounts_goblins_and_rogues() {
    let mut g = game_with(2, 0);
    let f = put(&mut g, 0, "Frogtosser Banneret");
    assert!(g.keywords(f).has(Keywords::HASTE));
    for _ in 0..3 {
        put(&mut g, 0, "Mountain");
    }
    let goblin = hand(&mut g, 0, "Goblin Trashmaster"); // {2}{R}{R}
    let other = hand(&mut g, 0, "Pia and Kiran Nalaar"); // {2}{R}{R}, no Goblin
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(goblin)), "{{1}} less");
    assert!(!l.contains(&Action::Cast(other)));
    act(&mut g, Action::Cast(goblin));
    settle(&mut g);
    assert_eq!(g.obj(goblin).zone, Zone::Battlefield);
}

#[test]
fn glacial_floodplain_is_a_snow_dual_that_enters_tapped() {
    let mut g = game_with(2, 0);
    let l = hand(&mut g, 0, "Glacial Floodplain");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    assert!(g.types_of(l).snow);
    assert!(g.has_subtype(l, "Plains") && g.has_subtype(l, "Island"));
    turn_of(&mut g, 5, 0);
    g.manual_mana[0] = true;
    let l2 = g.legal_actions();
    assert!(l2.contains(&Action::TapForMana(l, 0)) && l2.contains(&Action::TapForMana(l, 1)));
    assert!(!l2.contains(&Action::TapForMana(l, 2)));
}

#[test]
fn pip_boy_3000_offers_three_things_when_the_equipped_creature_attacks() {
    let setup = || {
        let mut g = game2();
        let b = put(&mut g, 0, "Grizzly Bears");
        let other = put(&mut g, 0, "Grizzly Bears");
        let p = put(&mut g, 0, "Pip-Boy 3000");
        act(&mut g, Action::Activate(p, 0));
        run(&mut g, pick(vec![Target::Object(b)]));
        assert_eq!(g.obj(p).attached_to.map(|a| a.0), Some(b));
        (g, b, other)
    };
    let mode = |m: u8| {
        move |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(m)) {
                Action::Mode(m)
            } else {
                l[0]
            }
        }
    };
    let (mut g, b, other) = setup();
    attack_with(&mut g, &[b, other], mode(1));
    assert_eq!((g.obj(b).counters, g.obj(other).counters), (1, 0));
    let (mut g, b, _) = setup();
    let (h, y) = (hand_len(&g, 0), g.players[0].graveyard.len());
    attack_with(&mut g, &[b], mode(0));
    assert_eq!(hand_len(&g, 0), h, "a card drawn, a card discarded");
    assert_eq!(g.players[0].graveyard.len(), y + 1);
    let (mut g, b, _) = setup();
    let tapped = |g: &Game| {
        g.permanents(0)
            .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
            .count()
    };
    assert_eq!(tapped(&g), 2, "equip {{2}}");
    let lands: Vec<Target> = g
        .permanents(0)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .map(Target::Object)
        .collect();
    attack_with(&mut g, &[b], |g| {
        let l = g.legal_actions();
        let t = lands.iter().map(|&t| Action::Target(t)).find(|a| l.contains(a));
        t.unwrap_or(if l.contains(&Action::Mode(2)) {
            Action::Mode(2)
        } else {
            l[0]
        })
    });
    assert_eq!(tapped(&g), 0, "both untapped");
    // Another creature attacking doesn't trigger it.
    let (mut g, _, other) = setup();
    attack_with(&mut g, &[other], first);
    assert_eq!(g.obj(other).counters, 0);
    assert_eq!(tapped(&g), 2);
}
