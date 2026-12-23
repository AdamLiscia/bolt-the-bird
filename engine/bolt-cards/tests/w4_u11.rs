//! Cards push 4, lane U11. Scripts in src/scripts/w4_u11.rs. Helpers from handoff/push4/test_helpers.rs.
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

/// The top card of `p`'s library.
fn top(g: &Game, p: usize) -> ObjId {
    *g.players[p].library.last().unwrap()
}

fn set_tapped(g: &mut Game, x: ObjId, tapped: bool) {
    g.objects[x.0 as usize].tapped = tapped;
}

/// The first of `want` that's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Seat 0 attacks seat `q` with `attackers` (no blocks), to the second main phase; `f` answers
/// triggers and decisions.
fn strike(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    for &a in attackers {
        let attack = if g.n_players() > 2 {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, attack);
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Passes priority around until seat `p` has it (the stack is empty before that).
fn priority_to(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

fn activate(g: &mut Game, x: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(x, n));
    run(g, f);
}

#[test]
fn every_lane_w4_u11_card_is_supported() {
    for name in bolt_cards::scripts::W4_U11_SCRIPTED {
        supported(name);
    }
    // Parked: what each card needs.
    // Jhoira's Familiar: [needs:cost] historic spells costing {1} less — no discount reads historic
    // Innkeeper's Talent: [needs:counters] ward for your permanents with counters on them — and doubling every kind of counter on permanents and players
    // Fling: [needs:count] damage from the spell equal to the sacrificed creature's power — ExtraDealsDamageEqualPower makes the creature the source of the damage
    // Tarrian's Soulcleaver: [needs:keyword-trigger] "another artifact or creature is put into a graveyard" — two triggers would count an artifact creature twice
    // Insidious Roots: [needs:token=0/1 green Plant][needs:keyword-trigger] "one or more creature cards leave your graveyard"
    // The Grey Havens: [needs:other] mana of the colors among legendary creature cards in your graveyard
    // The Reality Chip: [needs:zone-cast] playing from the top of your library only while attached to a creature
    // Nicol Bolas, Dragon-God: [needs:copy][needs:choice] all loyalty abilities of other planeswalkers — and exiling a card from hand or a permanent, each opponent's choice
    // Tippy-Toe, Terrific Partner: [needs:other] an additional Food per effect — trap: tokens_plus_one adds one for each token
    // Blacksmith's Skill: [needs:branch] +2/+2 if the target is an artifact creature — PumpIfSubtype checks a subtype only
    // Renata, Called to the Hunt: [needs:count] power equal to your devotion to green
    // Power Depot: [needs:counters][needs:other] modular — and restricted mana of any color beside an unrestricted {C}
    // Splash Portal: [needs:branch] draw a card if the returned creature is a Bird, Frog, Otter, or Rat
    // Split Up: [needs:other] destroying all tapped or all untapped creatures
    // Fomori Vault: [needs:count] looking at as many cards as you control artifacts
    // Party Thrasher: [needs:zone-cast][needs:cost] convoke for noncreature spells cast from exile — and choosing one of two exiled cards to play
    // One Ring to Rule Them All: [needs:count] mill equal to your Ring-bearer's power — and life loss per creature card in each opponent's graveyard
    // Hydra's Growth: [needs:counters] doubling the +1/+1 counters on the enchanted creature — DoubleCounters takes only target slots
    // Paladin Class: [needs:cost][needs:count] a tax on spells only (opp_tax_your_turn taxes abilities too) — and +1/+1 for each other attacker
    // Campsite Cuisine: [needs:choice][needs:branch] sacrificing X Foods on resolution, then X targets
    // Engulf the Shore: [needs:count] returning all creatures with toughness at most your Islands
    // Vorpal Sword: [needs:other] an Equipment gaining "that player loses the game" until end of turn
    // Spiteful Banditry: [needs:count] an enters trigger dealing the permanent's own X to each creature — DamageX reads only a spell's or ability's X
    // Golgari Grave-Troll: [needs:counters] entering with a counter for each creature card in your graveyard — and removing a +1/+1 counter to regenerate
    // Witch-king of Angmar: [needs:keyword-trigger] each opponent sacrificing a creature that dealt combat damage to you
    // Ulvenwald Tracker: [needs:other] two targets that must differ with different filters — lp_pd_pair has no "just different" relation
    // Caduceus, Staff of Hermes: [needs:branch] a life-total condition on a granted "prevent all damage"
    // Thorin, King of Durin's Folk: [needs:count] +1/+0 for each artifact token — no such Scale
    // Royal Treatment: [needs:token=royal_role] ready once merged
    // Kozilek's Unsealing: [needs:branch] a creature-spell trigger by the spell's mana value
    // Infiltration Lens: [needs:keyword-trigger] "equipped creature becomes blocked by a creature", once per blocker
    // Elspeth Conquers Death: [needs:cost][needs:counters] a noncreature tax until your next turn — and a counter of the card's kind on what returns
    // Crystal Skull, Isu Spyglass: [needs:zone-cast] playing only historic cards from the top of your library
    // Chainsaw: [needs:keyword-trigger][needs:counters] "one or more creatures die", anyone's — and rev counters
    // Breaker of Creation: [needs:count] life for each colorless permanent you control
    // Nyxborn Hydra: [needs:cost][needs:count] bestow with {X} — and a bonus for each counter on the Aura
    // Ori, Plate Stacker: [needs:count] life for each permanent destroyed
    // Monstrous Rage: [needs:token=monster_role] ready once merged
    // Koth, Fire of Resistance: [needs:keyword-trigger] an emblem trigger for a Mountain entering — SubtypeYouControlEnters checks permanents only
    // Koll, the Forgemaster: [needs:branch] "if it was enchanted or equipped" about a creature that died
}

// ---- Instants and sorceries ----

#[test]
fn shore_up_pumps_protects_and_untaps_your_creature() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    set_tapped(&mut g, mine, true);
    let c = hand(&mut g, 0, "Shore Up");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![mine]);
    assert_ne!(mine, theirs);
    run(&mut g, pick(vec![obj(mine)]));
    assert_eq!(pt(&g, mine), (3, 3));
    assert!(g.keywords(mine).has(Keywords::HEXPROOF) && !g.obj(mine).tapped);
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, mine), (2, 2), "until end of turn");
    assert!(!g.keywords(mine).has(Keywords::HEXPROOF));
}

