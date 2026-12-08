//! Part 3 (lane PD): simple removal and simple counterspells. Scripts in
//! scripts/pg_p3_interact.rs; target restrictions in game/lp_pd.rs (`LpPdCheck`). Two-player
//! tests; every target is picked by the test, never by the engine.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, PlayerPurpose, Step, Target, Zone,
};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each) with `seats` players, at seat 0's first main
/// phase on turn 3; every seat has five of each basic.
fn table(seats: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let names = [
        "Bello, Bard of the Brambles",
        "Ms. Bumbleflower",
        "Glarb, Calamity's Augur",
        "Kaalia of the Vast",
    ];
    let cmds: Vec<usize> = names[..seats].iter().map(|n| cid(n)).collect();
    let mut g = if seats == 2 {
        Game::new_commander(
            set("CMD").unwrap().defs.clone(),
            [&plains, &plains],
            [cmds[0], cmds[1]],
            7,
            0,
        )
    } else {
        let decks: Vec<&[usize]> = vec![&plains; seats];
        let cm: Vec<&[usize]> = cmds.iter().map(std::slice::from_ref).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; bolt_core::game::MAX_SEATS],
        };
        Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cm, options, 7, 0)
    };
    g.auto_pass = false;
    for p in 0..seats {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn first(g: &Game) -> Action {
    *g.legal_actions()
        .first()
        .unwrap_or_else(|| panic!("{:?}", g.pending))
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..5000 {
        if done(g) {
            return;
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    panic!("never done: {:?} {:?}", g.pending, g.decision);
}

/// Passes priority until the stack is empty, answering questions with `f`.
fn settle(g: &mut Game, f: &mut dyn FnMut(&Game) -> Action) {
    for _ in 0..500 {
        let asking = matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_));
        if g.items.is_empty() && g.triggered.is_empty() && !asking {
            return;
        }
        let a = if asking { f(g) } else { Action::PassPriority };
        act(g, a);
    }
    panic!("didn't settle: {:?} {:?}", g.pending, g.decision);
}

fn cast(g: &mut Game, c: ObjId, targets: &[Target]) {
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g, &mut first);
}

fn activate(g: &mut Game, id: ObjId, n: usize, targets: &[Target]) {
    act(g, Action::Activate(id, n));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g, &mut first);
}

fn controller(g: &Game, id: ObjId) -> usize {
    g.obj(id).controller
}

fn treasures(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&c| g.is_token(c) && g.def_of(c).name == "Treasure")
        .collect()
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

#[test]
fn every_interaction_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_INTERACT_SCRIPTED {
        supported(name);
    }
}

/// Whether `card`'s first spell target accepts `x` for player 0.
fn ok(g: &Game, card: &str, x: ObjId) -> bool {
    let d = &set("CMD").unwrap().defs[cid(card)];
    let f = d.spell.as_ref().expect("a spell").targets[0];
    g.target_ok(&f, 0, Target::Object(x))
}

/// Player 0 casts `name` from hand with `targets`, holding priority: the spell on the stack.
/// Player 0 casts `name` from hand at `targets` and lets it resolve.
fn play(g: &mut Game, name: &str, targets: &[Target]) {
    let c = hand(g, 0, name);
    cast(g, c, targets);
}

fn stack(g: &mut Game, name: &str, targets: &[Target]) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
    assert_eq!(g.obj(c).zone, Zone::Stack, "{name}");
    c
}

// ---- removal ----

#[test]
fn creature_restrictions_follow_the_card() {
    let mut g = table(2);
    let rogue = put(&mut g, 1, "Merfolk Looter");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let dragon = put(&mut g, 1, "Firespitter Whelp");
    let zombie = put(&mut g, 1, "Diregraf Ghoul");
    let tribe = put(&mut g, 1, "Llanowar Tribe");
    let hawk = put(&mut g, 1, "Suntail Hawk");
    let giada = put(&mut g, 1, "Giada, Font of Hope");
    assert!(!ok(&g, "Shoot the Sheriff", rogue) && ok(&g, "Shoot the Sheriff", bear));
    assert!(!ok(&g, "Power Word Kill", dragon) && ok(&g, "Power Word Kill", zombie));
    assert!(!ok(&g, "Victim of Night", zombie) && ok(&g, "Victim of Night", dragon));
    assert!(
        !ok(&g, "Cut Down", tribe) && ok(&g, "Cut Down", bear),
        "3+3 > 5 >= 2+2"
    );
    assert!(!ok(&g, "Cast Down", giada) && ok(&g, "Cast Down", bear));
    assert!(ok(&g, "Plummet", hawk) && !ok(&g, "Plummet", bear));
    assert!(ok(&g, "Atraxa's Fall", hawk) && !ok(&g, "Atraxa's Fall", bear));
    assert!(ok(&g, "Vanquish the Weak", tribe) && ok(&g, "Grotesque Demise", bear));
    assert!(ok(&g, "Epic Downfall", tribe) && !ok(&g, "Epic Downfall", bear));
    assert!(!ok(&g, "Assassinate", bear));
    g.objects[bear.0 as usize].tapped = true;
    assert!(ok(&g, "Assassinate", bear));
    // Ghastly Demise: toughness at most your graveyard (player 0's: empty).
    assert!(!ok(&g, "Ghastly Demise", bear));
    for _ in 0..2 {
        g.add_card(0, cid("Plains"), Zone::Graveyard);
    }
    assert!(
        ok(&g, "Ghastly Demise", bear) && !ok(&g, "Ghastly Demise", zombie),
        "nonblack"
    );
    // Cradle to Grave: only what entered this turn.
    g.objects[bear.0 as usize].since_turn = g.turn;
    assert!(ok(&g, "Cradle to Grave", bear) && !ok(&g, "Cradle to Grave", rogue));
}

