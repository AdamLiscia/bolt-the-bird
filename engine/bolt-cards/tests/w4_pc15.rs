//! Cards push 4, lane PC15 (Commander precon cards). Scripts in src/scripts/w4_pc15.rs. Helpers copied from
//! handoff/push4/test_helpers.rs.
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

#[test]
fn every_lane_w4_pc15_card_is_supported() {
    supported("Burning Vengeance");
    supported("Fiery Temper");
    supported("Hadana's Climb");
    supported("Moritte of the Frost");
    supported("Refuse // Cooperate");
    supported("Search for Azcanta");
    supported("Showdown of the Skalds");
    supported("Spreading Insurrection");
    supported("Thousand Winds");
    supported("Wingmate Roc");

    // Waiting for a lane already written (claims kept).
    // Ancient Cornucopia: waits for lane casttrig's spell trigger with colors; the rest is ready
    //   (`StopIfDoneThisTurn`, `MayContinue`, `MarkDoneThisTurn`, life by `N::Extra(Stat::Colors)`).
    // Brenard, Ginger Sculptor: waits for lane p5's group static ("a Food or a Golem" once); the token
    //   copy is ready (lane C).
    // Greven, Predator Captain: waits for lane count2's `SacrificeCreature`, `SacrificedPower` and
    //   `SacrificedToughness`; +X/+0 is ready (`N::LifeLost(W::You)`).
    // Kestia, the Cultivator: waits for lane scope's `W4cScopeGroupAttacks` ("enchanted creature or
    //   enchantment creature"); bestow is ready.
    // Nameless Inversion: waits for lane type's `no_creature_types`; +3/-3 is ready.
    // Runic Repetition: waits for lane p11's `OrExiled(&[Flashback, OwnedByYou])`; `Effect::Bounce`
    //   returns it.
    // Sanctum of Eternity: waits for lane p11's `Commander` with `OwnedByYou`; the rest is ready.
    // Shields of Velis Vel: waits for lane type's `CreaturesOfPlayer` with `all_creature_types`; +0/+1 is
    //   ready.
    //
    // Parked (claims released).
    // Altar of the Pantheon: [needs:other] "Your devotion to each color and each combination of colors is
    //   increased by one."
    // Archangel Avacyn: dietrig: [needs:keyword-trigger] "When a non-Angel creature you control dies":
    //   lane p1's dies trigger has no "not this subtype". Lane search has the next upkeep.
    // Archfiend of Spite: dmgtrig: [needs:choice] "loses that much life unless they sacrifice that many
    //   permanents of their choice". Its madness is ready.
    // Arlinn Kord: scope: [needs:other] an emblem with "Creatures you control have haste and" an activated
    //   damage ability.
    // Arlinn, the Pack's Hope: daybound: [needs:other] "Daybound", "Nightbound"; [needs:multiplayer]
    //   "Until your next turn, you may cast creature spells as though they had flash, and each creature you
    //   control enters with an additional +1/+1 counter on it."
    // Brimaz, King of Oreskos: tokens: [needs:other] "create a 1/1 white Cat Soldier creature token with
    //   vigilance that's blocking that creature" (lane copy2 does it for copies only).
    // Budoka Gardener // Dokai, Weaver of Life: flip cards: [needs:other] "flip this creature", and the
    //   pool row has no flipped half.
    // Chainer, Nightmare Adept: trigger conditions: [needs:keyword-trigger] "Whenever a nontoken creature
    //   you control enters, if you didn't cast it from your hand"; [needs:other] haste for that one creature
    //   "until your next turn". The graveyard cast is ready (lane E).
    // Chandra, Fire of Kaladesh: cond: [needs:count] "If Chandra has dealt 3 or more damage this turn"; an
    //   emblem for "Each player dealt damage this way".
    // Cliffside Rescuer: prevent: [needs:other] "Target permanent you control gains protection from each
    //   of your opponents until end of turn."
    // Cloudform: manifest and attach: [needs:other] "it becomes an Aura with enchant creature. Manifest
    //   the top card of your library and attach this enchantment to it" (lane facedown manifests, but
    //   attaches nothing).
    // Cosima, God of the Voyage: hold: [needs:zone-cast] an ability that works while its source is in
    //   exile, "Whenever a land you control enters, if Cosima is exiled", with voyage counters on the exiled
    //   card.
    // Creeping Renaissance: choice on resolution: [needs:choice] "Choose a permanent type. Return all
    //   cards of the chosen type from your graveyard to your hand."
    // Dream Cache: choice on resolution: [needs:choice] "put two cards from your hand both on top of your
    //   library or both on the bottom of your library": `DrawThenPutBack` has only the top.
    // Druid's Deliverance: prevent: [needs:other] "Prevent all combat damage that would be dealt to you
    //   this turn": lane prevent's `W4cPreventTo` has no you.
    // Duskmantle Seer: reveal: [needs:multiplayer] "each player reveals the top card of their library,
    //   loses life equal to that card's mana value, then puts it into their hand".
    // Elsha of the Infinite: zonecast2: [needs:zone-cast] "You may cast noncreature spells from the top of
    //   your library. If you cast a spell this way, you may cast it as though it had flash."
    // Exchange of Words: text boxes: [needs:other] "exchange the text boxes of those creatures".
    // Fleetfoot Panther: group: [needs:choice] "return a green or white creature you control to its
    //   owner's hand", chosen as it resolves: `ReturnCreatureOfColorYouControl` takes one color.
    // Frenetic Sliver: scope: [needs:other] "All Slivers have" an activated ability (lane p2 grants one),
    //   then "If this permanent is on the battlefield, flip a coin" and its own return at the next end step.
    // Ghalta and Mavren: tokens: [needs:count] "a tapped and attacking X/X green Dinosaur creature token
    //   with trample": `TokenXx` can't attack.
    // Ghired's Belligerence: delay: [needs:keyword-trigger] "Whenever a creature dealt damage this way
    //   dies this turn, populate." Lane targets divides X.
    // Gift of Doom: actcost2: [needs:cost] "Morph—Sacrifice another creature."; [needs:choice] "As this
    //   Aura is turned face up, you may attach it to a creature."
    // Grave Scrabbler: cond: [needs:branch] "if its madness cost was paid". Madness is ready.
    // Great Train Heist: delay: [needs:keyword-trigger] "Whenever a creature you control deals combat
    //   damage to that player this turn": lane delay's `CombatDamage` has neither your creatures nor that
    //   one player.
    // Ground Seal: restrict2: [needs:other] "Cards in graveyards can't be the targets of spells or
    //   abilities."
    // Happily Ever After: cond: [needs:branch] "six or more card types among permanents you control and/or
    //   cards in your graveyard" (and "five colors among permanents you control") as a trigger's condition.
    // Hunting Wilds: cond: [needs:other] "If this spell was kicked, untap all Forests put onto the
    //   battlefield this way. They become 3/3 green creatures with haste that are still lands."
    // Impulsive Maneuvers: prevent: [needs:other] "the next time that creature would deal combat damage
    //   this turn, it deals double that damage instead", or "prevent that damage".
    // Invincible Hymn: count2: [needs:count] "Count the number of cards in your library. Your life total
    //   becomes that number."
    // Jace, Vryn's Prodigy: cond: [needs:branch] "If there are five or more cards in your graveyard" as it
    //   resolves (lane cond counts them); [needs:multiplayer] "gets -2/-0 until your next turn":
    //   `PumpUntilYourNextTurn` ends after two turns, wrong with three or more players.
    // Kadena's Silencer: counter abilities: [needs:other] "counter all abilities your opponents control"
    //   (the one effect also counters spells and makes tokens). Lane facedown has megamorph.
    // Karplusan Minotaur: coins: [needs:cost] "Cumulative upkeep—Flip a coin."; [needs:choice] "any target
    //   of an opponent's choice".
    // Kitt Kanto, Mayhem Diva: group: [needs:cost] "you may tap two untapped creatures you control. When
    //   you do", inside a triggered ability.
    // Lathiel, the Bounteous Dawn: counters2: [needs:counters] "distribute up to that many +1/+1 counters
    //   among any number of other target creatures": lane targets divides only X or a greatest power.
    // Liliana's Contract: cond: [needs:branch] "if you control four or more Demons with different names"
    //   as a trigger's condition: `WinIfSubtypeDifferentNames` checks only as it resolves.
    // Lion Sash: cond: [needs:branch] "If it was a permanent card, put a +1/+1 counter on this permanent."
    //   The rest is ready (lane A's scale, reconfigure).
    // Mandate of Peace: phases: [needs:other] "End the combat phase."
    // Master of Predicaments: reveal: [needs:choice] "That player guesses whether the card's mana value is
    //   greater than 4."
    // Mila, Crafty Companion: atktrig: [needs:keyword-trigger] "Whenever an opponent attacks one or more
    //   planeswalkers you control"; the back's "Exile it at the beginning of your next upkeep".
    // Mogg Assassin: group: [needs:choice] "that opponent chooses target creature".
    // Nacatl War-Pride: restrict2: [needs:other] "This creature must be blocked by exactly one creature if
    //   able": the forced block is an effect of attacking, which the attacking token copies wouldn't have.
    //   The copies are ready (lane C's `DefendersCreatures`).
    // Nicol Bolas, the Ravager: count2: [needs:count] "Exile all but the bottom card of target player's
    //   library." Lane targets has "creature or planeswalker card".
    // Phyrexian Processor: castx: [needs:choice] "As this artifact enters, pay any amount of life", then
    //   "where X is the life paid as this artifact entered".
    // Planeswalker's Mischief: zonecast2: [needs:random] "Target opponent reveals a card at random from
    //   their hand"; [needs:zone-cast] castable free while exiled, returned at the next end step "if you
    //   haven't cast it".
    // Plargg, Dean of Chaos: reveal: [needs:other] "until you reveal a nonlegendary, nonland card with
    //   mana value 3 or less. You may cast that card without paying its mana cost."; [needs:choice] the
    //   back's "tap any number of creatures you control".
    // Profane Transfusion: count2: [needs:other] "Two target players exchange life totals", then an X/X by
    //   "the difference between those players' life totals".
    // Psychic Battle: change of targets: [needs:keyword-trigger] "Whenever a player chooses one or more
    //   targets".
    // Realmbreaker, the Invasion Tree: gyreturn: [needs:other] "It gains 'If this land would leave the
    //   battlefield, exile it instead of putting it anywhere else.'" for a chosen land card. Lane search
    //   finds any number of Praetors.
    // Sisay, Weatherlight Captain: count2: [needs:other] "Search your library for a legendary permanent
    //   card with mana value less than Sisay's power". Her +1/+1 is ready (`N::ColorsAmong`).
    // Soul Foundry: actcost2: [needs:cost] "{X}, {T}: ... X is the mana value of that card";
    //   [needs:choice] "you may exile a creature card from your hand".
    // Space Beleren: sectors: [needs:other] "Space sculptor".
    // Tectonic Hellion: count2: [needs:multiplayer] "each player who controls the most lands sacrifices
    //   two lands of their choice".
    // The Eternal Wanderer: restrict2: [needs:other] "No more than one creature can attack The Eternal
    //   Wanderer each combat."; a return "at the beginning of that player's next end step". Lane p3 has the
    //   -4.
    // Tovolar's Huntmaster: daybound: [needs:other] "Daybound", "Nightbound".
    // Unsettled Mariner: trigger conditions: [needs:keyword-trigger] "counter that spell or ability unless
    //   its controller pays {1}": lane c2 has this trigger (Parnesse) only with a payment in life.
    // Valentin, Dean of the Vein: dietrig: [needs:other] "If a nontoken creature an opponent controls
    //   would die, exile it instead. When you do, you may pay {2}." Lane replace has Kalitas's.
    // Valki, God of Lies: exiledwith: [needs:choice] "For each opponent, exile a creature card they
    //   revealed this way until Valki leaves the battlefield"; [needs:copy] "Valki becomes a copy of that
    //   card"; Tibalt's emblem.
    // Vesuvan Drifter: copy2: [needs:copy] "you may reveal the top card of your library. If you reveal a
    //   creature card this way, this creature becomes a copy of that card until end of turn, except it has
    //   flying."
    // Yannik, Scavenging Sentinel: counters2: [needs:counters] "distribute X +1/+1 counters among any
    //   number of target creatures, where X is the exiled creature's power".
    // Yusri, Fortune's Flame: coins: [needs:random] "choose a number between 1 and 5. Flip that many
    //   coins" with "for each flip you lose"; [needs:zone-cast] "you may cast spells from your hand this
    //   turn without paying their mana costs".
    // Zenith Flare: count2: [needs:count] "the number of cards with a cycling ability in your graveyard".
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// The first of `want` offered (as a target), else yes, else the first legal action.
fn aim(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
}

/// Passes until seat `q` has priority.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// `card` attacks one player each, unblocked, to the second main phase.
fn attack_each(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in attacks {
        act(g, Action::AttackPlayer(c, q));
    }
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

/// How seat 0's spell `card` is cast from their graveyard.
fn from_graveyard(g: &Game, card: ObjId) -> Action {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::CastFlashback(c) | Action::CastOmen(c) if *c == card))
        .expect("cast from the graveyard")
}