#[test]
fn supernatural_stamina_returns_the_creature_tapped() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Supernatural Stamina");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(pt(&g, b), (4, 2));
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert!(g.obj(b).tapped);
    assert_eq!(pt(&g, b), (2, 2), "a new object");
    // Only once: the new object doesn't have the ability.
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}

#[test]
fn pyretic_ritual_makes_three_red_from_two_lands() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Mountain");
    put(&mut g, 0, "Mountain");
    let c = hand(&mut g, 0, "Pyretic Ritual");
    let three = hand(&mut g, 0, "Molten Gatekeeper");
    assert!(!can(&g, Action::Cast(three)));
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    act(&mut g, Action::Cast(three));
    settle(&mut g);
    assert_eq!(g.obj(three).zone, Zone::Battlefield);
}

#[test]
fn songs_of_the_damned_counts_creature_cards_in_your_graveyard() {
    for (n, enough) in [(2, false), (3, true)] {
        let mut g = game_with(2, 0);
        put(&mut g, 0, "Swamp");
        put(&mut g, 1, "Grizzly Bears");
        for _ in 0..n {
            graveyard(&mut g, 0, "Grizzly Bears");
        }
        graveyard(&mut g, 0, "Shock");
        graveyard(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Songs of the Damned");
        let murder = hand(&mut g, 0, "Murder");
        assert!(!can(&g, Action::Cast(murder)));
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!(can(&g, Action::Cast(murder)), enough, "{n} creature cards");
    }
}

#[test]
fn archmages_charm_counters_draws_or_steals_at_four_seats() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Archmage's Charm");
    let before: Vec<usize> = (0..4).map(|p| lib(&g, p)).collect();
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![Target::Player(2)]));
    let drew: Vec<usize> = (0..4).map(|p| before[p] - lib(&g, p)).collect();
    assert_eq!(drew, [0, 0, 2, 0], "the third player draws");

    for _ in 0..3 {
        put(&mut g, 0, "Island");
    }
    let elves = put(&mut g, 2, "Llanowar Elves");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Archmage's Charm");
    act(&mut g, Action::CastModal(c, 2));
    let on = object_targets(&g);
    assert!(on.contains(&elves) && !on.contains(&bears));
    assert!(on.iter().all(|&x| !g.types_of(x).land));
    run(&mut g, pick(vec![obj(elves)]));
    assert_eq!((g.obj(elves).controller, g.obj(bears).controller), (0, 2));

    let mut g = game2();
    let div = hand(&mut g, 0, "Divination");
    let c = hand(&mut g, 0, "Archmage's Charm");
    let l = lib(&g, 0);
    act(&mut g, Action::Cast(div));
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![obj(div)]));
    assert_eq!((g.obj(div).zone, lib(&g, 0)), (Zone::Graveyard, l), "countered");
}

#[test]
fn gods_willing_protects_from_the_chosen_color_and_scries() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gods Willing");
    let t = top(&g, 0);
    cast_with(
        &mut g,
        c,
        prefer(vec![Action::Target(obj(b)), Action::Mode(3), Action::Yes]),
    );
    assert_eq!(g.protection(b), [false, false, false, true, false]);
    assert_eq!(g.players[0].library[0], t, "scried to the bottom");
}

