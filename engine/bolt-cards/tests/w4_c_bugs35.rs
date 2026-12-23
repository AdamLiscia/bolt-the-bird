//! Cards push 4, core lane bugs35: rules faults in live cards. Helpers copied from tests/w4_c_cmdr4.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{DISSIDENT_CAST, KESS_CAST, MAX_SEATS, YAWGMOTH_CAST};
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
    game_led_by(n, k, "Bello, Bard of the Brambles")
}

/// `game_with` with `leader` as the commander of players 0 and 2.
fn game_led_by(n: usize, k: usize, leader: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = [leader, "Ms. Bumbleflower"];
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Whether any way to cast `c` is offered.
fn castable(g: &Game, c: ObjId) -> bool {
    g.legal_actions().iter().any(|a| {
        matches!(a, Action::Cast(x) | Action::CastKicked(x) | Action::CastWith(x, _) | Action::CastFlashback(x)
            | Action::CastAlternative(x) | Action::CastModal(x, _) | Action::CastX(x, _) | Action::CastOmen(x) if *x == c)
    })
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && g.obj(x).tapped)
        .count()
}

/// Leaves `p` exactly `n` untapped lands of each basic type.
fn leave_each(g: &mut Game, p: usize, n: usize) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for (i, x) in named(g, p, land).into_iter().enumerate() {
            g.objects[x.0 as usize].tapped = i >= n;
        }
    }
}

fn tap(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].tapped = true;
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// Chooses `targets` in order, then no more; anything else gets the first legal answer.
fn targets(targets: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    let mut targets = targets.into_iter();
    move |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => targets
            .next()
            .map_or(Action::No, |x| Action::Target(Target::Object(x))),
        _ => first(g),
    }
}

/// Declares `attacks` (attacker, player attacked) and stops with priority once blocks are declared.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &(a, q) in attacks {
        let multi = Action::AttackPlayer(a, q);
        let a = if can(g, multi) { multi } else { Action::Attack(a) };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Plays on to the second main phase with no blocks, answering with `f`.
fn to_main2(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Passes, with no blocks, to `p`'s priority in the declare blockers step.
fn to_blocks(g: &mut Game, p: usize) {
    advance(g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(p) && g.items.is_empty()
    });
}

/// The seat counts every test here plays.
fn seats() -> [usize; 2] {
    [2, 4]
}

// ---------------------------------------------------- 1. modal double-faced cards (CR 712.8b)

const PETER: &str = "Peter Parker // Amazing Spider-Man";
const JENNIFER: &str = "Jennifer Walters // The Sensational She-Hulk";
const TCHALLA: &str = "King T'Challa // Black Panther, Hope Enduring";

/// Every scripted card whose layout is `modal_dfc` can cast its back, and no `transform` card can.
#[test]
fn modal_backs_follow_the_layout_in_the_card_data() {
    let cmd = set("CMD").unwrap();
    let (mut modal, mut transform) = (0, 0);
    for name in cmd.supported_names() {
        let c = cmd.index_of(name).unwrap();
        let layout = cmd.oracle_of(c).unwrap().layout.as_str();
        match layout {
            "modal_dfc" => modal += 1,
            "transform" => transform += 1,
            _ => {}
        }
        assert_eq!(cmd.defs[c].modal_back, layout == "modal_dfc", "{name}: {layout}");
    }
    assert!(modal > 0 && transform > 0);
}

/// Each back is cast from hand for its own mana cost, and is that face on the stack and the
/// battlefield, with its own mana value (CR 202.3b).
#[test]
fn a_modal_back_that_also_transforms_is_cast_for_its_own_cost() {
    for n in seats() {
        for (card, back, cost) in [
            (PETER, "Amazing Spider-Man", 4),
            (JENNIFER, "The Sensational She-Hulk", 6),
            (TCHALLA, "Black Panther, Hope Enduring", 6),
        ] {
            supported(card);
            let mut g = multi(n);
            let c = hand(&mut g, 0, card);
            assert!(can(&g, Action::Cast(c)), "{card}: its front");
            act(&mut g, Action::CastModal(c, 1));
            assert_eq!(zone(&g, c), Zone::Stack);
            assert_eq!(g.def_of(c).name, back);
            assert_eq!(tapped_lands(&g, 0), cost, "{back}");
            settle(&mut g);
            assert_eq!(zone(&g, c), Zone::Battlefield);
            assert_eq!(g.def_of(c).name, back);
            assert_eq!(g.def_of(c).cost.mana_value(), cost as u32, "{back}");
            assert!(tokens(&g, 0, "Spider").is_empty(), "Peter Parker never entered");
        }
    }
}

