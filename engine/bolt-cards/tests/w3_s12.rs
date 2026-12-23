//! Cards push 3, Standard lane S12. Scripts in src/scripts/w3_s12.rs. Helpers copied from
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => first(g),
    };
    act(g, a);
}

/// Steps until attackers are declared, then declares `attackers` at seat 1; the attack triggers wait.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        let action = if g.multi_combat {
            Action::AttackPlayer(a, 1)
        } else {
            Action::Attack(a)
        };
        act(g, action);
    }
    act(g, Action::FinishAttacks);
}

/// Attacks seat 1 with `attackers`, unblocked, through combat, with the first legal answers.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    declare(g, attackers);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Puts a card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Kills `victim` with player 0's Murder, answering what follows with `f`.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, f);
}

/// Chooses the object `t` as the target now asked for, then resolves everything.
fn cast_target(g: &mut Game, t: ObjId) {
    act(g, Action::Target(Target::Object(t)));
    settle(g);
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat, with the first legal answers.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

#[test]
fn every_lane_w3_s12_card_is_supported() {
    // Parked:
    // Darkness Descends: needs -1/-1 counters on each creature as one event — MinusCounterEach places one counter for one player at a time.
    // Luminollusk: needs vivid life gain — no life gain equal to the colors among your permanents.
    // Puca's Eye: needs become the chosen color on entering — and "activate only if there are five colors among permanents you control".
    // Spiral into Solitude: needs exile enchanted creature after its Aura is sacrificed for the cost — LpOEffect::ExileEnchanted needs the Aura on the battlefield.
    // Wary Farmer: needs creature entered under your control this turn condition — only the last-turn condition exists.
    // The Rise of Sozin // Fire Lord Sozin: needs firebending mana that lasts until end of combat — attack-trigger mana empties at the end of the declare attackers step; also a named-card exile from a graveyard, hand and library.
    // White Lotus Tile: needs mana equal to your largest shared creature type — only damage counts it (DamageSlotGreatestSharedType).
    // Waterbender Ascension: needs waterbend costs — tapping artifacts and creatures to pay for an activation.
    // Firebending Student: needs firebending mana that lasts until end of combat — attack-trigger mana empties at the end of the declare attackers step.
    // Elemental Teachings: needs an opponent-splits search for land cards onto the battlefield — SearchDifferentNamesOpponentSplits takes any cards, and only to hand or graveyard.
    // Iroh, Grand Lotus: needs firebending mana that lasts until end of combat — attack-trigger mana empties at the end of the declare attackers step; also granted flashback to graveyard cards on your turn.
    // Toph, the First Metalbender: needs nontoken artifacts you control are lands — no static that adds the land type.
    // Destined Confrontation: needs each player keeps creatures with total power N or less — no such choice.
    // Ember Island Production: needs token copy with a set size and an added creature type — no copy that is a 4/4 Hero or 2/2 Coward in addition.
    // Ruinous Waterbending: needs waterbend costs — tapping artifacts and creatures to pay for a spell's additional cost.
    // Fire Nation Attacks: needs a new token — "2/2 red Soldier creature token with firebending 1".
    // Yip Yip!: needs keyword grant if the target has a subtype — only PumpIfSubtype exists.
    // Sparring Dummy: needs mill then take a land card and check a milled Lesson — no such mill effect.
    // Dragonfly Swarm: needs Lesson card in your graveyard condition — also power equal to the noncreature, nonland cards in your graveyard.
    // Lost Days: needs owner chooses second from the top or bottom — SecondFromTop gives no choice.
    // Walltop Sentries: needs Lesson card in your graveyard condition — only the Elf card one exists.
    // Vindictive Warden: needs firebending mana that lasts until end of combat — attack-trigger mana empties at the end of the declare attackers step.
    // Norman Osborn // Green Goblin: needs granted mayhem to graveyard cards — also a discount for spells cast from your graveyard.
    // Cosmic Spider-Man: needs other creatures of a subtype gain keywords — GrantSubtypeYouControlEot includes the source.
    // With Great Power . . .: needs enchant "you control" rechecked as a state-based action — an Aura stays on a creature its controller no longer controls.
    // Black Cat, Cunning Thief: needs look at an opponent's top cards and exile some face down to play — no such look, pick and play effect.
    // Shadow of the Goblin: needs trigger on a land played or a spell cast from anywhere but your hand — only the from-exile one covers both.
    // Silk, Web Weaver: needs web-slinging as a card's own alternative cost — only the granted one exists (GrPdExt::legendary_web_slinging); also a new token, "1/1 green and white Human Citizen creature token".
    // Interdimensional Web Watch: needs mana spendable only on spells from exile — no such restriction.
    // Heroes' Hangout: needs "until the end of your next turn" for a chosen card with more than two players — LookTo::PlayFromExile ends two turns later.
    // Web-Warriors: needs a +1/+1 counter on each other creature you control — only CountersAll and the by-subtype one exist.
    for name in bolt_cards::scripts::W3_S12_SCRIPTED {
        supported(name);
    }
    // Already supported at 68da7a6b (keywords only).
    for name in ["Hullcarver", "Tajuru Pathwarden"] {
        supported(name);
    }
}

#[test]
fn requiting_hex_gains_life_only_when_blighted() {
    let mut g = game2();
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Ordinary Bear");
    let hex = hand(&mut g, 0, "Requiting Hex");
    assert!(
        !g.legal_actions().contains(&Action::CastModal(hex, 1)),
        "the life needs a blight"
    );
    act(&mut g, Action::CastModal(hex, 0));
    assert_eq!(object_targets(&g), vec![small], "not {big:?}: mana value 4");
    cast_target(&mut g, small);
    assert_eq!(g.obj(small).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40]);

    let small = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Ordinary Bear");
    let hex = hand(&mut g, 0, "Requiting Hex");
    act(&mut g, Action::CastWith(hex, mine));
    cast_target(&mut g, small);
    assert_eq!(g.obj(small).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![42, 40]);
    assert_eq!((g.power(mine), g.toughness(mine)), (3, 4), "blighted 1");
}