#[test]
fn flow_of_knowledge_draws_per_island_then_discards_two() {
    let mut g = game2();
    put(&mut g, 0, "Island");
    let c = hand(&mut g, 0, "Flow of Knowledge");
    let (l, h) = (lib(&g, 0), hand_len(&g, 0));
    cast_with(&mut g, c, first);
    assert_eq!(lib(&g, 0), l - 6, "six Islands of yours");
    assert_eq!(hand_len(&g, 0), h - 1 + 6 - 2);
    assert_eq!(g.players[0].graveyard.len(), 3);
}

#[test]
fn jarads_orders_splits_two_creatures_or_places_a_single_one_either_way() {
    for one_only in [false, true] {
        let mut g = game2();
        let a = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        let b = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
        let c = hand(&mut g, 0, "Jarad's Orders");
        let mut asked = 0;
        cast_with(&mut g, c, |g| {
            asked += 1;
            let l = g.legal_actions();
            assert!(l
                .iter()
                .all(|x| [Action::Pick(a), Action::Pick(b), Action::No].contains(x)));
            match (one_only, asked) {
                (true, 1) => Action::No,
                (_, 1) => Action::Pick(b),
                _ => Action::Pick(a),
            }
        });
        assert_eq!(g.obj(a).zone, Zone::Graveyard);
        let want = if one_only { Zone::Library } else { Zone::Hand };
        assert_eq!(g.obj(b).zone, want);
    }
}

#[test]
fn sleight_of_hand_takes_one_of_two() {
    let mut g = game2();
    let n = lib(&g, 0);
    let (a, b) = (g.players[0].library[n - 1], g.players[0].library[n - 2]);
    let c = hand(&mut g, 0, "Sleight of Hand");
    cast_with(&mut g, c, prefer(vec![Action::Pick(b)]));
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert_eq!(
        (g.players[0].library[0], lib(&g, 0)),
        (a, n - 1),
        "the other on the bottom"
    );
}

#[test]
fn deliberate_scries_two_then_draws() {
    let mut g = game2();
    let n = lib(&g, 0);
    let third = g.players[0].library[n - 3];
    let c = hand(&mut g, 0, "Deliberate");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(
        (g.obj(third).zone, lib(&g, 0)),
        (Zone::Hand, n - 1),
        "both to the bottom"
    );
}

#[test]
fn fangs_of_kalonia_doubles_on_one_or_each() {
    for overload in [false, true] {
        let mut g = game2();
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Savannah Lions");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Fangs of Kalonia");
        if overload {
            act(&mut g, Action::CastAlternative(c));
        } else {
            act(&mut g, Action::Cast(c));
            assert!(!object_targets(&g).contains(&theirs));
        }
        run(&mut g, pick(vec![obj(a)]));
        assert_eq!(g.obj(a).counters, 2);
        assert_eq!(g.obj(b).counters, if overload { 2 } else { 0 });
        assert_eq!(g.obj(theirs).counters, 0);
    }
}

#[test]
fn malevolent_rumble_takes_a_permanent_mills_the_rest_and_makes_a_spawn() {
    let mut g = game2();
    let b = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let shock = g.add_card(0, cid("Shock"), Zone::Library);
    let l = lib(&g, 0);
    let c = hand(&mut g, 0, "Malevolent Rumble");
    cast_with(&mut g, c, |g| {
        assert!(!can(g, Action::Pick(shock)), "not a permanent card");
        assert!(can(g, Action::No), "you may");
        Action::Pick(b)
    });
    assert_eq!((g.obj(b).zone, g.obj(shock).zone), (Zone::Hand, Zone::Graveyard));
    assert_eq!(
        (lib(&g, 0), g.players[0].graveyard.len()),
        (l - 4, 4),
        "three and the spell"
    );
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 1);
}

#[test]
fn claim_the_precious_destroys_and_the_ring_tempts_you() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Llanowar Elves");
    let b = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Claim the Precious");
    cast_with(&mut g, c, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!((g.ring_tempted[0], g.ring_tempted[1]), (1, 0));
    assert_eq!(g.ring_bearer(0), Some(mine));
}

