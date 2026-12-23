//! Cards push 3, Standard lane S13. Scripts in src/scripts/w3_s13.rs. Helpers copied from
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

fn stat(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Takes `a` when it's legal, else the first legal action.
fn pick_action(a: Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&a) {
            a
        } else {
            l[0]
        }
    }
}

/// Plays out this turn, cleanup included, to seat 1's next main phase.
fn to_seat_one(g: &mut Game) {
    advance(g, |g| {
        g.active == 1 && g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
}

/// Untapped lands `p` controls.
fn untapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

fn target(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

/// Seat 0 declares `attackers`; their triggers wait on the stack (or for targets).
fn declare(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// `declare`, resolves the triggers with first answers, then goes to the second main phase.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    declare(g, attackers);
    settle(g);
    advance(g, |g| g.step == Step::Main2);
}

/// Whether `x` is offered as a blocker (of anything) now.
fn can_block(g: &Game, x: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Block { blocker, .. } if *blocker == x))
}

#[test]
fn every_lane_w3_s13_card_is_supported() {
    // Dose of Dawnglow: needs conditional mandatory blight — no "blight N if it isn't your main phase" on a spell
    // Retched Wretch: needs dies trigger on a -1/-1 counter — no return with loss of all abilities
    // Pitiless Fists: needs enchanted creature fights a target — Fight and FightBetween take the source or a target slot, not the attached creature
    // Foraging Wickermaw: needs becomes the colour of the mana added — no colour change linked to a mana ability
    // Fated Firepower: needs damage plus counters replacement — no "that much plus X" for your sources against opponents
    // Aang's Iceberg: needs waterbend cost on an activated ability — only ward-waterbend (The Unagi) exists
    // Yue, the Moon Spirit: needs waterbend cost on an activated ability — only ward-waterbend (The Unagi) exists
    // The Last Agni Kai: needs excess damage of a fight as an amount — also needs unspent red mana kept until end of turn
    // Aang, at the Crossroads // Aang, Destined Savior: needs delayed trigger at the beginning of the next upkeep — only "your next upkeep" exists
    // Iroh, Tea Master: needs target opponent gains control of your target permanent — also needs a counter count by permanents opponents control that you own
    // Zuko, Conflicted: needs return under an opponent's control — exile and return only goes to the owner
    // Southern Air Temple: needs X +1/+1 counters on each creature you control — PerSubtypeYouControl has no CountersAll case
    // Honest Work: needs Aura that renames the creature and gives it a mana ability — no name change or granted {T}: Add {C}
    // The Spirit Oasis: needs subtype-enters trigger for noncreature permanents, tokens included — AnotherYouControlEntersWithSubtype sees only creatures, the other form only nontokens
    // Fire Navy Trebuchet: needs token "Ballistic Boulder", 2/1 colorless Construct artifact creature with flying — ungrown (tapped and attacking, sacrificed at end step)
    // Tundra Tank: needs firebending — mana that lasts until end of combat (the pool empties each step)
    // Fire Sages: needs firebending — mana that lasts until end of combat (the pool empties each step)
    // Flopsie, Bumi's Buddy: needs can't be blocked by more than one creature for your creatures with power 4 or greater — also power-filtered scope
    // Toph, the Blind Bandit: needs power equal to the counters on your lands — no such characteristic-defining count
    // Sokka, Lateral Strategist: needs attack trigger that counts other attackers as they are declared — GateAttackingAtLeast counts again on resolution
    // First-Time Flyer: needs static on a subtype card in your graveyard — no Lesson-in-graveyard condition
    // Sold Out: [needs:branch] effect if the target was dealt damage this turn — only a target filter exists
    // Foggy Swamp Vinebender: [needs:cost] waterbend cost on an activated ability — only ward-waterbend (The Unagi) exists
    // Behold the Sinister Six!: [needs:other] targets with different names — no up-to-six different-name graveyard target slots
    // The Clone Saga: [needs:choice] surveil 3 keeps the cards in their original order without asking — also a delayed copy of the next creature spell, and a chosen card name trigger
    for name in bolt_cards::scripts::W3_S13_SCRIPTED {
        supported(name);
    }
}

#[test]
fn shinestriker_draws_for_each_color_you_control() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 1, "Serra Angel"); // not yours
    let c = hand(&mut g, 0, "Shinestriker");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), h - 1 + 2, "green, and its own blue");
    assert!(g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn soulbright_seeker_adds_red_on_the_third_resolution() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Soulbright Seeker");
    hand(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::CastKicked(c)),
        "no Elemental to behold"
    );
    let before = untapped(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(before - untapped(&g, 0), 3, "the red mana and two more");
    let c2 = hand(&mut g, 0, "Soulbright Seeker");
    let before = untapped(&g, 0);
    act(&mut g, Action::CastKicked(c2));
    settle(&mut g);
    assert_eq!(before - untapped(&g, 0), 1, "beheld the one in play");

    let mut g = game2();
    let s = put(&mut g, 0, "Soulbright Seeker");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    for n in 1..=4 {
        act(&mut g, Action::Activate(s, 0));
        assert!(!object_targets(&g).contains(&theirs));
        act(&mut g, target(b));
        let had = g.players[0].pool.len();
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::PassPriority);
        assert!(g.keywords(b).has(Keywords::TRAMPLE));
        let want = if n == 3 { had + 4 } else { had };
        assert_eq!(g.players[0].pool.len(), want, "resolution {n}");
    }
}

