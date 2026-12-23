//! Cards push 4, lane bugs42: a granted alternative cost isn't the card's own one, and a draw from an
//! empty library counts only until state-based actions are next checked (CR 704.5b).
//! Engine: bolt-core game/w4c_bugs42.rs.
#![allow(dead_code, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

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

/// Passes until `done` (no attacks or blocks; `No`, or else the first legal answer, to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => no_or_first(g),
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

/// A seat that isn't next to seat 0: the only opponent, or seat 2 of four.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Taps every land of `p` but `keep` of the ones named `name`.
fn keep_lands(g: &mut Game, p: usize, name: &str, keep: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut left = keep;
    for x in lands {
        if left > 0 && g.def_of(x).name == name {
            left -= 1;
        } else {
            g.objects[x.0 as usize].tapped = true;
        }
    }
}

/// `name` on top of seat 0's library.
fn on_top(g: &mut Game, name: &str) -> ObjId {
    let c = g.add_card(0, cid(name), Zone::Library);
    g.players[0].library.retain(|&x| x != c);
    g.players[0].library.push(c);
    c
}

// ------------------------------------------------------------- Lorehold's granted miracle {2}

/// Seat 0 draws `name` first in its next turn, with Lorehold, and reveals it; what `setup` puts is
/// there. The miracle trigger is on the stack.
fn revealed(n: usize, name: &str, setup: impl FnOnce(&mut Game)) -> (Game, ObjId) {
    let mut g = multi(n);
    put(&mut g, 0, "Lorehold, the Historian");
    setup(&mut g);
    let c = on_top(&mut g, name);
    advance(&mut g, |g| {
        matches!(g.decision, Some(Decision::LpNsMiracleReveal { .. }))
    });
    assert_eq!((g.turn, g.step), (3 + n as u32, Step::Draw));
    act(&mut g, Action::Yes);
    assert_eq!(g.items.len(), 1, "the miracle trigger");
    (g, c)
}

/// The trigger resolves; whether the card may be cast now.
fn window(g: &mut Game) -> bool {
    while matches!(g.pending, Pending::Priority(_)) && !g.items.is_empty() {
        act(g, Action::PassPriority);
    }
    g.pending == Pending::FreeCast(0)
}

/// Every way of casting `c` now.
fn ways(g: &Game, c: ObjId) -> Vec<Action> {
    let of = |a: &Action| match *a {
        Action::Cast(x)
        | Action::CastAlternative(x)
        | Action::CastKicked(x)
        | Action::CastOmen(x)
        | Action::CastModal(x, _)
        | Action::CastX(x, _)
        | Action::CastWith(x, _) => x == c,
        _ => false,
    };
    g.legal_actions().into_iter().filter(of).collect()
}

/// CR 702.96a: "If you chose to pay this spell's overload cost, change its text by replacing all
/// instances of the word 'target' with the word 'each.'" The miracle cost isn't the overload cost.
#[test]
fn a_spell_cast_for_lorehold_s_miracle_isnt_overloaded() {
    for n in [2, 4] {
        let q = far(n);
        let (mut g, rift) = revealed(n, "Cyclonic Rift", |g| {
            put(g, q, "Grizzly Bears");
            put(g, q, "Elvish Warrior");
        });
        let bears = named(&g, q, "Grizzly Bears")[0];
        let elf = named(&g, q, "Elvish Warrior")[0];
        assert!(window(&mut g));
        assert_eq!(ways(&g, rift), vec![Action::CastAlternative(rift)]);
        let lands = untapped_lands(&g, 0);
        act(&mut g, Action::CastAlternative(rift));
        assert!(matches!(g.pending, Pending::ChooseTarget(0)), "it has a target");
        act(&mut g, Action::Target(obj(bears)));
        run(&mut g, first);
        assert_eq!(untapped_lands(&g, 0), lands - 2);
        assert_eq!((zone(&g, bears), zone(&g, elf)), (Zone::Hand, Zone::Battlefield));
    }
}

