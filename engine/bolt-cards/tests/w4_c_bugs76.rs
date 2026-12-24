//! Cards push 4, lane bugs76: attaching only what may be attached, and "that creature's controller" once
//! it has left. Helpers from handoff/push4/test_helpers.rs.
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

/// `e` attached to `c`, as from an earlier turn.
fn on(g: &mut Game, e: ObjId, c: ObjId) {
    let zcc = g.obj(c).zcc;
    g.objects[e.0 as usize].attached_to = Some((c, zcc));
}

fn holder(g: &Game, e: ObjId) -> Option<ObjId> {
    g.obj(e).attached_to.map(|a| a.0)
}

/// `e` becomes an artifact creature until end of turn.
fn animate(g: &mut Game, e: ObjId) {
    let turn = g.turn;
    g.objects[e.0 as usize].eot_creature = Some((turn, 1, 1, "Construct", Keywords::NONE));
    assert!(g.types_of(e).creature);
}

/// Seat 0's Savannah Lions with a Bonesplitter, and its Grizzly Bears with protection from artifacts.
fn lions_armed_and_bears_protected(seats: usize) -> (Game, ObjId, ObjId, ObjId) {
    let mut g = game_with(seats, 8);
    let lions = put(&mut g, 0, "Savannah Lions");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let axe = put(&mut g, 0, "Bonesplitter");
    on(&mut g, axe, lions);
    let tower = put(&mut g, 0, "Tower of the Magistrate");
    act(&mut g, Action::Activate(tower, 0));
    run(&mut g, pick(vec![obj(bears)]));
    (g, lions, bears, axe)
}

#[test]
fn an_attach_effect_doesnt_move_an_equipment_onto_a_protected_creature() {
    for seats in [2, 4] {
        for card in ["Iron Hills Stalwart", "Brass Squire", "Weapons Vendor"] {
            let (mut g, lions, bears, axe) = lions_armed_and_bears_protected(seats);
            let mut chosen = Vec::new();
            let f = |g: &Game| {
                let a = match g.pending {
                    Pending::ChooseTarget(_) => pick(vec![obj(axe), obj(bears)])(g),
                    _ => yes_or_first(g),
                };
                chosen.push(a);
                a
            };
            match card {
                "Iron Hills Stalwart" => {
                    let c = hand(&mut g, 0, card);
                    cast_with(&mut g, c, f);
                }
                "Brass Squire" => {
                    let c = put(&mut g, 0, card);
                    act(&mut g, Action::Activate(c, 0));
                    run(&mut g, f);
                }
                _ => {
                    put(&mut g, 0, card);
                    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
                    run(&mut g, f);
                }
            }
            for t in [axe, bears] {
                assert!(chosen.contains(&Action::Target(obj(t))), "{card}, {seats} seats");
            }
            assert_eq!(
                holder(&g, axe),
                Some(lions),
                "{card}, {seats} seats: it doesn't move"
            );
            assert_eq!((g.power(lions), g.power(bears)), (4, 2), "{card}, {seats} seats");
        }
    }
}

#[test]
fn an_entering_equipment_that_became_a_creature_isnt_attached() {
    for seats in [2, 4] {
        for card in ["Sigarda's Aid", "Hammer of Nazahn"] {
            for animated in [false, true] {
                let mut g = game_with(seats, 8);
                let bears = put(&mut g, 0, "Grizzly Bears");
                put(&mut g, 0, card);
                let axe = hand(&mut g, 0, "Bonesplitter");
                act(&mut g, Action::Cast(axe));
                advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
                act(&mut g, Action::Target(obj(bears)));
                if animated {
                    animate(&mut g, axe);
                }
                run(&mut g, yes_or_first);
                let want = (!animated).then_some(bears);
                assert_eq!(holder(&g, axe), want, "{card}, {seats} seats");
            }
        }
    }
}