#[test]
fn eclipsed_merrow_finds_a_merfolk_plains_or_island() {
    let mut g = game2();
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let swamp = g.add_card(0, cid("Swamp"), Zone::Library);
    let island = g.add_card(0, cid("Island"), Zone::Library);
    let looter = g.add_card(0, cid("Merfolk Looter"), Zone::Library);
    let c = hand(&mut g, 0, "Eclipsed Merrow");
    let mut offered = Vec::new();
    cast_with(&mut g, c, |g| {
        offered = g.legal_actions();
        Action::Pick(looter)
    });
    assert!(offered.contains(&Action::Pick(island)));
    assert!(!offered.contains(&Action::Pick(bears)) && !offered.contains(&Action::Pick(swamp)));
    assert_eq!(g.obj(looter).zone, Zone::Hand);
    assert!(
        g.players[0].library[..3].contains(&island),
        "the rest on the bottom"
    );
}

#[test]
fn rooftop_percher_exiles_up_to_two_cards_and_gains_three() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 1, "Shock");
    let c = hand(&mut g, 0, "Rooftop Percher");
    let l = life(&g)[0];
    cast_with(&mut g, c, pick(vec![Target::Object(a), Target::Object(b)]));
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Exile, Zone::Exile));
    assert_eq!(life(&g)[0], l + 3);
    assert!(g.has_subtype(c, "Goblin") && g.has_subtype(c, "Shapeshifter"));
    // "Up to": with no cards at all the life is still gained.
    let c = hand(&mut g, 0, "Rooftop Percher");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(life(&g)[0], l + 6);
}

#[test]
fn sun_dappled_celebrant_convokes() {
    let mut g = game_with(2, 0);
    for _ in 0..4 {
        put(&mut g, 0, "Plains");
    }
    let c = hand(&mut g, 0, "Sun-Dappled Celebrant");
    assert!(!g.legal_actions().contains(&Action::Cast(c)), "four mana for six");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    assert!(g.keywords(c).has(Keywords::VIGILANCE));
}

#[test]
fn stratosoarer_gives_flying_and_cycles_for_a_basic() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Stratosoarer");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::FLYING));

    let mut g = game2();
    let c = hand(&mut g, 0, "Stratosoarer");
    let land = g.add_card(0, cid("Forest"), Zone::Library);
    let other = g.add_card(0, cid("Azorius Guildgate"), Zone::Library);
    let before = untapped(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = g.legal_actions();
        Action::Pick(land)
    });
    assert!(!offered.contains(&Action::Pick(other)), "{offered:?}");
    assert_eq!(g.obj(land).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(before - untapped(&g, 0), 2);
}

#[test]
fn dream_seizer_blights_to_make_opponents_discard() {
    for yes in [true, false] {
        let mut g = game2();
        let b = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        hand(&mut g, 1, "Shock");
        let h = hand_len(&g, 1);
        let c = hand(&mut g, 0, "Dream Seizer");
        cast_with(&mut g, c, |g| {
            let l = g.legal_actions();
            assert!(!l.contains(&Action::Pick(theirs)));
            match (l.contains(&Action::Pick(b)), yes) {
                (true, true) => Action::Pick(b),
                (true, false) => Action::No,
                _ => l[0],
            }
        });
        assert_eq!(stat(&g, b), if yes { (1, 1) } else { (2, 2) });
        assert_eq!(hand_len(&g, 1), h - usize::from(yes));
    }
}

