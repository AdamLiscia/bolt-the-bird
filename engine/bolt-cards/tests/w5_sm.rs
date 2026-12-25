//! Cards push 5, lane SM (Standard meta decks): the cards it scripted (src/scripts/w5_sm.rs). Helpers from
//! handoff/push4/test_helpers.rs.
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
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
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

/// Kills `victim` with player 0's Murder, then resolves the whole stack.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(victim)));
    run(g, f);
}

/// Declares `attackers` at player `q` (or at the only defender), then resolves the triggers.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// Through combat damage to the second main phase, no blocks, triggers answered with the first choice.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

/// Whether `a` is legal now.
fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// A legal way to cast `card` (in a graveyard) now, if any.
fn from_graveyard(g: &Game, card: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|&a| matches!(a, Action::Cast(c) | Action::CastFromGraveyard(c) | Action::CastFromGraveyardAs(c, _) if c == card))
}

// ---- The cards ----

#[test]
fn hired_claw_pings_the_chosen_opponent_and_grows_once_after_life_loss() {
    let mut g = multi(4);
    let claw = put(&mut g, 0, "Hired Claw");
    // Nobody has lost life yet: the ability can't be activated.
    assert!(!legal(&g, Action::Activate(claw, 0)));
    // Attack seat 1; the trigger targets the non-adjacent seat 2.
    attack_with(&mut g, &[claw], 1, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    finish_combat(&mut g);
    assert_eq!(life(&g), vec![40, 39, 39, 40]);
    assert!(legal(&g, Action::Activate(claw, 0)));
    act(&mut g, Action::Activate(claw, 0));
    settle(&mut g);
    assert_eq!(g.objects[claw.0 as usize].counters, 1);
    // Only once each turn.
    assert!(!legal(&g, Action::Activate(claw, 0)));
}

#[test]
fn hired_claw_needs_a_lizard_attacking() {
    let mut g = multi(4);
    put(&mut g, 0, "Hired Claw");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[bears], 2, first);
    assert!(g.items.is_empty() && g.triggered.is_empty());
    assert_eq!(life(&g), vec![40; 4]);
}

#[test]
fn get_lost_gives_the_maps_to_the_destroyed_permanents_controller() {
    let mut g = multi(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let spell = hand(&mut g, 0, "Get Lost");
    cast_with(&mut g, spell, pick(vec![obj(angel)]));
    assert_eq!(g.objects[angel.0 as usize].zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 2, "Map").len(), 2);
    assert!(tokens(&g, 0, "Map").is_empty());
}

#[test]
fn get_lost_gives_the_maps_to_the_controller_not_the_owner() {
    let mut g = multi(4);
    // Owned by seat 3, controlled by seat 2.
    let angel = put(&mut g, 3, "Serra Angel");
    g.objects[angel.0 as usize].controller = 2;
    let spell = hand(&mut g, 0, "Get Lost");
    cast_with(&mut g, spell, pick(vec![obj(angel)]));
    assert_eq!(g.objects[angel.0 as usize].zone, Zone::Graveyard);
    assert!(g.players[3].graveyard.contains(&angel), "its owner's graveyard");
    assert_eq!(tokens(&g, 2, "Map").len(), 2, "the controller's Maps");
    assert!(tokens(&g, 3, "Map").is_empty());
    assert!(tokens(&g, 0, "Map").is_empty());
}

#[test]
fn nurturing_pixie_returns_a_permanent_and_grows() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let pixie = hand(&mut g, 0, "Nurturing Pixie");
    cast_with(&mut g, pixie, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&Action::Target(obj(bears))) {
            Action::Target(obj(bears))
        } else {
            l[0]
        }
    });
    assert_eq!(g.objects[bears.0 as usize].zone, Zone::Hand);
    assert_eq!(g.objects[pixie.0 as usize].counters, 1);
}

#[test]
fn nurturing_pixie_without_a_return_gets_no_counter() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    let pixie = hand(&mut g, 0, "Nurturing Pixie");
    cast_with(&mut g, pixie, no_or_first);
    assert_eq!(g.objects[pixie.0 as usize].counters, 0);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
}

#[test]
fn nurturing_pixie_cant_return_a_faerie_or_a_land() {
    let mut g = game2();
    let seer = put(&mut g, 0, "Faerie Seer");
    let pixie = hand(&mut g, 0, "Nurturing Pixie");
    act(&mut g, Action::Cast(pixie));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        offered.extend(object_targets(g));
        no_or_first(g)
    });
    assert!(!offered.contains(&seer));
    assert!(offered.iter().all(|&x| !g.def_of(x).types.land));
}

