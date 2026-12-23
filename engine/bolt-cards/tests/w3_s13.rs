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
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Plays through to the start of seat `q`'s turn `turn`, before its draw.
fn start_of(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active) == (turn, q)
    });
    assert!(matches!(g.step, Step::Untap | Step::Upkeep), "{:?}", g.step);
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
    // Dose of Dawnglow: [needs:branch] needs conditional mandatory blight — no "blight N if it isn't your main phase" on a spell
    // Retched Wretch: [needs:other] needs dies trigger on a -1/-1 counter — no return with loss of all abilities
    // Pitiless Fists: [needs:other] needs enchanted creature fights a target — Fight and FightBetween take the source or a target slot, not the attached creature
    // Foraging Wickermaw: [needs:other] needs becomes the colour of the mana added — no colour change linked to a mana ability
    // Fated Firepower: [needs:other] needs damage plus counters replacement — no "that much plus X" for your sources against opponents
    // Aang's Iceberg: [needs:cost] needs waterbend cost on an activated ability — only ward-waterbend (The Unagi) exists
    // Yue, the Moon Spirit: [needs:cost] needs waterbend cost on an activated ability — only ward-waterbend (The Unagi) exists
    // The Last Agni Kai: [needs:cost] needs excess damage of a fight as an amount — also needs unspent red mana kept until end of turn
    // Aang, at the Crossroads // Aang, Destined Savior: [needs:other] needs delayed trigger at the beginning of the next upkeep — only "your next upkeep" exists
    // Iroh, Tea Master: [needs:count] needs counters on a token for each permanent you own that opponents control — also a may-donate with a "when you do"
    // Zuko, Conflicted: [needs:other] needs return under an opponent's control — exile and return only goes to the owner
    // Southern Air Temple: [needs:counters] needs X +1/+1 counters on each creature you control — PerSubtypeYouControl has no CountersAll case
    // Honest Work: [needs:other] needs Aura that renames the creature and gives it a mana ability — no name change or granted {T}: Add {C}
    // Fire Navy Trebuchet: [needs:token=Ballistic Boulder", 2/1 colorless Construct artifact creature with flying] needs token "Ballistic Boulder", 2/1 colorless Construct artifact creature with flying — ungrown (tapped and attacking, sacrificed at end step)
    // Tundra Tank: [needs:other] needs firebending — mana that lasts until end of combat (the pool empties each step)
    // Fire Sages: [needs:other] needs firebending — mana that lasts until end of combat (the pool empties each step)
    // Flopsie, Bumi's Buddy: [needs:other] needs can't be blocked by more than one creature for your creatures with power 4 or greater — also power-filtered scope
    // Toph, the Blind Bandit: [needs:counters] needs power equal to the counters on your lands — no such characteristic-defining count
    // Sokka, Lateral Strategist: [needs:other] needs attack trigger that counts other attackers as they are declared — GateAttackingAtLeast counts again on resolution
    // First-Time Flyer: [needs:branch] needs static on a subtype card in your graveyard — no Lesson-in-graveyard condition
    // Sold Out: [needs:branch] effect if the target was dealt damage this turn — only a target filter exists
    // Foggy Swamp Vinebender: [needs:cost] waterbend cost on an activated ability — only ward-waterbend (The Unagi) exists
    // Behold the Sinister Six!: [needs:other] targets with different names — no up-to-six different-name graveyard target slots
    // The Clone Saga: [needs:choice] surveil 3 keeps the cards in their original order without asking — also a delayed copy of the next creature spell, and a chosen card name trigger
    // Biorganic Carapace: [needs:count] count of modified creatures — no draw per modified creature on a granted trigger
    // Spider-Man 2099: [needs:branch] cast restriction by turn number — also needs "played a land or cast a spell from outside your hand this turn"
    // Iron Spider, Stark Upgrade: [needs:counters][needs:cost] +1/+1 counter on each artifact creature and/or Vehicle — also removing counters from among artifacts as a cost
    // Silver Sable, Mercenary Leader: [needs:other] target filter for modified creatures — only a static scope exists
    // Secret Identity: [needs:other] becomes a creature type with base power and toughness until end of turn, keeping its colours — BecomeBaseEot sets colours
    // Pictures of Spider-Man: [needs:other] look at the top cards and take up to two of a type — LookAtTop takes one
    // Rhino, Barreling Brute: [needs:branch] condition on casting a spell with mana value 4 or greater this turn — no such condition
    // Selfless Police Captain: [needs:counters] its +1/+1 counters onto a target as it leaves — PutDeadCountersOn moves stun and keyword counters too
    // Doc Ock, Sinister Scientist: [needs:branch] static on the number of cards in your graveyard — only threshold (seven) exists; also base power and toughness while true
    // Grow Extra Arms: [needs:cost] cost reduction by the target's subtype — Reduction has no such case
    // Mechanical Mobster: [needs:keyword-trigger] target creature connives — only the source connives, or a target connives X
    // Sami, Wildcat Captain: [needs:cost] affinity for artifacts on your spells — no granted affinity
    // Beyond the Quiet: [needs:other] exile all creatures and Spacecraft — no untargeted mass exile by subtype
    // Mm'menon, the Right Hand: [needs:zone-cast] mana spendable only on spells from outside your hand — also granted to your artifacts
    // Requiem Monolith: [needs:other] granted dealt-damage trigger — also that creature's controller's may choice
    // Rust Harvester: [needs:cost] exile an artifact card from your graveyard as a cost — only any card or a creature card
    // Dyadrine, Synthesis Amalgam: [needs:counters] remove a +1/+1 counter from each of two creatures of your choice, "if you do" (robot_2_2_artifact exists)
    // Syr Vondam, Sunstar Exemplar: [needs:other] trigger on another creature dying or being exiled — no "put into exile" trigger
    // Illvoi Infiltrator: [needs:branch] static on spells cast this turn — no "cast two or more spells" static condition
    // Unravel: [needs:branch] mana spent compared with a target spell's mana value — no such condition
    // Hymn of the Faller: [needs:branch][needs:keyword-trigger] void — no "nonland permanent left the battlefield or a spell was warped this turn" condition
    // Voidforged Titan: [needs:branch][needs:keyword-trigger] void — no "nonland permanent left the battlefield or a spell was warped this turn" condition
    // Lithobraking: [needs:branch] may sacrifice an artifact as an effect — only artifact-or-creature exists
    // Territorial Bruntar: [needs:zone-cast] exile from the top until a nonland card, castable this turn — ExileUntilNonlandCastFree is free
    // Sami, Ship's Engineer: [needs:branch] an "if you control two or more tapped creatures" condition (robot_2_2_artifact exists)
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
    start_of(&mut g, 5, 0);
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
    start_of(&mut g, 7, 0);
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
    start_of(&mut g, 7, 0);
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
    start_of(&mut g, 11, 0);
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