#[test]
fn sizzling_changeling_exiles_a_card_to_play_through_your_next_turn() {
    let mut g = game2();
    let c = put(&mut g, 0, "Sizzling Changeling");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    assert!(g.has_subtype(c, "Goblin"));
    murder(&mut g, c, first);
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    turn_of(&mut g, 5, 0);
    assert!(g.legal_actions().contains(&Action::Cast(bolt)), "your next turn");
    turn_of(&mut g, 7, 0);
    assert!(!g.legal_actions().contains(&Action::Cast(bolt)), "too late");
}

#[test]
fn eclipsed_kithkin_takes_a_kithkin_forest_or_plains() {
    let mut g = game2();
    on_top(&mut g, 0, "Mountain");
    let forest = on_top(&mut g, 0, "Forest");
    let watcher = on_top(&mut g, 0, "Crossroads Watcher");
    on_top(&mut g, 0, "Lightning Bolt");
    let n = g.players[0].library.len();
    let k = hand(&mut g, 0, "Eclipsed Kithkin");
    act(&mut g, Action::Cast(k));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    assert!(l.contains(&Action::No), "you may");
    assert_eq!(l.len(), 3, "the Forest, the Kithkin and none: {l:?}");
    act(&mut g, Action::Pick(watcher));
    settle(&mut g);
    assert_eq!(g.obj(watcher).zone, Zone::Hand);
    assert_eq!(g.obj(forest).zone, Zone::Library);
    assert_eq!(g.players[0].library.len(), n - 1, "the rest are on the bottom");
}

#[test]
fn silvergill_peddler_loots_when_tapped() {
    let mut g = game2();
    let p = put(&mut g, 0, "Silvergill Peddler");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let n = hand_len(&g, 0);
    declare(&mut g, &[p]);
    run(&mut g, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|&a| a == Action::Discard(bolt))
            .unwrap_or(l[0])
    });
    assert_eq!(hand_len(&g, 0), n, "drew one, discarded one");
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
}

#[test]
fn boggart_prankster_pumps_an_attacking_goblin() {
    let mut g = game2();
    let p = put(&mut g, 0, "Boggart Prankster");
    let goblin = put(&mut g, 0, "Skirk Prospector");
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[goblin, bears]);
    assert_eq!(
        object_targets(&g),
        vec![goblin],
        "attacking Goblins only: not {p:?}, {bears:?}"
    );
    act(&mut g, Action::Target(Target::Object(goblin)));
    settle(&mut g);
    assert_eq!((g.power(goblin), g.toughness(goblin)), (2, 1));
}