/// With mana for the front only, only the front is offered.
#[test]
fn a_modal_back_needs_its_own_mana() {
    for n in seats() {
        let mut g = multi(n);
        leave_each(&mut g, 0, 0);
        for land in ["Plains", "Plains"] {
            put(&mut g, 0, land);
        }
        let c = hand(&mut g, 0, PETER);
        assert!(can(&g, Action::Cast(c)));
        assert!(!can(&g, Action::CastModal(c, 1)));
        for land in ["Forest", "Island"] {
            put(&mut g, 0, land);
        }
        assert!(can(&g, Action::CastModal(c, 1)), "{{1}}{{G}}{{W}}{{U}}");
    }
}

/// A back face that left the battlefield is its front again, and the front still turns over.
#[test]
fn the_front_still_transforms_and_the_card_is_its_front_elsewhere() {
    for n in seats() {
        let mut g = multi(n);
        let c = hand(&mut g, 0, PETER);
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!(g.def_of(c).name, PETER);
        assert_eq!(tokens(&g, 0, "Spider").len(), 1);
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!(g.def_of(c).name, "Amazing Spider-Man");
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![obj(c)]));
        assert_eq!(zone(&g, c), Zone::Graveyard);
        assert_eq!(g.def_of(c).name, PETER);
    }
}

/// Flash is each face's own: Black Panther can be cast in another player's turn, Amazing
/// Spider-Man can't.
#[test]
fn a_modal_back_keeps_its_own_timing() {
    for n in seats() {
        let mut g = multi(n);
        let (panther, spider) = (hand(&mut g, 1, TCHALLA), hand(&mut g, 1, PETER));
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(1));
        assert!(can(&g, Action::CastModal(panther, 1)));
        assert!(!can(&g, Action::CastModal(spider, 1)));
        assert!(!can(&g, Action::Cast(spider)));
    }
}

/// A `transform` card's back is never cast from hand (CR 712.8).
#[test]
fn a_transforming_back_is_not_cast_from_hand() {
    for n in seats() {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Malevolent Hermit // Benevolent Geist");
        assert!(can(&g, Action::Cast(c)));
        assert!(!can(&g, Action::CastModal(c, 1)));
    }
}

/// A token copy of a modal double-faced permanent with its back face up has that face up too, and
/// both faces (CR 707.8a).
#[test]
fn a_token_copy_of_a_modal_back_has_its_back_face_up() {
    for n in seats() {
        let mut g = multi(n);
        let hulk = put(&mut g, 1, JENNIFER);
        g.objects[hulk.0 as usize].transformed = true;
        let legion = hand(&mut g, 0, "Clone Legion");
        cast_with(&mut g, legion, pick(vec![Target::Player(1)]));
        assert_eq!(tokens(&g, 0, "The Sensational She-Hulk").len(), 1);
        assert!(tokens(&g, 0, JENNIFER).is_empty());
    }
}

// ------------------------- 2. additional costs of a spell cast with a permission (CR 118.8, 601.2f)

const ARTIFACT_TYPE: u8 = 0; // as Muldrotha's action numbers them
const CREATURE_TYPE: u8 = 1;