/// CR 118.9a: "Only one alternative cost can be applied to any one spell as it's being cast."
#[test]
fn a_spell_s_own_alternative_cost_isnt_paid_with_lorehold_s_miracle() {
    for n in [2, 4] {
        let q = far(n);
        // "If the {1}{B} cost was paid, an opponent draws a card."
        let (mut g, mastery) = revealed(n, "Baleful Mastery", |g| {
            put(g, q, "Grizzly Bears");
        });
        let bears = named(&g, q, "Grizzly Bears")[0];
        assert!(window(&mut g));
        let hands: Vec<usize> = g.players.iter().map(|p| p.hand.len()).collect();
        act(&mut g, Action::CastAlternative(mastery));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(zone(&g, bears), Zone::Exile);
        for p in 1..n {
            assert_eq!(g.players[p].hand.len(), hands[p], "seat {p} draws nothing");
        }
        // Snuff Out: 4 life rather than its mana cost.
        let (mut g, snuff) = revealed(n, "Snuff Out", |g| {
            put(g, q, "Grizzly Bears");
        });
        let bears = named(&g, q, "Grizzly Bears")[0];
        assert!(window(&mut g));
        let lands = untapped_lands(&g, 0);
        act(&mut g, Action::CastAlternative(snuff));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(zone(&g, bears), Zone::Graveyard);
        assert_eq!((g.players[0].life, untapped_lands(&g, 0)), (40, lands - 2));
        // Gush: two Islands returned rather than its mana cost.
        let (mut g, gush) = revealed(n, "Gush", |_| {});
        assert!(window(&mut g));
        let islands = named(&g, 0, "Island").len();
        let lands = untapped_lands(&g, 0);
        act(&mut g, Action::CastAlternative(gush));
        run(&mut g, first);
        assert_eq!(named(&g, 0, "Island").len(), islands);
        assert_eq!(untapped_lands(&g, 0), lands - 2);
    }
}

/// CR 601.2b: "If the spell is modal, the player announces the mode choice".
#[test]
fn a_modal_spell_cast_for_lorehold_s_miracle_has_its_mode_chosen() {
    for n in [2, 4] {
        let q = far(n);
        let (mut g, charm) = revealed(n, "Boros Charm", |_| {});
        assert!(window(&mut g));
        let l = ways(&g, charm);
        assert!(l.contains(&Action::CastModal(charm, 0)) && l.contains(&Action::CastModal(charm, 1)));
        assert!(!l.contains(&Action::CastAlternative(charm)), "a mode is chosen");
        let lands = untapped_lands(&g, 0);
        act(&mut g, Action::CastModal(charm, 0));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!((g.players[q].life, untapped_lands(&g, 0)), (36, lands - 2));
    }
}

/// CR 118.9d: "If an alternative cost is being paid to cast a spell, any additional costs, cost
/// increases, and cost reductions that affect that spell are applied to that alternative cost."
#[test]
fn additional_costs_are_paid_with_lorehold_s_miracle() {
    for n in [2, 4] {
        // "As an additional cost to cast this spell, sacrifice a creature."
        let (mut g, rites) = revealed(n, "Village Rites", |g| {
            put(g, 0, "Grizzly Bears");
        });
        let bears = named(&g, 0, "Grizzly Bears")[0];
        assert!(window(&mut g));
        let l = ways(&g, rites);
        assert!(l.contains(&Action::CastWith(rites, bears)));
        assert!(
            !l.contains(&Action::CastAlternative(rites)),
            "not without a sacrifice"
        );
        let (lands, cards) = (untapped_lands(&g, 0), g.players[0].hand.len());
        act(&mut g, Action::CastWith(rites, bears));
        run(&mut g, first);
        assert_eq!(zone(&g, bears), Zone::Graveyard);
        assert_eq!(g.players[0].hand.len(), cards - 1 + 2);
        assert_eq!(untapped_lands(&g, 0), lands - 2);
        // Kicker {1}{B}: "If this spell was kicked, exile target nonland permanent instead."
        let q = far(n);
        let (mut g, tear) = revealed(n, "Tear Asunder", |g| {
            put(g, q, "Grizzly Bears");
        });
        let bears = named(&g, q, "Grizzly Bears")[0];
        assert!(window(&mut g));
        assert_eq!(
            ways(&g, tear),
            vec![Action::CastKicked(tear)],
            "only a creature to aim at"
        );
        let lands = untapped_lands(&g, 0);
        act(&mut g, Action::CastKicked(tear));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(zone(&g, bears), Zone::Exile);
        assert_eq!(untapped_lands(&g, 0), lands - 4, "{{2}} and {{1}}{{B}}");
        // Thalia: noncreature spells cost {1} more.
        let (mut g, bolt) = revealed(n, "Lightning Bolt", |g| {
            put(g, q, "Thalia, Guardian of Thraben");
        });
        assert!(window(&mut g));
        let lands = untapped_lands(&g, 0);
        act(&mut g, Action::CastAlternative(bolt));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!((g.players[q].life, untapped_lands(&g, 0)), (37, lands - 3));
    }
}