/// Casts Scheming Symmetry at `chosen`: each of them finds their own Grizzly Bears, and nobody
/// else's library changes.
fn symmetry(n: usize, chosen: [usize; 2]) {
    let mut g = multi(n);
    let mut bears = Vec::new();
    for p in 0..n {
        let b = g.add_card(p, cid("Grizzly Bears"), Zone::Library);
        // From the top to the bottom, so only the search can put it on top.
        let library = &mut g.players[p].library;
        library.retain(|&x| x != b);
        library.insert(0, b);
        bears.push(b);
    }
    let before: Vec<Vec<ObjId>> = (0..n).map(|p| g.players[p].library.clone()).collect();
    let hands: Vec<usize> = (0..n).map(|p| hand_len(&g, p)).collect();
    let c = hand(&mut g, 0, "Scheming Symmetry");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(chosen[0])));
    assert!(
        !can(&g, Action::Target(Target::Player(chosen[0]))),
        "two different players"
    );
    assert!(!can(&g, Action::No), "two players, not one");
    act(&mut g, Action::Target(Target::Player(chosen[1])));
    let mut searched = Vec::new();
    run(&mut g, |g| {
        let Pending::Decide(p) = g.pending else {
            panic!("{:?}", g.pending);
        };
        searched.push(p);
        assert!(
            (0..n).all(|q| can(g, Action::Pick(bears[q])) == (q == p)),
            "their own library"
        );
        Action::Pick(bears[p])
    });
    assert_eq!(searched, chosen, "each of them searches");
    for p in 0..n {
        assert_eq!(hand_len(&g, p), hands[p], "seat {p}");
        assert_eq!(lib(&g, p), before[p].len(), "seat {p}");
        if chosen.contains(&p) {
            assert_eq!(top(&g, p), bears[p], "seat {p}: on top after the shuffle");
            assert_ne!(
                g.players[p].library[..lib(&g, p) - 1],
                before[p][1..],
                "seat {p} shuffled"
            );
        } else {
            assert_eq!(g.players[p].library, before[p], "seat {p} isn't affected");
        }
    }
}

#[test]
fn scheming_symmetry_has_both_players_put_a_card_on_top() {
    symmetry(2, [0, 1]);
}

#[test]
fn scheming_symmetry_affects_only_the_two_chosen_players_at_four_seats() {
    symmetry(4, [0, 2]);
    symmetry(4, [2, 1]);
}

// ---- Creatures ----

#[test]
fn ioreth_untaps_a_permanent_or_two_different_other_legends() {
    let mut g = game2();
    let i = put(&mut g, 0, "Ioreth of the Healing House");
    let a = put(&mut g, 0, "Honest Rutstein");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(
        !can(&g, Action::Activate(i, 1)),
        "only one other legendary creature"
    );
    let b = put(&mut g, 1, "Vraan, Executioner Thane");
    for x in [a, b, bears] {
        set_tapped(&mut g, x, true);
    }
    act(&mut g, Action::Activate(i, 1));
    let on = object_targets(&g);
    assert!(on.contains(&a) && on.contains(&b) && !on.contains(&i) && !on.contains(&bears));
    act(&mut g, Action::Target(obj(a)));
    assert!(!object_targets(&g).contains(&a), "two different creatures");
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert_eq!(
        [i, a, b, bears].map(|x| g.obj(x).tapped),
        [true, false, false, true]
    );

    set_tapped(&mut g, i, false);
    let land = named(&g, 1, "Forest")[0];
    set_tapped(&mut g, land, true);
    act(&mut g, Action::Activate(i, 0));
    assert!(!object_targets(&g).contains(&i), "another");
    run(&mut g, pick(vec![obj(land)]));
    assert!(!g.obj(land).tapped && g.obj(i).tapped);
}

#[test]
fn enduring_curiosity_draws_on_a_hit_and_returns_as_an_enchantment_at_four_seats() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "Enduring Curiosity");
    let b = put(&mut g, 0, "Grizzly Bears");
    let l = lib(&g, 0);
    strike(&mut g, &[b, e], 2, first);
    assert_eq!(life(&g), [40, 40, 34, 40]);
    assert_eq!(lib(&g, 0), l - 2, "one for each creature");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(e)]));
    assert_eq!(g.obj(e).zone, Zone::Battlefield);
    assert!(g.types_of(e).enchantment && !g.types_of(e).creature);
}

#[test]
fn felidar_guardian_blinks_another_permanent_of_yours() {
    for yes in [true, false] {
        let mut g = game2();
        let s = put(&mut g, 0, "Prized Statue");
        let theirs = put(&mut g, 1, "Sol Ring");
        let c = hand(&mut g, 0, "Felidar Guardian");
        cast_with(&mut g, c, |g| {
            let on = object_targets(g);
            assert!(!on.contains(&theirs) && !on.contains(&c));
            let answer = if yes { Action::Yes } else { Action::No };
            prefer(vec![Action::Target(obj(s)), answer])(g)
        });
        assert_eq!(g.obj(s).zone, Zone::Battlefield);
        assert_eq!(
            tokens(&g, 0, "Treasure").len(),
            usize::from(yes),
            "it entered again"
        );
    }
}

#[test]
fn wavebreak_hippocamp_draws_on_the_first_spell_of_each_opponents_turn() {
    let mut g = multi(4);
    put(&mut g, 0, "Wavebreak Hippocamp");
    let shock = |g: &mut Game, drew: usize, why: &str| {
        priority_to(g, 0);
        let c = hand(g, 0, "Shock");
        let l = lib(g, 0);
        cast_with(g, c, pick(vec![Target::Player(2)]));
        assert_eq!(l - lib(g, 0), drew, "{why}");
    };
    shock(&mut g, 0, "your own turn");
    turn_of(&mut g, 4, 1);
    shock(&mut g, 1, "seat 1's turn");
    turn_of(&mut g, 5, 2);
    shock(&mut g, 1, "seat 2's turn");
    shock(&mut g, 0, "the second spell");
}