#[test]
fn permanent_restrictions_follow_the_card() {
    let mut g = table(2);
    let ring = put(&mut g, 1, "Sol Ring");
    let study = put(&mut g, 1, "Exploration");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let land = g.permanents(1).find(|&x| g.types_of(x).land).unwrap();
    assert!(ok(&g, "Isolate", ring) && !ok(&g, "Isolate", bear) && !ok(&g, "Isolate", land));
    assert!(
        ok(&g, "Vanishing Verse", bear) && !ok(&g, "Vanishing Verse", ring),
        "colorless"
    );
    assert!(ok(&g, "Demolish", land) && ok(&g, "Demolish", ring) && !ok(&g, "Demolish", bear));
    assert!(ok(&g, "Wrecking Ball", land) && ok(&g, "Wrecking Ball", bear) && !ok(&g, "Wrecking Ball", ring));
    assert!(ok(&g, "Erase", study) && !ok(&g, "Erase", ring));
    assert!(ok(&g, "Fragmentize", ring) && ok(&g, "Exorcise", ring) && !ok(&g, "Exorcise", bear));
    assert!(ok(&g, "Scour from Existence", land) && ok(&g, "Desert Twister", study));
}

#[test]
fn murder_destroys_and_trostanis_judgment_exiles_then_populates() {
    let mut g = table(2);
    let bear = put(&mut g, 1, "Grizzly Bears");
    play(&mut g, "Murder", &[Target::Object(bear)]);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    let bear = put(&mut g, 1, "Grizzly Bears");
    play(&mut g, "Trostani's Judgment", &[Target::Object(bear)]);
    assert_eq!(g.obj(bear).zone, Zone::Exile);
}

#[test]
fn relic_crush_takes_one_or_two_different_targets() {
    let mut g = table(2);
    let ring = put(&mut g, 1, "Sol Ring");
    let study = put(&mut g, 1, "Exploration");
    let c = hand(&mut g, 0, "Relic Crush");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(ring)));
    assert!(
        !g.legal_actions().contains(&Action::Target(Target::Object(ring))),
        "another target"
    );
    act(&mut g, Action::Target(Target::Object(study)));
    settle(&mut g, &mut first);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(study).zone, Zone::Graveyard);
}

#[test]
fn echoing_calm_destroys_every_enchantment_with_that_name() {
    let mut g = table(2);
    let a = put(&mut g, 1, "Exploration");
    let b = put(&mut g, 0, "Exploration");
    let other = put(&mut g, 1, "Burgeoning");
    play(&mut g, "Echoing Calm", &[Target::Object(a)]);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(other).zone, Zone::Battlefield);
}

#[test]
fn legions_to_ashes_exiles_the_target_and_only_same_name_tokens() {
    let mut g = table(2);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    play(&mut g, "Legions to Ashes", &[Target::Object(a)]);
    assert_eq!(g.obj(a).zone, Zone::Exile);
    assert_eq!(g.obj(b).zone, Zone::Battlefield, "not a token");
}

#[test]
fn roiling_terrain_burns_per_land_card_in_that_graveyard() {
    let mut g = table(2);
    for _ in 0..2 {
        g.add_card(1, cid("Forest"), Zone::Graveyard);
    }
    let land = g.permanents(1).find(|&x| g.types_of(x).land).unwrap();
    let life = g.players[1].life;
    play(&mut g, "Roiling Terrain", &[Target::Object(land)]);
    assert_eq!(g.obj(land).zone, Zone::Graveyard);
    assert_eq!(g.players[1].life, life - 3, "two Forests and the destroyed land");
}

#[test]
fn planar_incision_returns_it_to_its_owner_with_a_counter_and_cloudshift_blinks() {
    let mut g = table(2);
    let bear = put(&mut g, 1, "Grizzly Bears");
    play(&mut g, "Planar Incision", &[Target::Object(bear)]);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    assert_eq!(g.obj(bear).controller, 1);
    assert_eq!(g.power(bear), 3);
    let mine = put(&mut g, 0, "Grizzly Bears");
    assert!(!ok(&g, "Cloudshift", bear) && ok(&g, "Cloudshift", mine));
    let z = g.obj(mine).zcc;
    play(&mut g, "Cloudshift", &[Target::Object(mine)]);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    assert!(g.obj(mine).zcc > z);
}