/// CR 107.3b: X is 0, as {2} has no {X}.
#[test]
fn x_is_zero_with_lorehold_s_miracle() {
    for n in [2, 4] {
        let (mut g, wastes) = revealed(n, "Secure the Wastes", |_| {});
        assert!(window(&mut g));
        assert_eq!(ways(&g, wastes), vec![Action::CastX(wastes, 0)]);
        let lands = untapped_lands(&g, 0);
        act(&mut g, Action::CastX(wastes, 0));
        run(&mut g, first);
        assert!(tokens(&g, 0, "Warrior").is_empty());
        assert_eq!(untapped_lands(&g, 0), lands - 2);
        // "X can't be 0."
        let (mut g, grind) = revealed(n, "Mind Grind", |_| {});
        assert!(!window(&mut g));
        assert_eq!(zone(&g, grind), Zone::Hand);
        // Kozilek's Command, modal with {X}.
        let (mut g, command) = revealed(n, "Kozilek's Command", |_| {});
        assert!(window(&mut g));
        let modal = ways(&g, command)[0];
        assert!(matches!(modal, Action::CastModal(..)));
        let lands = untapped_lands(&g, 0);
        act(&mut g, modal);
        assert_eq!(g.legal_actions(), vec![Action::Amount(0)]);
        run(&mut g, first);
        assert_eq!(untapped_lands(&g, 0), lands - 2);
    }
}

/// A split card: either half, or both fused (CR 702.102a), each for {2}.
#[test]
fn a_split_card_may_be_cast_either_way_for_lorehold_s_miracle() {
    for n in [2, 4] {
        let q = far(n);
        for way in 0..3 {
            let (mut g, card) = revealed(n, "Wear // Tear", |g| {
                put(g, q, "Sol Ring");
                put(g, q, "Glorious Anthem");
            });
            let ring = named(&g, q, "Sol Ring")[0];
            let anthem = named(&g, q, "Glorious Anthem")[0];
            assert!(window(&mut g));
            let all = [
                Action::CastAlternative(card),
                Action::CastOmen(card),
                Action::CastKicked(card),
            ];
            for a in all {
                assert!(ways(&g, card).contains(&a), "{a:?}");
            }
            let lands = untapped_lands(&g, 0);
            act(&mut g, all[way]);
            run(&mut g, first);
            assert_eq!(untapped_lands(&g, 0), lands - 2, "way {way}");
            assert_eq!(zone(&g, ring) == Zone::Graveyard, way != 1);
            assert_eq!(zone(&g, anthem) == Zone::Graveyard, way != 0);
        }
    }
}

/// CR 113.7a: "Once activated or triggered, an ability exists on the stack independently of its
/// source."
#[test]
fn lorehold_s_miracle_trigger_resolves_without_lorehold() {
    for n in [2, 4] {
        let q = far(n);
        let (mut g, bolt) = revealed(n, "Lightning Bolt", |_| {});
        let lorehold = named(&g, 0, "Lorehold, the Historian")[0];
        let murder = hand(&mut g, q, "Murder");
        while g.pending != Pending::Priority(q) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Cast(murder));
        act(&mut g, Action::Target(obj(lorehold)));
        assert!(window(&mut g));
        assert_eq!(zone(&g, lorehold), Zone::Graveyard);
        act(&mut g, Action::CastAlternative(bolt));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(g.players[q].life, 37);
    }
}