#[test]
fn contested_war_zone_goes_to_the_last_controller_of_a_creature_that_died() {
    // (seats, the creature's owner, its controller)
    for (seats, owner, q) in [(2, 0, 1), (4, 3, 2)] {
        for dies in [false, true] {
            let mut g = multi(seats);
            let zone = put(&mut g, 0, "Contested War Zone");
            let bears = put(&mut g, owner, "Grizzly Bears");
            g.objects[bears.0 as usize].controller = q;
            turn_of(&mut g, 3 + q as u32, q);
            attack_with(&mut g, &[bears], 0, first);
            advance(&mut g, |g| {
                g.items.iter().any(|i| i.source == zone) && g.pending == Pending::Priority(0)
            });
            if dies {
                let murder = hand(&mut g, 0, "Murder");
                act(&mut g, Action::Cast(murder));
                act(&mut g, Action::Target(obj(bears)));
            }
            settle(&mut g);
            let gone = g.obj(bears).zone == Zone::Graveyard;
            assert_eq!(gone, dies, "{seats} seats");
            assert_eq!(g.obj(zone).controller, q, "{seats} seats, it died: {dies}");
        }
    }
}

#[test]
fn equip_does_nothing_once_its_source_is_a_creature() {
    for seats in [2, 4] {
        for animated in [false, true] {
            let mut g = game_with(seats, 8);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let axe = put(&mut g, 0, "Bonesplitter");
            act(&mut g, Action::Activate(axe, 0));
            act(&mut g, Action::Target(obj(bears)));
            assert_eq!(g.items.len(), 1, "{seats} seats: equip is on the stack");
            if animated {
                animate(&mut g, axe);
            }
            settle(&mut g);
            assert_eq!(holder(&g, axe), (!animated).then_some(bears), "{seats} seats");
            assert_eq!(g.power(bears), if animated { 2 } else { 4 }, "{seats} seats");
        }
    }
}

#[test]
fn equip_does_nothing_once_its_source_isnt_an_equipment() {
    // In response it becomes a copy of Sol Ring.
    for seats in [2, 4] {
        let mut g = game_with(seats, 8);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let axe = put(&mut g, 0, "Bonesplitter");
        let ring = put(&mut g, 0, "Sol Ring");
        act(&mut g, Action::Activate(axe, 0));
        act(&mut g, Action::Target(obj(bears)));
        g.objects[axe.0 as usize].def = g.obj(ring).def;
        assert!(!g.has_subtype(axe, "Equipment"));
        settle(&mut g);
        assert_eq!(holder(&g, axe), None, "{seats} seats");
    }
}

#[test]
fn a_living_weapon_that_became_a_creature_doesnt_hold_its_germ() {
    for seats in [2, 4] {
        for animated in [false, true] {
            let mut g = game_with(seats, 8);
            let skull = hand(&mut g, 0, "Batterskull");
            act(&mut g, Action::Cast(skull));
            advance(&mut g, |g| {
                g.obj(skull).zone == Zone::Battlefield && g.items.iter().any(|i| i.source == skull)
            });
            if animated {
                animate(&mut g, skull);
            }
            settle(&mut g);
            assert_eq!(holder(&g, skull).is_some(), !animated, "{seats} seats");
            let germs = g
                .permanents(0)
                .filter(|&x| g.has_subtype(x, "Germ") && g.is_token(x));
            assert_eq!(
                germs.count(),
                usize::from(!animated),
                "{seats} seats: a 0/0 alone dies"
            );
        }
    }
}

#[test]
fn an_auras_own_attach_ability_still_moves_it() {
    for seats in [2, 4] {
        let mut g = game_with(seats, 8);
        let lions = put(&mut g, 0, "Savannah Lions");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let umbra = put(&mut g, 0, "Felidar Umbra");
        on(&mut g, umbra, lions);
        act(&mut g, Action::Activate(umbra, 0));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(holder(&g, umbra), Some(bears), "{seats} seats");
    }
}

// ---- Ajani's Chosen ----

fn can_say_yes(g: &Game) -> bool {
    g.legal_actions().contains(&Action::Yes)
}