/// The cards or permanents `Decision::PickOneOf` or `Decision::DiscardCardsForCost` offers.
fn picked(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

/// Seat 0 casts Yawgmoth's Will, with an empty hand and graveyard otherwise.
fn yawgmoth(n: usize) -> Game {
    supported("Yawgmoth's Will");
    let mut g = multi(n);
    g.players[0].hand.clear();
    let will = hand(&mut g, 0, "Yawgmoth's Will");
    cast_with(&mut g, will, first);
    g
}

#[test]
fn kess_casts_village_rites_by_sacrificing_the_creature_chosen() {
    supported("Village Rites");
    for n in seats() {
        let mut g = multi(n);
        let kess = put(&mut g, 0, "Kess, Dissident Mage");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let rites = graveyard(&mut g, 0, "Village Rites");
        let before = g.players[0].hand.len();
        act(&mut g, Action::CastFromGraveyardAs(rites, KESS_CAST));
        let options = picked(&g);
        assert!(options.contains(&bears) && options.contains(&kess) && !options.contains(&theirs));
        act(&mut g, Action::Pick(bears));
        assert_eq!((zone(&g, rites), zone(&g, bears)), (Zone::Stack, Zone::Graveyard));
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before + 2);
        assert_eq!(zone(&g, rites), Zone::Exile, "Kess: exiled instead");
        assert_eq!(zone(&g, kess), Zone::Battlefield);
    }
}

#[test]
fn a_permission_does_not_offer_a_spell_whose_additional_cost_cannot_be_paid() {
    supported("Cathartic Reunion");
    for n in seats() {
        let mut g = yawgmoth(n);
        let rites = graveyard(&mut g, 0, "Village Rites");
        let reunion = graveyard(&mut g, 0, "Cathartic Reunion");
        hand(&mut g, 0, "Plains");
        assert!(
            !can(&g, Action::CastFromGraveyardAs(rites, YAWGMOTH_CAST)),
            "no creature"
        );
        assert!(
            !can(&g, Action::CastFromGraveyardAs(reunion, YAWGMOTH_CAST)),
            "one card"
        );
        put(&mut g, 0, "Grizzly Bears");
        hand(&mut g, 0, "Island");
        assert!(can(&g, Action::CastFromGraveyardAs(rites, YAWGMOTH_CAST)));
        assert!(can(&g, Action::CastFromGraveyardAs(reunion, YAWGMOTH_CAST)));
    }
}

#[test]
fn yawgmoths_will_discards_the_two_cards_chosen_for_cathartic_reunion() {
    for n in seats() {
        let mut g = yawgmoth(n);
        let reunion = graveyard(&mut g, 0, "Cathartic Reunion");
        let cards: Vec<ObjId> = ["Plains", "Island", "Swamp"]
            .into_iter()
            .map(|c| hand(&mut g, 0, c))
            .collect();
        act(&mut g, Action::CastFromGraveyardAs(reunion, YAWGMOTH_CAST));
        assert_eq!(picked(&g).len(), 3);
        assert!(!can(&g, Action::No), "the permission is used: the cast goes on");
        act(&mut g, Action::Pick(cards[0]));
        act(&mut g, Action::Pick(cards[2]));
        settle(&mut g);
        assert_eq!(zone(&g, cards[1]), Zone::Hand, "not chosen");
        assert_eq!(zone(&g, cards[0]), Zone::Exile, "Yawgmoth's Will: exiled instead");
        assert_eq!(zone(&g, cards[2]), Zone::Exile);
        assert_eq!(g.players[0].hand.len(), 1 + 3);
    }
}

#[test]
fn muldrotha_casts_creatures_with_their_additional_costs() {
    supported("Vile Mutilator");
    supported("Lesser Masticore");
    for n in seats() {
        let mut g = multi(n);
        g.players[0].hand.clear();
        let muldrotha = put(&mut g, 0, "Muldrotha, the Gravetide");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let mutilator = graveyard(&mut g, 0, "Vile Mutilator");
        let masticore = graveyard(&mut g, 0, "Lesser Masticore");
        assert!(
            !can(&g, Action::CastFromGraveyardAs(masticore, ARTIFACT_TYPE)),
            "nothing to discard"
        );
        act(&mut g, Action::CastFromGraveyardAs(mutilator, CREATURE_TYPE));
        act(&mut g, Action::Pick(bears));
        settle(&mut g);
        assert_eq!(zone(&g, bears), Zone::Graveyard);
        assert_eq!(zone(&g, muldrotha), Zone::Battlefield);
        assert_eq!(zone(&g, mutilator), Zone::Battlefield);
        let plains = hand(&mut g, 0, "Plains");
        act(&mut g, Action::CastFromGraveyardAs(masticore, ARTIFACT_TYPE));
        settle(&mut g);
        assert_eq!(zone(&g, plains), Zone::Graveyard, "the only card there was");
        assert_eq!(zone(&g, masticore), Zone::Battlefield);
    }
}