#[test]
fn burning_vengeance_deals_2_only_for_spells_from_your_graveyard() {
    let mut g = multi(4);
    put(&mut g, 0, "Burning Vengeance");
    let held = hand(&mut g, 0, "Think Twice");
    cast_with(&mut g, held, first);
    assert_eq!(life(&g), [40, 40, 40, 40], "from hand");
    act(&mut g, Action::CastFlashback(held));
    let mut players = Vec::new();
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            players = (0..4)
                .filter(|&q| can(g, Action::Target(Target::Player(q))))
                .collect();
        }
        aim(vec![Target::Player(2)])(g)
    });
    assert_eq!(players, [0, 1, 2, 3], "any target");
    assert_eq!(life(&g), [40, 40, 38, 40]);
    assert_eq!(g.obj(held).zone, Zone::Exile);
}

#[test]
fn fiery_temper_deals_3_and_its_madness_cost_is_red_and_no_life() {
    let mut g = game2();
    let temper = hand(&mut g, 0, "Fiery Temper");
    cast_with(&mut g, temper, aim(vec![Target::Player(1)]));
    assert_eq!(life(&g), [40, 37]);

    let bears = put(&mut g, 1, "Grizzly Bears");
    let temper = hand(&mut g, 0, "Fiery Temper");
    let triumph = hand(&mut g, 0, "Bitter Triumph");
    act(&mut g, Action::CastWith(triumph, temper));
    act(&mut g, Action::Target(obj(bears)));
    while !g.items.is_empty() && !matches!(g.pending, Pending::FreeCast(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.obj(temper).zone, Zone::Exile, "discarded into exile");
    let tapped = |g: &Game| g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    let before = tapped(&g);
    act(&mut g, Action::CastAlternative(temper));
    act(&mut g, Action::Target(Target::Player(1)));
    assert_eq!(tapped(&g) - before, 1, "madness {{R}}");
    settle(&mut g);
    assert_eq!(life(&g), [40, 34]);
}

/// The counter is counted: with it the creature has three. The Temple then doubles it.
#[test]
fn hadanas_climb_transforms_at_three_counters_and_the_temple_doubles_power() {
    let mut g = game2();
    let climb = put(&mut g, 0, "Hadana's Climb");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].counters = 1;
    let attacks = |g: &Game| g.active == 0 && matches!(g.pending, Pending::DeclareAttackers(_));
    advance(&mut g, attacks);
    assert_eq!(g.obj(bears).counters, 2);
    assert!(!g.obj(climb).transformed, "two counters");
    turn_of(&mut g, 5, 0);
    assert!(!g.obj(climb).transformed);
    advance(&mut g, attacks);
    assert_eq!(g.obj(bears).counters, 3);
    assert!(g.obj(climb).transformed && g.types_of(climb).land);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());

    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(climb, 0));
    assert!(!object_targets(&g).contains(&theirs), "a creature you control");
    run(&mut g, pick(vec![obj(bears)]));
    assert!(g.obj(climb).tapped);
    assert!(g.keywords(bears).has(Keywords::FLYING));
    assert_eq!((g.power(bears), g.toughness(bears)), (10, 10), "5/5 and +5/+5");
}