#[test]
fn shore_up_pumps_grants_hexproof_and_untaps() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let spell = hand(&mut g, 0, "Shore Up");
    cast_with(&mut g, spell, pick(vec![obj(bears)]));
    assert!(!g.objects[bears.0 as usize].tapped);
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    assert!(g.keywords(bears).has(Keywords::HEXPROOF));
}

#[test]
fn sleight_of_hand_takes_one_and_bottoms_the_other() {
    let mut g = game2();
    let (h, l) = (g.players[0].hand.len(), g.players[0].library.len());
    let spell = hand(&mut g, 0, "Sleight of Hand");
    cast_with(&mut g, spell, first);
    assert_eq!(g.players[0].hand.len(), h + 1);
    assert_eq!(g.players[0].library.len(), l - 1);
}

#[test]
fn harvester_of_misery_shrinks_every_other_creature_and_cycles_from_hand() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let h = hand(&mut g, 0, "Harvester of Misery");
    cast_with(&mut g, h, first);
    assert_eq!(g.objects[mine.0 as usize].zone, Zone::Graveyard);
    assert_eq!(g.objects[theirs.0 as usize].zone, Zone::Graveyard);
    assert_eq!((g.power(h), g.toughness(h)), (5, 4));
    assert_eq!((g.power(angel), g.toughness(angel)), (2, 2));
    // The second copy from hand: -2/-2 more on the Angel kills it.
    let h2 = hand(&mut g, 0, "Harvester of Misery");
    assert!(legal(&g, Action::Activate(h2, 0)));
    act(&mut g, Action::Activate(h2, 0));
    run(&mut g, pick(vec![obj(angel)]));
    assert_eq!(g.objects[h2.0 as usize].zone, Zone::Graveyard);
    assert_eq!(g.objects[angel.0 as usize].zone, Zone::Graveyard);
}

#[test]
fn turn_inside_out_pumps_and_manifests_dread_when_it_dies() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let spell = hand(&mut g, 0, "Turn Inside Out");
    cast_with(&mut g, spell, pick(vec![obj(bears)]));
    assert_eq!(g.power(bears), 5);
    let (lib, yard) = (g.players[0].library.len(), g.players[0].graveyard.len());
    murder(&mut g, bears, first);
    let down: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.objects[x.0 as usize].face_down)
        .collect();
    assert_eq!(down.len(), 1);
    assert_eq!((g.power(down[0]), g.toughness(down[0])), (2, 2));
    assert_eq!(g.players[0].library.len(), lib - 2);
    // The Bears, Murder and the card not manifested.
    assert_eq!(g.players[0].graveyard.len(), yard + 3);
}

#[test]
fn turn_inside_out_does_nothing_more_if_the_creature_lives() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let spell = hand(&mut g, 0, "Turn Inside Out");
    cast_with(&mut g, spell, pick(vec![obj(bears)]));
    turn_of(&mut g, 5, 0);
    assert_eq!(g.power(bears), 2);
    murder(&mut g, bears, first);
    assert!(g.permanents(0).all(|x| !g.objects[x.0 as usize].face_down));
}

#[test]
fn case_of_the_uneaten_feast_gains_life_solves_and_lets_creatures_be_cast_from_the_graveyard() {
    let mut g = game2();
    let case = put(&mut g, 0, "Case of the Uneaten Feast");
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    assert!(!legal(&g, Action::Activate(case, 0)), "unsolved");
    for _ in 0..5 {
        let elf = hand(&mut g, 0, "Elvish Mystic");
        cast_with(&mut g, elf, first);
    }
    assert_eq!(g.players[0].life, 45);
    // An opponent's creature doesn't count.
    put(&mut g, 1, "Grizzly Bears");
    settle(&mut g);
    assert_eq!(g.players[0].life, 45);
    turn_of(&mut g, 5, 0);
    assert!(from_graveyard(&g, dead).is_none());
    assert!(legal(&g, Action::Activate(case, 0)), "solved at the end step");
    act(&mut g, Action::Activate(case, 0));
    settle(&mut g);
    assert_eq!(g.objects[case.0 as usize].zone, Zone::Graveyard);
    let cast = from_graveyard(&g, dead).expect("castable from the graveyard");
    act(&mut g, cast);
    settle(&mut g);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
}