#[test]
fn spinneret_grows_with_two_spiders_and_plays_off_four_damage() {
    let mut g = game2();
    let s = put(&mut g, 0, "Spinneret and Spiderling");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[s, b]);
    assert_eq!(g.obj(s).counters, 0, "one Spider");
    let spin = put(&mut g, 0, "Spinner of Souls");
    g.objects[s.0 as usize].counters = 2;
    start_of(&mut g, 5, 0);
    let top = g.add_card(0, cid("Forest"), Zone::Library);
    let exiled = |g: &Game| g.objects.iter().filter(|o| o.zone == Zone::Exile).count();
    let drawn_then = g.add_card(0, cid("Swamp"), Zone::Library); // the draw step's card
    attack(&mut g, &[s, spin]);
    assert_eq!(g.obj(s).counters, 3);
    assert_eq!(g.obj(drawn_then).zone, Zone::Hand);
    assert_eq!(g.obj(top).zone, Zone::Exile, "4 damage");
    assert!(g.legal_actions().contains(&Action::PlayLand(top)));
    // Three damage: nothing.
    g.objects[s.0 as usize].counters = 2;
    let n = exiled(&g);
    start_of(&mut g, 7, 0);
    attack(&mut g, &[s]);
    assert_eq!(exiled(&g), n);
}