/// "Blight 1 or pay {3}": the player chooses which.
#[test]
fn kess_asks_which_way_to_pay_an_or_cost() {
    supported("Bogslither's Embrace");
    for n in seats() {
        for blight in [true, false] {
            let mut g = multi(n);
            let kess = put(&mut g, 0, "Kess, Dissident Mage");
            put(&mut g, 0, "Grizzly Bears");
            let victim = put(&mut g, 1, "Serra Angel");
            let embrace = graveyard(&mut g, 0, "Bogslither's Embrace");
            act(&mut g, Action::CastFromGraveyardAs(embrace, KESS_CAST));
            assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
            act(&mut g, Action::Mode(blight as u8));
            if blight {
                act(&mut g, Action::Pick(kess));
            }
            run(&mut g, pick(vec![obj(victim)]));
            assert_eq!(zone(&g, victim), Zone::Exile);
            assert_eq!(counters(&g, kess), -(blight as i32));
            assert_eq!(tapped_lands(&g, 0), if blight { 2 } else { 5 });
        }
    }
}

/// Kicker is an additional cost too (CR 702.33a).
#[test]
fn a_spell_cast_with_muldrothas_permission_can_be_kicked() {
    supported("Skyclave Relic");
    for n in seats() {
        for kicked in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Muldrotha, the Gravetide");
            let relic = graveyard(&mut g, 0, "Skyclave Relic");
            act(&mut g, Action::CastFromGraveyardAs(relic, ARTIFACT_TYPE));
            act(&mut g, Action::Mode(if kicked { 2 } else { 0 }));
            settle(&mut g);
            let relics = named(&g, 0, "Skyclave Relic").len();
            assert_eq!(relics, if kicked { 3 } else { 1 });
            assert_eq!(tapped_lands(&g, 0), if kicked { 6 } else { 3 });
        }
    }
}

