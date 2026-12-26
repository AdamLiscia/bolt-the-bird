//! Cards push 5, lane meta3: the cards core lane meta3's pieces unlock (src/scripts/w5_meta3.rs).
//! Helpers copied from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::act;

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
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// Player 0 with exactly these lands (no others), two seats unless `n`.
fn with_lands(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for l in lands {
        put(&mut g, 0, l);
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !tapped(g, x))
        .count()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

fn obj(x: ObjId) -> Target {
    Target::Object(x)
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

fn cast(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn can_activate(g: &Game, id: ObjId, n: usize) -> bool {
    g.legal_actions().contains(&Action::Activate(id, n))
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

/// Declares the attackers (at seat 1) and stops with priority in the declare attackers step.
fn attack(g: &mut Game, who: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, 1)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

fn blocks(g: &Game, blocker: ObjId, attacker: ObjId) -> bool {
    g.legal_actions().contains(&Action::Block { blocker, attacker })
}

// ---- two-color target filters ----

#[test]
fn deathmark_destroys_only_a_green_or_white_creature() {
    let mut g = with_lands(2, &["Swamp"]);
    let elf = put(&mut g, 1, "Llanowar Elves");
    let lion = put(&mut g, 1, "Savannah Lions");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let c = hand(&mut g, 0, "Deathmark");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&elf) && t.contains(&lion), "{t:?}");
    assert!(!t.contains(&dragon), "red");
    act(&mut g, Action::Target(obj(lion)));
    run(&mut g, first);
    assert_eq!(zone(&g, lion), Zone::Graveyard);
    assert_eq!(zone(&g, elf), Zone::Battlefield);
}

#[test]
fn celestial_purge_exiles_a_black_or_red_permanent() {
    let mut g = with_lands(2, &["Plains", "Plains"]);
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let arena = put(&mut g, 1, "Phyrexian Arena");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Celestial Purge");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&dragon) && t.contains(&arena), "{t:?}");
    assert!(!t.contains(&elf));
    act(&mut g, Action::Target(obj(arena)));
    run(&mut g, first);
    assert_eq!(zone(&g, arena), Zone::Exile);
}

#[test]
fn terminal_criticism_destroys_a_blue_or_red_creature_or_planeswalker() {
    let mut g = with_lands(2, &["Swamp", "Swamp"]);
    let jace = walker(&mut g, 1, "Jace, the Mind Sculptor", 3);
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Terminal Criticism");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&jace) && t.contains(&dragon), "{t:?}");
    assert!(!t.contains(&elf));
    act(&mut g, Action::Target(obj(jace)));
    run(&mut g, first);
    assert_eq!(zone(&g, jace), Zone::Graveyard);
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn precise_redaction_counters_only_a_white_or_black_spell() {
    // Lands put just before each spell, so each pays with its own.
    let mut g = with_lands(2, &["Mountain"]);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let murder = hand(&mut g, 0, "Murder");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Precise Redaction");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    for _ in 0..3 {
        put(&mut g, 0, "Swamp");
    }
    act(&mut g, Action::Cast(murder));
    act(&mut g, Action::Target(obj(bears)));
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Island");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&murder), "{t:?}");
    assert!(!t.contains(&bolt), "red");
    act(&mut g, Action::Target(obj(murder)));
    run(&mut g, first);
    assert_eq!(zone(&g, murder), Zone::Graveyard);
    assert_eq!(zone(&g, bears), Zone::Battlefield, "Murder was countered");
    assert_eq!(life(&g)[1], 37, "the Bolt resolved");
}

#[test]
fn essence_burn_exiles_a_planeswalker_or_creature_it_kills() {
    let mut g = with_lands(2, &["Mountain", "Mountain", "Mountain", "Mountain"]);
    let lili = walker(&mut g, 1, "Liliana of the Veil", 3);
    let elf = put(&mut g, 1, "Llanowar Elves");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let c = hand(&mut g, 0, "Essence Burn");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&lili) && t.contains(&elf), "{t:?}");
    assert!(!t.contains(&dragon), "red");
    act(&mut g, Action::Target(obj(lili)));
    run(&mut g, first);
    assert_eq!(
        zone(&g, lili),
        Zone::Exile,
        "a planeswalker that would die is exiled"
    );
    let c = hand(&mut g, 0, "Essence Burn");
    cast(&mut g, c, pick(vec![obj(elf)]));
    assert_eq!(zone(&g, elf), Zone::Exile);
}