#[test]
fn dream_seizer_makes_all_three_opponents_discard() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Grizzly Bears");
    for p in 0..4 {
        hand(&mut g, p, "Shock");
    }
    let c = hand(&mut g, 0, "Dream Seizer");
    let h: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    cast_with(&mut g, c, pick_action(Action::Pick(b)));
    let now: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(
        now,
        [h[0] - 1, h[1] - 1, h[2] - 1, h[3] - 1],
        "seat 0 only cast it"
    );
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
}

#[test]
fn feed_the_flames_exiles_what_it_kills() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Feed the Flames");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Exile);
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Feed the Flames");
    cast_with(&mut g, c, pick(vec![Target::Object(big)]));
    assert_eq!(g.obj(big).zone, Zone::Battlefield, "5 damage doesn't kill it");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Object(big)]));
    assert_eq!(g.obj(big).zone, Zone::Exile, "it still would die this turn");
}

#[test]
fn gilt_leafs_embrace_protects_for_the_turn_and_pumps() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gilt-Leaf's Embrace");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(stat(&g, b), (4, 2));
    let both = Keywords::TRAMPLE.with(Keywords::INDESTRUCTIBLE);
    assert!(g.keywords(b).has(both));
    to_seat_one(&mut g);
    assert_eq!(stat(&g, b), (4, 2));
    assert!(!g.keywords(b).has(Keywords::TRAMPLE) && !g.keywords(b).has(Keywords::INDESTRUCTIBLE));
    let own = hand(&mut g, 0, "Gilt-Leaf's Embrace");
    act(&mut g, Action::PassPriority);
    assert!(g.legal_actions().contains(&Action::Cast(own)), "flash");
}

#[test]
fn feisty_spikeling_has_first_strike_on_your_turn() {
    let mut g = game2();
    let c = put(&mut g, 0, "Feisty Spikeling");
    assert!(g.has_subtype(c, "Elf"));
    assert!(g.keywords(c).has(Keywords::FIRST_STRIKE));
    to_seat_one(&mut g);
    assert!(!g.keywords(c).has(Keywords::FIRST_STRIKE));
}

#[test]
fn earth_kingdom_jailer_jails_mana_value_three_or_more() {
    let mut g = game2();
    let small = put(&mut g, 1, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let honden = put(&mut g, 1, "Honden of Cleansing Fire");
    let mine = put(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Earth Kingdom Jailer");
    let mut offered = Vec::new();
    cast_with(&mut g, c, |g| {
        offered = object_targets(g);
        target(honden)
    });
    assert!(!offered.contains(&small) && !offered.contains(&ring) && !offered.contains(&mine));
    assert_eq!(g.obj(honden).zone, Zone::Exile);
    let kill = hand(&mut g, 0, "Murder");
    cast_with(&mut g, kill, pick(vec![Target::Object(c)]));
    assert_eq!(g.obj(honden).zone, Zone::Battlefield);
}

#[test]
fn ty_lee_pays_one_to_stop_a_blocker() {
    for pay in [true, false] {
        let mut g = game2();
        let c = put(&mut g, 0, "Ty Lee, Artful Acrobat");
        let b = put(&mut g, 1, "Grizzly Bears");
        let shock = hand(&mut g, 0, "Shock");
        cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
        assert_eq!(stat(&g, c), (4, 3), "prowess");
        let before = untapped(&g, 0);
        declare(&mut g, &[c]);
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&target(b)) {
                target(b)
            } else if pay {
                Action::Yes
            } else {
                Action::No
            }
        });
        assert_eq!(before - untapped(&g, 0), usize::from(pay));
        assert_eq!(g.keywords(b).has(Keywords::CANT_BLOCK), pay);
    }
}