#[test]
fn leaf_crowned_visionary_pumps_elves_and_draws_for_green() {
    for pay in [true, false] {
        let mut g = game2();
        let v = put(&mut g, 0, "Leaf-Crowned Visionary");
        let e = put(&mut g, 0, "Llanowar Elves");
        let theirs = put(&mut g, 1, "Llanowar Elves");
        assert_eq!([v, e, theirs].map(|x| pt(&g, x)), [(1, 1), (2, 2), (1, 1)]);
        let l = lib(&g, 0);
        let c = hand(&mut g, 0, "Llanowar Elves");
        cast_with(&mut g, c, if pay { yes_or_first } else { no_or_first });
        assert_eq!(l - lib(&g, 0), usize::from(pay));
        let b = hand(&mut g, 0, "Grizzly Bears");
        let l = lib(&g, 0);
        cast_with(&mut g, b, yes_or_first);
        assert_eq!(lib(&g, 0), l, "not an Elf");
    }
}

#[test]
fn molten_gatekeeper_pings_each_opponent_and_unearths() {
    let mut g = multi(4);
    let m = graveyard(&mut g, 0, "Molten Gatekeeper");
    activate(&mut g, m, 0, first);
    assert_eq!(g.obj(m).zone, Zone::Battlefield);
    assert!(g.keywords(m).has(Keywords::HASTE));
    assert_eq!(life(&g), [40; 4], "not for itself");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g), [40, 39, 39, 39]);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(m).zone, Zone::Exile, "unearth");
}

#[test]
fn honest_rutstein_returns_a_creature_card_and_discounts_creatures() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let shock = graveyard(&mut g, 0, "Shock");
    let c = hand(&mut g, 0, "Honest Rutstein");
    cast_with(&mut g, c, |g| {
        let on = object_targets(g);
        assert!(!on.contains(&theirs) && !on.contains(&shock));
        first(g)
    });
    assert_eq!(g.obj(b).zone, Zone::Hand);

    let mut g = game_with(2, 0);
    put(&mut g, 0, "Forest");
    let b = hand(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::Cast(b)));
    put(&mut g, 0, "Honest Rutstein");
    assert!(can(&g, Action::Cast(b)), "{{G}} instead of {{1}}{{G}}");
}

#[test]
fn elrond_scries_and_tempts_on_the_second_resolution_only() {
    let mut g = game2();
    for (name, tempted) in [
        ("Elrond, Lord of Rivendell", 0),
        ("Grizzly Bears", 1),
        ("Llanowar Elves", 1),
    ] {
        let c = hand(&mut g, 0, name);
        let t = top(&g, 0);
        cast_with(&mut g, c, yes_or_first);
        assert_eq!(g.players[0].library[0], t, "{name}: scry 1");
        assert_eq!(g.ring_tempted[0], tempted, "{name}");
    }
    let c = hand(&mut g, 0, "Shock");
    let t = top(&g, 0);
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(top(&g, 0), t, "no creature entered");
}

#[test]
fn selfless_savior_makes_another_creature_indestructible() {
    let mut g = game2();
    let s = put(&mut g, 0, "Selfless Savior");
    assert!(!can(&g, Action::Activate(s, 0)), "needs another creature");
    let b = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, s, 0, pick(vec![obj(b)]));
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
}

#[test]
fn golgari_thug_puts_a_creature_card_on_top_and_dredges_four() {
    let mut g = game2();
    let t = put(&mut g, 0, "Golgari Thug");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(obj(t)));
    run(&mut g, pick(vec![obj(b)]));
    assert_eq!((top(&g, 0), g.obj(t).zone), (b, Zone::Graveyard));
    let opt = hand(&mut g, 0, "Divination");
    let l = lib(&g, 0);
    cast_with(&mut g, opt, prefer(vec![Action::Pick(t)]));
    assert_eq!(g.obj(t).zone, Zone::Hand, "dredged");
    assert_eq!(lib(&g, 0), l - 5, "four milled, then one drawn");
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}

#[test]
fn workshop_assistant_returns_another_artifact_card() {
    let mut g = game2();
    let w = put(&mut g, 0, "Workshop Assistant");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(obj(w)));
    run(&mut g, |g| {
        let on = object_targets(g);
        assert!(!on.contains(&w) && !on.contains(&b));
        first(g)
    });
    assert_eq!((g.obj(ring).zone, g.obj(w).zone), (Zone::Hand, Zone::Graveyard));
}