#[test]
fn get_out_counters_a_creature_spell_or_returns_one_or_two_of_yours() {
    let mut g = with_lands(2, &["Forest", "Forest"]);
    let spell = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Get Out");
    act(&mut g, Action::Cast(spell));
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Island");
    act(&mut g, Action::CastModal(c, 0));
    act(&mut g, Action::Target(obj(spell)));
    run(&mut g, first);
    assert_eq!(zone(&g, spell), Zone::Graveyard, "countered");

    let mut g = with_lands(2, &["Island", "Island"]);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let arena = put(&mut g, 0, "Phyrexian Arena");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Get Out");
    act(&mut g, Action::CastModal(c, 1));
    let t = object_targets(&g);
    assert!(t.contains(&bears) && t.contains(&arena), "{t:?}");
    assert!(!t.contains(&theirs), "you don't own it");
    act(&mut g, Action::Target(obj(bears)));
    assert!(!object_targets(&g).contains(&bears), "two different targets");
    act(&mut g, Action::Target(obj(arena)));
    run(&mut g, first);
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!(zone(&g, arena), Zone::Hand);
}

// ---- discard, counter, draw ----

#[test]
fn duress_takes_only_a_noncreature_nonland_card_four_seats() {
    let mut g = with_lands(4, &["Swamp"]);
    let bears = hand(&mut g, 2, "Grizzly Bears");
    let land = hand(&mut g, 2, "Plains");
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    let seat1 = hand_len(&g, 1);
    let c = hand(&mut g, 0, "Duress");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(2)));
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::PickDiscard { .. })) {
            let l = g.legal_actions();
            assert!(l.contains(&Action::Pick(bolt)), "{l:?}");
            assert!(
                !l.contains(&Action::Pick(bears)) && !l.contains(&Action::Pick(land)),
                "{l:?}"
            );
        }
        first(g)
    });
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!(hand_len(&g, 1), seat1, "only the target");

    // Only creatures and lands: nothing to choose.
    let mut g = with_lands(2, &["Swamp"]);
    let bears = hand(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Duress");
    cast(&mut g, c, first);
    assert_eq!(zone(&g, bears), Zone::Hand);
}

#[test]
fn no_more_lies_exiles_the_spell_unless_three_is_paid() {
    let mut g = with_lands(2, &["Forest", "Forest"]);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "No More Lies");
    act(&mut g, Action::Cast(bears));
    put(&mut g, 0, "Plains");
    put(&mut g, 0, "Island");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(bears)));
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::PayOrCountered { .. })) {
            Action::No
        } else {
            first(g)
        }
    });
    assert_eq!(
        zone(&g, bears),
        Zone::Exile,
        "exiled instead of its owner's graveyard"
    );

    // Paid: it resolves.
    let mut g = with_lands(2, &["Forest", "Forest"]);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "No More Lies");
    act(&mut g, Action::Cast(bears));
    for l in ["Plains", "Island", "Forest", "Forest", "Forest"] {
        put(&mut g, 0, l);
    }
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(bears)));
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::PayOrCountered { .. })) {
            Action::Yes
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(untapped_lands(&g, 0), 0, "three paid");
}

#[test]
fn quantum_riddler_draws_one_more_with_one_or_fewer_cards_in_hand() {
    let mut g = with_lands(2, &["Island", "Island", "Island", "Island", "Island"]);
    for _ in 0..hand_len(&g, 0) {
        let x = g.players[0].hand[0];
        g.objects[x.0 as usize].zone = Zone::Graveyard;
        g.players[0].hand.remove(0);
    }
    let c = hand(&mut g, 0, "Quantum Riddler");
    cast(&mut g, c, first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(hand_len(&g, 0), 2, "its enters draw, with no cards in hand: two");

    // Divination with nothing else in hand: the first draw is two, the second one.
    let mut g = with_lands(2, &["Island", "Island", "Island"]);
    for _ in 0..hand_len(&g, 0) {
        let x = g.players[0].hand[0];
        g.objects[x.0 as usize].zone = Zone::Graveyard;
        g.players[0].hand.remove(0);
    }
    put(&mut g, 0, "Quantum Riddler");
    let c = hand(&mut g, 0, "Divination");
    cast(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), 3, "draw two becomes three");

    // Two cards in hand: unchanged.
    let mut g = with_lands(2, &["Island", "Island", "Island"]);
    put(&mut g, 0, "Quantum Riddler");
    let before = hand_len(&g, 0);
    assert!(before >= 2);
    let c = hand(&mut g, 0, "Divination");
    cast(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), before + 2);

    // An opponent's Riddler does nothing for you.
    let mut g = with_lands(2, &["Island", "Island", "Island"]);
    for _ in 0..hand_len(&g, 0) {
        let x = g.players[0].hand[0];
        g.objects[x.0 as usize].zone = Zone::Graveyard;
        g.players[0].hand.remove(0);
    }
    put(&mut g, 1, "Quantum Riddler");
    let c = hand(&mut g, 0, "Divination");
    cast(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), 2);
}

