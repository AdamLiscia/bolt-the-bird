//! Cards push 4, lane want2: Ajani Resolute, Ajani Unrelenting, Liliana the Faultless, Tomik, Orzhov
//! Lawmage and Gideon, Ally of Zendikar (bolt-core game/w4c_want2.rs), at two and four seats.
//! Helpers copied from tests/w3_s18.rs.
#![allow(clippy::nonminimal_bool)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, Keywords, ObjId, Pending, PlayerId, Step, Target, Zone};
use common::act;

const RESOLUTE: &str = "Ajani Resolute";
const UNRELENTING: &str = "Ajani Unrelenting";
const LILIANA: &str = "Liliana the Faultless";
const TOMIK: &str = "Tomik, Orzhov Lawmage";
const GIDEON: &str = "Gideon, Ally of Zendikar";

const SEATS: [usize; 2] = [2, 4];

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn table(n: usize) -> Game {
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
    g.multi_combat = n > 2;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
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

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: PlayerId, name: &str) -> ObjId {
    put_def(g, p, cid(name))
}

fn put_def(g: &mut Game, p: PlayerId, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// A planeswalker for `p` with this loyalty.
fn walker(g: &mut Game, p: PlayerId, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

/// A Cadet token for `p`.
fn put_cadet(g: &mut Game, p: PlayerId) -> ObjId {
    let def = (0..g.defs.len())
        .find(|&i| g.defs[i].token && g.defs[i].name == "Cadet")
        .expect("the Cadet token");
    put_def(g, p, def)
}

fn hand(g: &mut Game, p: PlayerId, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: PlayerId, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

/// Resolves everything on the stack; a choice of a target or permanent takes `want` if it's offered,
/// else the first legal answer.
fn settle(g: &mut Game, want: Option<ObjId>) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) => {
                let l = g.legal_actions();
                want.into_iter()
                    .flat_map(|x| [Action::Target(Target::Object(x)), Action::Pick(x)])
                    .find(|a| l.contains(a))
                    .unwrap_or(l[0])
            }
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

/// Activates loyalty ability `n` of `id` and resolves everything.
fn loyalty(g: &mut Game, id: ObjId, n: usize) {
    act(g, Action::Loyalty(id, n));
    settle(g, None);
}

/// Seat `p` casts `name` from hand (at `target`) and everything resolves.
fn cast(g: &mut Game, p: PlayerId, name: &str, target: Option<ObjId>) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    settle(g, target);
    c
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
            _ => g.legal_actions()[0],
        };
        act(g, a);
    }
}

/// Seat `q`'s next first main phase, with priority.
fn main_of(g: &mut Game, q: PlayerId) {
    advance(g, |g| {
        g.active == q && g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
    });
}

fn declare_attackers(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
}