#[test]
fn moritte_copies_a_permanent_you_control_and_a_creature_gets_counters() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 2, "Serra Angel");
    let moritte = hand(&mut g, 0, "Moritte of the Frost");
    cast_with(&mut g, moritte, |g| {
        assert!(
            can(g, Action::Pick(ring)) && can(g, Action::No),
            "you may; any permanent"
        );
        assert!(!can(g, Action::Pick(theirs)), "one you control");
        Action::Pick(bears)
    });
    assert_eq!(g.def_of(moritte).name, "Grizzly Bears");
    assert_eq!((g.power(moritte), g.toughness(moritte)), (4, 4));
    assert!(g.types_of(moritte).legendary && g.types_of(moritte).snow);
    assert!(
        g.has_subtype(moritte, "Bear") && g.has_subtype(moritte, "Goblin"),
        "changeling"
    );
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "not legendary itself");

    let mut g = multi(4);
    let ring = put(&mut g, 0, "Sol Ring");
    let moritte = hand(&mut g, 0, "Moritte of the Frost");
    cast_with(&mut g, moritte, |_| Action::Pick(ring));
    assert_eq!(g.def_of(moritte).name, "Sol Ring");
    assert_eq!(g.obj(moritte).counters, 0, "not a creature");
    assert!(g.types_of(moritte).legendary && g.types_of(moritte).snow);
    assert!(!g.types_of(moritte).creature && !g.has_subtype(moritte, "Goblin"));

    let moritte = hand(&mut g, 0, "Moritte of the Frost");
    cast_with(&mut g, moritte, no_or_first);
    assert_eq!(g.obj(moritte).zone, Zone::Graveyard, "itself is a 0/0");
}