/// The ruling: Riddler applies to the whole instruction first ("draw two" becomes three), then
/// Alhammarret's Archive doubles each card's draw: six.
#[test]
fn quantum_riddler_applies_before_the_archive_doubles() {
    let mut g = with_lands(2, &["Island", "Island", "Island"]);
    while let Some(x) = g.players[0].hand.pop() {
        g.objects[x.0 as usize].zone = Zone::Graveyard;
    }
    put(&mut g, 0, "Quantum Riddler");
    put(&mut g, 0, "Alhammarret's Archive");
    let c = hand(&mut g, 0, "Divination");
    cast(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), 6);
}

#[test]
fn no_more_lies_asks_the_spells_controller_four_seats() {
    let mut g = game_with(4, 1);
    act(&mut g, Action::PassPriority); // seat 0
    act(&mut g, Action::PassPriority); // seat 1
    assert_eq!(g.pending, Pending::Priority(2));
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(0)));
    act(&mut g, Action::PassPriority); // seat 2
    act(&mut g, Action::PassPriority); // seat 3
    assert_eq!(g.pending, Pending::Priority(0));
    let c = hand(&mut g, 0, "No More Lies");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(bolt)));
    let mut asked = None;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::PayOrCountered { .. })) {
            asked = Some(g.pending);
            return Action::No;
        }
        first(g)
    });
    assert_eq!(
        asked,
        Some(Pending::Decide(2)),
        "the spell's controller pays or not"
    );
    assert_eq!(zone(&g, bolt), Zone::Exile);
    assert_eq!(life(&g)[0], 40);
}

// ---- mass destruction, combat ----

#[test]
fn split_up_destroys_all_tapped_or_all_untapped_creatures() {
    let mut g = with_lands(2, &["Plains", "Plains", "Plains"]);
    let tapped_one = put(&mut g, 1, "Grizzly Bears");
    g.objects[tapped_one.0 as usize].tapped = true;
    let untapped_one = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Split Up");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, tapped_one), Zone::Graveyard);
    assert_eq!(zone(&g, untapped_one), Zone::Battlefield);

    let mut g = with_lands(2, &["Plains", "Plains", "Plains"]);
    let tapped_one = put(&mut g, 1, "Grizzly Bears");
    g.objects[tapped_one.0 as usize].tapped = true;
    let untapped_one = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Split Up");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, first);
    assert_eq!(zone(&g, tapped_one), Zone::Battlefield);
    assert_eq!(zone(&g, untapped_one), Zone::Graveyard);
}