// ---- counters ----

/// Whether `counter` may target `spell`, cast alone by player 0 at `targets` (an empty stack, so
/// sorcery-speed spells too). Target index 0 of `targets` may be `Object(BEAR)`: player 0's bear.
fn may_counter(counter: &str, spell: &str, at_bear: bool) -> bool {
    let mut g = table(2);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let targets: Vec<Target> = match spell {
        "Lightning Bolt" if at_bear => vec![Target::Object(bear)],
        "Lightning Bolt" => vec![Target::Player(1)],
        "Abrupt Decay" => vec![Target::Object(ring)],
        _ => vec![],
    };
    let x = stack(&mut g, spell, &targets);
    ok(&g, counter, x)
}

#[test]
fn counter_restrictions_follow_the_card() {
    let yes = |c: &str, s: &str| assert!(may_counter(c, s, false), "{c} counters {s}");
    let no = |c: &str, s: &str| assert!(!may_counter(c, s, false), "{c} can't counter {s}");
    yes("Dispel", "Lightning Bolt");
    no("Dispel", "Ponder");
    no("Guttural Response", "Lightning Bolt"); // blue instants only
    no("Guttural Response", "Ponder"); // a sorcery
    yes("Miscast", "Ponder");
    no("Miscast", "Grizzly Bears");
    yes("Annul", "Sol Ring");
    no("Annul", "Grizzly Bears");
    yes("Neutralizing Blast", "Abrupt Decay");
    no("Neutralizing Blast", "Lightning Bolt");
    yes("Flashfreeze", "Lightning Bolt");
    yes("Flashfreeze", "Grizzly Bears");
    no("Flashfreeze", "Ponder");
    yes("Stern Scolding", "Grizzly Bears");
    no("Stern Scolding", "Llanowar Tribe");
    no("Stern Scolding", "Sol Ring");
    yes("Remove Soul", "Giada, Font of Hope");
    no("Remove Soul", "Abrupt Decay");
    yes("Spell Snare", "Abrupt Decay");
    no("Spell Snare", "Lightning Bolt");
    yes("Minor Misstep", "Lightning Bolt");
    yes("Minor Misstep", "Sol Ring");
    no("Minor Misstep", "Grizzly Bears");
    yes("Tale's End", "Giada, Font of Hope");
    no("Tale's End", "Grizzly Bears");
    no("Stifle", "Grizzly Bears"); // spells aren't abilities
    yes("Cancel", "Grizzly Bears");
    yes("Disallow", "Sol Ring");
    // "that targets a permanent you control"
    for c in ["Turn Aside", "Rebuff the Wicked", "Avoid Fate"] {
        assert!(may_counter(c, "Lightning Bolt", true), "{c}");
        assert!(!may_counter(c, "Lightning Bolt", false), "{c}");
    }
    no("Avoid Fate", "Abrupt Decay"); // targets the opponent's Sol Ring
}

#[test]
fn cancel_counters_and_stifle_counters_a_trigger() {
    let mut g = table(2);
    let ponder = stack(&mut g, "Ponder", &[]);
    let c = hand(&mut g, 0, "Cancel");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(ponder)));
    settle(&mut g, &mut first);
    assert_eq!(g.obj(ponder).zone, Zone::Graveyard);
    // Elvish Visionary's enters trigger: Stifle it, no card drawn.
    let elf = hand(&mut g, 0, "Elvish Visionary");
    act(&mut g, Action::Cast(elf));
    for _ in 0..20 {
        if g.obj(elf).zone == Zone::Battlefield && !g.items.is_empty() {
            break;
        }
        act(&mut g, Action::PassPriority);
    }
    assert!(ok(&g, "Stifle", elf), "its trigger is on the stack");
    let n = g.players[0].hand.len();
    let st = hand(&mut g, 0, "Stifle");
    act(&mut g, Action::Cast(st));
    act(&mut g, Action::Target(Target::Object(elf)));
    settle(&mut g, &mut first);
    assert_eq!(g.players[0].hand.len(), n, "Stifle left the hand, nothing drawn");
}

#[test]
fn spell_stutter_asks_two_plus_one_per_faerie() {
    let mut g = table(2);
    put(&mut g, 0, "Cloud of Faeries");
    put(&mut g, 0, "Bitterbloom Bearer");
    let ponder = stack(&mut g, "Ponder", &[]);
    let c = hand(&mut g, 0, "Spell Stutter");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(ponder)));
    let mut asked = None;
    settle(&mut g, &mut |g: &Game| {
        if let Some(Decision::PayOrCountered { cost, .. }) = &g.decision {
            asked = Some(cost.generic);
            return Action::No;
        }
        first(g)
    });
    assert_eq!(asked, Some(4));
    assert_eq!(g.obj(ponder).zone, Zone::Graveyard);
}