#[test]
fn kelpie_guide_untaps_yours_and_taps_with_eight_lands() {
    let mut g = game_with(2, 1);
    let k = put(&mut g, 0, "Kelpie Guide");
    let land = named(&g, 0, "Forest")[0];
    let theirs = put(&mut g, 1, "Sol Ring");
    put(&mut g, 0, "Forest");
    put(&mut g, 0, "Forest");
    assert!(!can(&g, Action::Activate(k, 1)), "seven lands");
    set_tapped(&mut g, land, true);
    act(&mut g, Action::Activate(k, 0));
    let on = object_targets(&g);
    assert!(!on.contains(&k) && !on.contains(&theirs));
    run(&mut g, pick(vec![obj(land)]));
    assert!(!g.obj(land).tapped && g.obj(k).tapped);
    set_tapped(&mut g, k, false);
    put(&mut g, 0, "Forest");
    activate(&mut g, k, 1, pick(vec![obj(theirs)]));
    assert!(g.obj(theirs).tapped);
}

#[test]
fn vraan_drains_each_opponent_once_each_turn() {
    let mut g = multi(4);
    put(&mut g, 0, "Vraan, Executioner Thane");
    let mine: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let shock = |g: &mut Game, x: ObjId| {
        let c = hand(g, 0, "Shock");
        cast_with(g, c, pick(vec![obj(x)]));
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    };
    shock(&mut g, theirs);
    assert_eq!(life(&g), [40; 4], "not yours");
    shock(&mut g, mine[0]);
    assert_eq!(life(&g), [42, 38, 38, 38]);
    shock(&mut g, mine[1]);
    assert_eq!(life(&g), [42, 38, 38, 38], "once each turn");
    turn_of(&mut g, 5, 2);
    priority_to(&mut g, 0);
    shock(&mut g, mine[2]);
    assert_eq!(life(&g), [44, 36, 36, 36], "another turn");
}

#[test]
fn coppercoat_vanguard_pumps_and_wards_other_humans() {
    let mut g = game_with(2, 1);
    let v = put(&mut g, 1, "Coppercoat Vanguard");
    let h = put(&mut g, 1, "Honest Rutstein");
    let b = put(&mut g, 1, "Grizzly Bears");
    assert_eq!([v, h, b].map(|x| pt(&g, x)), [(2, 2), (4, 2), (2, 2)]);
    for (x, warded) in [(h, true), (v, false)] {
        for l in named(&g, 0, "Mountain") {
            set_tapped(&mut g, l, false);
        }
        let shock = hand(&mut g, 0, "Shock");
        let mut asked = false;
        act(&mut g, Action::Cast(shock));
        act(&mut g, Action::Target(obj(x)));
        run(&mut g, |g| {
            asked = true;
            no_or_first(g)
        });
        assert_eq!(asked, warded);
        let want = if warded {
            Zone::Battlefield
        } else {
            Zone::Graveyard
        };
        assert_eq!(g.obj(x).zone, want);
    }
}

// ---- Enchantments ----

#[test]
fn psychic_corrosion_mills_each_opponent_two_per_card() {
    let mut g = multi(4);
    put(&mut g, 0, "Psychic Corrosion");
    let before: Vec<usize> = (0..4).map(|p| lib(&g, p)).collect();
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, first);
    let gone: Vec<usize> = (0..4).map(|p| before[p] - lib(&g, p)).collect();
    assert_eq!(gone, [2, 4, 4, 4]);
    assert_eq!(g.players[2].graveyard.len(), 4);
}

#[test]
fn night_of_the_sweets_revenge_makes_food_mana_and_pumps_per_food() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let n = hand(&mut g, 0, "Night of the Sweets' Revenge");
    cast_with(&mut g, n, first);
    let c = hand(&mut g, 0, "Night of the Sweets' Revenge");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 2);
    activate(&mut g, n, 0, first);
    assert_eq!(g.obj(n).zone, Zone::Graveyard);
    assert_eq!((pt(&g, b), pt(&g, theirs)), ((4, 4), (2, 2)), "two Foods");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, b), (2, 2), "until end of turn");

    // A Food taps for {G} (and only that) while the enchantment is there.
    let mut g = game2();
    let n = hand(&mut g, 0, "Night of the Sweets' Revenge");
    cast_with(&mut g, n, first);
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        set_tapped(&mut g, l, true);
    }
    let elves = hand(&mut g, 0, "Llanowar Elves");
    let shock = hand(&mut g, 0, "Shock");
    assert!(!can(&g, Action::Cast(shock)));
    act(&mut g, Action::Cast(elves));
    settle(&mut g);
    assert_eq!(g.obj(elves).zone, Zone::Battlefield);
    assert!(g.obj(tokens(&g, 0, "Food")[0]).tapped);
}

#[test]
fn sylvan_anthem_pumps_green_creatures_and_scries_for_them() {
    let mut g = game2();
    put(&mut g, 0, "Sylvan Anthem");
    let green = put(&mut g, 0, "Llanowar Elves");
    let white = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    assert_eq!(
        [green, white, theirs].map(|x| pt(&g, x)),
        [(2, 2), (2, 1), (1, 1)]
    );
    for (name, scries) in [("Grizzly Bears", true), ("Savannah Lions", false)] {
        let c = hand(&mut g, 0, name);
        let t = top(&g, 0);
        cast_with(&mut g, c, yes_or_first);
        assert_eq!(g.players[0].library[0] == t, scries, "{name}");
        assert_eq!(top(&g, 0) == t, !scries, "{name}");
    }
}