/// Escape's cost is the mana cost and three other cards; the additional cost comes on top.
#[test]
fn underworld_breach_pays_the_additional_cost_as_well() {
    supported("Underworld Breach");
    for n in seats() {
        let mut g = multi(n);
        put(&mut g, 0, "Underworld Breach");
        let rites = graveyard(&mut g, 0, "Village Rites");
        let others: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Plains")).collect();
        assert!(
            !can(&g, Action::CastFromGraveyard(rites)),
            "no creature to sacrifice"
        );
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 0, "Serra Angel");
        let before = g.players[0].hand.len();
        act(&mut g, Action::CastFromGraveyard(rites));
        for &x in &others {
            act(&mut g, Action::Pick(x));
        }
        assert_eq!(picked(&g).len(), 2);
        act(&mut g, Action::Pick(bears));
        settle(&mut g);
        assert_eq!(
            (zone(&g, bears), zone(&g, angel)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!(g.players[0].hand.len(), before + 2);
        assert_eq!(zone(&g, others[0]), Zone::Exile);
    }
}

/// "In addition to paying their other costs": Dawnhand Dissident's counters and the discard.
#[test]
fn dawnhand_dissident_pays_the_additional_cost_as_well() {
    supported("Dawnhand Dissident");
    for n in seats() {
        let mut g = multi(n);
        g.players[0].hand.clear();
        let exiler = put(&mut g, 0, "Dawnhand Dissident");
        let other = put(&mut g, 0, "Dawnhand Dissident");
        let hoof = put(&mut g, 0, "Craterhoof Behemoth");
        let masticore = graveyard(&mut g, 0, "Lesser Masticore");
        act(&mut g, Action::ActivateWith(exiler, 1, hoof)); // blight 2
        run(&mut g, pick(vec![obj(masticore)]));
        act(&mut g, Action::ActivateWith(other, 0, hoof)); // blight 1
        run(&mut g, no_or_first);
        assert_eq!((zone(&g, masticore), counters(&g, hoof)), (Zone::Exile, -3));
        let cast = Action::CastFromGraveyardAs(masticore, DISSIDENT_CAST);
        assert!(!can(&g, cast), "nothing to discard");
        let cards = [hand(&mut g, 0, "Plains"), hand(&mut g, 0, "Island")];
        act(&mut g, cast);
        for _ in 0..3 {
            act(&mut g, Action::Mode(0));
        }
        act(&mut g, Action::Pick(cards[1]));
        settle(&mut g);
        assert_eq!(zone(&g, masticore), Zone::Battlefield);
        assert_eq!(
            (zone(&g, cards[0]), zone(&g, cards[1])),
            (Zone::Hand, Zone::Graveyard)
        );
        assert_eq!(counters(&g, hoof), 0);
    }
}

// ---------- 3. a Treasure sacrificed as a cost doesn't also pay mana (CR 601.2g, 601.2h, 701.21a)

/// A Treasure token for `p`.
fn treasure(g: &mut Game, p: usize) -> ObjId {
    let cmd = set("CMD").unwrap();
    let def = (0..cmd.defs.len())
        .find(|&c| cmd.is_token(c) && cmd.defs[c].name == "Treasure")
        .expect("a Treasure");
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Seat 0 with one untapped Swamp, `k` Treasures, and Deadly Dispute ({1}{B}) in hand.
fn dispute(n: usize, k: usize) -> (Game, ObjId, Vec<ObjId>) {
    supported("Deadly Dispute");
    let mut g = multi(n);
    leave_each(&mut g, 0, 0);
    put(&mut g, 0, "Swamp");
    let treasures = (0..k).map(|_| treasure(&mut g, 0)).collect();
    let c = hand(&mut g, 0, "Deadly Dispute");
    (g, c, treasures)
}

#[test]
fn one_treasure_is_not_both_the_sacrifice_and_the_mana() {
    for n in seats() {
        let (mut g, c, t) = dispute(n, 1);
        assert!(
            !can(&g, Action::CastWith(c, t[0])),
            "{{B}} is all there is without it"
        );
        put(&mut g, 0, "Swamp");
        assert!(can(&g, Action::CastWith(c, t[0])), "two Swamps pay");
        act(&mut g, Action::CastWith(c, t[0]));
        assert_eq!(zone(&g, c), Zone::Stack);
        assert!(!g.permanents(0).any(|x| x == t[0]), "sacrificed");
        assert_eq!(tapped_lands(&g, 0), 25 + 2);
    }
}

#[test]
fn of_two_treasures_one_is_sacrificed_and_the_other_pays() {
    for n in seats() {
        let (mut g, c, t) = dispute(n, 2);
        act(&mut g, Action::CastWith(c, t[0]));
        assert!(!g.permanents(0).any(|x| t.contains(&x)), "both are gone");
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "Deadly Dispute's own");
    }
}

/// The Treasure's mana ability can be activated first: it's then gone, and its mana pays for the
/// spell with another permanent sacrificed.
#[test]
fn a_treasure_tapped_first_pays_and_cannot_be_the_sacrifice() {
    for n in seats() {
        for by_hand in [true, false] {
            let (mut g, c, t) = dispute(n, 1);
            let bears = put(&mut g, 0, "Grizzly Bears");
            if by_hand {
                g.manual_mana[0] = true;
                act(&mut g, Action::TapForMana(t[0], 0));
                g.manual_mana[0] = false;
                assert!(!g.permanents(0).any(|x| x == t[0]));
                assert_eq!(g.players[0].pool.len(), 1);
            }
            assert!(!can(&g, Action::CastWith(c, t[0])));
            act(&mut g, Action::CastWith(c, bears));
            assert_eq!(zone(&g, bears), Zone::Graveyard);
            assert!(!g.permanents(0).any(|x| x == t[0]), "its mana paid");
            assert!(g.players[0].pool.is_empty());
            settle(&mut g);
            assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
        }
    }
}

// ------------------------------------------------------------ 4. Meteor Blast, Comet Storm (CR 601.2c)

/// The numbers `Action::CastX` offers for `c`.
fn xs(g: &Game, c: ObjId) -> Vec<u8> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::CastX(x, n) if x == c => Some(n),
            _ => None,
        })
        .collect()
}