/// Seat 1 of 4 casts a spell with mana value 3; later the aftermath half copies a Bolt.
#[test]
fn refuse_burns_the_spells_controller_and_cooperate_copies_a_spell() {
    let mut g = multi(4);
    turn_of(&mut g, 4, 1);
    let refuse = hand(&mut g, 0, "Refuse // Cooperate");
    let spell = hand(&mut g, 1, "Divination");
    act(&mut g, Action::Cast(spell));
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(refuse));
    assert_eq!(object_targets(&g), [spell]);
    run(&mut g, aim(vec![obj(spell)]));
    assert_eq!(life(&g), [40, 37, 40, 40]);
    assert_eq!(g.obj(refuse).zone, Zone::Graveyard);

    turn_of(&mut g, 7, 0);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(2)));
    let cooperate = from_graveyard(&g, refuse);
    act(&mut g, cooperate);
    run(&mut g, aim(vec![obj(bolt), Target::Player(3)]));
    assert_eq!(life(&g), [40, 37, 37, 37]);
    assert_eq!(g.obj(refuse).zone, Zone::Exile);
}

/// To seat 0's next main phase with `filled` cards in the graveyard and the surveil answered
/// `surveil`; whether the transformation was offered, and the game.
fn azcanta(filled: usize, surveil: Action, transform: Action) -> (Game, ObjId, bool) {
    let mut g = game2();
    let search = put(&mut g, 0, "Search for Azcanta");
    for _ in 0..filled {
        graveyard(&mut g, 0, "Forest");
    }
    let mut offered = false;
    let mut guard = 0;
    while (g.turn, g.step) != (5, Step::Main1) || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match (&g.decision, g.pending) {
            (Some(Decision::Surveil { .. }), Pending::Decide(_)) => surveil,
            (Some(Decision::May), Pending::Decide(_)) => {
                offered = true;
                transform
            }
            (_, Pending::DeclareAttackers(_)) => Action::FinishAttacks,
            (_, Pending::DeclareBlockers(_)) => Action::FinishBlocks,
            (_, Pending::Priority(_)) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    (g, search, offered)
}

#[test]
fn search_for_azcanta_counts_the_surveiled_card_and_may_transform() {
    let (g, search, offered) = azcanta(6, Action::Yes, Action::Yes);
    assert!(offered && g.obj(search).transformed, "the seventh card");
    let (g, search, offered) = azcanta(6, Action::No, Action::Yes);
    assert!(!offered && !g.obj(search).transformed, "six cards");
    let (g, search, offered) = azcanta(6, Action::Yes, Action::No);
    assert!(offered && !g.obj(search).transformed, "you may");
}

#[test]
fn azcanta_takes_a_noncreature_nonland_card_of_the_top_four() {
    let (mut g, search, _) = azcanta(6, Action::Yes, Action::Yes);
    let bears = library(&mut g, 0, "Grizzly Bears");
    let bolt = library(&mut g, 0, "Lightning Bolt");
    let land = library(&mut g, 0, "Forest");
    let ring = library(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(search, 0));
    let mut asked = false;
    run(&mut g, |g| {
        if !asked && matches!(g.pending, Pending::Decide(_)) {
            asked = true;
            assert!(can(g, Action::Pick(bolt)) && can(g, Action::Pick(ring)));
            assert!(can(g, Action::No), "you may");
            assert!(!can(g, Action::Pick(bears)) && !can(g, Action::Pick(land)));
            return Action::Pick(bolt);
        }
        first(g)
    });
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    let bottom = &g.players[0].library[..3];
    for c in [bears, land, ring] {
        assert!(bottom.contains(&c), "on the bottom");
    }
}

/// Four seats: the cards can be played through your next turn, and chapters II and III each watch
/// one turn, for creature and noncreature spells alike.
#[test]
fn showdown_of_the_skalds_exiles_four_and_rewards_each_spell() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = library(&mut g, 0, "Sol Ring");
    let lions = library(&mut g, 0, "Savannah Lions");
    let angel = library(&mut g, 0, "Serra Angel");
    let land = library(&mut g, 0, "Forest");
    let saga = hand(&mut g, 0, "Showdown of the Skalds");
    cast_with(&mut g, saga, first);
    for c in [ring, lions, angel, land] {
        assert_eq!(g.obj(c).zone, Zone::Exile);
    }
    assert!(can(&g, Action::Cast(ring)) && can(&g, Action::PlayLand(land)));
    let sol = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, sol, first);
    assert_eq!(g.obj(bears).counters, 0, "chapter I watches nothing");

    turn_of(&mut g, 7, 0);
    assert!(can(&g, Action::Cast(angel)), "your next turn");
    cast_with(&mut g, lions, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).counters, 1, "a creature spell");
    cast_with(&mut g, ring, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).counters, 2, "a noncreature spell");

    turn_of(&mut g, 11, 0);
    assert!(!can(&g, Action::Cast(angel)), "over");
    assert_eq!(g.obj(saga).zone, Zone::Graveyard);
    let sol = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, sol, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).counters, 3, "chapter III, the Saga gone");
}