#[test]
fn gossips_talent_surveils_makes_unblockable_and_blinks_at_four_seats() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "Gossip's Talent");
    let big = put(&mut g, 0, "Colossal Dreadmaw");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Llanowar Elves");
    let card = top(&g, 0);
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.obj(card).zone, Zone::Graveyard, "surveil 1");
    assert!(!can(&g, Action::Activate(t, 1)), "level 2 first");
    activate(&mut g, t, 0, first);
    let mut offered = Vec::new();
    strike(&mut g, &[big, b], 2, |g| {
        offered.extend(object_targets(g));
        first(g)
    });
    assert_eq!(offered, vec![b], "power 3 or less");
    assert!(g.keywords(b).has(Keywords::UNBLOCKABLE) && !g.keywords(big).has(Keywords::UNBLOCKABLE));
    assert_eq!(life(&g), [40, 40, 32, 40]);
    assert!(g.obj(big).tapped && g.obj(b).tapped, "no blink at level 2");

    turn_of(&mut g, 7, 0);
    activate(&mut g, t, 1, first);
    let before = [big, b].map(|x| g.obj(x).zcc);
    strike(&mut g, &[big, b], 2, yes_or_first);
    assert_eq!(life(&g), [40, 40, 24, 40]);
    for (x, zcc) in [big, b].into_iter().zip(before) {
        assert_eq!(g.obj(x).zone, Zone::Battlefield);
        assert!(!g.obj(x).tapped && g.obj(x).zcc != zcc, "exiled and returned");
    }
}

#[test]
fn stormchasers_talent_makes_otters_and_returns_a_spell() {
    let mut g = game2();
    let shock = graveyard(&mut g, 0, "Shock");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Stormchaser's Talent");
    cast_with(&mut g, t, first);
    let otters = tokens(&g, 0, "Otter");
    assert_eq!(otters.len(), 1);
    assert_eq!(pt(&g, otters[0]), (1, 1));
    activate(&mut g, t, 0, |g| {
        assert!(!object_targets(g).contains(&b));
        first(g)
    });
    assert_eq!(g.obj(shock).zone, Zone::Hand);
    cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    assert_eq!(tokens(&g, 0, "Otter").len(), 1, "not at level 2");
    activate(&mut g, t, 1, first);
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    assert_eq!(tokens(&g, 0, "Otter").len(), 2);
    assert_eq!(pt(&g, otters[0]), (3, 3), "prowess, twice this turn");
}

// ---- Artifacts ----

#[test]
fn lizard_blades_reconfigures_and_gives_double_strike() {
    let mut g = game2();
    let l = put(&mut g, 0, "Lizard Blades");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(g.types_of(l).creature && g.keywords(l).has(Keywords::DOUBLE_STRIKE));
    assert!(!can(&g, Action::Activate(l, 1)), "not attached");
    act(&mut g, Action::Activate(l, 0));
    assert_eq!(object_targets(&g), vec![b]);
    run(&mut g, pick(vec![obj(b)]));
    assert!(!g.types_of(l).creature && g.keywords(b).has(Keywords::DOUBLE_STRIKE));
    activate(&mut g, l, 1, first);
    assert!(g.types_of(l).creature && !g.keywords(b).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn beamtown_beatstick_pumps_and_makes_treasure_at_four_seats() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "Beamtown Beatstick");
    let b = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Savannah Lions");
    activate(&mut g, e, 0, pick(vec![obj(b)]));
    assert_eq!(pt(&g, b), (3, 2));
    assert!(g.keywords(b).has(Keywords::MENACE));
    strike(&mut g, &[b, other], 2, first);
    assert_eq!(life(&g), [40, 40, 35, 40]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "only the equipped creature");
}

#[test]
fn prized_statue_makes_treasure_entering_and_leaving() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Prized Statue");
    cast_with(&mut g, s, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let c = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, c, pick(vec![obj(s)]));
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