#[test]
fn case_of_the_uneaten_feast_skips_creatures_that_die_after_it_resolves() {
    let mut g = game2();
    let case = put(&mut g, 0, "Case of the Uneaten Feast");
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    for _ in 0..5 {
        let elf = hand(&mut g, 0, "Elvish Mystic");
        cast_with(&mut g, elf, first);
    }
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(case, 0));
    settle(&mut g);
    assert!(
        from_graveyard(&g, dead).is_some(),
        "in the graveyard as it resolved"
    );
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![obj(lions)]));
    assert_eq!(g.objects[lions.0 as usize].zone, Zone::Graveyard);
    assert!(
        from_graveyard(&g, lions).is_none(),
        "died after the solved ability resolved (CR 611.2c)"
    );
}

#[test]
fn case_of_the_uneaten_feast_stays_unsolved_below_five_life() {
    let mut g = game2();
    let case = put(&mut g, 0, "Case of the Uneaten Feast");
    for _ in 0..4 {
        let elf = hand(&mut g, 0, "Elvish Mystic");
        cast_with(&mut g, elf, first);
    }
    turn_of(&mut g, 5, 0);
    assert!(!legal(&g, Action::Activate(case, 0)));
}

#[test]
fn ardyn_copies_a_creature_card_from_any_graveyard_as_a_hasty_demon() {
    let mut g = multi(4);
    let ardyn = put(&mut g, 0, "Ardyn, the Usurper");
    let bears = graveyard(&mut g, 2, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.step, Step::BeginCombat);
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!(g.objects[bears.0 as usize].zone, Zone::Exile);
    let t = tokens(&g, 0, "Grizzly Bears");
    assert_eq!(t.len(), 1);
    let t = t[0];
    assert_eq!((g.power(t), g.toughness(t)), (5, 5));
    assert_eq!(g.colors_of(t), [false, false, true, false, false]);
    assert!(g.has_subtype(t, "Demon") && !g.has_subtype(t, "Bear"));
    let k = g.keywords(t);
    assert!(k.has(Keywords::HASTE) && k.has(Keywords::MENACE) && k.has(Keywords::LIFELINK));
    // Ardyn isn't a Demon.
    assert!(!g.keywords(ardyn).has(Keywords::LIFELINK));
}

#[test]
fn ardyn_with_no_target_makes_nothing() {
    let mut g = game2();
    put(&mut g, 0, "Ardyn, the Usurper");
    advance(&mut g, |g| g.step == Step::Main2);
    assert!(g.permanents(0).all(|x| !g.is_token(x)));
}

#[test]
fn enduring_curiosity_draws_on_combat_damage_and_returns_as_an_enchantment() {
    let mut g = multi(4);
    let cur = put(&mut g, 0, "Enduring Curiosity");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let h = g.players[0].hand.len();
    attack_with(&mut g, &[bears], 2, first);
    finish_combat(&mut g);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(g.players[0].hand.len(), h + 1);
    murder(&mut g, cur, first);
    let back = named(&g, 0, "Enduring Curiosity");
    assert_eq!(back.len(), 1);
    assert!(!g.types_of(back[0]).creature && g.types_of(back[0]).enchantment);
}