#[test]
fn ajanis_chosen_offers_the_cat_only_an_aura_that_can_enchant_it() {
    // CR 303.4j.
    for seats in [2, 4] {
        for (card, on_land) in [("Wild Growth", true), ("Rancor", false)] {
            let mut g = game_with(seats, 8);
            put(&mut g, 0, "Ajani's Chosen");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let host = if on_land { named(&g, 0, "Forest")[0] } else { bears };
            let aura = hand(&mut g, 0, card);
            let mut asked = 0;
            cast_with(&mut g, aura, |g| {
                if can_say_yes(g) {
                    asked += 1;
                    return Action::Yes;
                }
                pick(vec![obj(host)])(g)
            });
            let cats = tokens(&g, 0, "Cat");
            assert_eq!(cats.len(), 1, "{card}, {seats} seats");
            assert_eq!(asked, usize::from(!on_land), "{card}, {seats} seats");
            let want = if on_land { host } else { cats[0] };
            assert_eq!(holder(&g, aura), Some(want), "{card}, {seats} seats");
            assert_eq!(g.obj(aura).zone, Zone::Battlefield, "{card}, {seats} seats");
        }
    }
}

// ---- An Equipment that left and came back ----

/// Seat 0 answers with Displacer Kitten: `e` leaves and comes back, a new object (CR 400.7).
fn blink(g: &mut Game, e: ObjId) {
    put(g, 0, "Displacer Kitten");
    let bolt = hand(g, 0, "Lightning Bolt");
    let last = g.n_players() - 1;
    act(g, Action::Cast(bolt));
    act(g, Action::Target(Target::Player(last)));
    // The Kitten's trigger.
    let offered = |g: &Game| g.legal_actions().contains(&Action::Target(obj(e)));
    advance(g, offered);
    act(g, Action::Target(obj(e)));
    let zcc = g.obj(e).zcc;
    advance(g, |g| {
        g.obj(e).zcc != zcc && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(g.obj(e).zone, Zone::Battlefield);
}

#[test]
fn an_old_attach_ability_doesnt_find_an_equipment_that_came_back() {
    // Equip, reconfigure, and equip commander with one commander and with two.
    for seats in [2, 4] {
        for (card, commanders) in [
            ("Bonesplitter", 0),
            ("Komainu Battle Armor", 0),
            ("Unstable Molecule Suit", 1),
            ("Unstable Molecule Suit", 2),
        ] {
            for blinked in [false, true] {
                let why = format!("{card}, {commanders} commanders, {seats} seats");
                let mut g = game_with(seats, 8);
                let e = put(&mut g, 0, card);
                let bears = put(&mut g, 0, "Grizzly Bears");
                if commanders > 0 {
                    g.commanders[0] = Some(bears);
                }
                if commanders > 1 {
                    let lions = put(&mut g, 0, "Savannah Lions");
                    g.partners[0] = Some(lions);
                }
                act(&mut g, Action::Activate(e, 0));
                match g.pending {
                    Pending::ChooseTarget(_) => {
                        act(&mut g, Action::Target(obj(bears)));
                    }
                    Pending::Decide(_) => {
                        act(&mut g, Action::Pick(bears));
                    }
                    _ => {}
                }
                assert_eq!(g.items.len(), 1, "{why}");
                if blinked {
                    blink(&mut g, e);
                }
                settle(&mut g);
                assert_eq!(holder(&g, e), (!blinked).then_some(bears), "{why}");
            }
        }
    }
}

#[test]
fn an_old_enters_ability_doesnt_move_an_equipment_that_came_back() {
    // Living weapon and job select: the new Equipment has its own token, and keeps it.
    for seats in [2, 4] {
        for card in ["Batterskull", "Black Mage's Rod"] {
            let mut g = game_with(seats, 8);
            let e = hand(&mut g, 0, card);
            act(&mut g, Action::Cast(e));
            advance(&mut g, |g| {
                g.obj(e).zone == Zone::Battlefield && g.items.iter().any(|i| i.source == e)
            });
            assert_eq!(g.items.len(), 1, "{card}: its first ability");
            blink(&mut g, e);
            advance(&mut g, |g| {
                g.items.len() == 1 && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))
            });
            let own = holder(&g, e);
            assert!(own.is_some(), "{card}, {seats} seats: the new one's token");
            settle(&mut g);
            assert_eq!(holder(&g, e), own, "{card}, {seats} seats");
        }
    }
}