#[test]
fn enraged_flamecaster_pings_for_mana_value_four() {
    let mut g = game2();
    put(&mut g, 0, "Enraged Flamecaster");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(life(&g), vec![40, 40]);
    let giant = hand(&mut g, 0, "Ordinary Bear");
    cast_with(&mut g, giant, first);
    assert_eq!(life(&g), vec![40, 38]);
}

#[test]
fn crossroads_watcher_grows_for_another_creature_of_yours() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Crossroads Watcher");
    cast_with(&mut g, w, first);
    assert_eq!(g.power(w), 3, "not for itself");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!((g.power(w), g.toughness(w)), (4, 3));
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.power(w), 3);
}

#[test]
fn chitinous_graspling_is_every_creature_type_with_reach() {
    let mut g = game2();
    let c = put(&mut g, 0, "Chitinous Graspling");
    assert!(g.has_subtype(c, "Goblin") && g.has_subtype(c, "Merfolk"));
    assert!(g.keywords(c).has(Keywords::REACH));
}

/// Chooses mode `m` when asked, and the target `t` when it's offered.
fn mode_then(m: u8, t: Option<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        [
            Some(Action::Mode(m)),
            t.map(|t| Action::Target(Target::Object(t))),
        ]
        .into_iter()
        .flatten()
        .find(|a| l.contains(a))
        .unwrap_or(l[0])
    }
}

/// Crews `v` (its ability `n`) with `by` (enough power alone).
fn crew_with(g: &mut Game, v: ObjId, n: usize, by: ObjId) {
    act(g, Action::ActivateWith(v, n, by));
    settle(g);
    assert!(g.types_of(v).creature, "crewed");
    assert!(g.obj(by).tapped);
}

#[test]
fn momo_leaves_with_a_choice_of_three() {
    for m in 0..3u8 {
        let mut g = game2();
        let momo = put(&mut g, 0, "Momo, Playful Pet");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let mut scried = false;
        let mut choose = mode_then(m, Some(bears));
        murder(&mut g, momo, |g| {
            scried |= matches!(g.decision, Some(Decision::Scry { .. }));
            assert!(!object_targets(g).contains(&theirs), "a creature you control");
            choose(g)
        });
        assert_eq!(tokens(&g, 0, "Food").len(), usize::from(m == 0));
        assert_eq!(g.power(bears), if m == 1 { 3 } else { 2 });
        assert_eq!(scried, m == 2);
    }
}

#[test]
fn sokkas_haiku_counters_draws_mills_and_untaps_a_land() {
    let mut g = game2();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let haiku = hand(&mut g, 0, "Sokka's Haiku");
    let island = put(&mut g, 1, "Island");
    g.objects[island.0 as usize].tapped = true;
    let library = g.players[0].library.len();
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::Cast(haiku));
    let n = hand_len(&g, 0);
    act(&mut g, Action::Target(Target::Object(bears)));
    cast_target(&mut g, island);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.players[0].library.len(), library - 4, "one drawn, three milled");
    assert_eq!(
        g.players[0].graveyard.len(),
        5,
        "the spell, the Haiku and three milled"
    );
    assert!(!g.obj(island).tapped);
}

#[test]
fn fire_nation_engineer_rewards_a_raid() {
    let mut g = game2();
    let e = put(&mut g, 0, "Fire Nation Engineer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ship = put(&mut g, 0, "Fire Nation Warship");
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[bears]);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.step, Step::End);
    let l = object_targets(&g);
    assert!(
        l.contains(&bears) && l.contains(&ship),
        "a creature or an uncrewed Vehicle"
    );
    assert!(!l.contains(&e) && !l.contains(&ring) && !l.contains(&theirs));
    cast_target(&mut g, ship);
    assert_eq!(g.obj(ship).counters, 1);

    let mut g = game2();
    put(&mut g, 0, "Fire Nation Engineer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.obj(bears).counters, 0, "you didn't attack");
}

#[test]
fn twin_blades_enters_attached_with_double_strike() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let blades = hand(&mut g, 0, "Twin Blades");
    act(&mut g, Action::Cast(blades));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(!object_targets(&g).contains(&theirs));
    cast_target(&mut g, bears);
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    assert!(g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
    attack(&mut g, &[bears]);
    assert_eq!(life(&g), vec![40, 34]);
    advance(&mut g, |g| g.turn == 4);
    assert!(!g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
    assert_eq!(g.power(bears), 3, "still equipped");
    let other = put(&mut g, 0, "Elvish Warrior");
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(blades, 0));
    cast_target(&mut g, other);
    assert_eq!((g.power(other), g.power(bears)), (3, 2));
}