#[test]
fn weatherlight_crews_and_finds_a_historic_card_at_four_seats() {
    let mut g = multi(4);
    let w = put(&mut g, 0, "Weatherlight");
    let elves = put(&mut g, 0, "Llanowar Elves");
    assert!(g.keywords(w).has(Keywords::FLYING) && !g.types_of(w).creature);
    let crews = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(*a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if x == w))
    };
    assert!(crews(&g).is_none(), "power 1 isn't enough");
    let big = put(&mut g, 0, "Colossal Dreadmaw");
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let b = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let l = lib(&g, 0);
    // The player names the creature that crews.
    let n = g
        .def_of(w)
        .activated
        .iter()
        .position(|a| a.crew == 3)
        .expect("crew 3");
    act(&mut g, Action::ActivateWith(w, n, big));
    settle(&mut g);
    assert!(g.types_of(w).creature && g.obj(big).tapped);
    assert!(!g.obj(elves).tapped);
    strike(&mut g, &[w], 2, |g| {
        assert!(!can(g, Action::Pick(b)), "not historic");
        assert!(can(g, Action::No), "you may");
        Action::Pick(ring)
    });
    assert_eq!(life(&g), [40, 40, 36, 40]);
    assert_eq!((g.obj(ring).zone, lib(&g, 0)), (Zone::Hand, l - 1));
    assert!(g.players[0].library[..4].contains(&b), "the rest on the bottom");
}

#[test]
fn geths_grimoire_draws_for_each_card_an_opponent_discards() {
    for yes in [true, false] {
        let mut g = multi(4);
        put(&mut g, 0, "Geth's Grimoire");
        for p in 0..4 {
            for _ in 0..2 {
                hand(&mut g, p, "Shock");
            }
        }
        let l = lib(&g, 0);
        let discard = hand(&mut g, 0, "Corrupt Court Official");
        let h = hand_len(&g, 2);
        let answer = if yes { Action::Yes } else { Action::No };
        cast_with(
            &mut g,
            discard,
            prefer(vec![Action::Target(Target::Player(2)), answer]),
        );
        let gone = h - hand_len(&g, 2);
        assert!(gone > 0);
        assert_eq!(l - lib(&g, 0), if yes { gone } else { 0 });
        // Your own discards don't count: five cards drawn by the spell itself, two discarded.
        let l = lib(&g, 0);
        let c = hand(&mut g, 0, "Flow of Knowledge");
        cast_with(&mut g, c, prefer(vec![answer]));
        assert_eq!(l - lib(&g, 0), 5);
    }
}

#[test]
fn rogues_gloves_may_draw_on_a_hit_at_four_seats() {
    for yes in [true, false] {
        let mut g = multi(4);
        let e = put(&mut g, 0, "Rogue's Gloves");
        let b = put(&mut g, 0, "Grizzly Bears");
        let other = put(&mut g, 0, "Savannah Lions");
        activate(&mut g, e, 0, pick(vec![obj(b)]));
        let l = lib(&g, 0);
        strike(
            &mut g,
            &[b, other],
            2,
            if yes { yes_or_first } else { no_or_first },
        );
        assert_eq!(life(&g), [40, 40, 36, 40]);
        assert_eq!(l - lib(&g, 0), usize::from(yes));
    }
}

// ---- Lands ----

#[test]
fn abstergo_entertainment_makes_any_color_and_exiles_every_graveyard() {
    let mut g = game_with(2, 0);
    let a = put(&mut g, 0, "Abstergo Entertainment");
    let elves = hand(&mut g, 0, "Llanowar Elves");
    let ring = hand(&mut g, 0, "Sol Ring");
    assert!(
        can(&g, Action::Cast(ring)) && !can(&g, Action::Cast(elves)),
        "alone: {{C}}"
    );
    put(&mut g, 0, "Plains");
    act(&mut g, Action::Cast(elves));
    settle(&mut g);
    assert!(g.obj(a).tapped);
    assert_eq!(g.obj(elves).zone, Zone::Battlefield);

    for take in [true, false] {
        let mut g = multi(4);
        let a = put(&mut g, 0, "Abstergo Entertainment");
        let ring = graveyard(&mut g, 0, "Sol Ring");
        let b = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = [1, 2, 3].map(|p| graveyard(&mut g, p, "Sol Ring"));
        act(&mut g, Action::Activate(a, 0));
        assert_eq!(object_targets(&g), vec![ring], "historic, yours");
        let answer = if take {
            Action::Target(obj(ring))
        } else {
            Action::No
        };
        act(&mut g, answer);
        settle(&mut g);
        let want = if take { Zone::Hand } else { Zone::Exile };
        assert_eq!(g.obj(ring).zone, want);
        assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Exile, Zone::Exile));
        assert!(theirs.iter().all(|&x| g.obj(x).zone == Zone::Exile));
    }
}

#[test]
fn valgavoths_lair_enters_tapped_and_makes_the_chosen_color() {
    let mut g = game_with(2, 0);
    let l = hand(&mut g, 0, "Valgavoth's Lair");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, prefer(vec![Action::Mode(3)]));
    assert!(g.obj(l).tapped && g.keywords(l).has(Keywords::HEXPROOF));
    assert!(g.types_of(l).enchantment && g.types_of(l).land);
    set_tapped(&mut g, l, false);
    let shock = hand(&mut g, 0, "Shock");
    let elves = hand(&mut g, 0, "Llanowar Elves");
    assert!(can(&g, Action::Cast(shock)) && !can(&g, Action::Cast(elves)));
}