#[test]
fn every_lane_w5_sm_card_is_supported() {
    // Parked, one line per card:
    // Esper Origins // Summon: Esper Maduin: [needs:branch][needs:zone-cast] no "if this spell was cast from a graveyard" condition, and no putting a resolving spell onto the battlefield transformed (the Saga back).
    // Assemble the Players: [needs:zone-cast] no "once each turn, cast a creature spell with power 2 or less from the top of your library".
    // Pawpatch Recruit: [needs:other] the "becomes the target" trigger (W4cP910 YoursTargetedByOpponent) keeps the spell, not the targeted creature, so "other than that creature" can't be enforced.
    // Rockface Village: [needs:other] no red "spend only on a creature spell" restricted mana (only Mudflat Village's black G13 variant).
    // Scalding Viper // Steam Clean: [needs:other] no "whenever an opponent casts a spell with mana value 3 or less" trigger.
    // Duress: [needs:choice] ChooseDiscard picks any nonland card; no noncreature, nonland pick.
    // Torch the Tower: [needs:branch] no "if this spell was bargained" condition for the 3 damage and scry (bargain exists only for Beseech the Mirror's found card).
    // Magda, the Hoardmaster: [needs:choice][needs:token=4/4 red Scorpion Dragon creature with flying and haste] "Sacrifice three Treasures" has the engine pick two of them (tapped vs untapped matters); token not grown.
    // Ghost Vacuum: [needs:other] put each creature card exiled with it onto the battlefield as a 1/1 Spirit in addition to its types with a flying counter.
    // No More Lies: [needs:other] CounterUnlessPays has no "exile it instead of its owner's graveyard".
    // Steamcore Scholar: [needs:choice] "discard two cards unless you discard an instant or sorcery card or a creature card with flying" (only DiscardTwoUnlessCreature exists).
    // Outrageous Robbery: [needs:zone-cast] the opponent exiles X face down; play them as long as they remain exiled, mana of any type.
    // Gastal Thrillroller: [needs:zone-cast][needs:other] "{2}{R}, Discard a card: return this card from your graveyard with a finality counter" and the Vehicle's enters "becomes an artifact creature until end of turn".
    // Cut Propulsion: [needs:other] no single-target "deals damage to itself equal to its power, twice that if it has flying" (only the mass DamageItselfByPower).
    // Vengeful Tracker: [needs:other] no "whenever an opponent sacrifices an artifact" trigger (only creatures, nontoken, noncreature tokens).
    // Chainsaw: [needs:counters][needs:other] no "whenever one or more creatures die" batch trigger, and no equip bonus per rev counter.
    // Keen-Eyed Curator: [needs:count] card types among cards exiled with this creature.
    // Full Bore: [needs:branch] no "if that creature was cast for its warp cost" condition.
    // Dreadmaw's Ire: [needs:other] grant "whenever this creature deals combat damage to a player, destroy target artifact that player controls" until end of turn.
    // Callous Sell-Sword // Burn Together: [needs:other] Burn Together's "any other target" can be the same creature as the first slot (nothing enforces "other").
    // Questing Druid // Seek the Beast: [needs:other] no one-trigger "whenever you cast a spell that's white, blue, black, or red" (four YouCastColor triggers double up on a multicolored spell).
    // Leyline of Resonance: [needs:copy] no cast trigger for "an instant or sorcery spell that targets only a single creature you control".
    // Ill-Timed Explosion: [needs:count][needs:branch] "you may discard two. When you do, X damage to each creature, X the greatest mana value discarded".
    // The Irencrag: [needs:other] becoming the legendary Equipment Everflame, Heroes' Legacy (gains equip {3} and +3/+3, loses other abilities).
    // Elusive Otter // Grove's Bounty: [needs:other] no "distribute X +1/+1 counters among any number of target creatures" (divide is a fixed number).
    // Amalia Benavides Aguirre: [needs:branch] no "if its power is exactly 20" condition for destroying all other creatures.
    // Essence Channeler: [needs:branch] no "as long as you've lost life this turn" static condition.
    // Zoraline, Cosmos Caller: [needs:other] no targeted return from your graveyard with a finality counter after "you may pay {W}{B} and 2 life. When you do".
    // Overlord of the Balemurk: [needs:other] no "return a non-Avatar creature card or a planeswalker card" pick (Pick::CreatureOrPlaneswalker takes Avatars too).
    // Town Greeter: [needs:branch] no "if you put a Town card into your hand this way, you gain 2 life".
    // Oblivious Bookworm: [needs:branch] no "unless a permanent entered face down under your control or you turned one face up this turn".
    // Bringer of the Last Gift: [needs:other] each player sacrifices all other creatures, then returns creature cards not put into the graveyard this way.
    // Get Out: [needs:other] no "creature or enchantment spell" target filter.
    // Eddymurk Crab: [needs:other] no "this creature enters tapped if it's not your turn".
    // Hearth Elemental // Stoke Genius: [needs:cost] no reduction counting cards that have an Adventure.
    // Sphinx of the Final Word: [needs:other] no "instant and sorcery spells you control can't be countered".
    // Deadly Cover-Up: [needs:cost][needs:other] no collect evidence, and no search of graveyard, hand and library for same-name cards.
    // Abhorrent Oculus: [needs:cost] no "exile six cards from your graveyard" additional cost.
    // Quag Feast: [needs:count] no "destroy it if its mana value is at most the number of cards in your graveyard" (only the toughness check).
    // Floodpits Drowner: [needs:other] no "shuffle this and target creature into their owners' libraries".
    // Kaito, Bane of Nightmares: [needs:other] a planeswalker that's a 3/4 Ninja creature with hexproof during your turn; draw per opponent who lost life.
    // Heartless Act: [needs:counters] no "creature with no counters on it" target filter.
    // Doomsday Excruciator: [needs:other] "each player exiles all but the bottom six cards of their library face down".
    // The End: [needs:other][needs:cost] no search of graveyard, hand and library for same-name cards, and no "{2} less if your life total is 5 or less".
    // Nowhere to Run: [needs:other] no "creatures your opponents control can be targeted as though they didn't have hexproof; their ward doesn't trigger".
    // Cruelclaw's Heist: [needs:zone-cast][needs:branch] cast the exiled card for as long as it remains exiled, any mana, only if the gift was promised.
    for name in bolt_cards::scripts::W5_SM_SCRIPTED {
        supported(name);
    }
}