#[test]
fn meteor_blast_with_x_0_has_no_targets() {
    supported("Meteor Blast");
    for n in seats() {
        let mut g = multi(n);
        let bears = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Meteor Blast");
        act(&mut g, Action::CastX(c, 0));
        assert_eq!((zone(&g, c), g.pending), (Zone::Stack, Pending::Priority(0)));
        settle(&mut g);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        assert_eq!(life(&g), vec![40; n]);
        assert_eq!(tapped_lands(&g, 0), 3);
    }
}

#[test]
fn meteor_blast_needs_x_different_targets() {
    for n in seats() {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Meteor Blast");
        assert_eq!(xs(&g, c), (0..=n as u8).collect::<Vec<_>>(), "the players");
        let bears: Vec<ObjId> = (0..12).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
        let all = n as u8 + 12;
        assert_eq!(xs(&g, c).last(), Some(&all));
        act(&mut g, Action::CastX(c, all));
        settle(&mut g);
        assert!(bears.iter().all(|&b| zone(&g, b) == Zone::Graveyard));
        assert_eq!(life(&g), vec![36; n]);
    }
}

#[test]
fn comet_storm_is_kicked_only_as_often_as_there_are_other_targets() {
    supported("Comet Storm");
    for n in seats() {
        let mut g = multi(n);
        let elves: Vec<ObjId> = (0..8).map(|_| put(&mut g, 1, "Llanowar Elves")).collect();
        let c = hand(&mut g, 0, "Comet Storm");
        act(&mut g, Action::CastX(c, 1));
        let most = n as u8 + 8 - 1;
        let kicks: Vec<Action> = (0..=most).map(Action::Amount).collect();
        assert_eq!(g.legal_actions(), kicks, "a target each, more than eight in all");
        act(&mut g, Action::Amount(most));
        settle(&mut g);
        assert!(elves.iter().all(|&e| zone(&g, e) == Zone::Graveyard));
        assert_eq!(life(&g), vec![39; n]);
        assert_eq!(tapped_lands(&g, 0), 3 + most as usize);
    }
}

// ---------------------------------------------------------------- 4. Silverquill's casualty

/// An {X} spell and a modal one have casualty from Silverquill as well: asked once X or the mode is
/// chosen.
#[test]
fn silverquill_gives_x_and_modal_spells_casualty() {
    supported("Silverquill, the Disputant");
    for n in seats() {
        for (name, how) in [("Meteor Blast", None), ("Boros Charm", Some(0))] {
            for casualty in [true, false] {
                let mut g = multi(n);
                let quill = put(&mut g, 0, "Silverquill, the Disputant");
                let bears = put(&mut g, 0, "Grizzly Bears");
                let c = hand(&mut g, 0, name);
                act(
                    &mut g,
                    how.map_or(Action::CastX(c, 1), |m| Action::CastModal(c, m)),
                );
                assert_eq!(
                    g.legal_actions(),
                    vec![Action::Mode(0), Action::Mode(1)],
                    "{name}"
                );
                act(&mut g, Action::Mode(casualty as u8));
                if casualty {
                    assert_eq!(picked(&g).len(), 2);
                    act(&mut g, Action::Pick(bears));
                }
                let q = n - 1;
                run(&mut g, pick(vec![Target::Player(q)]));
                let left = if casualty { 32 } else { 36 };
                assert_eq!(g.players[q].life, left, "{name}");
                assert_eq!(zone(&g, bears) == Zone::Graveyard, casualty);
                assert_eq!(zone(&g, quill), Zone::Battlefield);
            }
        }
    }
}

// ---------------------------------------------------------------- 4. Mai, Scornful Striker

/// "Whenever a player casts a noncreature spell, they lose 2 life": only the one who cast it.
#[test]
fn mai_makes_only_the_caster_lose_life() {
    supported("Mai, Scornful Striker");
    for n in seats() {
        for q in 0..n {
            let mut g = multi(n);
            put(&mut g, 0, "Mai, Scornful Striker");
            while g.pending != Pending::Priority(q) {
                act(&mut g, Action::PassPriority);
            }
            let ritual = hand(&mut g, q, "Dark Ritual");
            cast_with(&mut g, ritual, first);
            let mut want = vec![40; n];
            want[q] -= 2;
            assert_eq!(life(&g), want, "seat {q} cast it");
        }
    }
}