// ----------------------------------------------------------- other granted alternative costs

/// Nissa, Worldsoul Speaker: eight {E} rather than the mana cost. It isn't the evoke, morph, dash or
/// bestow cost.
#[test]
fn a_permanent_cast_for_nissa_s_energy_was_not_cast_for_its_own_alternative_cost() {
    for n in [2, 4] {
        for name in [
            "Shriekmaw",
            "Solitude",
            "Krosan Cloudscraper",
            "Kolaghan, the Storm's Fury",
            "Boon Satyr",
        ] {
            let mut g = multi(n);
            let nissa = put(&mut g, 0, "Nissa, Worldsoul Speaker");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let c = hand(&mut g, 0, name);
            g.players[0].energy = 8;
            let lands = untapped_lands(&g, 0);
            act(&mut g, Action::CastWith(c, nissa));
            run(&mut g, pick(vec![obj(bears)])); // what Shriekmaw destroys
            assert_eq!(zone(&g, c), Zone::Battlefield, "{name}: not evoked");
            assert_eq!(zone(&g, nissa), Zone::Battlefield);
            assert_eq!((g.players[0].energy, untapped_lands(&g, 0)), (0, lands));
            assert!(!g.obj(c).face_down && g.types_of(c).creature, "{name}");
            assert_eq!(g.obj(c).attached_to, None, "{name}: not bestowed");
            advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
            assert_eq!(zone(&g, c), Zone::Battlefield, "{name}: not dashed");
        }
    }
}

/// Web-slinging {G}{W}{U} (CR 702.188a) isn't morph, and morph isn't web-slinging.
#[test]
fn web_slinging_and_a_card_s_own_morph_are_two_ways() {
    for n in [2, 4] {
        for sling in [true, false] {
            let mut g = multi(n);
            let peter = put(&mut g, 0, "Peter Parker // Amazing Spider-Man");
            act(&mut g, Action::Activate(peter, 0)); // "Transform Peter Parker."
            run(&mut g, first);
            for x in g.permanents(0).collect::<Vec<_>>() {
                g.objects[x.0 as usize].tapped = false;
            }
            let bears = put(&mut g, 0, "Grizzly Bears");
            g.objects[bears.0 as usize].tapped = true;
            let akroma = hand(&mut g, 0, "Akroma, Angel of Fury");
            if !sling {
                keep_lands(&mut g, 0, "Mountain", 3); // {3}, not {G}{W}{U}
                let l = g.legal_actions();
                assert!(!l.contains(&Action::CastWith(akroma, bears)));
            }
            let lands = untapped_lands(&g, 0);
            let how = if sling {
                Action::CastWith(akroma, bears)
            } else {
                Action::CastAlternative(akroma)
            };
            act(&mut g, how);
            run(&mut g, first);
            assert_eq!(zone(&g, akroma), Zone::Battlefield);
            assert_eq!(g.obj(akroma).face_down, !sling);
            assert_eq!(zone(&g, bears) == Zone::Hand, sling);
            assert_eq!(untapped_lands(&g, 0), lands - 3);
        }
    }
}

#[test]
fn a_creature_cast_for_fist_of_suns_wasnt_evoked() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Fist of Suns");
        let solitude = hand(&mut g, 0, "Solitude");
        let lands = untapped_lands(&g, 0);
        act(&mut g, Action::CastAlternative(solitude));
        run(&mut g, no_or_first);
        assert_eq!(zone(&g, solitude), Zone::Battlefield);
        assert_eq!(untapped_lands(&g, 0), lands - 5);
    }
}