fn size(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

#[test]
fn the_cards_are_supported() {
    for name in [RESOLUTE, UNRELENTING, LILIANA, TOMIK, GIDEON] {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

// ---- Ajani Resolute ----

/// "Whenever you gain life, put a loyalty counter on Ajani. / 0: You gain 1 life."
#[test]
fn ajani_resolute_grows_when_you_gain_life() {
    for n in SEATS {
        let mut g = table(n);
        let ajani = walker(&mut g, 0, RESOLUTE, 2);
        let theirs = walker(&mut g, n - 1, RESOLUTE, 2);
        loyalty(&mut g, ajani, 0);
        assert_eq!(g.players[0].life, 41, "{n} seats");
        assert_eq!(g.obj(ajani).loyalty, 3, "{n} seats");
        assert_eq!(g.obj(theirs).loyalty, 2, "{n} seats: another player gained life");
    }
}

/// The Pridemate has the same ability for +1/+1 counters.
#[test]
fn ajani_resolutes_pridemate_grows_when_you_gain_life() {
    for n in SEATS {
        let mut g = table(n);
        let ajani = walker(&mut g, 0, RESOLUTE, 5);
        loyalty(&mut g, ajani, 1);
        assert_eq!(g.obj(ajani).loyalty, 1, "{n} seats");
        let cat = tokens(&g, 0, "Ajani's Pridemate");
        assert_eq!(cat.len(), 1, "{n} seats");
        let cat = cat[0];
        assert_eq!(size(&g, cat), (2, 2), "{n} seats");
        assert!(g.has_subtype(cat, "Cat") && g.has_subtype(cat, "Soldier"));
        assert_eq!(g.colors_of(cat), [true, false, false, false, false]);
        put(&mut g, 0, LILIANA);
        cast(&mut g, 0, "Grizzly Bears", None);
        assert_eq!(size(&g, cat), (3, 3), "{n} seats: one life gained");
        assert_eq!(g.obj(ajani).loyalty, 2, "{n} seats");
    }
}

/// CR 114.4: the emblem's ability works without Ajani, for creatures that come later too. Each
/// emblem counts.
#[test]
fn ajani_resolutes_emblem_is_two_two_for_your_creatures() {
    for n in SEATS {
        let mut g = table(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        let ajani = walker(&mut g, 0, RESOLUTE, 10);
        loyalty(&mut g, ajani, 2);
        assert_eq!(g.obj(ajani).zone, Zone::Graveyard, "{n} seats: no loyalty left");
        assert_eq!(size(&g, mine), (4, 4), "{n} seats");
        assert_eq!(size(&g, theirs), (2, 2), "{n} seats");
        let later = put(&mut g, 0, "Grizzly Bears");
        assert_eq!(size(&g, later), (4, 4), "{n} seats");
        let second = walker(&mut g, 0, RESOLUTE, 10);
        loyalty(&mut g, second, 2);
        assert_eq!(size(&g, mine), (6, 6), "{n} seats: two emblems");
        let gideon = walker(&mut g, 0, GIDEON, 4);
        loyalty(&mut g, gideon, 2);
        assert_eq!(size(&g, mine), (7, 7), "{n} seats: and Gideon's");
        assert_eq!(size(&g, theirs), (2, 2), "{n} seats");
    }
}

// ---- Ajani Unrelenting ----

/// "Whenever you activate a loyalty ability": of any planeswalker, and only you.
#[test]
fn ajani_unrelenting_makes_a_cadet_for_each_loyalty_ability_you_activate() {
    for n in SEATS {
        let mut g = table(n);
        let ajani = walker(&mut g, 0, UNRELENTING, 5);
        let resolute = walker(&mut g, 0, RESOLUTE, 2);
        let theirs = walker(&mut g, 1, RESOLUTE, 2);
        loyalty(&mut g, resolute, 0);
        let cadets = tokens(&g, 0, "Cadet");
        assert_eq!(cadets.len(), 1, "{n} seats");
        assert_eq!(size(&g, cadets[0]), (2, 2));
        assert!(g.has_subtype(cadets[0], "Wizard") && g.has_subtype(cadets[0], "Soldier"));
        assert_eq!(g.colors_of(cadets[0]), [false; 5]);
        loyalty(&mut g, ajani, 0);
        assert_eq!(tokens(&g, 0, "Cadet").len(), 2, "{n} seats: Ajani's own");
        main_of(&mut g, 1);
        loyalty(&mut g, theirs, 0);
        assert_eq!(
            tokens(&g, 0, "Cadet").len(),
            2,
            "{n} seats: another player's ability"
        );
        assert_eq!(tokens(&g, 1, "Cadet").len(), 0, "{n} seats");
    }
}

/// "If you activate his first loyalty ability, the token created will get +1/+0 and gain haste until
/// end of turn." (ruling)
#[test]
fn ajani_unrelentings_cadet_is_there_before_the_ability_resolves() {
    for n in SEATS {
        let mut g = table(n);
        let ajani = walker(&mut g, 0, UNRELENTING, 5);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        loyalty(&mut g, ajani, 0);
        assert_eq!(g.obj(ajani).loyalty, 6, "{n} seats");
        let cadet = tokens(&g, 0, "Cadet")[0];
        for x in [mine, cadet] {
            assert_eq!(size(&g, x), (3, 2), "{n} seats");
            assert!(g.keywords(x).has(Keywords::HASTE), "{n} seats");
        }
        assert_eq!(size(&g, theirs), (2, 2), "{n} seats");
        assert!(!g.keywords(theirs).has(Keywords::HASTE), "{n} seats");
        main_of(&mut g, 1);
        assert_eq!(size(&g, cadet), (2, 2), "{n} seats: until end of turn");
        assert!(!g.keywords(cadet).has(Keywords::HASTE), "{n} seats");
    }
}

/// "−2: Discard your hand, then draw a card for each creature you control.", the new Cadet too.
#[test]
fn ajani_unrelenting_replaces_your_hand() {
    for n in SEATS {
        let mut g = table(n);
        let ajani = walker(&mut g, 0, UNRELENTING, 5);
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, n - 1, "Grizzly Bears");
        let old = hand(&mut g, 0, "Shock");
        let theirs = g.players[n - 1].hand.len();
        loyalty(&mut g, ajani, 1);
        assert_eq!(g.obj(ajani).loyalty, 3, "{n} seats");
        assert_eq!(g.obj(old).zone, Zone::Graveyard, "{n} seats");
        assert_eq!(g.players[0].hand.len(), 2, "{n} seats: the Bears and the Cadet");
        assert_eq!(g.players[n - 1].hand.len(), theirs, "{n} seats");
    }
}

/// "−3: Ajani deals 4 damage to each creature except for tokens you control.", also when the cost
/// took the last loyalty counters.
#[test]
fn ajani_unrelenting_spares_only_your_tokens() {
    for n in SEATS {
        let mut g = table(n);
        let ajani = walker(&mut g, 0, UNRELENTING, 3);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Colossal Dreadmaw");
        let their_token = put_cadet(&mut g, 1);
        let my_token = put_cadet(&mut g, 0);
        loyalty(&mut g, ajani, 2);
        assert_eq!(g.obj(ajani).zone, Zone::Graveyard, "{n} seats");
        assert_eq!(
            g.obj(mine).zone,
            Zone::Graveyard,
            "{n} seats: your nontoken creature"
        );
        assert_eq!(g.obj(theirs).damage, 4, "{n} seats");
        assert!(
            tokens(&g, 1, "Cadet").is_empty(),
            "{n} seats: another player's token"
        );
        assert_ne!(g.obj(their_token).zone, Zone::Battlefield, "{n} seats");
        assert_eq!(
            tokens(&g, 0, "Cadet").len(),
            2,
            "{n} seats: yours and the new one"
        );
        assert_eq!(g.obj(my_token).damage, 0, "{n} seats");
    }
}

// ---- Liliana the Faultless ----

/// "Whenever another creature or planeswalker you control enters, you gain 1 life."
#[test]
fn liliana_gains_life_for_your_creatures_and_planeswalkers() {
    for n in SEATS {
        let mut g = table(n);
        cast(&mut g, 0, LILIANA, None);
        assert_eq!(g.players[0].life, 40, "{n} seats: not for herself");
        cast(&mut g, 0, "Grizzly Bears", None);
        assert_eq!(g.players[0].life, 41, "{n} seats: a creature");
        cast(&mut g, 0, "Sol Ring", None);
        assert_eq!(g.players[0].life, 41, "{n} seats: neither");
        let gideon = cast(&mut g, 0, GIDEON, None);
        assert_eq!(g.players[0].life, 42, "{n} seats: a planeswalker");
        loyalty(&mut g, gideon, 1);
        assert_eq!(g.players[0].life, 43, "{n} seats: a token");
        main_of(&mut g, 1);
        cast(&mut g, 1, "Grizzly Bears", None);
        assert_eq!(life(&g), {
            let mut l = vec![40; n];
            l[0] = 43;
            l
        });
    }
}

/// Gideon was already on the battlefield; becoming a creature isn't entering (ruling).
#[test]
fn liliana_does_not_see_gideon_become_a_creature() {
    for n in SEATS {
        let mut g = table(n);
        put(&mut g, 0, LILIANA);
        let gideon = walker(&mut g, 0, GIDEON, 4);
        loyalty(&mut g, gideon, 0);
        assert!(g.types_of(gideon).creature, "{n} seats");
        assert_eq!(g.players[0].life, 40, "{n} seats");
    }
}

/// "{1}, {T}, Discard a card: Another target creature or planeswalker you control gains hexproof
/// until end of turn." You choose the card.
#[test]
fn liliana_gives_a_planeswalker_hexproof() {
    for n in SEATS {
        let mut g = table(n);
        let liliana = put(&mut g, 0, LILIANA);
        let gideon = walker(&mut g, 0, GIDEON, 4);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        let (a, b) = (hand(&mut g, 0, "Shock"), hand(&mut g, 0, "Murder"));
        let offers: Vec<ObjId> = g
            .legal_actions()
            .into_iter()
            .filter_map(|x| match x {
                Action::ActivateWith(id, _, c) if id == liliana => Some(c),
                _ => None,
            })
            .collect();
        assert!(
            offers.contains(&a) && offers.contains(&b),
            "{n} seats: any card in hand"
        );
        let ability = g
            .legal_actions()
            .into_iter()
            .find(|&x| matches!(x, Action::ActivateWith(id, _, c) if id == liliana && c == b))
            .unwrap();
        act(&mut g, ability);
        let to = object_targets(&g);
        assert!(to.contains(&gideon) && to.contains(&bears), "{n} seats");
        assert!(!to.contains(&liliana) && !to.contains(&theirs), "{n} seats");
        settle(&mut g, Some(gideon));
        assert!(g.obj(liliana).tapped, "{n} seats");
        assert_eq!(g.obj(b).zone, Zone::Graveyard, "{n} seats");
        assert_eq!(g.obj(a).zone, Zone::Hand, "{n} seats");
        assert!(g.keywords(gideon).has(Keywords::HEXPROOF), "{n} seats");
        // CR 702.11b: opponents can't target it.
        act(&mut g, Action::PassPriority);
        let downfall = hand(&mut g, 1, "Hero's Downfall");
        act(&mut g, Action::Cast(downfall));
        let to = object_targets(&g);
        assert!(to.contains(&bears) && !to.contains(&gideon), "{n} seats");
        settle(&mut g, Some(bears));
        main_of(&mut g, 1);
        assert!(
            !g.keywords(gideon).has(Keywords::HEXPROOF),
            "{n} seats: until end of turn"
        );
    }
}

// ---- Tomik, Orzhov Lawmage ----

fn can_attack(g: &Game, c: ObjId, w: ObjId) -> bool {
    g.legal_actions().contains(&Action::AttackPlaneswalker(c, w))
}

/// "No more than one creature can attack this planeswalker each combat." (CR 508.1c), each of
/// Tomik's controller's planeswalkers for itself.
#[test]
fn tomik_lets_one_creature_attack_each_of_your_planeswalkers() {
    for n in SEATS {
        let mut g = table(n);
        put(&mut g, 1, TOMIK);
        let gideon = walker(&mut g, 1, GIDEON, 4);
        let ajani = walker(&mut g, 1, RESOLUTE, 2);
        let other = (n > 2).then(|| walker(&mut g, 2, RESOLUTE, 2));
        let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        declare_attackers(&mut g);
        assert!(can_attack(&g, bears[0], gideon), "{n} seats");
        act(&mut g, Action::AttackPlaneswalker(bears[0], gideon));
        assert!(!can_attack(&g, bears[1], gideon), "{n} seats: a second one");
        assert!(g.apply(Action::AttackPlaneswalker(bears[1], gideon)).is_err());
        assert!(can_attack(&g, bears[1], ajani), "{n} seats: another planeswalker");
        act(&mut g, Action::AttackPlaneswalker(bears[1], ajani));
        assert!(!can_attack(&g, bears[2], gideon) && !can_attack(&g, bears[2], ajani));
        let player = if n == 2 {
            Action::Attack(bears[2])
        } else {
            Action::AttackPlayer(bears[2], 1)
        };
        assert!(
            g.legal_actions().contains(&player),
            "{n} seats: the player isn't limited"
        );
        if let Some(w) = other {
            assert!(can_attack(&g, bears[2], w), "a player without Tomik");
        }
        act(&mut g, Action::FinishAttacks);
        // "Each combat": the next one starts afresh.
        main_of(&mut g, 0);
        g.objects[gideon.0 as usize].loyalty = 4;
        if g.obj(gideon).zone == Zone::Battlefield {
            declare_attackers(&mut g);
            let c = bears.iter().copied().find(|&c| can_attack(&g, c, gideon));
            assert!(c.is_some(), "{n} seats: the next combat");
        }
    }
}

/// Players without Tomik have no limit, and it's gone with Tomik.
#[test]
fn without_tomik_any_number_attack_a_planeswalker() {
    for n in SEATS {
        for killed in [false, true] {
            let mut g = table(n);
            // The attacker's own Tomik protects only the attacker's planeswalkers.
            put(&mut g, 0, TOMIK);
            if killed {
                let tomik = put(&mut g, 1, TOMIK);
                cast(&mut g, 0, "Murder", Some(tomik));
                assert_eq!(g.obj(tomik).zone, Zone::Graveyard);
            }
            let gideon = walker(&mut g, 1, GIDEON, 4);
            let bears: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
            declare_attackers(&mut g);
            act(&mut g, Action::AttackPlaneswalker(bears[0], gideon));
            assert!(can_attack(&g, bears[1], gideon), "{n} seats, {killed}");
        }
    }
}

/// CR 508.1d: "If the number of requirements that are being obeyed is fewer than the maximum possible
/// number of requirements that could be obeyed without disobeying any restrictions, the declaration
/// of attackers is illegal." Its example: "The only legal attack is for just the creature that
/// 'attacks if able' to attack. It's illegal to attack with the other creature, attack with both, or
/// attack with neither." Every other attack costs mana here.
#[test]
fn a_creature_that_must_attack_needs_a_planeswalker_it_can_attack() {
    for n in SEATS {
        let mut g = table(n);
        for q in 1..n {
            put(&mut g, q, "Ghostly Prison");
        }
        put(&mut g, 1, TOMIK);
        let gideon = walker(&mut g, 1, GIDEON, 4);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let juggernaut = put(&mut g, 0, "Juggernaut");
        declare_attackers(&mut g);
        assert!(can_attack(&g, juggernaut, gideon), "{n} seats");
        assert!(
            !g.legal_actions().contains(&Action::FinishAttacks),
            "{n} seats: it must"
        );
        assert!(!can_attack(&g, bears, gideon), "{n} seats: Juggernaut's place");
        assert!(g.apply(Action::AttackPlaneswalker(bears, gideon)).is_err());
        assert!(
            g.legal_actions().contains(&at_player(n, bears, 1)),
            "{n} seats: for {{2}}, the player"
        );
        act(&mut g, Action::AttackPlaneswalker(juggernaut, gideon));
        assert!(!can_attack(&g, bears, gideon), "{n} seats: a second one");
        assert!(g.legal_actions().contains(&Action::FinishAttacks), "{n} seats");
    }
}

/// The declaration of `c` attacking player `q`.
fn at_player(n: usize, c: ObjId, q: PlayerId) -> Action {
    if n == 2 {
        Action::Attack(c)
    } else {
        Action::AttackPlayer(c, q)
    }
}

/// CR 508.1d: while the creature that must attack has another free attack, any creature may take the
/// planeswalker; it still has to attack.
#[test]
fn a_creature_that_must_attack_leaves_the_planeswalker_if_it_can_attack_the_player() {
    for n in SEATS {
        let mut g = table(n);
        put(&mut g, 1, TOMIK);
        let gideon = walker(&mut g, 1, GIDEON, 4);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let juggernaut = put(&mut g, 0, "Juggernaut");
        declare_attackers(&mut g);
        assert!(can_attack(&g, bears, gideon), "{n} seats");
        act(&mut g, Action::AttackPlaneswalker(bears, gideon));
        assert!(!g.legal_actions().contains(&Action::FinishAttacks), "{n} seats");
        act(&mut g, at_player(n, juggernaut, 1));
        assert!(g.legal_actions().contains(&Action::FinishAttacks), "{n} seats");
    }
}

/// CR 508.1d: of two creatures that must attack, with one free attack between them, either takes it,
/// and the other needn't pay.
#[test]
fn one_of_two_creatures_that_must_attack_takes_the_planeswalker() {
    for n in SEATS {
        for first in [0, 1] {
            let mut g = table(n);
            for q in 1..n {
                put(&mut g, q, "Ghostly Prison");
            }
            put(&mut g, 1, TOMIK);
            let gideon = walker(&mut g, 1, GIDEON, 4);
            let both = [put(&mut g, 0, "Juggernaut"), put(&mut g, 0, "Juggernaut")];
            declare_attackers(&mut g);
            assert!(both.iter().all(|&c| can_attack(&g, c, gideon)), "{n} seats");
            act(&mut g, Action::AttackPlaneswalker(both[first], gideon));
            assert!(!can_attack(&g, both[1 - first], gideon), "{n} seats");
            assert!(g.legal_actions().contains(&Action::FinishAttacks), "{n} seats");
        }
    }
}

/// Crawlspace, the same rule (CR 508.1d): "No more than two creatures can attack you each combat."
/// The creature that must attack is one of the two; at four seats the other players cost {2}.
#[test]
fn crawlspace_keeps_a_place_for_a_creature_that_must_attack() {
    for n in SEATS {
        let mut g = table(n);
        put(&mut g, 1, "Crawlspace");
        for q in 2..n {
            put(&mut g, q, "Ghostly Prison");
        }
        let bears = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears")];
        let juggernaut = put(&mut g, 0, "Juggernaut");
        declare_attackers(&mut g);
        act(&mut g, at_player(n, bears[0], 1));
        let second = at_player(n, bears[1], 1);
        assert!(
            !g.legal_actions().contains(&second),
            "{n} seats: Juggernaut's place"
        );
        assert!(g.apply(second).is_err(), "{n} seats");
        assert!(!g.legal_actions().contains(&Action::FinishAttacks), "{n} seats");
        act(&mut g, at_player(n, juggernaut, 1));
        assert!(!g.legal_actions().contains(&second), "{n} seats: a third one");
        assert!(g.legal_actions().contains(&Action::FinishAttacks), "{n} seats");
    }
}

/// Crawlspace at four seats: with another player free to attack, the creature that must attack needs
/// no place at Crawlspace's controller.
#[test]
fn crawlspace_keeps_no_place_while_another_player_can_be_attacked() {
    let mut g = table(4);
    put(&mut g, 1, "Crawlspace");
    let bears = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears")];
    let juggernaut = put(&mut g, 0, "Juggernaut");
    declare_attackers(&mut g);
    act(&mut g, Action::AttackPlayer(bears[0], 1));
    act(&mut g, Action::AttackPlayer(bears[1], 1));
    assert!(!g.legal_actions().contains(&Action::FinishAttacks));
    assert!(!g.legal_actions().contains(&Action::AttackPlayer(juggernaut, 1)));
    act(&mut g, Action::AttackPlayer(juggernaut, 2));
    assert!(g.legal_actions().contains(&Action::FinishAttacks));
}

/// A game at the declaration of attackers where Chaos Dragon ("can't attack those players or
/// planeswalkers they control this combat") is barred from seat `q`: `build` makes the board.
fn dragon_barred(n: usize, q: PlayerId, build: impl Fn(&mut Game)) -> (Game, ObjId) {
    let mut before = table(n);
    build(&mut before);
    let dragon = put(&mut before, 0, "Chaos Dragon");
    for seed in 0..500 {
        let mut g = before.clone();
        g.w3cg_seed(seed);
        declare_attackers(&mut g);
        if !g.legal_actions().contains(&at_player(n, dragon, q)) {
            return (g, dragon);
        }
    }
    panic!("seat {q} never rolled highest");
}

/// CR 508.1d counts only requirements "that could be obeyed without disobeying any restrictions": no
/// place is kept for a creature that can't attack there. Every other player costs {2}.
#[test]
fn crawlspace_keeps_no_place_for_a_creature_that_cannot_attack_there() {
    for n in SEATS {
        let q = n / 2; // seat 1 of two, seat 2 of four
        let (mut g, dragon) = dragon_barred(n, q, |g| {
            put(g, q, "Crawlspace");
            for p in (1..n).filter(|&p| p != q) {
                put(g, p, "Ghostly Prison");
            }
        });
        let bears = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears")];
        assert!(g.legal_actions().contains(&Action::FinishAttacks), "{n} seats");
        act(&mut g, at_player(n, bears[0], q));
        assert!(
            g.legal_actions().contains(&at_player(n, bears[1], q)),
            "{n} seats: the second place"
        );
        act(&mut g, at_player(n, bears[1], q));
        assert!(!g.legal_actions().contains(&at_player(n, dragon, q)), "{n} seats");
        assert!(g.legal_actions().contains(&Action::FinishAttacks), "{n} seats");
    }
}

/// The same with Tomik: the one free attack is on a planeswalker the Dragon can't attack.
#[test]
fn tomik_keeps_no_place_for_a_creature_that_cannot_attack_there() {
    for n in SEATS {
        let q = n / 2;
        let (mut g, dragon) = dragon_barred(n, q, |g| {
            put(g, q, TOMIK);
            for p in 1..n {
                put(g, p, "Ghostly Prison");
            }
        });
        let gideon = walker(&mut g, q, GIDEON, 4);
        let bears = put(&mut g, 0, "Grizzly Bears");
        assert!(!can_attack(&g, dragon, gideon), "{n} seats");
        assert!(can_attack(&g, bears, gideon), "{n} seats");
        assert!(g.legal_actions().contains(&Action::FinishAttacks), "{n} seats");
    }
}

/// CR 508.1d: "If a creature can't attack unless a player pays a cost, that player is not required to
/// pay that cost": Sivitri's 2 life too, and no place is kept for it.
#[test]
fn a_creature_that_must_attack_need_not_pay_life_with_crawlspace() {
    for n in SEATS {
        let mut g = table(n);
        put(&mut g, 1, "Crawlspace");
        for q in 2..n {
            put(&mut g, q, "Ghostly Prison");
        }
        let sivitri = walker(&mut g, 1, "Sivitri, Dragon Master", 4);
        main_of(&mut g, 1);
        act(&mut g, Action::Loyalty(sivitri, 0));
        settle(&mut g, None);
        main_of(&mut g, 0);
        let bears = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears")];
        let juggernaut = put(&mut g, 0, "Juggernaut");
        declare_attackers(&mut g);
        assert!(
            g.legal_actions().contains(&at_player(n, juggernaut, 1)),
            "{n} seats"
        );
        assert!(g.legal_actions().contains(&Action::FinishAttacks), "{n} seats");
        act(&mut g, at_player(n, bears[0], 1));
        assert!(
            g.legal_actions().contains(&at_player(n, bears[1], 1)),
            "{n} seats: no place kept"
        );
        assert!(g.legal_actions().contains(&Action::FinishAttacks), "{n} seats");
    }
}

/// "{T}: Target creature with a +1/+1 counter on it gains flying until end of turn.", anyone's.
#[test]
fn tomik_gives_a_creature_with_a_counter_flying() {
    for n in SEATS {
        let mut g = table(n);
        let tomik = put(&mut g, 0, TOMIK);
        assert!(g.keywords(tomik).has(Keywords::FLYING));
        let plain = put(&mut g, 0, "Grizzly Bears");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        for x in [mine, theirs] {
            g.objects[x.0 as usize].counters = 1;
        }
        act(&mut g, Action::Activate(tomik, 0));
        let to = object_targets(&g);
        assert!(
            to.contains(&mine) && to.contains(&theirs) && !to.contains(&plain),
            "{n} seats"
        );
        settle(&mut g, Some(mine));
        assert!(g.obj(tomik).tapped, "{n} seats");
        assert!(g.keywords(mine).has(Keywords::FLYING), "{n} seats");
        assert!(!g.keywords(theirs).has(Keywords::FLYING), "{n} seats");
        main_of(&mut g, 1);
        assert!(
            !g.keywords(mine).has(Keywords::FLYING),
            "{n} seats: until end of turn"
        );
    }
}

// ---- Gideon, Ally of Zendikar ----

/// "+1: Until end of turn, Gideon becomes a 5/5 Human Soldier Ally creature with indestructible
/// that's still a planeswalker. Prevent all damage that would be dealt to him this turn."
#[test]
fn gideon_becomes_a_creature_and_takes_no_damage() {
    for n in SEATS {
        let mut g = table(n);
        let gideon = walker(&mut g, 0, GIDEON, 4);
        let bears = put(&mut g, 0, "Grizzly Bears");
        loyalty(&mut g, gideon, 0);
        assert_eq!(g.obj(gideon).loyalty, 5, "{n} seats");
        let t = g.types_of(gideon);
        assert!(t.creature && t.planeswalker, "{n} seats");
        assert_eq!(size(&g, gideon), (5, 5), "{n} seats");
        for s in ["Human", "Soldier", "Ally", "Gideon"] {
            assert!(g.has_subtype(gideon, s), "{n} seats: {s}");
        }
        assert!(g.keywords(gideon).has(Keywords::INDESTRUCTIBLE), "{n} seats");
        cast(&mut g, 0, "Shock", Some(gideon));
        assert_eq!(
            (g.obj(gideon).loyalty, g.obj(gideon).damage),
            (5, 0),
            "{n} seats: prevented"
        );
        cast(&mut g, 0, "Shock", Some(bears));
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "{n} seats: only his damage");
        declare_attackers(&mut g);
        let a = if n == 2 {
            Action::Attack(gideon)
        } else {
            Action::AttackPlayer(gideon, 1)
        };
        act(&mut g, a);
        if matches!(g.pending, Pending::DeclareAttackers(_)) {
            act(&mut g, Action::FinishAttacks);
        }
        main_of(&mut g, 1);
        assert_eq!(g.players[1].life, 35, "{n} seats: he attacked");
        let t = g.types_of(gideon);
        assert!(!t.creature && t.planeswalker, "{n} seats: until end of turn");
        cast(&mut g, 1, "Shock", Some(gideon));
        assert_eq!(g.obj(gideon).loyalty, 3, "{n} seats: another turn");
    }
}

/// He can't attack the turn he enters (ruling; CR 302.6).
#[test]
fn a_new_gideon_cannot_attack() {
    for n in SEATS {
        let mut g = table(n);
        let gideon = cast(&mut g, 0, GIDEON, None);
        assert_eq!(g.obj(gideon).loyalty, 4, "{n} seats");
        loyalty(&mut g, gideon, 0);
        let bears = put(&mut g, 0, "Grizzly Bears");
        declare_attackers(&mut g);
        let attackers: Vec<ObjId> = g
            .legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::Attack(c) | Action::AttackPlayer(c, _) => Some(c),
                _ => None,
            })
            .collect();
        assert!(
            attackers.contains(&bears) && !attackers.contains(&gideon),
            "{n} seats"
        );
    }
}