#[test]
fn endbringer_stops_a_creature_attacking_or_blocking_this_turn() {
    let mut g = with_lands(2, &[]);
    put(&mut g, 0, "Sol Ring");
    let e = put(&mut g, 0, "Endbringer");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    activate(&mut g, e, 1, pick(vec![obj(theirs)]));
    assert!(tapped(&g, e));
    attack(&mut g, &[mine]);
    // No legal block: the declaration is skipped.
    advance(&mut g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::Main2
    });
    assert!(!blocks(&g, theirs, mine), "it can't block this turn");
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 38, "unblocked");

    // {T}: 1 damage to any target; {C}{C}, {T}: draw.
    let mut g = with_lands(2, &[]);
    put(&mut g, 0, "Sol Ring");
    let e = put(&mut g, 0, "Endbringer");
    activate(&mut g, e, 0, |_| Action::Target(Target::Player(1)));
    assert_eq!(life(&g)[1], 39);
    let mut g = with_lands(2, &[]);
    put(&mut g, 0, "Sol Ring");
    let e = put(&mut g, 0, "Endbringer");
    let before = hand_len(&g, 0);
    activate(&mut g, e, 2, first);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn endbringer_target_cant_attack_on_its_turn() {
    let mut g = with_lands(2, &[]);
    put(&mut g, 0, "Sol Ring");
    let e = put(&mut g, 0, "Endbringer");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    // On seat 1's turn, in their upkeep: their creature can't attack.
    advance(&mut g, |g| {
        g.active == 1 && g.step == Step::Upkeep && g.pending == Pending::Priority(1)
    });
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    activate(&mut g, e, 1, pick(vec![obj(theirs)]));
    assert!(tapped(&g, e));
    assert!(
        g.cant_attack_until.iter().any(|t| t.0 == theirs),
        "{:?} turn {}",
        g.cant_attack_until,
        g.turn
    );
    advance(&mut g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(1)) || g.step == Step::Main2
    });
    let l = g.legal_actions();
    assert!(
        !l.iter()
            .any(|a| matches!(a, Action::Attack(x) | Action::AttackPlayer(x, _) if *x == theirs)),
        "{l:?} {:?} turn {}",
        g.cant_attack_until,
        g.turn
    );
}

#[test]
fn brazen_borrower_blocks_only_fliers_and_petty_theft_bounces() {
    let mut g = with_lands(2, &["Island", "Island"]);
    let arena = put(&mut g, 1, "Phyrexian Arena");
    let c = hand(&mut g, 0, "Brazen Borrower // Petty Theft");
    act(&mut g, Action::CastOmen(c));
    let t = object_targets(&g);
    assert!(t.contains(&arena), "{t:?}");
    act(&mut g, Action::Target(obj(arena)));
    run(&mut g, first);
    assert_eq!(zone(&g, arena), Zone::Hand);
    assert_eq!(zone(&g, c), Zone::Exile, "on an adventure");

    // Seat 1 attacks with a flier and a ground creature: it can block only the flier.
    let mut g = with_lands(2, &[]);
    let b = put(&mut g, 0, "Brazen Borrower // Petty Theft");
    let angel = put(&mut g, 1, "Serra Angel");
    let bears = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
    act(&mut g, Action::Attack(angel));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(0)));
    assert!(blocks(&g, b, angel));
    assert!(!blocks(&g, b, bears));
}

// ---- statics ----

#[test]
fn lord_of_atlantis_pumps_every_other_merfolk() {
    let mut g = with_lands(2, &[]);
    let lord = put(&mut g, 0, "Lord of Atlantis");
    let mine = put(&mut g, 0, "Merfolk Looter");
    let theirs = put(&mut g, 1, "Silvergill Adept");
    let bears = put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(lord), g.toughness(lord)), (2, 2), "not itself");
    assert_eq!((g.power(mine), g.toughness(mine)), (2, 2));
    assert_eq!((g.power(theirs), g.toughness(theirs)), (3, 2), "anyone's Merfolk");
    assert!(g.keywords(theirs).has(Keywords::ISLANDWALK));
    assert!(!g.keywords(lord).has(Keywords::ISLANDWALK));
    assert_eq!(g.power(bears), 2);
}

#[test]
fn illness_in_the_ranks_shrinks_every_creature_token() {
    let mut g = with_lands(2, &[]);
    put(&mut g, 0, "Illness in the Ranks");
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.types.creature && d.power == 2 && d.toughness == 2)
        .expect("a 2/2 creature token");
    let mine = g.add_card(0, def, Zone::Battlefield);
    let theirs = g.add_card(1, def, Zone::Battlefield);
    let bears = put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(mine), g.toughness(mine)), (1, 1));
    assert_eq!((g.power(theirs), g.toughness(theirs)), (1, 1));
    assert_eq!(g.power(bears), 2, "not a token");
}