/// CR 118.9a: the prototype cost is paid, so the Monolith's {0} wasn't.
#[test]
fn a_prototype_cast_doesnt_use_up_darksteel_monolith() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Darksteel Monolith");
        let golem = hand(&mut g, 0, "Cradle Clearcutter");
        let ring = hand(&mut g, 0, "Sol Ring");
        let lands = untapped_lands(&g, 0);
        act(&mut g, Action::CastAlternative(golem));
        run(&mut g, first);
        assert_eq!((g.power(golem), untapped_lands(&g, 0)), (1, lands - 3));
        act(&mut g, Action::CastAlternative(ring));
        run(&mut g, first);
        assert_eq!(untapped_lands(&g, 0), lands - 3, "{{0}}");
    }
}

// ------------------------------------------------------------- draws from an empty library

/// Seat 0 with an empty library and "you can't lose the game" from `card`: a permanent (returned) or
/// an instant, cast.
fn protected(n: usize, card: &str) -> (Game, Option<ObjId>) {
    let mut g = multi(n);
    g.players[0].library.clear();
    if card == "Angel's Grace" {
        let c = hand(&mut g, 0, card);
        cast_with(&mut g, c, first);
        return (g, None);
    }
    let c = put(&mut g, 0, card);
    (g, Some(c))
}

fn whisper(g: &mut Game) {
    let c = hand(g, 0, "Night's Whisper");
    cast_with(g, c, first);
}

fn alive(g: &Game) -> bool {
    !g.is_over() && !g.players[0].lost
}

/// CR 704.5b: "If a player attempted to draw a card from a library with no cards in it since the last
/// time state-based actions were checked, that player loses the game."
#[test]
fn an_old_draw_from_an_empty_library_doesnt_count_once_the_protection_is_gone() {
    for n in [2, 4] {
        for card in ["Platinum Angel", "Herald of Eternal Dawn"] {
            let (mut g, angel) = protected(n, card);
            whisper(&mut g);
            assert!(alive(&g));
            let murder = hand(&mut g, 0, "Murder");
            cast_with(&mut g, murder, pick(vec![obj(angel.unwrap())]));
            assert_eq!(zone(&g, angel.unwrap()), Zone::Graveyard);
            assert!(alive(&g), "{card}: the draws were before the last check");
            whisper(&mut g);
            assert!(g.players[0].lost, "{card}: this one counts");
        }
        let (mut g, _) = protected(n, "Angel's Grace");
        whisper(&mut g);
        advance(&mut g, |g| g.turn > 3 && g.step == Step::Main1);
        assert!(alive(&g), "Angel's Grace");
        advance(&mut g, |g| g.players[0].lost || g.turn > 3 + n as u32);
        assert!(g.players[0].lost, "the next draw step's draw counts");
    }
}

/// CR 704.5a, 704.5c, 704.6c: these look at how things are, not at what happened since the last check.
#[test]
fn no_life_ten_poison_and_commander_damage_still_count_once_the_protection_is_gone() {
    for n in [2, 4] {
        for why in 0..3 {
            for angel in [true, false] {
                let card = if angel { "Platinum Angel" } else { "Angel's Grace" };
                let (mut g, angel) = protected(n, card);
                match why {
                    0 => g.players[0].life = 0,
                    1 => g.players[0].poison = 10,
                    _ => {
                        let bears = put(&mut g, 1, "Grizzly Bears");
                        g.commander_damage_from.push((bears, 0, 21));
                    }
                }
                act(&mut g, Action::PassPriority);
                assert!(alive(&g), "{card} {why}");
                while g.pending != Pending::Priority(0) {
                    assert!(alive(&g));
                    let a = no_or_pass(&g);
                    act(&mut g, a);
                }
                if let Some(x) = angel {
                    let murder = hand(&mut g, 1, "Murder");
                    while g.pending != Pending::Priority(1) {
                        let a = no_or_pass(&g);
                        act(&mut g, a);
                    }
                    act(&mut g, Action::Cast(murder));
                    act(&mut g, Action::Target(obj(x)));
                }
                advance(&mut g, |g| g.is_over() || g.players[0].lost || g.turn > 4);
                assert!(g.players[0].lost && g.turn <= 4, "{card} {why}");
            }
        }
    }
}

fn no_or_pass(g: &Game) -> Action {
    match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => no_or_first(g),
    }
}