#[test]
fn professor_zei_loots_and_returns_a_spell_on_your_turn() {
    let mut g = game2();
    let zei = put(&mut g, 0, "Professor Zei, Anthropologist");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(zei, 0, bolt));
    settle(&mut g);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);

    advance(&mut g, |g| g.turn == 4 && g.pending == Pending::Priority(0));
    g.objects[zei.0 as usize].tapped = false;
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Activate(zei, 1)), "only during your turn");
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(zei, 1));
    assert_eq!(object_targets(&g), vec![bolt], "not {bears:?}");
    cast_target(&mut g, bolt);
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    assert_eq!(g.obj(zei).zone, Zone::Graveyard);
}

#[test]
fn fire_nation_warship_is_crewed_and_leaves_a_clue() {
    let mut g = game2();
    let ship = put(&mut g, 0, "Fire Nation Warship");
    let small = put(&mut g, 0, "Llanowar Elves");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.types_of(ship).creature);
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(ship, 0, ship)),
        "it can't crew itself"
    );
    crew_with(&mut g, ship, 0, bears);
    assert!(!g.obj(small).tapped);
    assert_eq!((g.power(ship), g.toughness(ship)), (4, 4));
    murder(&mut g, ship, first);
    assert_eq!(g.obj(ship).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn glider_kids_scries() {
    let mut g = game2();
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    let k = hand(&mut g, 0, "Glider Kids");
    let mut asked = false;
    cast_with(&mut g, k, |g| {
        asked |= g.decision
            == Some(Decision::Scry {
                cards: vec![bolt],
                kept: vec![],
            });
        let l = g.legal_actions();
        l.iter().copied().find(|&a| a == Action::No).unwrap_or(l[0])
    });
    assert!(asked, "scry 1");
    assert!(g.keywords(k).has(Keywords::FLYING));
}

#[test]
fn callous_inspector_hurts_you_and_leaves_a_clue() {
    let mut g = game2();
    let c = put(&mut g, 0, "Callous Inspector");
    murder(&mut g, c, first);
    assert_eq!(life(&g), vec![39, 40]);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn pirate_peddlers_grow_when_you_sacrifice_another_permanent() {
    let mut g = game2();
    let p = put(&mut g, 0, "Pirate Peddlers");
    let goblin = put(&mut g, 0, "Skirk Prospector");
    let theirs = put(&mut g, 1, "Pirate Peddlers");
    act(&mut g, Action::ActivateWith(goblin, 0, goblin));
    settle(&mut g);
    assert_eq!(g.obj(goblin).zone, Zone::Graveyard);
    assert_eq!(
        (g.obj(p).counters, g.obj(theirs).counters),
        (1, 0),
        "you sacrificed it"
    );
    let bears = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, bears, first);
    assert_eq!(g.obj(p).counters, 1, "destroyed, not sacrificed");
}

#[test]
fn fire_nation_raider_investigates_after_an_attack() {
    for raid in [false, true] {
        let mut g = game2();
        let bears = put(&mut g, 0, "Grizzly Bears");
        if raid {
            attack(&mut g, &[bears]);
        }
        let r = hand(&mut g, 0, "Fire Nation Raider");
        cast_with(&mut g, r, first);
        assert_eq!(tokens(&g, 0, "Clue").len(), usize::from(raid));
    }
}

#[test]
fn earth_rumble_makes_a_land_creature_that_can_fight() {
    for fight in [true, false] {
        let mut g = game2();
        let plains = named(&g, 0, "Plains")[0];
        let theirs = put(&mut g, 1, "Llanowar Elves");
        let mine = put(&mut g, 0, "Elvish Warrior");
        let r = hand(&mut g, 0, "Earth Rumble");
        act(&mut g, Action::Cast(r));
        assert!(
            !object_targets(&g).contains(&named(&g, 1, "Plains")[0]),
            "a land you control"
        );
        act(&mut g, Action::Target(Target::Object(plains)));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!((g.power(plains), g.toughness(plains)), (2, 2));
        assert_eq!(object_targets(&g), vec![theirs]);
        act(&mut g, Action::Target(Target::Object(theirs)));
        let l = object_targets(&g);
        assert!(
            l.contains(&mine) && l.contains(&plains),
            "the land is a creature now: {l:?}"
        );
        if fight {
            act(&mut g, Action::Target(Target::Object(mine)));
        } else {
            act(&mut g, Action::No);
        }
        settle(&mut g);
        assert_eq!(g.obj(theirs).zone == Zone::Graveyard, fight);
        assert_eq!(g.obj(mine).damage, i32::from(fight));
    }
}

#[test]
fn earthbending_lesson_animates_a_land_that_comes_back_tapped() {
    let mut g = game2();
    let plains = named(&g, 0, "Plains")[0];
    let l = hand(&mut g, 0, "Earthbending Lesson");
    act(&mut g, Action::Cast(l));
    cast_target(&mut g, plains);
    assert!(g.types_of(plains).creature && g.types_of(plains).land);
    assert_eq!((g.power(plains), g.toughness(plains)), (4, 4));
    assert!(g.keywords(plains).has(Keywords::HASTE));
    murder(&mut g, plains, first);
    assert_eq!(g.obj(plains).zone, Zone::Battlefield, "returned");
    assert!(g.obj(plains).tapped);
    assert!(!g.types_of(plains).creature);
}

#[test]
fn misty_palms_oasis_enters_tapped_and_cycles_itself_away() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Misty Palms Oasis");
    act(&mut g, Action::PlayLand(o));
    settle(&mut g);
    assert!(g.obj(o).tapped);
    turn_of(&mut g, 5, 0);
    g.objects[o.0 as usize].tapped = false;
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(o, 0));
    settle(&mut g);
    assert_eq!(g.obj(o).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1);
    let o = put(&mut g, 0, "Misty Palms Oasis");
    g.manual_mana[0] = true;
    let l = g.legal_actions();
    let taps = |c: u8| l.contains(&Action::TapForMana(o, c));
    assert_eq!(
        [taps(0), taps(1), taps(2), taps(3), taps(4)],
        [true, false, true, false, false]
    );
}