/// One spell before it: one copy, which takes another player's creature.
#[test]
fn spreading_insurrection_storms_over_two_opponents_creatures() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 1, "Serra Angel");
    let b = put(&mut g, 2, "Savannah Lions");
    for c in [a, b] {
        g.objects[c.0 as usize].tapped = true;
    }
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    let card = hand(&mut g, 0, "Spreading Insurrection");
    act(&mut g, Action::Cast(card));
    let offered = object_targets(&g);
    assert!(offered.contains(&a) && offered.contains(&b) && !offered.contains(&mine));
    act(&mut g, Action::Target(obj(a)));
    run(&mut g, aim(vec![obj(b)]));
    for c in [a, b] {
        assert_eq!(g.obj(c).controller, 0);
        assert!(!g.obj(c).tapped && g.keywords(c).has(Keywords::HASTE));
    }
    turn_of(&mut g, 4, 1);
    assert_eq!((g.obj(a).controller, g.obj(b).controller), (1, 2));
}

#[test]
fn thousand_winds_turned_up_returns_all_other_tapped_creatures() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let untapped = put(&mut g, 2, "Savannah Lions");
    let ring = put(&mut g, 3, "Sol Ring");
    let winds = hand(&mut g, 0, "Thousand Winds");
    act(&mut g, Action::CastAlternative(winds));
    settle(&mut g);
    assert_eq!((g.power(winds), g.toughness(winds)), (2, 2), "face down");
    for c in [mine, theirs, ring, winds] {
        g.objects[c.0 as usize].tapped = true;
    }
    act(&mut g, Action::Activate(winds, 0));
    settle(&mut g);
    assert_eq!(g.obj(mine).zone, Zone::Hand);
    assert_eq!(g.obj(theirs).zone, Zone::Hand);
    assert!(g.players[1].hand.contains(&theirs), "its owner's");
    assert_eq!(g.obj(untapped).zone, Zone::Battlefield);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield, "not a creature");
    assert_eq!(g.obj(winds).zone, Zone::Battlefield, "other");
    assert_eq!((g.power(winds), g.toughness(winds)), (5, 6));
}

#[test]
fn wingmate_roc_raids_for_a_bird_and_gains_life_for_each_attacker() {
    let mut g = multi(4);
    let lions = put(&mut g, 0, "Savannah Lions");
    let early = hand(&mut g, 0, "Wingmate Roc");
    cast_with(&mut g, early, first);
    assert!(tokens(&g, 0, "Bird").is_empty(), "no attack yet");
    attack_each(&mut g, &[(lions, 1)]);
    let roc = hand(&mut g, 0, "Wingmate Roc");
    cast_with(&mut g, roc, first);
    let birds = tokens(&g, 0, "Bird");
    assert_eq!(birds.len(), 1);
    let bird = birds[0];
    assert_eq!((g.power(bird), g.toughness(bird)), (3, 4));
    assert!(g.keywords(bird).has(Keywords::FLYING));

    turn_of(&mut g, 7, 0);
    assert_eq!(life(&g)[0], 40);
    attack_each(&mut g, &[(roc, 1), (bird, 2), (lions, 3)]);
    assert_eq!(life(&g)[0], 43, "three attackers, one Roc among them");
}