/// Damage that can't be prevented is marked on Gideon and removes that many loyalty counters
/// (ruling; CR 615.12).
#[test]
fn unpreventable_damage_hurts_gideon() {
    for n in SEATS {
        let mut g = table(n);
        put(&mut g, n - 1, "Leyline of Punishment");
        let gideon = walker(&mut g, 0, GIDEON, 4);
        loyalty(&mut g, gideon, 0);
        cast(&mut g, 0, "Shock", Some(gideon));
        assert_eq!((g.obj(gideon).loyalty, g.obj(gideon).damage), (3, 2), "{n} seats");
        assert_eq!(g.obj(gideon).zone, Zone::Battlefield, "{n} seats");
    }
}

/// CR 400.7: a Gideon that left and came back before the ability resolved is a new object, which
/// doesn't become a creature and whose damage isn't prevented.
#[test]
fn a_blinked_gideon_takes_damage() {
    for n in SEATS {
        let mut g = table(n);
        put(&mut g, 0, "Displacer Kitten");
        let gideon = walker(&mut g, 0, GIDEON, 4);
        let before = g.obj(gideon).zcc;
        act(&mut g, Action::Loyalty(gideon, 0));
        let shock = hand(&mut g, 0, "Shock");
        act(&mut g, Action::Cast(shock));
        assert!(g.legal_actions().contains(&Action::Target(Target::Player(1))));
        act(&mut g, Action::Target(Target::Player(1)));
        settle(&mut g, Some(gideon));
        assert_ne!(g.obj(gideon).zcc, before, "{n} seats: a new object");
        assert_eq!(g.obj(gideon).loyalty, 4, "{n} seats");
        assert!(!g.types_of(gideon).creature, "{n} seats: not a creature");
        assert!(
            !g.keywords(gideon).has(Keywords::INDESTRUCTIBLE),
            "{n} seats: nor indestructible"
        );
        // The Kitten's second trigger takes no target ("up to one").
        let shock = hand(&mut g, 0, "Shock");
        act(&mut g, Action::Cast(shock));
        act(&mut g, Action::Target(Target::Object(gideon)));
        while g.obj(shock).zone != Zone::Graveyard {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => Action::No,
            };
            act(&mut g, a);
        }
        assert_eq!(g.obj(gideon).loyalty, 2, "{n} seats: dealt");
    }
}

/// "0: Create a 2/2 white Knight Ally creature token. / −4: You get an emblem with "Creatures you
/// control get +1/+1.""
#[test]
fn gideon_makes_a_knight_ally_and_an_emblem() {
    for n in SEATS {
        let mut g = table(n);
        let gideon = walker(&mut g, 0, GIDEON, 4);
        loyalty(&mut g, gideon, 1);
        assert_eq!(g.obj(gideon).loyalty, 4, "{n} seats");
        let knight = tokens(&g, 0, "Knight Ally");
        assert_eq!(knight.len(), 1, "{n} seats");
        let knight = knight[0];
        assert_eq!(size(&g, knight), (2, 2), "{n} seats");
        assert!(g.has_subtype(knight, "Knight") && g.has_subtype(knight, "Ally"));
        assert_eq!(g.colors_of(knight), [true, false, false, false, false]);
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        main_of(&mut g, 1);
        main_of(&mut g, 0);
        loyalty(&mut g, gideon, 2);
        assert_eq!(g.obj(gideon).zone, Zone::Graveyard, "{n} seats: no loyalty left");
        assert_eq!(size(&g, knight), (3, 3), "{n} seats");
        assert_eq!(size(&g, theirs), (2, 2), "{n} seats");
    }
}