#[test]
fn arana_counts_attackers_and_modified_hits() {
    let mut g = game2();
    let arana = put(&mut g, 0, "Araña, Heart of the Spider");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Elvish Warrior");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    let below = g.players[0].library[g.players[0].library.len() - 2];
    declare(&mut g, &[bears, other]);
    let l = object_targets(&g);
    assert!(
        l.contains(&bears) && l.contains(&other) && !l.contains(&arana),
        "attacking creatures"
    );
    act(&mut g, Action::Target(Target::Object(bears)));
    while g.step != Step::Main2 {
        step(&mut g);
    }
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(life(&g), vec![40, 35]);
    assert_eq!(g.obj(bolt).zone, Zone::Exile, "the modified creature hit");
    assert_eq!(
        g.obj(below).zone,
        Zone::Library,
        "the unmodified one gave nothing"
    );
    assert!(g.legal_actions().contains(&Action::Cast(bolt)), "this turn");
    turn_of(&mut g, 5, 0);
    assert!(!g.legal_actions().contains(&Action::Cast(bolt)));
}

#[test]
fn flash_thompson_taps_untaps_or_both() {
    for m in 0..3u8 {
        let mut g = game2();
        let up = put(&mut g, 1, "Grizzly Bears");
        let down = put(&mut g, 0, "Elvish Warrior");
        g.objects[down.0 as usize].tapped = true;
        let f = hand(&mut g, 0, "Flash Thompson, Spider-Fan");
        act(&mut g, Action::Cast(f));
        let mut seen = 0;
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(m)) {
                return Action::Mode(m);
            }
            let first_word = seen == 0 && m != 1;
            seen += 1;
            let t = Action::Target(Target::Object(if first_word { up } else { down }));
            assert!(l.contains(&t));
            t
        });
        assert_eq!(g.obj(up).tapped, m != 1, "mode {m}");
        assert_eq!(g.obj(down).tapped, m == 0, "mode {m}");
    }
    // Both on the same creature: it's tapped, then untapped.
    let mut g = game2();
    let one = put(&mut g, 1, "Grizzly Bears");
    let f = hand(&mut g, 0, "Flash Thompson, Spider-Fan");
    act(&mut g, Action::Cast(f));
    let mut chosen = 0;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(2)) {
            return Action::Mode(2);
        }
        let t = Action::Target(Target::Object(one));
        assert!(l.contains(&t), "the same creature for both");
        chosen += 1;
        t
    });
    assert_eq!(chosen, 2);
    assert!(!g.obj(one).tapped);
}