#[test]
fn gryffs_boon_finds_itself_after_returning_itself() {
    // CR 400.7j: its own ability put it onto the battlefield.
    for seats in [2, 4] {
        let mut g = game_with(seats, 8);
        let theirs = put(&mut g, seats - 1, "Grizzly Bears");
        let boon = graveyard(&mut g, 0, "Gryff's Boon");
        act(&mut g, Action::Activate(boon, 0));
        run(&mut g, pick(vec![obj(theirs)]));
        assert_eq!(g.obj(boon).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(holder(&g, boon), Some(theirs), "{seats} seats");
        assert_eq!(g.power(theirs), 3, "{seats} seats");
    }
}

// ---- An Aura that's also a creature ----

#[test]
fn an_aura_that_became_a_creature_isnt_attached() {
    // CR 303.4d: by its own ability, and by Ajani's Chosen.
    for seats in [2, 4] {
        let mut g = game_with(seats, 8);
        let lions = put(&mut g, 0, "Savannah Lions");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let umbra = put(&mut g, 0, "Felidar Umbra");
        on(&mut g, umbra, lions);
        act(&mut g, Action::Activate(umbra, 0));
        act(&mut g, Action::Target(obj(bears)));
        animate(&mut g, umbra);
        settle(&mut g);
        assert_ne!(holder(&g, umbra), Some(bears), "{seats} seats");

        let mut g = game_with(seats, 8);
        put(&mut g, 0, "Ajani's Chosen");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let rancor = hand(&mut g, 0, "Rancor");
        act(&mut g, Action::Cast(rancor));
        act(&mut g, Action::Target(obj(bears)));
        advance(&mut g, |g| {
            g.obj(rancor).zone == Zone::Battlefield && g.items.len() == 1
        });
        animate(&mut g, rancor);
        run(&mut g, |g| {
            assert!(!can_say_yes(g), "{seats} seats: nothing to attach");
            first(g)
        });
        assert_eq!(tokens(&g, 0, "Cat").len(), 1, "{seats} seats");
    }
}

// ---- The rest of the changed places ----

#[test]
fn a_creature_equipment_isnt_attached_to_a_commander_or_a_hero() {
    for seats in [2, 4] {
        for commanders in [1, 2] {
            let mut g = game_with(seats, 8);
            let suit = put(&mut g, 0, "Unstable Molecule Suit");
            let bears = put(&mut g, 0, "Grizzly Bears");
            g.commanders[0] = Some(bears);
            if commanders == 2 {
                let lions = put(&mut g, 0, "Savannah Lions");
                g.partners[0] = Some(lions);
            }
            act(&mut g, Action::Activate(suit, 0));
            if commanders == 2 {
                act(&mut g, Action::Pick(bears));
            }
            animate(&mut g, suit);
            settle(&mut g);
            assert_eq!(holder(&g, suit), None, "{commanders} commanders, {seats} seats");
        }
        for animated in [false, true] {
            let mut g = game_with(seats, 8);
            let rod = hand(&mut g, 0, "Black Mage's Rod");
            act(&mut g, Action::Cast(rod));
            advance(&mut g, |g| {
                g.obj(rod).zone == Zone::Battlefield && g.items.iter().any(|i| i.source == rod)
            });
            if animated {
                animate(&mut g, rod);
            }
            settle(&mut g);
            let heroes = tokens(&g, 0, "Hero");
            assert_eq!(heroes.len(), 1, "{seats} seats");
            let want = (!animated).then_some(heroes[0]);
            assert_eq!(holder(&g, rod), want, "{seats} seats");
        }
    }
}

#[test]
fn an_equipment_that_became_a_creature_isnt_moved_by_the_others_either() {
    for seats in [2, 4] {
        for card in ["Iron Hills Stalwart", "Brass Squire", "Weapons Vendor"] {
            for animated in [false, true] {
                let mut g = game_with(seats, 8);
                let bears = put(&mut g, 0, "Grizzly Bears");
                let axe = put(&mut g, 0, "Bonesplitter");
                match card {
                    "Iron Hills Stalwart" => {
                        let c = hand(&mut g, 0, card);
                        act(&mut g, Action::Cast(c));
                    }
                    "Brass Squire" => {
                        let c = put(&mut g, 0, card);
                        act(&mut g, Action::Activate(c, 0));
                    }
                    _ => {
                        put(&mut g, 0, card);
                        advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
                        act(&mut g, Action::Yes);
                    }
                }
                advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
                while matches!(g.pending, Pending::ChooseTarget(_)) {
                    let a = pick(vec![obj(axe), obj(bears)])(&g);
                    act(&mut g, a);
                }
                if animated {
                    animate(&mut g, axe);
                }
                run(&mut g, yes_or_first);
                let want = (!animated).then_some(bears);
                assert_eq!(holder(&g, axe), want, "{card}, {seats} seats");
            }
        }
    }
}

#[test]
fn an_entering_equipment_isnt_attached_to_a_creature_protected_from_it() {
    // The Baron has protection from black. The Aid is white, which it has protection from too.
    for seats in [2, 4] {
        let mut g = game_with(seats, 8);
        let baron = put(&mut g, 0, "Blood Baron of Vizkopa");
        put(&mut g, 0, "Hammer of Nazahn");
        let shovel = hand(&mut g, 0, "Gisa's Favorite Shovel");
        let mut offered = Vec::new();
        cast_with(&mut g, shovel, |g| {
            offered.extend(object_targets(g));
            yes_or_first(g)
        });
        assert!(offered.contains(&baron), "{seats} seats: the Hammer is colorless");
        assert_eq!(holder(&g, shovel), None, "{seats} seats");

        let (mut g, _, bears, _) = lions_armed_and_bears_protected(seats);
        put(&mut g, 0, "Sigarda's Aid");
        let axe = hand(&mut g, 0, "Bonesplitter");
        let mut offered = Vec::new();
        cast_with(&mut g, axe, |g| {
            offered.extend(object_targets(g));
            match g.pending {
                Pending::ChooseTarget(_) => pick(vec![obj(bears)])(g),
                _ => yes_or_first(g),
            }
        });
        assert!(offered.contains(&bears), "{seats} seats: the Aid is no artifact");
        assert_eq!(holder(&g, axe), None, "{seats} seats");
    }
}

#[test]
fn an_equipment_returned_attached_stays_off_a_protected_creature() {
    for seats in [2, 4] {
        // Unfinished Business: the Baron has protection from the black Shovel.
        let mut g = game_with(seats, 8);
        let baron = graveyard(&mut g, 0, "Blood Baron of Vizkopa");
        let shovel = graveyard(&mut g, 0, "Gisa's Favorite Shovel");
        let axe = graveyard(&mut g, 0, "Bonesplitter");
        let c = hand(&mut g, 0, "Unfinished Business");
        cast_with(&mut g, c, pick(vec![obj(baron), obj(shovel), obj(axe)]));
        assert_eq!(g.obj(baron).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(g.obj(shovel).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(holder(&g, shovel), None, "{seats} seats");
        assert_eq!(holder(&g, axe), Some(baron), "{seats} seats");

        // Mantle of the Ancients on Karmic Guide, which has protection from black.
        let mut g = game_with(seats, 8);
        let guide = put(&mut g, 0, "Karmic Guide");
        let shovel = graveyard(&mut g, 0, "Gisa's Favorite Shovel");
        let axe = graveyard(&mut g, 0, "Bonesplitter");
        let c = hand(&mut g, 0, "Mantle of the Ancients");
        cast_with(&mut g, c, pick(vec![obj(guide), obj(shovel), obj(axe)]));
        assert_eq!(holder(&g, c), Some(guide), "{seats} seats");
        assert_eq!(g.obj(shovel).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(holder(&g, shovel), None, "{seats} seats");
        assert_eq!(holder(&g, axe), Some(guide), "{seats} seats");
    }
}