#[test]
fn hobgoblin_grows_when_you_discard() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hobgoblin, Mantled Marauder");
    hand(&mut g, 0, "Opt");
    let l = hand(&mut g, 0, "Faithless Looting");
    cast_with(&mut g, l, first);
    assert_eq!(stat(&g, h), (5, 2), "two cards");
}

#[test]
fn wraith_cant_be_blocked() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wraith, Vicious Vigilante");
    let b = put(&mut g, 1, "Grizzly Bears");
    let before = life(&g)[1];
    declare(&mut g, &[w]);
    advance(&mut g, |g| {
        assert!(!can_block(g, b));
        g.step == Step::Main2
    });
    assert_eq!(life(&g)[1], before - 2, "double strike");
}

#[test]
fn inner_demons_gangsters_discard_for_power_and_menace() {
    let mut g = game2();
    let c = put(&mut g, 0, "Inner Demons Gangsters");
    g.players[0].hand.clear();
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::ActivateWith(x, ..) if *x == c)));
    let card = hand(&mut g, 0, "Shock");
    act(&mut g, Action::ActivateWith(c, 0, card));
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert_eq!(stat(&g, c), (4, 4));
    assert!(g.keywords(c).has(Keywords::MENACE));
    let card = hand(&mut g, 0, "Shock");
    advance(&mut g, |g| {
        g.step == Step::End && g.pending == Pending::Priority(0)
    });
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(c, 0, card)),
        "only as a sorcery"
    );
}

#[test]
fn angry_rabble_pings_for_big_spells_and_grows() {
    let mut g = game2();
    let c = put(&mut g, 0, "Angry Rabble");
    let before = life(&g)[1];
    let x = hand(&mut g, 0, "Night's Whisper");
    cast_with(&mut g, x, first);
    assert_eq!(life(&g)[1], before, "mana value 2");
    let x = hand(&mut g, 0, "Harmonize");
    cast_with(&mut g, x, first);
    assert_eq!(life(&g)[1], before - 1, "mana value 4");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).counters, 2);
    advance(&mut g, |g| g.active == 1 && g.pending == Pending::Priority(0));
    assert!(
        !g.legal_actions().contains(&Action::Activate(c, 0)),
        "only as a sorcery"
    );
}

#[test]
fn angry_rabble_pings_all_three_opponents() {
    let mut g = multi(4);
    put(&mut g, 0, "Angry Rabble");
    let l = life(&g);
    let x = hand(&mut g, 0, "Harmonize");
    cast_with(&mut g, x, first);
    assert_eq!(life(&g), [l[0], l[1] - 1, l[2] - 1, l[3] - 1]);
}

#[test]
fn spider_rex_has_ward_two() {
    for pay in [true, false] {
        let mut g = game2();
        let c = put(&mut g, 1, "Spider-Rex, Daring Dino");
        assert!(g.keywords(c).has(Keywords::REACH.with(Keywords::TRAMPLE)));
        let m = hand(&mut g, 0, "Murder");
        cast_with(&mut g, m, |g| {
            let l = g.legal_actions();
            if l.contains(&target(c)) {
                target(c)
            } else if pay {
                Action::Yes
            } else {
                Action::No
            }
        });
        let zone = if pay { Zone::Graveyard } else { Zone::Battlefield };
        assert_eq!(g.obj(c).zone, zone);
    }
}

#[test]
fn sinister_hideout_enters_tapped_and_surveils() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Sinister Hideout");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    let l = put(&mut g, 0, "Sinister Hideout");
    let top = g.add_card(0, cid("Shock"), Zone::Library);
    act(&mut g, Action::Activate(l, 0));
    let mut seen = 0;
    run(&mut g, |g| {
        seen += 1;
        let l = g.legal_actions();
        *l.iter()
            .find(|a| matches!(a, Action::Pick(x) if *x == top))
            .unwrap_or_else(|| l.iter().find(|a| **a == Action::Yes).unwrap_or(&l[0]))
    });
    assert!(seen > 0);
    assert_eq!(g.obj(top).zone, Zone::Graveyard);
    let l = put(&mut g, 0, "Sinister Hideout");
    g.manual_mana[0] = true;
    let acts = g.legal_actions();
    assert!(acts.contains(&Action::TapForMana(l, 1)) && acts.contains(&Action::TapForMana(l, 2)));
    assert!(!acts.contains(&Action::TapForMana(l, 3)));
}