#[test]
fn school_daze_draws_three_or_counters_and_draws() {
    let mut g = game2();
    let d = hand(&mut g, 0, "School Daze");
    let n = hand_len(&g, 0);
    assert!(
        !g.legal_actions().contains(&Action::CastModal(d, 1)),
        "no spell to counter"
    );
    act(&mut g, Action::CastModal(d, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 2);

    let mut g = game2();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let d = hand(&mut g, 0, "School Daze");
    act(&mut g, Action::Cast(bears));
    let n = hand_len(&g, 0);
    act(&mut g, Action::CastModal(d, 1));
    cast_target(&mut g, bears);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn ezekiel_sims_pumps_a_spider_each_combat_of_yours() {
    let mut g = game2();
    let e = put(&mut g, 0, "Ezekiel Sims, Spider-Totem");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let changeling = put(&mut g, 0, "Chitinous Graspling");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let l = object_targets(&g);
    assert!(
        l.contains(&e) && l.contains(&changeling) && !l.contains(&bears),
        "Spiders you control"
    );
    cast_target(&mut g, e);
    assert_eq!((g.power(e), g.toughness(e)), (5, 7));
    advance(&mut g, |g| g.turn == 4);
    assert_eq!((g.power(e), g.toughness(e)), (3, 5));
    advance(&mut g, |g| g.turn == 5);
    assert_eq!(g.power(e), 3, "not on the opponent's turn");
}

#[test]
fn morbius_digs_from_the_graveyard() {
    let mut g = game2();
    let m = graveyard(&mut g, 0, "Morbius the Living Vampire");
    let plains = on_top(&mut g, 0, "Island");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    let mut picked = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if !picked {
            picked = true;
            assert!(!l.contains(&Action::No), "one must be taken");
            return Action::Pick(bolt);
        }
        l[0]
    });
    assert_eq!(g.obj(m).zone, Zone::Exile);
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    let bottom = &g.players[0].library[..2];
    assert!(bottom.contains(&plains) && bottom.contains(&bears));
}

#[test]
fn daily_bugle_reporters_puff_up_or_dig_up() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Elvish Warrior");
    let r = hand(&mut g, 0, "Daily Bugle Reporters");
    act(&mut g, Action::Cast(r));
    let mut want = vec![a, b];
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Mode(0)) {
            return Action::Mode(0);
        }
        assert!(g.legal_actions().contains(&Action::No), "up to two");
        Action::Target(Target::Object(want.remove(0)))
    });
    assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 1));

    let mut g = game2();
    let small = graveyard(&mut g, 0, "Grizzly Bears");
    let big = graveyard(&mut g, 0, "Ordinary Bear");
    let r = hand(&mut g, 0, "Daily Bugle Reporters");
    act(&mut g, Action::Cast(r));
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Mode(1)) {
            return Action::Mode(1);
        }
        assert_eq!(object_targets(g), vec![small], "not {big:?}");
        Action::Target(Target::Object(small))
    });
    assert_eq!(g.obj(small).zone, Zone::Hand);
}

#[test]
fn arana_triggers_on_a_hit_to_any_opponent() {
    let mut g = multi(4);
    let arana = put(&mut g, 0, "Araña, Heart of the Spider");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    attack_seat(&mut g, &[arana], 2);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
}

#[test]
fn enraged_flamecaster_hits_all_three_opponents() {
    let mut g = multi(4);
    put(&mut g, 0, "Enraged Flamecaster");
    let bear = hand(&mut g, 0, "Ordinary Bear");
    cast_with(&mut g, bear, first);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
}

#[test]
fn sizzling_changeling_lasts_through_three_opponents_turns() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Sizzling Changeling");
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    murder(&mut g, c, first);
    for turn in 4..=7 {
        advance(&mut g, |g| g.turn == turn && g.pending == Pending::Priority(0));
        assert!(g.legal_actions().contains(&Action::Cast(bolt)), "turn {turn}");
    }
    assert_eq!(g.active, 0, "turn 7 is your next turn");
    advance(&mut g, |g| g.turn == 8 && g.pending == Pending::Priority(0));
    assert!(
        !g.legal_actions().contains(&Action::Cast(bolt)),
        "it ended with that turn"
    );
}