#[test]
fn foggy_swamp_spirit_keeper_makes_a_spirit_on_the_second_draw() {
    let mut g = game2();
    put(&mut g, 0, "Foggy Swamp Spirit Keeper");
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    assert_eq!(
        tokens(&g, 0, "Spirit").len(),
        1,
        "the draw step's card, then Opt's"
    );
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    let s = tokens(&g, 0, "Spirit");
    assert_eq!(s.len(), 1, "only the second");
    assert_eq!(stat(&g, s[0]), (1, 1));
    assert_eq!(g.colors_of(s[0]), [false; 5]);
    g.objects[s[0].0 as usize].since_turn = 0;
    let bears = put(&mut g, 1, "Grizzly Bears");
    let spirit = put(&mut g, 1, "Spinner of Souls");
    declare(&mut g, &[s[0]]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    assert!(!can_block(&g, bears) && can_block(&g, spirit));
}

#[test]
fn trusty_boomerang_taps_a_creature_and_comes_back() {
    let mut g = game2();
    let e = put(&mut g, 0, "Trusty Boomerang");
    let b = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 1, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::Activate(e, 0)),
        "attached to nothing"
    );
    act(&mut g, Action::Activate(e, 1));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(e).attached_to.map(|a| a.0), Some(b));
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, pick(vec![Target::Object(foe)]));
    assert!(g.obj(b).tapped && g.obj(foe).tapped);
    assert_eq!(g.obj(e).zone, Zone::Hand);
}

#[test]
fn jeong_jeongs_deserters_puts_a_counter_on_a_creature() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Jeong Jeong's Deserters");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).counters, 1);
    assert_eq!(g.obj(c).counters, 0);
}

#[test]
fn octopus_form_pumps_protects_and_untaps() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Octopus Form");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(stat(&g, b), (3, 3));
    assert!(g.keywords(b).has(Keywords::HEXPROOF));
    assert!(!g.obj(b).tapped);
}

#[test]
fn canyon_crawler_makes_food_and_swampcycles() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Canyon Crawler");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    assert!(g.keywords(c).has(Keywords::DEATHTOUCH));

    let mut g = game2();
    let c = hand(&mut g, 0, "Canyon Crawler");
    let land = g.add_card(0, cid("Swamp"), Zone::Library);
    let other = g.add_card(0, cid("Forest"), Zone::Library);
    let before = untapped(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = g.legal_actions();
        Action::Pick(land)
    });
    assert!(!offered.contains(&Action::Pick(other)), "{offered:?}");
    assert_eq!(g.obj(land).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(before - untapped(&g, 0), 2);
}

#[test]
fn firebending_lesson_deals_two_or_five_kicked() {
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Firebending Lesson");
    cast_with(&mut g, c, pick(vec![Target::Object(a)]));
    assert_eq!(g.obj(a).damage, 2);
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Firebending Lesson");
    let before = untapped(&g, 0);
    act(&mut g, Action::CastKicked(c));
    run(&mut g, pick(vec![Target::Object(a)]));
    assert_eq!(before - untapped(&g, 0), 5);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
}

#[test]
fn cat_owl_untaps_an_artifact_or_creature() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cat-Owl");
    let ring = put(&mut g, 0, "Sol Ring");
    let honden = put(&mut g, 0, "Honden of Cleansing Fire");
    g.objects[ring.0 as usize].tapped = true;
    declare(&mut g, &[c]);
    let offered = object_targets(&g);
    assert!(offered.contains(&c) && !offered.contains(&honden), "{offered:?}");
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert!(!g.obj(ring).tapped);
    assert!(g.obj(c).tapped);
}

#[test]
fn wandering_musicians_pump_your_creatures() {
    let mut g = game2();
    let c = put(&mut g, 0, "Wandering Musicians");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    declare(&mut g, &[c]);
    settle(&mut g);
    assert_eq!(
        (stat(&g, c), stat(&g, b), stat(&g, theirs)),
        ((3, 5), (3, 2), (2, 2))
    );
}

#[test]
fn north_pole_gates_enters_tapped_and_cashes_in() {
    let mut g = game2();
    let l = hand(&mut g, 0, "North Pole Gates");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    g.objects[l.0 as usize].tapped = false;
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h + 1);
    let l = put(&mut g, 0, "North Pole Gates");
    g.manual_mana[0] = true;
    let l_acts = g.legal_actions();
    assert!(l_acts.contains(&Action::TapForMana(l, 0)) && l_acts.contains(&Action::TapForMana(l, 1)));
    assert!(!l_acts.contains(&Action::TapForMana(l, 2)));
}