#[test]
fn honor_puts_a_counter_and_draws() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Honor");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).counters, 1);
    assert_eq!(hand_len(&g, 0), h);
}

#[test]
fn sunstar_expansionist_catches_up_on_lands() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Sunstar Expansionist");
    cast_with(&mut g, c, first);
    assert!(tokens(&g, 0, "Lander").is_empty(), "the same number of lands");
    put(&mut g, 1, "Forest");
    let c2 = hand(&mut g, 0, "Sunstar Expansionist");
    cast_with(&mut g, c2, first);
    assert_eq!(tokens(&g, 0, "Lander").len(), 1);
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(stat(&g, c), (3, 3));
}

#[test]
fn glacier_godmaw_lands_and_pumps_on_landfall() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Glacier Godmaw");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Lander").len(), 1);
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(
        (stat(&g, c), stat(&g, b), stat(&g, theirs)),
        ((7, 7), (3, 3), (2, 2))
    );
    let both = Keywords::VIGILANCE.with(Keywords::HASTE);
    assert!(g.keywords(b).has(both) && g.keywords(c).has(both));
}

#[test]
fn seedship_agrarian_makes_a_lander_as_it_taps_and_grows() {
    let mut g = game2();
    let c = put(&mut g, 0, "Seedship Agrarian");
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(g.obj(c).counters, 1);
    assert!(tokens(&g, 0, "Lander").is_empty());
    declare(&mut g, &[c]);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Lander").len(), 1);
}

#[test]
fn the_spirit_oasis_draws_for_each_shrine_then_for_each_other_one_that_enters() {
    for shrines in [0, 2] {
        let mut g = game2();
        put(&mut g, 1, "Honden of Seeing Winds"); // an opponent's Shrine never counts
        for name in ["Honden of Infinite Rage", "Honden of Life's Web"]
            .into_iter()
            .take(shrines)
        {
            put(&mut g, 0, name);
        }
        let o = hand(&mut g, 0, "The Spirit Oasis");
        let n = hand_len(&g, 0);
        cast_with(&mut g, o, first);
        assert_eq!(
            hand_len(&g, 0),
            n - 1 + shrines + 1,
            "itself included, and no second trigger"
        );
    }
    let mut g = game_with(2, 12); // mana for three spells
    put(&mut g, 0, "The Spirit Oasis");
    let theirs = put(&mut g, 1, "Go-Shintai of Lost Wisdom");
    // A noncreature Shrine card, then an enchantment that isn't a Shrine.
    for (name, drawn) in [("Honden of Cleansing Fire", 1), ("Glorious Anthem", 0)] {
        let c = hand(&mut g, 0, name);
        let n = hand_len(&g, 0);
        cast_with(&mut g, c, first);
        assert_eq!(g.obj(c).zone, Zone::Battlefield, "{name}");
        assert_eq!(hand_len(&g, 0), n - 1 + drawn, "{name}");
    }
    // A token Shrine counts too.
    let c = hand(&mut g, 0, "Rite of Replication");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![Target::Object(theirs)]));
    assert_eq!(tokens(&g, 0, "Go-Shintai of Lost Wisdom").len(), 1);
    assert_eq!(hand_len(&g, 0), n, "-1 cast, +1 drawn");
    // Not an opponent's.
    let mut g = game2();
    put(&mut g, 0, "The Spirit Oasis");
    turn_of(&mut g, 4, 1);
    let c = hand(&mut g, 1, "Honden of Cleansing Fire");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!((g.obj(c).zone, hand_len(&g, 0)), (Zone::Battlefield, n));
}