#[test]
fn plague_engineer_shrinks_the_chosen_type_opponents_control() {
    let mut g = with_lands(2, &["Swamp", "Swamp", "Swamp"]);
    let mine = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let other = put(&mut g, 1, "Elvish Visionary");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Plague Engineer");
    cast(&mut g, c, |g| match &g.decision {
        Some(Decision::ChooseCreatureType { options, .. }) => {
            let i = options
                .iter()
                .position(|o| o == "Elf")
                .expect("an opponent's Elf can be named");
            Action::Mode(i as u8)
        }
        _ => first(g),
    });
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(zone(&g, theirs), Zone::Graveyard, "a 1/1 Elf");
    assert_eq!(zone(&g, other), Zone::Graveyard, "a 1/1 Elf");
    assert_eq!(g.power(bears), 2);
    assert_eq!(g.power(mine), 2, "yours aren't");
}

#[test]
fn sphinx_of_the_final_word_your_instants_cant_be_countered() {
    let mut g = with_lands(2, &["Mountain"]);
    put(&mut g, 0, "Sphinx of the Final Word");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let counter = hand(&mut g, 0, "Counterspell");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Island");
    act(&mut g, Action::Cast(counter));
    act(&mut g, Action::Target(obj(bolt)));
    run(&mut g, first);
    assert_eq!(life(&g)[1], 37, "the Bolt resolved");

    // A creature spell still can be.
    let mut g = with_lands(2, &["Forest", "Forest"]);
    put(&mut g, 0, "Sphinx of the Final Word");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let counter = hand(&mut g, 0, "Counterspell");
    act(&mut g, Action::Cast(bears));
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Island");
    act(&mut g, Action::Cast(counter));
    act(&mut g, Action::Target(obj(bears)));
    run(&mut g, first);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

#[test]
fn choke_keeps_islands_tapped_in_their_controllers_untap_step() {
    let mut g = with_lands(2, &[]);
    put(&mut g, 0, "Choke");
    let island = put(&mut g, 1, "Island");
    let plains = put(&mut g, 1, "Plains");
    let mine = put(&mut g, 0, "Island");
    for x in [island, plains, mine] {
        g.objects[x.0 as usize].tapped = true;
    }
    advance(&mut g, |g| g.active == 1 && g.step == Step::Upkeep);
    assert!(tapped(&g, island), "Choke");
    assert!(!tapped(&g, plains));
    advance(&mut g, |g| g.active == 0 && g.step == Step::Upkeep);
    assert!(tapped(&g, mine), "yours too");
}

// ---- look, cast triggers ----

#[test]
fn ancient_stirrings_takes_a_colorless_card() {
    let mut g = with_lands(2, &["Forest"]);
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let c = hand(&mut g, 0, "Ancient Stirrings");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(ring)) {
            assert!(!l.contains(&Action::Pick(bears)), "green");
            return Action::Pick(ring);
        }
        first(g)
    });
    assert_eq!(zone(&g, ring), Zone::Hand);
    assert_eq!(zone(&g, bears), Zone::Library);
}

#[test]
fn questing_druid_grows_on_white_blue_black_or_red_spells_once() {
    let mut g = with_lands(2, &["Mountain", "Forest", "Swamp", "Mountain"]);
    let d = put(&mut g, 0, "Questing Druid // Seek the Beast");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast(&mut g, bolt, |_| Action::Target(Target::Player(1)));
    assert_eq!(counters(&g, d), 1);
    let growth = hand(&mut g, 0, "Giant Growth");
    cast(&mut g, growth, pick(vec![obj(d)]));
    assert_eq!(counters(&g, d), 1, "green");

    // Seek the Beast: two exiled, playable.
    let mut g = with_lands(2, &["Mountain", "Mountain"]);
    let c = hand(&mut g, 0, "Questing Druid // Seek the Beast");
    let lib = g.players[0].library.len();
    act(&mut g, Action::CastOmen(c));
    run(&mut g, first);
    assert_eq!(g.players[0].library.len(), lib - 2);
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn pick_your_poison_each_opponent_sacrifices_a_flier_four_seats() {
    let mut g = with_lands(4, &["Forest"]);
    let angel = put(&mut g, 2, "Serra Angel");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let birds = put(&mut g, 3, "Birds of Paradise");
    let mine = put(&mut g, 0, "Serra Angel");
    let seat1 = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Pick Your Poison");
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, first);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    assert_eq!(zone(&g, birds), Zone::Graveyard);
    assert_eq!(zone(&g, bears), Zone::Battlefield, "no flying");
    assert_eq!(zone(&g, seat1), Zone::Battlefield);
    assert_eq!(zone(&g, mine), Zone::Battlefield, "opponents only");

    // Seat 2 with two fliers chooses which.
    let mut g = with_lands(4, &["Forest"]);
    let angel = put(&mut g, 2, "Serra Angel");
    let birds = put(&mut g, 2, "Birds of Paradise");
    let c = hand(&mut g, 0, "Pick Your Poison");
    act(&mut g, Action::CastModal(c, 2));
    let mut asked = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(birds)) {
            asked.push(g.pending);
            assert!(l.contains(&Action::Pick(angel)));
            return Action::Pick(birds);
        }
        first(g)
    });
    assert_eq!(asked, vec![Pending::Decide(2)]);
    assert_eq!(zone(&g, birds), Zone::Graveyard);
    assert_eq!(zone(&g, angel), Zone::Battlefield);

    let mut g = with_lands(2, &["Forest"]);
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Pick Your Poison");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