#[test]
fn doctor_octopus_leads_villains_and_fills_the_hand_to_eight() {
    let mut g = game2();
    let d = put(&mut g, 0, "Doctor Octopus, Master Planner");
    let v = put(&mut g, 0, "Batroc the Leaper");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((stat(&g, d), stat(&g, v), stat(&g, b)), ((4, 8), (4, 4), (2, 2)));
    g.players[0].hand.truncate(3);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(hand_len(&g, 0), 8, "drawn to eight, and none discarded");
    // Already past eight: no draw, and a discard down to eight rather than seven.
    turn_of(&mut g, 5, 0);
    while hand_len(&g, 0) < 10 {
        hand(&mut g, 0, "Shock");
    }
    let size = g.players[0].library.len();
    advance(&mut g, |g| g.active == 1);
    assert_eq!(hand_len(&g, 0), 8);
    assert_eq!(g.players[0].library.len(), size);
}

#[test]
fn the_death_of_gwen_stacy_kills_taxes_and_exiles_graveyards() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "The Death of Gwen Stacy");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard, "I");
    // II: seat 0 discards, seat 1 takes the loss.
    hand(&mut g, 0, "Shock");
    hand(&mut g, 1, "Shock");
    let l = life(&g);
    g.start_turn(5, 0);
    advance(&mut g, |g| g.obj(c).lore == 2 && !g.items.is_empty());
    let (h0, h1) = (hand_len(&g, 0), hand_len(&g, 1));
    run(&mut g, |g| {
        let l = g.legal_actions();
        match g.pending {
            Pending::Decide(1) => Action::No,
            _ => *l.iter().find(|a| **a != Action::No).unwrap(),
        }
    });
    assert_eq!((hand_len(&g, 0), hand_len(&g, 1)), (h0 - 1, h1));
    assert_eq!(life(&g), vec![l[0], l[1] - 3], "II");
    // III: any number of target players: only seat 1.
    let mine = graveyard(&mut g, 0, "Opt");
    g.start_turn(7, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let them = Action::Target(Target::Player(1));
        if l.contains(&them) {
            them
        } else {
            Action::No
        }
    });
    assert_eq!(g.obj(b).zone, Zone::Exile, "III");
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "sacrificed after III");
}

#[test]
fn the_death_of_gwen_stacy_asks_and_exiles_by_player_at_four_seats() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "The Death of Gwen Stacy");
    g.objects[c.0 as usize].lore = 1;
    for p in 0..4 {
        hand(&mut g, p, "Shock");
    }
    let cards: Vec<ObjId> = (0..4).map(|p| graveyard(&mut g, p, "Opt")).collect();
    let l = life(&g);
    g.start_turn(5, 0);
    advance(&mut g, |g| g.obj(c).lore == 2 && !g.items.is_empty());
    let h: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let mut asked = Vec::new();
    // Seats 0 and 2 discard; seats 1 and 3 don't.
    run(&mut g, |g| {
        let Pending::Decide(p) = g.pending else {
            return first(g);
        };
        asked.push(p);
        let l = g.legal_actions();
        assert!(l.contains(&Action::No), "may");
        if p % 2 == 1 {
            Action::No
        } else {
            *l.iter().find(|a| **a != Action::No).unwrap()
        }
    });
    assert_eq!(asked, [0, 1, 2, 3]);
    let now: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(now, [h[0] - 1, h[1], h[2] - 1, h[3]]);
    assert_eq!(life(&g), [l[0], l[1] - 3, l[2], l[3] - 3]);
    // III: only seat 2's graveyard.
    g.start_turn(9, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    for p in 0..4 {
        assert!(
            g.legal_actions().contains(&Action::Target(Target::Player(p))),
            "seat {p}"
        );
    }
    run(&mut g, |g| {
        let them = Action::Target(Target::Player(2));
        if g.legal_actions().contains(&them) {
            them
        } else {
            Action::No
        }
    });
    for (p, &x) in cards.iter().enumerate() {
        let want = if p == 2 { Zone::Exile } else { Zone::Graveyard };
        assert_eq!(g.obj(x).zone, want, "seat {p}");
    }
}