#[test]
fn eidolon_of_the_great_revel_hits_whoever_casts_a_small_spell_four_seats() {
    let mut g = with_lands(
        4,
        &[
            "Mountain", "Mountain", "Island", "Island", "Island", "Island", "Island",
        ],
    );
    put(&mut g, 2, "Eidolon of the Great Revel");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast(&mut g, bolt, |_| Action::Target(Target::Player(3)));
    assert_eq!(life(&g), vec![38, 40, 40, 37], "the caster takes 2");
    // Mana value 4 or more: nothing.
    let big = hand(&mut g, 0, "Tolarian Terror");
    let before = life(&g);
    cast(&mut g, big, first);
    assert_eq!(life(&g)[0], before[0]);

    // An X spell's mana value includes X: X = 1 is 2, X = 3 is 4.
    let mut g = with_lands(2, &["Plains", "Plains", "Plains", "Plains", "Plains", "Plains"]);
    put(&mut g, 1, "Eidolon of the Great Revel");
    let c = hand(&mut g, 0, "Secure the Wastes");
    act(&mut g, Action::CastX(c, 1));
    run(&mut g, first);
    assert_eq!(life(&g)[0], 38);
    let c = hand(&mut g, 0, "Secure the Wastes");
    act(&mut g, Action::CastX(c, 3));
    run(&mut g, first);
    assert_eq!(life(&g)[0], 38, "mana value 4");
}

#[test]
fn the_wondrous_wasp_taps_and_strips_abilities_while_it_stays() {
    let mut g = with_lands(2, &["Island", "Island"]);
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "The Wondrous Wasp");
    cast(&mut g, c, pick(vec![obj(angel)]));
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert!(tapped(&g, angel));
    assert!(!g.keywords(angel).has(Keywords::FLYING), "lost its abilities");
    assert!(!g.keywords(angel).has(Keywords::VIGILANCE));
    // The Wasp leaves: the angel has them again.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    put(&mut g, 0, "Mountain");
    cast(&mut g, bolt, pick(vec![obj(c)]));
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert!(g.keywords(angel).has(Keywords::FLYING));
}

#[test]
fn every_lane_w5_meta3_card_is_supported() {
    for name in bolt_cards::scripts::W5_META3_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Firespout: [needs:choice] "if {R} was spent": a flexible source paying {R/G} makes either color as its
    //   controller chooses; the engine's spent-colors answer takes the most colors, not the player's choice.
    // Skullcrack, Impractical Joke: [needs:other] "damage can't be prevented this turn" (every prevention site).
    // Harbinger of the Seas: [needs:other] "Nonbasic lands are Islands" — Blood Moon's Mountain is wired into
    //   mana, subtypes and abilities in many places; an Island version is a lane of its own.
}

/// Only this lane's cards use core lane meta3's pieces (`W5cMeta3Ext`, its effects, filters,
/// scopes, picks and cast trigger).
#[test]
fn only_lane_w5_meta3_cards_use_the_meta3_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_META3_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_meta3 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.omen,
                    f.loyalty_abilities
                );
                s.contains("W5cMeta3") || s.contains("w5c_meta3: C")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()) || d.name == "Fanged Flames", // w5_mod3
                "{} uses lane meta3's pieces",
                d.name
            );
        }
    }
}
