//! Cards push 3, Standard lane S10. Scripts in src/scripts/w3_s10.rs. Helpers copied from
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

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

/// Names each of `want` that's offered, then finishes choosing targets (`No`) where that's legal.
fn only(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .chain([Action::No])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// One game step: a pass, no attacks or blocks, else the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => g.legal_actions()[0],
    };
    act(g, a);
}

/// Seat 0 declares `attackers` against seat 1; attack triggers are left on the stack.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// `declare`, then no blocks, through combat damage.
fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    declare(g, attackers);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// `card`, warped from hand: on the battlefield, exiled at the next end step, then castable from exile.
fn warps(g: &mut Game, card: ObjId, answers: impl FnMut(&Game) -> Action) {
    act(g, Action::CastAlternative(card));
    run(g, answers);
    assert_eq!(g.obj(card).zone, Zone::Battlefield);
}

fn warp_exiles(g: &mut Game, card: ObjId) {
    while g.step != Step::Cleanup && g.obj(card).zone == Zone::Battlefield {
        step(g);
    }
    assert_eq!((g.step, g.obj(card).zone), (Step::End, Zone::Exile));
    turn_of(g, g.turn + 2, 0);
    assert!(
        g.legal_actions().contains(&Action::Cast(card)),
        "from exile on a later turn"
    );
}

/// Taps `with` to station `craft`.
fn station(g: &mut Game, craft: ObjId, with: ObjId) {
    act(g, Action::ActivateWith(craft, 0, with));
    settle(g);
    assert!(g.obj(with).tapped);
}

/// Seat 0 attacks seat `q` with `attacker` in a multiplayer game (no blocks), to the second main phase.
fn attack_player(g: &mut Game, attacker: ObjId, q: usize) {
    g.multi_combat = true;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    act(g, Action::AttackPlayer(attacker, q));
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Plays the turn out, cleanup and all.
fn end_turn(g: &mut Game) {
    let turn = g.turn;
    while g.turn == turn {
        step(g);
    }
}

/// The offered crew activation of `v`, if any.
fn crew_action(g: &Game, v: ObjId) -> Option<Action> {
    g.legal_actions().into_iter().find(|a| match *a {
        Action::Activate(x, n) | Action::ActivateWith(x, n, _) => x == v && g.def_of(v).activated[n].crew > 0,
        _ => false,
    })
}

/// Cycles `card` from hand: discarded, one card drawn.
fn cycles(g: &mut Game, card: ObjId) {
    let n = g
        .def_of(card)
        .activated
        .iter()
        .position(|a| a.from_hand_discard)
        .expect("cycling");
    let l = lib(g, 0);
    act(g, Action::Activate(card, n));
    settle(g);
    assert_eq!((g.obj(card).zone, lib(g, 0)), (Zone::Graveyard, l - 1));
}

#[test]
fn every_lane_w3_s10_card_is_supported() {
    for name in bolt_cards::scripts::W3_S10_SCRIPTED {
        supported(name);
    }
    // Supported without a script (keywords only).
    for name in ["Leonin Skyhunter", "Fire Elemental", "Magnigoth Sentry"] {
        supported(name);
    }
    // Parked: what each card needs from bolt-core.
    // Wanderwine Farewell: [needs:count] a Merfolk token for each permanent returned to its owner's hand this way — no effect counts the permanents a bounce returned (merfolk_1_1_white_blue exists now)
    // Bristlebane Outrider: needs a "creature entered this turn" static condition — no StaticCondition for another creature entering under your control this turn
    // Reluctant Dounguard: needs a -1/-1 counter trigger condition — no Condition for the source having a -1/-1 counter as another creature enters
    // Gravelgill Scoundrel: needs a "you may tap another untapped creature" effect — no Decision to pick the creature to tap on resolution
    // Wildvine Pummeler: needs a cost reduction per color among your permanents (vivid) — no Reduction counts colors
    // Koh, the Face Stealer: needs gaining all abilities of a chosen exiled card — no effect copies another card's activated and triggered abilities
    // Bumi, Unleashed: needs an extra combat phase only land creatures can attack in — AdditionalCombat has no attacker restriction
    // Obsessive Pursuit: needs a count of permanents you've sacrificed this turn — no such X or condition
    // Fire Lord Azula: needs a cast trigger while the source is attacking — no Condition for the source attacking
    // Boomerang Basics: needs a draw if you controlled the returned permanent — no bounce effect checks who controlled the target
    // North Pole Patrol: needs waterbend costs — no activated cost lets you tap artifacts and creatures to help pay
    // Combustion Technique: needs a count of Lesson cards in your graveyard — no damage effect counts a subtype in your graveyard
    // Solstice Revelations: needs an exile-until-nonland free cast limited by the number of Mountains you control — no effect compares the spell's mana value with a land count
    // Bumi, King of Three Trials: needs a count of Lesson cards in your graveyard — no "choose up to X" modes for a trigger
    // Cruel Administrator: needs a 2/2 red Soldier token with firebending 1 — no such token (key would be soldier_2_2_red_firebending_1)
    // Platypus-Bear: [needs:other] "attack as though it didn't have defender" condition — no static checks for a Lesson card in your graveyard
    // Anti-Venom, Horrifying Healer: [needs:counters] damage to itself replaced by +1/+1 counters — no static prevents it and puts that many counters
    // Miles Morales // Ultimate Spider-Man: [needs:counters] doubling each kind of counter on several creatures — DoubleCounters takes only target slots, and becoming colorless has no effect
    // Rent Is Due: [needs:choice] choice of untapped creatures and/or Treasures to tap on resolution — no such Decision
    // Spider-Sense: [needs:cost] web-slinging — no alternative cost returns a tapped creature you control
    // J. Jonah Jameson: [needs:other] attack trigger filtered by keyword — no When for your creature with menace attacking
    // Spider-Ham, Peter Porker: [needs:other] lord scope over several subtypes — Scope::OtherYourSubtype takes one, and stacking it counts a creature with two types twice
    // Aunt May: [needs:branch] "if it's a [subtype]" rider on a trigger — no effect puts a counter only if the entering creature has a subtype
    // Madame Web, Clairvoyant: [needs:zone-cast] casting only Spider and noncreature spells from the top of your library — no such top-of-library permission
    // Spider-Man Noir: [needs:choice][needs:other] trigger for a creature of yours attacking alone that knows that creature — and needs surveil order choice
    // Wisecrack: [needs:branch] "if that creature is attacking" rider with damage to its controller — no such condition or effect
    // Spider-Man India: [needs:cost] web-slinging — no alternative cost returns a tapped creature you control
    // Unstable Experiment: [needs:keyword-trigger] connive on a target creature — only the source, the attackers or a morbid X connive
    // Alpharael, Stonechosen: [needs:keyword-trigger] void — nothing records a nonland permanent leaving or a spell warped this turn
    // Sunstar Chaplain: [needs:count] count of tapped creatures condition — no Condition for two or more tapped creatures
    // Archenemy's Charm: [needs:other] creature-or-planeswalker card graveyard filter — Filter has none
    // Loading Zone: [needs:counters] counter doubler for creatures, Spacecraft and Planets — no static doubles every kind of counter
    // Ragost, Deft Gastronaut: [needs:other] artifacts to be Foods with the Food ability — no static grants a subtype and an ability to artifacts
    // Rescue Skiff: [needs:other] creature-or-enchantment card graveyard filter — Filter has none
    // Faller's Faithful: [needs:branch] draw unless the destroyed creature was dealt damage this turn — no effect checks it
    // Ruinous Rampage: [needs:other] exiling all artifacts by mana value — DestroyAllMatching destroys, and has no mana value for artifacts
    // Haliya, Ascendant Cadet: [needs:counters] "one or more creatures with +1/+1 counters deal combat damage to a player" trigger — the existing one triggers once per creature
    // Flight-Deck Coordinator: [needs:count] count of tapped creatures condition — no Condition for two or more tapped creatures
    // Starbreach Whale: [needs:choice] surveil order choice
    // Gravkill: [needs:other] creature-or-Spacecraft filter — Filter has only creature or Vehicle
    // Orbital Plunge: [needs:branch] excess damage rider on fixed damage — only DamageXExcessTokens checks it
    // Wurmwall Sweeper: [needs:choice] surveil order choice
    // Yuna, Hope of Spira: [needs:counters] finality counters and a scope of enchantment creatures — no reanimation adds a finality counter
    // The Water Crystal: [needs:other] "mill that many plus four instead" — only doubling an opponent's mill exists
    // Vincent Valentine // Galian Beast: [needs:count][needs:counters] counters equal to a dying opponent creature's power — no effect reads that power for counters on the source
    // Choco, Seeker of Paradise: [needs:count] look at as many cards as attacking Birds with two destinations — no such effect
    // Sin, Spira's Punishment: [needs:random][needs:copy] random graveyard exile that copies and repeats — no such effect
    // Xande, Dark Mage: [needs:count] scale of noncreature, nonland cards in your graveyard — no such Scale
    // Self-Destruct: [needs:other] power damage to any target that stops if the dealing creature is gone — Bite can't hit a player, DamageEqualSlotPower deals it anyway
    // Crystal Fragments // Summon: Alexander: [needs:other] preventing all damage to your creatures this turn and tapping all creatures of your opponents — neither effect exists
    // Ultros, Obnoxious Octopus: [needs:branch] noncreature-cast trigger with a mana-spent condition — ManaSpentToCastAtLeast works only with every-spell triggers
    // Galuf's Final Act: [needs:counters] granting a dies trigger that puts its power in counters on a target — no effect grants one
    // Cloud of Darkness: [needs:count] -X/-X for the permanent cards in your graveyard on one target — only the all-creatures version exists
    // Ultimecia, Time Sorceress // Ultimecia, Omnipotent: [needs:choice] surveil order choice
    // Eden, Seat of the Sanctum: [needs:branch] "you may sacrifice this land. When you do" reflexive trigger — no effect makes the sacrifice optional before Reflexive
    // Hazoret, Godseeker: [needs:keyword-trigger] start your engines and max speed — no speed in the engine
    // Pyrewood Gearhulk: [needs:other] "damage can't be prevented this turn" — only permanents' statics say it
    // Skyseer's Chariot: [needs:cost] tax on activated abilities of sources with a chosen name — no such cost increase
    // Waxen Shapethief: [needs:copy] entering as a copy of an artifact or creature you control — copy_artifact ignores who controls it
    // Daretti, Rocketeer Engineer: [needs:branch][needs:count] optional artifact sacrifice on resolution with a returned target — and a base power of the greatest artifact mana value
    // Aatchik, Emerald Radian: [needs:count] tokens per artifact and/or creature card in your graveyard — no such count
    // Samut, the Driving Force: [needs:keyword-trigger] start your engines and max speed — no speed in the engine
    // Canyon Vaulter: [needs:keyword-trigger] trigger for saddling a Mount or crewing a Vehicle — no When for the crewing creature
    // Roadside Blowout: [needs:cost] cost reduction by the target's mana value — Reduction has no such case
    // Carrion Cruiser: [needs:other] returning a creature-or-Vehicle card of your choice from your graveyard as it resolves — no such effect
    // Outpace Oblivion: [needs:keyword-trigger] start your engines and max speed — no speed in the engine
    // Autarch Mammoth: [needs:keyword-trigger] "attacks while saddled" trigger — no such When
    // Ooze Patrol: [needs:count] count of artifact and/or creature cards in your graveyard — no such effect
    // Broodheart Engine: [needs:other] creature-or-Vehicle card graveyard filter — Filter's creature or Vehicle covers permanents only
    // Pit Automaton: [needs:copy] mana only for activating abilities and copying an exhaust ability — neither exists
    // Grim Bauble: [needs:choice] surveil order choice
    // Streaking Oilgorger: [needs:keyword-trigger] start your engines and max speed — no speed in the engine
    // Gastal Blockbuster: [needs:branch] optional sacrifice of a creature or Vehicle on resolution — MaySacrificeArtifactOrCreature takes any artifact
    // Tribute to Hunger: [needs:count] life equal to the sacrificed creature's toughness — only power and mana value are remembered
    // Confiscate: [needs:other] Aura that can enchant any permanent — the Aura check drops one on an enchantment that's nothing else
    // Kitesail Corsair: [needs:other] static condition for the source attacking — no such StaticCondition
}
#[test]
fn nightmare_sower_shrinks_a_creature_only_on_an_opponents_turn() {
    let mut g = game2();
    put(&mut g, 0, "Nightmare Sower");
    let b = put(&mut g, 1, "Grizzly Bears");
    let o = hand(&mut g, 0, "Opt");
    cast_with(&mut g, o, only(vec![obj(b)]));
    assert_eq!(pt(&g, b), (2, 2), "your own turn: nothing");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let o = hand(&mut g, 0, "Opt");
    cast_with(&mut g, o, only(vec![obj(b)]));
    assert_eq!(pt(&g, b), (1, 1));
    assert_eq!(g.obj(b).counters, -1);
}

#[test]
fn impolite_entrance_gives_trample_and_haste_and_draws() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Impolite Entrance");
    let l = lib(&g, 0);
    cast_with(&mut g, c, only(vec![obj(b)]));
    assert!(g.keywords(b).has(Keywords::TRAMPLE) && g.keywords(b).has(Keywords::HASTE));
    assert_eq!(lib(&g, 0), l - 1);
}

#[test]
fn twinflame_travelers_doubles_another_elementals_triggers_only() {
    let mut g = game2();
    put(&mut g, 0, "Twinflame Travelers");
    let m = hand(&mut g, 0, "Mulldrifter");
    let l = lib(&g, 0);
    act(&mut g, Action::Cast(m));
    settle(&mut g);
    assert_eq!(lib(&g, 0), l - 4, "draw two, twice");
    let b = hand(&mut g, 0, "Elvish Visionary");
    let l = lib(&g, 0);
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(lib(&g, 0), l - 1, "not an Elemental: once");
}

#[test]
fn bile_vial_boggart_leaves_a_minus_counter_as_it_dies() {
    let mut g = game2();
    let b = put(&mut g, 0, "Bile-Vial Boggart");
    let x = put(&mut g, 1, "Colossal Dreadmaw");
    let bolt = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(b)));
    run(&mut g, only(vec![obj(x)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(pt(&g, x), (5, 5));
}

#[test]
fn cinder_strike_deals_two_or_four_with_blight() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    let x = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Cinder Strike");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, only(vec![obj(x)]));
    assert_eq!(g.obj(x).zone, Zone::Battlefield, "2 damage isn't enough");
    assert_eq!(g.obj(mine).counters, 0);
    let mut g = game2();
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    let x = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Cinder Strike");
    assert!(
        !g.legal_actions().contains(&Action::CastModal(c, 1)),
        "4 damage only with the blight"
    );
    act(&mut g, Action::CastWith(c, mine));
    run(&mut g, only(vec![obj(x)]));
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).counters, -1);
}

#[test]
fn reckless_ransacking_pumps_and_makes_a_treasure() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Reckless Ransacking");
    cast_with(&mut g, c, only(vec![obj(b)]));
    assert_eq!(pt(&g, b), (5, 4));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn prideful_feastling_is_every_creature_type() {
    let mut g = game2();
    let f = put(&mut g, 0, "Prideful Feastling");
    assert!(g.has_subtype(f, "Goblin") && g.keywords(f).has(Keywords::LIFELINK));
    assert!(g.has_subtype(f, "Merfolk") && !g.has_subtype(f, "Forest"));
}

#[test]
fn tiger_seal_taps_in_upkeep_and_untaps_on_the_second_draw() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tiger-Seal");
    turn_of(&mut g, 4, 1);
    assert!(!g.obj(t).tapped, "not on their upkeep");
    turn_of(&mut g, 5, 0);
    assert!(g.obj(t).tapped);
    let o = hand(&mut g, 0, "Opt");
    cast_with(&mut g, o, first);
    assert!(!g.obj(t).tapped, "the draw step's card, then Opt's");
}

#[test]
fn earthbender_ascension_earthbends_fetches_and_pays_off_at_four() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let n = lands(&g);
    let forest = named(&g, 0, "Forest")[0];
    let c = hand(&mut g, 0, "Earthbender Ascension");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let t = Action::Target(obj(forest));
        if l.contains(&t) {
            return t;
        }
        l.into_iter()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or_else(|| first(g))
    });
    assert_eq!(lands(&g), n + 1, "a basic fetched");
    assert_eq!(pt(&g, forest), (2, 2));
    assert!(g.types_of(forest).creature && g.types_of(forest).land);
    let asc = named(&g, 0, "Earthbender Ascension")[0];
    assert_eq!(g.obj(asc).quest, 1, "the fetched land's landfall");
    g.objects[asc.0 as usize].quest = 2;
    let p = hand(&mut g, 0, "Plains");
    act(&mut g, Action::PlayLand(p));
    run(&mut g, only(vec![obj(b)]));
    assert_eq!((g.obj(asc).quest, pt(&g, b)), (3, (2, 2)), "three: nothing");
    turn_of(&mut g, 5, 0);
    let p = hand(&mut g, 0, "Plains");
    act(&mut g, Action::PlayLand(p));
    run(&mut g, only(vec![obj(b)]));
    assert_eq!((g.obj(asc).quest, pt(&g, b)), (4, (3, 3)));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}

#[test]
fn sokka_bold_boomeranger_rummages_and_grows_from_artifacts_and_lessons() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Plains");
    let y = hand(&mut g, 0, "Plains");
    let c = hand(&mut g, 0, "Sokka, Bold Boomeranger");
    let (h, l) = (hand_len(&g, 0), lib(&g, 0));
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [
            Action::Discard(x),
            Action::Pick(x),
            Action::Discard(y),
            Action::Pick(y),
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0])
    });
    assert_eq!((hand_len(&g, 0), lib(&g, 0)), (h - 1, l - 2));
    assert_eq!((g.obj(x).zone, g.obj(y).zone), (Zone::Graveyard, Zone::Graveyard));
    let s = named(&g, 0, "Sokka, Bold Boomeranger")[0];
    let r = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, r, first);
    assert_eq!(g.obj(s).counters, 1, "an artifact");
    let r = hand(&mut g, 0, "Abandon Attachments");
    cast_with(&mut g, r, first);
    assert_eq!(g.obj(s).counters, 2, "a Lesson");
    let r = hand(&mut g, 0, "Opt");
    cast_with(&mut g, r, first);
    assert_eq!(g.obj(s).counters, 2, "neither");
}

#[test]
fn airbenders_reversal_destroys_an_attacker_or_airbends() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    let theirs = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Airbender's Reversal");
    assert!(
        !g.legal_actions().contains(&Action::CastModal(c, 0)),
        "nothing attacks"
    );
    act(&mut g, Action::CastModal(c, 1));
    assert_eq!(object_targets(&g), vec![mine], "only a creature you control");
    act(&mut g, Action::Target(obj(mine)));
    settle(&mut g);
    assert_eq!(g.obj(mine).zone, Zone::Exile);
    assert!(
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Cast(x) | Action::CastAlternative(x) if *x == mine)),
        "castable from exile"
    );
    let c = hand(&mut g, 1, "Airbender's Reversal");
    let att = put(&mut g, 0, "Serra Angel");
    declare(&mut g, &[att]);
    while g.pending != Pending::Priority(1) {
        step(&mut g);
    }
    act(&mut g, Action::CastModal(c, 0));
    assert_eq!(object_targets(&g), vec![att]);
    act(&mut g, Action::Target(obj(att)));
    settle(&mut g);
    assert_eq!(g.obj(att).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
}

#[test]
fn invasion_reinforcements_makes_a_white_ally() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Invasion Reinforcements");
    cast_with(&mut g, c, first);
    let a = tokens(&g, 0, "Ally");
    assert_eq!((a.len(), pt(&g, a[0])), (1, (1, 1)));
    assert_eq!(g.colors_of(a[0]), [true, false, false, false, false]);
}

#[test]
fn cat_gator_burns_for_your_swamps() {
    let mut g = game2();
    put(&mut g, 0, "Swamp");
    let before = life(&g);
    let c = hand(&mut g, 0, "Cat-Gator");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(
        life(&g),
        vec![before[0] + 6, before[1] - 6],
        "six Swamps, and its lifelink"
    );
}

#[test]
fn northern_air_temple_drains_for_shrines_then_for_each_new_one() {
    let mut g = game_with(4, 9);
    put(&mut g, 0, "Honden of Cleansing Fire");
    put(&mut g, 1, "Honden of Cleansing Fire");
    let c = hand(&mut g, 0, "Northern Air Temple");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![42, 38, 38, 38], "two Shrines; you gain X once");
    let h = hand(&mut g, 0, "Honden of Seeing Winds");
    cast_with(&mut g, h, first);
    assert_eq!(life(&g), vec![43, 37, 37, 37]);
    let o = hand(&mut g, 0, "Glorious Anthem");
    cast_with(&mut g, o, first);
    assert_eq!(life(&g), vec![43, 37, 37, 37], "not a Shrine");
}

#[test]
fn rockalanche_earthbends_for_your_forests_and_the_land_comes_back() {
    let mut g = game2();
    let p = named(&g, 0, "Plains")[0];
    let c = hand(&mut g, 0, "Rockalanche");
    act(&mut g, Action::Cast(c));
    assert!(object_targets(&g)
        .iter()
        .all(|&x| g.types_of(x).land && g.obj(x).controller == 0));
    act(&mut g, Action::Target(obj(p)));
    settle(&mut g);
    assert_eq!((pt(&g, p), g.obj(p).counters), ((5, 5), 5), "five Forests");
    assert!(g.types_of(p).land && g.types_of(p).creature && g.keywords(p).has(Keywords::HASTE));
    let k = hand(&mut g, 0, "Murder");
    cast_with(&mut g, k, only(vec![obj(p)]));
    assert_eq!(g.obj(p).zone, Zone::Battlefield, "returned");
    assert!(g.obj(p).tapped && !g.types_of(p).creature);
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::CastFlashback(c));
    let i = named(&g, 0, "Island")[0];
    run(&mut g, only(vec![obj(i)]));
    assert_eq!((pt(&g, i), g.obj(c).zone), ((5, 5), Zone::Exile));
}

#[test]
fn jet_burns_for_your_creatures_and_leaves_counters() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Llanowar Elves");
    let x = put(&mut g, 1, "Aegis Turtle");
    let j = hand(&mut g, 0, "Jet, Freedom Fighter");
    act(&mut g, Action::Cast(j));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(object_targets(&g), vec![x], "an opponent's creature");
    settle(&mut g);
    assert_eq!(g.obj(x).damage, 3, "three creatures");
    let k = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(k));
    act(&mut g, Action::Target(obj(j)));
    run(&mut g, only(vec![obj(a), obj(b)]));
    assert_eq!((pt(&g, a), pt(&g, b)), ((3, 3), (2, 2)));
}

#[test]
fn compassionate_healer_gains_as_it_becomes_tapped() {
    let mut g = game2();
    let h = put(&mut g, 0, "Compassionate Healer");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[b]);
    assert_eq!(life(&g), vec![40, 38], "another creature tapping: nothing");
    turn_of(&mut g, 5, 0);
    declare(&mut g, &[h]);
    let mut scried = false;
    run(&mut g, |g| {
        scried |= matches!(g.decision, Some(Decision::Scry { .. }));
        first(g)
    });
    assert_eq!(life(&g)[0], 41);
    assert!(scried);
}

#[test]
fn sandbenders_storm_destroys_the_big_or_earthbends() {
    let mut g = game_with(2, 9);
    let small = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sandbenders' Storm");
    assert!(!g.legal_actions().contains(&Action::CastModal(c, 0)), "power 2");
    let big = put(&mut g, 1, "Alpine Grizzly");
    act(&mut g, Action::CastModal(c, 0));
    assert_eq!(object_targets(&g), vec![big]);
    settle(&mut g);
    assert_eq!(
        (g.obj(big).zone, g.obj(small).zone),
        (Zone::Graveyard, Zone::Battlefield)
    );
    let c = hand(&mut g, 0, "Sandbenders' Storm");
    let f = named(&g, 0, "Forest")[0];
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, only(vec![obj(f)]));
    assert_eq!(pt(&g, f), (3, 3));
    let k = hand(&mut g, 0, "Swords to Plowshares");
    cast_with(&mut g, k, only(vec![obj(f)]));
    assert_eq!(g.obj(f).zone, Zone::Battlefield, "exiled, then returned");
    assert!(g.obj(f).tapped && !g.types_of(f).creature);
}

#[test]
fn iguana_parrot_has_prowess() {
    let mut g = game2();
    let p = put(&mut g, 0, "Iguana Parrot");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(pt(&g, p), (2, 2), "a creature spell");
    let o = hand(&mut g, 0, "Opt");
    cast_with(&mut g, o, first);
    assert_eq!(pt(&g, p), (3, 3));
    assert!(g.keywords(p).has(Keywords::FLYING) && g.keywords(p).has(Keywords::VIGILANCE));
}

#[test]
fn azula_always_lies_does_either_or_both() {
    for mode in 0..3u8 {
        let mut g = game2();
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Llanowar Elves");
        let c = hand(&mut g, 0, "Azula Always Lies");
        act(&mut g, Action::CastModal(c, mode));
        if mode != 1 {
            act(&mut g, Action::Target(obj(theirs)));
        }
        if mode != 0 {
            assert_eq!(
                object_targets(&g).len(),
                2,
                "the same creature may be chosen twice"
            );
            act(&mut g, Action::Target(obj(mine)));
        }
        settle(&mut g);
        let dead = g.obj(theirs).zone == Zone::Graveyard;
        assert_eq!(
            (dead, pt(&g, mine)),
            (mode != 1, if mode == 0 { (2, 2) } else { (3, 3) })
        );
    }
}

#[test]
fn hog_monkey_grows_once_and_gives_menace_at_combat() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hog-Monkey");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    assert_eq!(pt(&g, h), (5, 4));
    assert!(!g.legal_actions().contains(&Action::Activate(h, 0)), "exhausted");
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        step(&mut g);
    }
    assert_eq!(
        (g.step, object_targets(&g)),
        (Step::BeginCombat, vec![h]),
        "only with a +1/+1 counter"
    );
    settle(&mut g);
    assert!(g.keywords(h).has(Keywords::MENACE) && !g.keywords(b).has(Keywords::MENACE));
}

#[test]
fn deserters_disciple_makes_a_small_creature_unblockable() {
    let mut g = game2();
    let d = put(&mut g, 0, "Deserter's Disciple");
    let b = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Colossal Dreadmaw");
    put(&mut g, 1, "Llanowar Elves");
    act(&mut g, Action::Activate(d, 0));
    assert_eq!(
        object_targets(&g),
        vec![b],
        "not itself, not power 6, not an opponent's"
    );
    settle(&mut g);
    assert!(g.keywords(b).has(Keywords::UNBLOCKABLE) && g.obj(d).tapped);
}

#[test]
fn deepchannel_duelist_leads_merfolk_and_untaps_one() {
    let mut g = game2();
    let d = put(&mut g, 0, "Deepchannel Duelist");
    let m = put(&mut g, 0, "Merfolk Looter");
    let b = put(&mut g, 0, "Grizzly Bears");
    let t = put(&mut g, 1, "Merfolk Looter");
    let stats = [d, m, b, t].map(|x| pt(&g, x));
    assert_eq!(stats, [(2, 2), (2, 2), (2, 2), (1, 1)]);
    for x in [m, b, t] {
        g.objects[x.0 as usize].tapped = true;
    }
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.step, Step::End);
    let mut targets = object_targets(&g);
    targets.sort_by_key(|x| x.0);
    assert_eq!(targets, vec![d, m], "Merfolk you control");
    act(&mut g, Action::Target(obj(m)));
    settle(&mut g);
    assert!(!g.obj(m).tapped && g.obj(b).tapped);
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| {
        assert!(
            !matches!(g.pending, Pending::ChooseTarget(_)),
            "your end step only"
        );
        g.turn == 5
    });
}

#[test]
fn white_lotus_reinforcements_lead_your_other_allies() {
    let mut g = game2();
    let w = put(&mut g, 0, "White Lotus Reinforcements");
    let a = put(&mut g, 0, "Zulaport Cutthroat");
    let b = put(&mut g, 0, "Grizzly Bears");
    let t = put(&mut g, 1, "Zulaport Cutthroat");
    let stats = [w, a, b, t].map(|x| pt(&g, x));
    assert_eq!(stats, [(2, 3), (2, 2), (2, 2), (1, 1)]);
    let w2 = put(&mut g, 0, "White Lotus Reinforcements");
    assert_eq!((pt(&g, w), pt(&g, w2), pt(&g, a)), ((3, 4), (3, 4), (3, 3)));
}

#[test]
fn yuyan_archers_may_trade_a_card() {
    for yes in [true, false] {
        let mut g = game2();
        let x = hand(&mut g, 0, "Sol Ring");
        let c = hand(&mut g, 0, "Yuyan Archers");
        let l = lib(&g, 0);
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            let l = g.legal_actions();
            if !yes && l.contains(&Action::No) {
                return Action::No;
            }
            [Action::Discard(x), Action::Pick(x), Action::Yes]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        assert_eq!(g.obj(x).zone == Zone::Graveyard, yes);
        assert_eq!(l - lib(&g, 0), usize::from(yes));
    }
}

#[test]
fn saber_tooth_moose_lion_forestcycles_for_any_forest() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Saber-Tooth Moose-Lion");
    let f = g.add_card(0, cid("Overgrown Tomb"), Zone::Library);
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(
            !l.iter()
                .any(|a| matches!(a, Action::Pick(x) if g.def_of(*x).name == "Plains")),
            "Forests only"
        );
        if l.contains(&Action::Pick(f)) {
            Action::Pick(f)
        } else {
            l[0]
        }
    });
    assert_eq!((g.obj(m).zone, g.obj(f).zone), (Zone::Graveyard, Zone::Hand));
}

#[test]
fn foggy_bottom_swamp_enters_tapped_and_cashes_in() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Foggy Bottom Swamp");
    act(&mut g, Action::PlayLand(c));
    assert!(g.obj(c).tapped);
    assert!(!g.legal_actions().contains(&Action::Activate(c, 0)));
    turn_of(&mut g, 5, 0);
    let l = lib(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((g.obj(c).zone, lib(&g, 0)), (Zone::Graveyard, l - 1));
    let m = g.mana_sources(0);
    assert!(!m.is_empty());
}

#[test]
fn daily_bugle_building_filters_mana_and_smears_a_legend() {
    let mut g = game_with(2, 0);
    let d = put(&mut g, 0, "Daily Bugle Building");
    put(&mut g, 0, "Plains");
    let opt = hand(&mut g, 0, "Opt");
    assert!(
        g.legal_actions().contains(&Action::Cast(opt)),
        "blue from {{1}}, {{T}}"
    );
    let l = put(&mut g, 1, "Yargle, Glutton of Urborg");
    put(&mut g, 1, "Grizzly Bears");
    let n = (0..g.def_of(d).activated.len())
        .find(|&n| g.legal_actions().contains(&Action::Activate(d, n)))
        .unwrap();
    act(&mut g, Action::Activate(d, n));
    assert_eq!(object_targets(&g), vec![l]);
    settle(&mut g);
    assert!(g.keywords(l).has(Keywords::MENACE) && g.obj(d).tapped);
}

#[test]
fn wild_pack_squad_boosts_up_to_one_creature_at_combat() {
    let mut g = game2();
    put(&mut g, 0, "Wild Pack Squad");
    let b = put(&mut g, 0, "Grizzly Bears");
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        step(&mut g);
    }
    assert_eq!(g.step, Step::BeginCombat);
    assert!(g.legal_actions().contains(&Action::No), "up to one");
    run(&mut g, only(vec![obj(b)]));
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE) && g.keywords(b).has(Keywords::VIGILANCE));
}

#[test]
fn green_goblin_draws_for_every_card_discarded_this_turn() {
    let mut g = game2();
    let gg = put(&mut g, 0, "Green Goblin, Revenant");
    for _ in 0..4 {
        hand(&mut g, 0, "Plains");
    }
    let r = put(&mut g, 0, "Rummaging Goblin");
    let x = hand(&mut g, 0, "Plains");
    act(&mut g, Action::ActivateWith(r, 0, x));
    settle(&mut g);
    declare(&mut g, &[gg]);
    let (h, l) = (hand_len(&g, 0), lib(&g, 0));
    settle(&mut g);
    assert_eq!(
        (hand_len(&g, 0), lib(&g, 0)),
        (h + 1, l - 2),
        "one discarded now, two this turn"
    );
}
#[test]
fn venom_evil_unleashed_leaves_the_graveyard_for_counters() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let v = graveyard(&mut g, 0, "Venom, Evil Unleashed");
    act(&mut g, Action::Activate(v, 0));
    run(&mut g, only(vec![obj(b)]));
    assert_eq!((pt(&g, b), g.obj(v).zone), ((4, 4), Zone::Exile));
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH));
    let v = graveyard(&mut g, 0, "Venom, Evil Unleashed");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert!(
        !g.legal_actions().contains(&Action::Activate(v, 0)),
        "only as a sorcery"
    );
}

#[test]
fn professional_wrestler_takes_one_blocker_at_most() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Professional Wrestler");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Llanowar Elves"));
    turn_of(&mut g, 5, 0);
    declare(&mut g, &[c]);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        step(&mut g);
    }
    act(
        &mut g,
        Action::Block {
            blocker: a,
            attacker: c,
        },
    );
    assert!(!g.legal_actions().contains(&Action::Block {
        blocker: b,
        attacker: c
    }));
}

#[test]
fn bagel_and_schmear_shares_or_noshes() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let f = put(&mut g, 0, "Bagel and Schmear");
    let l = lib(&g, 0);
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, only(vec![obj(b)]));
    assert_eq!(
        (pt(&g, b), lib(&g, 0), g.obj(f).zone),
        ((3, 3), l - 1, Zone::Graveyard)
    );
    let f = put(&mut g, 0, "Bagel and Schmear");
    act(&mut g, Action::Activate(f, 0));
    assert!(g.legal_actions().contains(&Action::No), "up to one");
    run(&mut g, only(vec![]));
    assert_eq!(
        (pt(&g, b), lib(&g, 0)),
        ((3, 3), l - 2),
        "no target: still a card"
    );
    let f = put(&mut g, 0, "Bagel and Schmear");
    act(&mut g, Action::Activate(f, 1));
    settle(&mut g);
    assert_eq!(
        (life(&g)[0], lib(&g, 0), g.obj(f).zone),
        (43, l - 3, Zone::Graveyard)
    );
}

#[test]
fn subway_train_may_buy_a_basic_and_is_crewed() {
    for pay in [true, false] {
        let mut g = game2();
        let c = hand(&mut g, 0, "Subway Train");
        let l = lib(&g, 0);
        cast_with(&mut g, c, |g| {
            let l = g.legal_actions();
            let want = if pay { Action::Yes } else { Action::No };
            if l.contains(&want) {
                return want;
            }
            l.iter()
                .copied()
                .find(|a| matches!(a, Action::Pick(_)))
                .unwrap_or(l[0])
        });
        assert_eq!(l - lib(&g, 0), usize::from(pay));
        assert!(!g.types_of(c).creature);
        put(&mut g, 0, "Llanowar Elves");
        let crews = |g: &Game| {
            g.legal_actions().into_iter().find(|a| match a {
                Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) => *x == c,
                _ => false,
            })
        };
        assert_eq!(crews(&g), None, "power 1");
        let b = put(&mut g, 0, "Grizzly Bears");
        let a = crews(&g).expect("crewable");
        act(&mut g, a);
        settle(&mut g);
        assert!(g.types_of(c).creature && g.obj(b).tapped);
        assert_eq!(pt(&g, c), (3, 1));
    }
}

#[test]
fn nova_hellkite_pings_and_warps() {
    let mut g = game2();
    put(&mut g, 0, "Llanowar Elves");
    let x = put(&mut g, 1, "Llanowar Elves");
    let n = hand(&mut g, 0, "Nova Hellkite");
    act(&mut g, Action::CastAlternative(n));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(object_targets(&g), vec![x]);
    settle(&mut g);
    assert_eq!(
        (g.obj(x).zone, g.obj(n).zone),
        (Zone::Graveyard, Zone::Battlefield)
    );
    assert!(g.keywords(n).has(Keywords::HASTE) && g.keywords(n).has(Keywords::FLYING));
    warp_exiles(&mut g, n);
}

#[test]
fn dual_sun_adepts_pump_your_creatures() {
    let mut g = game2();
    let d = put(&mut g, 0, "Dual-Sun Adepts");
    let b = put(&mut g, 0, "Grizzly Bears");
    let t = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert_eq!((pt(&g, d), pt(&g, b), pt(&g, t)), ((3, 3), (3, 3), (2, 2)));
    assert!(g.keywords(d).has(Keywords::DOUBLE_STRIKE));
}
#[test]
fn ultimate_green_goblin_discards_itself_and_comes_back_for_mayhem() {
    let mut g = game2();
    put(&mut g, 0, "Ultimate Green Goblin");
    g.players[0].hand.clear();
    let other = hand(&mut g, 0, "Ultimate Green Goblin");
    advance(&mut g, |g| {
        g.obj(other).zone == Zone::Graveyard && g.items.is_empty() && g.triggered.is_empty()
    });
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert!(
        !g.legal_actions().contains(&Action::CastAlternative(other)),
        "timing rules still apply"
    );
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    let old = graveyard(&mut g, 0, "Ultimate Green Goblin");
    assert!(
        !g.legal_actions().contains(&Action::CastAlternative(old)),
        "not discarded this turn"
    );
    act(&mut g, Action::CastAlternative(other));
    settle(&mut g);
    assert_eq!(named(&g, 0, "Ultimate Green Goblin").len(), 1, "the legend rule");
}

#[test]
fn spider_islanders_can_be_cast_the_turn_theyre_discarded() {
    let mut g = game_with(2, 1);
    let old = graveyard(&mut g, 0, "Spider-Islanders");
    let s = hand(&mut g, 0, "Spider-Islanders");
    let r = put(&mut g, 0, "Rummaging Goblin");
    act(&mut g, Action::ActivateWith(r, 0, s));
    settle(&mut g);
    assert!(!g.legal_actions().contains(&Action::CastAlternative(old)));
    act(&mut g, Action::CastAlternative(s));
    settle(&mut g);
    assert_eq!((g.obj(s).zone, pt(&g, s)), (Zone::Battlefield, (4, 3)));
    let left = g
        .mana_sources(0)
        .iter()
        .filter(|&&(x, _)| !g.obj(x).tapped)
        .count();
    assert_eq!(left, 3, "two of five lands");
}

#[test]
fn specimen_freighter_bounces_non_spacecraft_and_mills_as_it_attacks() {
    let mut g = game2();
    let craft = put(&mut g, 1, "Galvanizing Sawship");
    g.objects[craft.0 as usize].kind_counters = 3;
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Llanowar Elves");
    let d = put(&mut g, 0, "Colossal Dreadmaw");
    let s = hand(&mut g, 0, "Specimen Freighter");
    act(&mut g, Action::Cast(s));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(!object_targets(&g).contains(&craft), "a Spacecraft creature");
    run(&mut g, only(vec![obj(a), obj(b)]));
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Hand, Zone::Hand));
    station(&mut g, s, d);
    assert_eq!(g.obj(s).kind_counters, 6);
    assert!(!g.types_of(s).creature, "nine or more");
    turn_of(&mut g, 5, 0);
    station(&mut g, s, d);
    assert!(g.types_of(s).creature && g.keywords(s).has(Keywords::FLYING));
}

#[test]
fn specimen_freighter_mills_only_the_defending_player_of_four() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Specimen Freighter");
    g.objects[s.0 as usize].kind_counters = 9;
    let l: Vec<usize> = (0..4).map(|p| lib(&g, p)).collect();
    attack_player(&mut g, s, 2);
    assert_eq!(
        (0..4).map(|p| l[p] - lib(&g, p)).collect::<Vec<_>>(),
        [0, 0, 4, 0]
    );
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
}

#[test]
fn codecracker_hound_takes_one_of_two() {
    let mut g = game2();
    let deep = g.add_card(0, cid("Opt"), Zone::Library);
    let top = g.add_card(0, cid("Shock"), Zone::Library);
    let c = hand(&mut g, 0, "Codecracker Hound");
    warps(&mut g, c, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::No), "one must be taken");
        if l.contains(&Action::Pick(deep)) {
            Action::Pick(deep)
        } else {
            l[0]
        }
    });
    assert_eq!((g.obj(deep).zone, g.obj(top).zone), (Zone::Hand, Zone::Graveyard));
    warp_exiles(&mut g, c);
}

#[test]
fn susurian_dirgecraft_edicts_each_opponent_and_stations() {
    let mut g = game_n(4);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Colossal Dreadmaw");
    let c = put(&mut g, 2, "Llanowar Elves");
    let d = put(&mut g, 3, "Serra Angel");
    let mine = put(&mut g, 0, "Kalakscion, Hunger Tyrant");
    let s = hand(&mut g, 0, "Susurian Dirgecraft");
    cast_with(&mut g, s, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(a)) {
            assert_eq!(g.pending.player(), Some(1), "their choice");
            return Action::Pick(a);
        }
        l[0]
    });
    let zones = [a, b, c, d, mine].map(|x| g.obj(x).zone == Zone::Graveyard);
    assert_eq!(zones, [true, false, true, true, false]);
    assert!(!g.types_of(s).creature);
    station(&mut g, s, mine);
    assert!(g.types_of(s).creature && g.keywords(s).has(Keywords::FLYING));
    assert_eq!(pt(&g, s), (4, 3));
}

#[test]
fn galvanizing_sawship_attacks_the_turn_its_stationed() {
    let mut g = game2();
    let d = put(&mut g, 0, "Alpine Grizzly");
    let s = hand(&mut g, 0, "Galvanizing Sawship");
    cast_with(&mut g, s, first);
    assert!(!g.types_of(s).creature);
    station(&mut g, s, d);
    assert!(g.types_of(s).creature);
    attack_with(&mut g, &[s]);
    assert_eq!(life(&g)[1], 34, "haste");
}
#[test]
fn edge_rover_gives_each_player_a_lander() {
    let mut g = game_n(4);
    let r = put(&mut g, 0, "Edge Rover");
    let k = hand(&mut g, 0, "Murder");
    cast_with(&mut g, k, only(vec![obj(r)]));
    for p in 0..4 {
        assert_eq!(tokens(&g, p, "Lander").len(), 1, "seat {p}");
    }
}

#[test]
fn meltstrider_eulogist_draws_for_your_dead_with_plus_counters() {
    let mut g = game_with(2, 9);
    let m = put(&mut g, 0, "Meltstrider Eulogist");
    let grown = put(&mut g, 0, "Grizzly Bears");
    let plain = put(&mut g, 0, "Grizzly Bears");
    let shrunk = put(&mut g, 0, "Colossal Dreadmaw");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    for (x, n) in [(m, 1), (grown, 1), (shrunk, -1), (theirs, 1)] {
        g.objects[x.0 as usize].counters = n;
    }
    for (x, drew) in [(theirs, 0), (plain, 0), (shrunk, 0), (grown, 1), (m, 1)] {
        let l = lib(&g, 0);
        let k = hand(&mut g, 0, "Swords to Plowshares");
        if x == theirs {
            cast_with(&mut g, k, only(vec![obj(x)]));
            assert_eq!(lib(&g, 0), l, "exiled, and not yours");
            continue;
        }
        let k = hand(&mut g, 0, "Murder");
        cast_with(&mut g, k, only(vec![obj(x)]));
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
        assert_eq!(l - lib(&g, 0), drew, "{x:?}");
    }
}

#[test]
fn bygone_colossus_warps_in_for_three() {
    let mut g = game_with(2, 1);
    let c = hand(&mut g, 0, "Bygone Colossus");
    assert!(!g.legal_actions().contains(&Action::Cast(c)), "nine mana");
    warps(&mut g, c, first);
    assert_eq!(pt(&g, c), (9, 9));
    while g.obj(c).zone == Zone::Battlefield {
        step(&mut g);
    }
    assert_eq!((g.step, g.obj(c).zone), (Step::End, Zone::Exile));
}

#[test]
fn weftblade_enhancer_grows_up_to_two() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Weftblade Enhancer");
    warps(&mut g, c, only(vec![obj(a), obj(b)]));
    assert_eq!((pt(&g, a), pt(&g, b), pt(&g, c)), ((3, 3), (2, 2), (3, 4)));
    warp_exiles(&mut g, c);
    act(&mut g, Action::Cast(c));
    run(&mut g, only(vec![obj(a)]));
    assert_eq!((pt(&g, a), pt(&g, b)), ((4, 4), (2, 2)), "just one");
}

#[test]
fn illvoi_operative_grows_on_the_second_spell_only() {
    let mut g = game2();
    let i = put(&mut g, 0, "Illvoi Operative");
    for n in [0, 1, 1] {
        let o = hand(&mut g, 0, "Opt");
        cast_with(&mut g, o, first);
        assert_eq!(g.obj(i).counters, n);
    }
}

#[test]
fn bombard_deals_four_to_a_creature() {
    let mut g = game2();
    let x = put(&mut g, 1, "Serra Angel");
    let y = put(&mut g, 1, "Colossal Dreadmaw");
    for t in [x, y] {
        let b = hand(&mut g, 0, "Bombard");
        act(&mut g, Action::Cast(b));
        assert!(!g.legal_actions().contains(&Action::Target(Target::Player(1))));
        run(&mut g, only(vec![obj(t)]));
    }
    assert_eq!((g.obj(x).zone, g.obj(y).damage), (Zone::Graveyard, 4));
}
#[test]
fn samis_curiosity_gains_and_makes_a_lander() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Sami's Curiosity");
    cast_with(&mut g, c, first);
    assert_eq!((life(&g), tokens(&g, 0, "Lander").len()), (vec![42, 40], 1));
}

#[test]
fn diplomatic_relations_bites_with_the_pumped_power() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let x = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Diplomatic Relations");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![mine]);
    act(&mut g, Action::Target(obj(mine)));
    assert_eq!(object_targets(&g), vec![x]);
    act(&mut g, Action::Target(obj(x)));
    settle(&mut g);
    assert_eq!(
        (g.obj(x).damage, g.obj(mine).damage, pt(&g, mine)),
        (3, 0, (3, 2))
    );
    assert!(g.keywords(mine).has(Keywords::VIGILANCE));
    // Your creature gone: no damage (CR 608.2b).
    let mine = put(&mut g, 0, "Alpine Grizzly");
    let c = hand(&mut g, 0, "Diplomatic Relations");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(mine)));
    act(&mut g, Action::Target(obj(x)));
    let k = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(k));
    act(&mut g, Action::Target(obj(mine)));
    settle(&mut g);
    assert_eq!((g.obj(mine).zone, g.obj(x).damage), (Zone::Graveyard, 3));
}

#[test]
fn zell_dincht_counts_lands_and_returns_one_at_your_end_step() {
    let mut g = game_with(2, 1);
    let z = put(&mut g, 0, "Zell Dincht");
    assert_eq!(pt(&g, z), (5, 3));
    for _ in 0..3 {
        hand(&mut g, 0, "Plains");
    }
    for n in 6..8 {
        let a = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::PlayLand(_)))
            .unwrap();
        act(&mut g, a);
        assert_eq!(pt(&g, z), (n, 3));
    }
    assert!(
        !g.legal_actions().iter().any(|a| matches!(a, Action::PlayLand(_))),
        "two a turn"
    );
    let swamp = named(&g, 0, "Swamp")[0];
    advance(&mut g, |g| g.legal_actions().contains(&Action::Pick(swamp)));
    assert_eq!(g.step, Step::End);
    act(&mut g, Action::Pick(swamp));
    assert_eq!((g.obj(swamp).zone, g.power(z)), (Zone::Hand, 6));
}

#[test]
fn relms_sketching_copies_an_artifact_creature_or_land() {
    for name in ["Sol Ring", "Colossal Dreadmaw", "Overgrown Tomb"] {
        let mut g = game2();
        let x = put(&mut g, 1, name);
        let e = put(&mut g, 1, "Glorious Anthem");
        let c = hand(&mut g, 0, "Relm's Sketching");
        act(&mut g, Action::Cast(c));
        assert!(!object_targets(&g).contains(&e), "not an enchantment");
        act(&mut g, Action::Target(obj(x)));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, name).len(), 1, "{name}");
    }
}

#[test]
fn coral_sword_ambushes_and_re_equips() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let s = hand(&mut g, 0, "Coral Sword");
    act(&mut g, Action::Cast(s));
    run(&mut g, only(vec![obj(b)]));
    assert_eq!(pt(&g, b), (3, 2), "flash, attached as it enters");
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE));
    end_turn(&mut g);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    assert!(!g.keywords(b).has(Keywords::FIRST_STRIKE));
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, only(vec![obj(c)]));
    assert_eq!((pt(&g, b), pt(&g, c)), ((2, 2), (2, 1)));
}

#[test]
fn judge_magister_gabranth_grows_from_your_dead_creatures_and_artifacts() {
    let mut g = game_with(2, 9);
    let j = put(&mut g, 0, "Judge Magister Gabranth");
    let b = put(&mut g, 0, "Grizzly Bears");
    let o = put(&mut g, 0, "Ornithopter");
    let t = put(&mut g, 1, "Grizzly Bears");
    let f = put(&mut g, 0, "Bagel and Schmear");
    for (x, n) in [(b, 1), (o, 2), (t, 2)] {
        let k = hand(&mut g, 0, "Murder");
        cast_with(&mut g, k, only(vec![obj(x)]));
        assert_eq!(
            g.obj(j).counters,
            n,
            "an artifact creature once, an opponent's never"
        );
    }
    act(&mut g, Action::Activate(f, 1));
    settle(&mut g);
    assert_eq!(g.obj(j).counters, 3, "a noncreature artifact");
}
#[test]
fn magitek_infantry_wants_another_artifact_and_finds_its_twins() {
    let mut g = game2();
    let m = put(&mut g, 0, "Magitek Infantry");
    put(&mut g, 1, "Sol Ring");
    assert_eq!(pt(&g, m), (1, 1), "their artifact doesn't count");
    let twin = g.add_card(0, cid("Magitek Infantry"), Zone::Library);
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(twin).zone, Zone::Battlefield);
    assert!(g.obj(twin).tapped);
    assert_eq!((pt(&g, m), pt(&g, twin)), ((2, 1), (2, 1)));
}

#[test]
fn dragoons_wyvern_brings_a_hero() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Dragoon's Wyvern");
    cast_with(&mut g, c, first);
    let h = tokens(&g, 0, "Hero");
    assert_eq!(
        (h.len(), pt(&g, h[0]), g.colors_of(h[0])),
        (1, (1, 1), [false; 5])
    );
}

#[test]
fn scorpion_sentinel_and_gigantoad_grow_at_seven_lands() {
    let mut g = game_with(2, 1);
    let s = put(&mut g, 0, "Scorpion Sentinel");
    let t = put(&mut g, 0, "Gigantoad");
    put(&mut g, 0, "Plains");
    assert_eq!((pt(&g, s), pt(&g, t)), ((1, 4), (4, 4)), "six lands");
    put(&mut g, 0, "Plains");
    assert_eq!((pt(&g, s), pt(&g, t)), ((4, 4), (6, 6)));
}

#[test]
fn qutrub_forayer_finishes_the_wounded_or_exiles_from_one_graveyard() {
    let mut g = game2();
    let hurt = put(&mut g, 1, "Colossal Dreadmaw");
    put(&mut g, 1, "Grizzly Bears");
    let b = hand(&mut g, 0, "Shock");
    cast_with(&mut g, b, only(vec![obj(hurt)]));
    let c = hand(&mut g, 0, "Qutrub Forayer");
    act(&mut g, Action::Cast(c));
    while g.decision != Some(Decision::ChooseMode) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Mode(0));
    assert_eq!(object_targets(&g), vec![hurt]);
    settle(&mut g);
    assert_eq!(g.obj(hurt).zone, Zone::Graveyard);
    let (a, b) = (graveyard(&mut g, 1, "Opt"), graveyard(&mut g, 1, "Shock"));
    let mine = graveyard(&mut g, 0, "Opt");
    let c = hand(&mut g, 0, "Qutrub Forayer");
    act(&mut g, Action::Cast(c));
    while g.decision != Some(Decision::ChooseMode) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Mode(1));
    act(&mut g, Action::Target(obj(a)));
    assert!(!object_targets(&g).contains(&mine), "a single graveyard");
    run(&mut g, only(vec![obj(b)]));
    assert_eq!(
        (g.obj(a).zone, g.obj(b).zone, g.obj(mine).zone),
        (Zone::Exile, Zone::Exile, Zone::Graveyard)
    );
}

#[test]
fn haste_magic_pumps_and_leaves_a_card_playable_to_your_next_end_step() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let top = g.add_card(0, cid("Opt"), Zone::Library);
    let c = hand(&mut g, 0, "Haste Magic");
    cast_with(&mut g, c, only(vec![obj(b)]));
    assert_eq!((pt(&g, b), g.obj(top).zone), ((5, 3), Zone::Exile));
    assert!(g.keywords(b).has(Keywords::HASTE));
    assert!(g.legal_actions().contains(&Action::Cast(top)));
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert!(
        !g.legal_actions().contains(&Action::Cast(top)),
        "your end step has passed"
    );
}

#[test]
fn haste_magic_on_an_opponents_turn_lasts_through_the_table_of_four() {
    let mut g = game_n(4);
    let b = put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 5, 2);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    let top = g.add_card(0, cid("Opt"), Zone::Library);
    let c = hand(&mut g, 0, "Haste Magic");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(b)));
    advance(&mut g, |g| {
        g.obj(top).zone == Zone::Exile && g.pending == Pending::Priority(0)
    });
    for seat in [2, 3, 0] {
        advance(&mut g, |g| {
            g.active == seat && g.step == Step::Main1 && g.pending == Pending::Priority(0)
        });
        assert!(
            g.legal_actions().contains(&Action::Cast(top)),
            "seat {seat}'s turn"
        );
    }
    advance(&mut g, |g| g.active == 1 && g.pending == Pending::Priority(0));
    assert!(
        !g.legal_actions().contains(&Action::Cast(top)),
        "your end step has passed"
    );
}
#[test]
fn ultima_destroys_artifacts_and_creatures_and_ends_the_turn() {
    let mut g = game2();
    let gone = [
        put(&mut g, 0, "Colossal Dreadmaw"),
        put(&mut g, 1, "Sol Ring"),
        put(&mut g, 1, "Grizzly Bears"),
    ];
    let stays = put(&mut g, 1, "Glorious Anthem");
    let colossus = put(&mut g, 0, "Darksteel Colossus");
    let u = hand(&mut g, 0, "Ultima");
    act(&mut g, Action::Cast(u));
    let turn = g.turn;
    while g.turn == turn {
        assert!(
            g.obj(u).zone == Zone::Stack || !matches!(g.step, Step::Main2 | Step::End),
            "no more of this turn"
        );
        step(&mut g);
    }
    assert!(gone.iter().all(|&x| g.obj(x).zone == Zone::Graveyard));
    assert_eq!(
        (g.obj(stays).zone, g.obj(colossus).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert_eq!(g.obj(u).zone, Zone::Exile);
}

#[test]
fn thunder_magic_deals_more_for_more_mana() {
    for (mode, dmg) in [(0u8, 2), (1, 4), (2, 8)] {
        let mut g = game_with(2, 2);
        let x = put(&mut g, 1, "Darksteel Colossus");
        let t = hand(&mut g, 0, "Thunder Magic");
        act(&mut g, Action::CastModal(t, mode));
        run(&mut g, only(vec![obj(x)]));
        assert_eq!(g.obj(x).damage, dmg);
        let used = g.permanents(0).filter(|&l| g.obj(l).tapped).count();
        assert_eq!(used, [1, 4, 7][mode as usize]);
    }
    let mut g = game_with(2, 1);
    put(&mut g, 1, "Grizzly Bears");
    let t = hand(&mut g, 0, "Thunder Magic");
    assert!(
        !g.legal_actions().contains(&Action::CastModal(t, 2)),
        "seven mana"
    );
}

#[test]
fn instant_ramen_draws_at_instant_speed_and_feeds() {
    let mut g = game2();
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let l = lib(&g, 0);
    let r = hand(&mut g, 0, "Instant Ramen");
    cast_with(&mut g, r, first);
    assert_eq!(lib(&g, 0), l - 1);
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!((life(&g)[0], g.obj(r).zone), (43, Zone::Graveyard));
}

#[test]
fn crossroads_village_taps_for_the_chosen_color() {
    let mut g = game_with(2, 0);
    let v = hand(&mut g, 0, "Crossroads Village");
    act(&mut g, Action::PlayLand(v));
    let mut n = 0;
    while !matches!(g.pending, Pending::Priority(_)) {
        let l = g.legal_actions();
        assert_eq!(l.len(), 5, "a color");
        act(&mut g, l[1]); // blue
        n += 1;
    }
    assert_eq!(n, 1);
    assert!(g.obj(v).tapped);
    turn_of(&mut g, 5, 0);
    let (blue, red) = (hand(&mut g, 0, "Opt"), hand(&mut g, 0, "Shock"));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(blue)) && !l.contains(&Action::Cast(red)));
}

#[test]
fn vector_enters_tapped_for_black_or_red() {
    let mut g = game_with(2, 0);
    let v = hand(&mut g, 0, "Vector, Imperial Capital");
    act(&mut g, Action::PlayLand(v));
    assert!(g.obj(v).tapped);
    turn_of(&mut g, 5, 0);
    let (blue, red) = (hand(&mut g, 0, "Opt"), hand(&mut g, 0, "Shock"));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Cast(blue)) && l.contains(&Action::Cast(red)));
}

#[test]
fn summon_primal_garuda_blasts_a_tapped_creature_then_lifts_another() {
    let mut g = game2();
    let x = put(&mut g, 1, "Serra Angel");
    put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[x.0 as usize].tapped = true;
    let s = hand(&mut g, 0, "Summon: Primal Garuda");
    act(&mut g, Action::Cast(s));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(object_targets(&g), vec![x], "tapped, an opponent's");
    settle(&mut g);
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
    assert!(g.keywords(s).has(Keywords::FLYING) && g.types_of(s).creature);
    for _ in 0..2 {
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        assert_eq!(object_targets(&g), vec![b], "another creature");
        settle(&mut g);
        assert_eq!(pt(&g, b), (3, 2));
        assert!(g.keywords(b).has(Keywords::FLYING));
    }
    assert_eq!(g.obj(s).zone, Zone::Graveyard, "sacrificed after III");
}
#[test]
fn phantom_train_feeds_on_another_artifact_or_creature() {
    let mut g = game2();
    let t = put(&mut g, 0, "Phantom Train");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateWith(x, ..) if *x == t)),
        "not itself"
    );
    let b = put(&mut g, 0, "Grizzly Bears");
    let r = put(&mut g, 0, "Sol Ring");
    act(&mut g, Action::ActivateWith(t, 0, b));
    settle(&mut g);
    assert_eq!((g.obj(b).zone, pt(&g, t)), (Zone::Graveyard, (5, 5)));
    assert!(g.types_of(t).creature && g.types_of(t).artifact);
    assert!(g.has_subtype(t, "Spirit") && g.has_subtype(t, "Vehicle"));
    act(&mut g, Action::ActivateWith(t, 0, r));
    settle(&mut g);
    assert_eq!(pt(&g, t), (6, 6));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(t).creature && !g.has_subtype(t, "Spirit"));
    assert_eq!(g.obj(t).counters, 2);
}

#[test]
fn lindblum_is_a_land_or_mage_siege_first() {
    let mut g = game_n(4);
    let l = hand(&mut g, 0, "Lindblum, Industrial Regency // Mage Siege");
    act(&mut g, Action::CastOmen(l));
    settle(&mut g);
    let w = tokens(&g, 0, "Wizard");
    assert_eq!((w.len(), pt(&g, w[0]), g.colors_of(w[0])[2]), (1, (0, 1), true));
    assert_eq!(g.obj(l).zone, Zone::Exile, "on an adventure");
    let o = hand(&mut g, 0, "Opt");
    cast_with(&mut g, o, first);
    assert_eq!(life(&g), vec![40, 39, 39, 39], "each opponent");
    assert!(
        g.legal_actions().contains(&Action::PlayLand(l)),
        "the land from exile"
    );
    act(&mut g, Action::PlayLand(l));
    assert_eq!(g.obj(l).zone, Zone::Battlefield);
    assert!(g.obj(l).tapped);
}

#[test]
fn shefet_archfiend_shrinks_all_others_and_cycles() {
    let mut g = game2();
    let a = put(&mut g, 0, "Colossal Dreadmaw");
    let b = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Shefet Archfiend");
    cast_with(&mut g, s, first);
    assert_eq!(
        (pt(&g, s), pt(&g, a), g.obj(b).zone),
        ((5, 5), (4, 4), Zone::Graveyard)
    );
    let s = hand(&mut g, 0, "Shefet Archfiend");
    cycles(&mut g, s);
}

#[test]
fn haunted_hellride_boosts_an_attacker_and_untaps_it() {
    let mut g = game2();
    let h = put(&mut g, 0, "Haunted Hellride");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    declare(&mut g, &[b]);
    assert!(g.obj(b).tapped);
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, only(vec![obj(b)]));
    assert_eq!(pt(&g, b), (3, 2));
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH) && !g.obj(b).tapped);
    turn_of(&mut g, 5, 0);
    let a = crew_action(&g, h).expect("crew 1");
    act(&mut g, a);
    settle(&mut g);
    assert!(g.types_of(h).creature);
}

#[test]
fn lightshield_parry_pumps_or_cycles() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Lightshield Parry");
    cast_with(&mut g, c, only(vec![obj(b)]));
    assert_eq!(pt(&g, b), (4, 4));
    let c = hand(&mut g, 0, "Lightshield Parry");
    cycles(&mut g, c);
}

#[test]
fn skybox_ferry_is_crewed_by_two_power_or_cycled() {
    let mut g = game2();
    let f = put(&mut g, 0, "Skybox Ferry");
    let e = put(&mut g, 0, "Llanowar Elves");
    assert_eq!(crew_action(&g, f), None, "power 1");
    let e2 = put(&mut g, 0, "Llanowar Elves");
    let a = crew_action(&g, f).expect("two Elves");
    act(&mut g, a);
    settle(&mut g);
    assert!(g.types_of(f).creature && g.obj(e).tapped && g.obj(e2).tapped);
    assert_eq!(pt(&g, f), (4, 4));
    let c = hand(&mut g, 0, "Skybox Ferry");
    cycles(&mut g, c);
}
#[test]
fn nimble_thopterist_makes_a_flying_thopter() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Nimble Thopterist");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Thopter");
    assert_eq!(
        (t.len(), pt(&g, t[0]), g.colors_of(t[0])),
        (1, (1, 1), [false; 5])
    );
    assert!(g.keywords(t[0]).has(Keywords::FLYING) && g.types_of(t[0]).artifact);
}

#[test]
fn beastrider_vanguard_may_take_a_permanent_card() {
    for take in [true, false] {
        let mut g = game2();
        let v = put(&mut g, 0, "Beastrider Vanguard");
        let deep = g.add_card(0, cid("Forest"), Zone::Library);
        let a = g.add_card(0, cid("Forest"), Zone::Library);
        let b = g.add_card(0, cid("Shock"), Zone::Library);
        let c = g.add_card(0, cid("Glorious Anthem"), Zone::Library);
        let l = lib(&g, 0);
        act(&mut g, Action::Activate(v, 0));
        while !g.legal_actions().contains(&Action::Pick(c)) {
            act(&mut g, Action::PassPriority);
        }
        let offered = g.legal_actions();
        assert!(offered.contains(&Action::Pick(a)) && offered.contains(&Action::Pick(c)));
        assert!(!offered.contains(&Action::Pick(b)) && !offered.contains(&Action::Pick(deep)));
        assert!(offered.contains(&Action::No), "you may");
        act(&mut g, if take { Action::Pick(c) } else { Action::No });
        settle(&mut g);
        assert_eq!(g.obj(c).zone == Zone::Hand, take);
        assert_eq!(lib(&g, 0), l - usize::from(take));
        assert_eq!(
            *g.players[0].library.last().unwrap(),
            deep,
            "the rest went to the bottom"
        );
    }
}

#[test]
fn silken_strength_untaps_a_creature_or_vehicle() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let v = put(&mut g, 0, "Skybox Ferry");
    let rock = put(&mut g, 0, "Sol Ring");
    for x in [b, v] {
        g.objects[x.0 as usize].tapped = true;
        let a = hand(&mut g, 0, "Silken Strength");
        act(&mut g, Action::Cast(a));
        assert!(!object_targets(&g).contains(&rock), "neither");
        run(&mut g, only(vec![obj(x)]));
        assert_eq!(g.obj(a).zone, Zone::Battlefield);
        assert!(!g.obj(x).tapped);
    }
    assert_eq!(pt(&g, b), (3, 4));
    assert!(g.keywords(b).has(Keywords::REACH) && g.keywords(v).has(Keywords::REACH));
}

#[test]
fn roadside_assistance_brings_a_pilot_that_crews_for_three() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let v = put(&mut g, 0, "Skybox Ferry"); // crew 2
    g.objects[b.0 as usize].tapped = true;
    assert_eq!(crew_action(&g, v), None);
    let a = hand(&mut g, 0, "Roadside Assistance");
    cast_with(&mut g, a, only(vec![obj(b)]));
    assert_eq!(pt(&g, b), (3, 3));
    assert!(g.keywords(b).has(Keywords::LIFELINK));
    let p = tokens(&g, 0, "Pilot");
    assert_eq!(
        (p.len(), pt(&g, p[0]), g.colors_of(p[0])),
        (1, (1, 1), [false; 5])
    );
    let c = crew_action(&g, v).expect("the Pilot alone");
    act(&mut g, c);
    settle(&mut g);
    assert!(g.types_of(v).creature && g.obj(p[0]).tapped);
}

#[test]
fn flood_the_engine_shuts_a_creature_or_vehicle_down() {
    let mut g = game2();
    let x = put(&mut g, 1, "Serra Angel");
    let v = put(&mut g, 1, "Skybox Ferry");
    let free = put(&mut g, 1, "Grizzly Bears");
    for t in [x, v] {
        let a = hand(&mut g, 0, "Flood the Engine");
        cast_with(&mut g, a, only(vec![obj(t)]));
        assert!(g.obj(t).tapped, "tapped as it enters");
    }
    g.objects[free.0 as usize].tapped = true;
    assert!(!g.keywords(x).has(Keywords::FLYING) && !g.keywords(x).has(Keywords::VIGILANCE));
    turn_of(&mut g, 4, 1);
    assert!(g.obj(x).tapped && g.obj(v).tapped && !g.obj(free).tapped);
    assert_eq!(crew_action(&g, v), None, "no crew ability");
}

#[test]
fn wild_roads_wants_a_mount_or_vehicle_and_becomes_a_pilot() {
    let mut g = game_with(2, 1);
    put(&mut g, 1, "Skybox Ferry");
    let r = hand(&mut g, 0, "Wild Roads");
    act(&mut g, Action::PlayLand(r));
    assert!(g.obj(r).tapped, "only theirs");
    turn_of(&mut g, 5, 0);
    put(&mut g, 0, "Skybox Ferry");
    let r2 = hand(&mut g, 0, "Wild Roads");
    act(&mut g, Action::PlayLand(r2));
    assert!(!g.obj(r2).tapped);
    act(&mut g, Action::Activate(r2, 0));
    settle(&mut g);
    assert_eq!(
        (g.obj(r2).zone, tokens(&g, 0, "Pilot").len()),
        (Zone::Graveyard, 1)
    );
    turn_of(&mut g, 6, 1);
    act(&mut g, Action::PassPriority);
    assert!(
        !g.legal_actions().contains(&Action::Activate(r, 0)),
        "only as a sorcery"
    );
}
#[test]
fn darksteel_colossus_shuffles_away_from_every_graveyard_trip() {
    let mut g = game2();
    let c = put(&mut g, 0, "Darksteel Colossus");
    let k = hand(&mut g, 0, "Murder");
    cast_with(&mut g, k, only(vec![obj(c)]));
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "indestructible");
    let l = lib(&g, 0);
    let t = put(&mut g, 0, "Phantom Train");
    act(&mut g, Action::ActivateWith(t, 0, c));
    settle(&mut g);
    assert_eq!((g.obj(c).zone, lib(&g, 0)), (Zone::Library, l + 1), "sacrificed");
    let c = hand(&mut g, 0, "Darksteel Colossus");
    let r = put(&mut g, 0, "Rummaging Goblin");
    act(&mut g, Action::ActivateWith(r, 0, c));
    assert_eq!(g.obj(c).zone, Zone::Library, "discarded");
}

#[test]
fn nullpriest_of_oblivion_reanimates_only_when_kicked() {
    let mut g = game2();
    let dead = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let theirs = graveyard(&mut g, 1, "Serra Angel");
    let n = hand(&mut g, 0, "Nullpriest of Oblivion");
    cast_with(&mut g, n, |g| {
        assert!(!matches!(g.pending, Pending::ChooseTarget(_)), "not kicked");
        first(g)
    });
    assert_eq!(g.obj(dead).zone, Zone::Graveyard);
    let n = hand(&mut g, 0, "Nullpriest of Oblivion");
    act(&mut g, Action::CastKicked(n));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(object_targets(&g), vec![dead], "your graveyard, not {theirs:?}");
    settle(&mut g);
    assert_eq!(g.obj(dead).zone, Zone::Battlefield);
}

#[test]
fn crawling_barrens_grows_and_may_wake() {
    let mut g = game2();
    let b = put(&mut g, 0, "Crawling Barrens");
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, no_or_first);
    assert_eq!(g.obj(b).counters, 2);
    assert!(!g.types_of(b).creature, "you may");
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, yes_or_first);
    assert!(g.types_of(b).creature && g.types_of(b).land && g.has_subtype(b, "Elemental"));
    assert_eq!(pt(&g, b), (4, 4));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(b).creature);
    assert_eq!(g.obj(b).counters, 4);
}

#[test]
fn battle_rattle_shaman_may_pump_at_your_combat() {
    for yes in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Battle-Rattle Shaman");
        let b = put(&mut g, 0, "Grizzly Bears");
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        assert_eq!(g.step, Step::BeginCombat);
        act(&mut g, Action::Target(obj(b)));
        run(&mut g, if yes { yes_or_first } else { no_or_first });
        assert_eq!(pt(&g, b), (if yes { 4 } else { 2 }, 2));
        turn_of(&mut g, 4, 1);
        advance(&mut g, |g| {
            assert!(!matches!(g.pending, Pending::ChooseTarget(_)), "your turn only");
            g.step == Step::Main2
        });
    }
}

#[test]
fn syr_alin_leads_the_others() {
    let mut g = game2();
    let s = put(&mut g, 0, "Syr Alin, the Lion's Claw");
    let b = put(&mut g, 0, "Grizzly Bears");
    let t = put(&mut g, 1, "Grizzly Bears");
    declare(&mut g, &[s]);
    settle(&mut g);
    assert_eq!((pt(&g, s), pt(&g, b), pt(&g, t)), ((4, 4), (3, 3), (2, 2)));
}

#[test]
fn venom_connoisseur_shares_on_the_second_resolution() {
    let mut g = game2();
    let v = put(&mut g, 0, "Venom Connoisseur");
    let b = put(&mut g, 0, "Grizzly Bears");
    let t = put(&mut g, 1, "Grizzly Bears");
    let touch = |g: &Game, x| g.keywords(x).has(Keywords::DEATHTOUCH);
    let e = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, e, first);
    assert!(touch(&g, v) && !touch(&g, b) && !touch(&g, e));
    let e2 = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, e2, first);
    assert!([v, b, e, e2].iter().all(|&x| touch(&g, x)) && !touch(&g, t));
    let e3 = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, e3, first);
    assert!(!touch(&g, e3), "the third time");
    end_turn(&mut g);
    assert!(!touch(&g, v) && !touch(&g, b));
}
#[test]
fn angelic_edict_exiles_a_creature_or_enchantment() {
    let mut g = game_with(2, 9);
    let c = put(&mut g, 1, "Serra Angel");
    let e = put(&mut g, 1, "Glorious Anthem");
    let rock = put(&mut g, 1, "Sol Ring");
    for x in [c, e] {
        let a = hand(&mut g, 0, "Angelic Edict");
        act(&mut g, Action::Cast(a));
        assert!(!object_targets(&g).contains(&rock));
        run(&mut g, only(vec![obj(x)]));
        assert_eq!(g.obj(x).zone, Zone::Exile);
    }
}

#[test]
fn crow_of_dark_tidings_mills_coming_and_going() {
    let mut g = game2();
    let l = (lib(&g, 0), lib(&g, 1));
    let c = hand(&mut g, 0, "Crow of Dark Tidings");
    cast_with(&mut g, c, first);
    assert_eq!(lib(&g, 0), l.0 - 2);
    let k = hand(&mut g, 0, "Murder");
    cast_with(&mut g, k, only(vec![obj(c)]));
    assert_eq!((lib(&g, 0), lib(&g, 1)), (l.0 - 4, l.1));
}

#[test]
fn felidar_cub_trades_itself_for_an_enchantment() {
    let mut g = game2();
    let c = put(&mut g, 0, "Felidar Cub");
    let bears = put(&mut g, 1, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::Activate(c, 0)),
        "no enchantment"
    );
    let e = put(&mut g, 1, "Glorious Anthem");
    act(&mut g, Action::Activate(c, 0));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert_eq!(object_targets(&g), vec![e]);
    }
    run(&mut g, only(vec![obj(e)]));
    let zones = [c, e, bears].map(|x| g.obj(x).zone);
    assert_eq!(zones, [Zone::Graveyard, Zone::Graveyard, Zone::Battlefield]);
}

#[test]
fn kavaron_stations_to_twelve_then_trades_a_land_for_a_robot_and_a_hasty_team() {
    let mut g = game2();
    let k = hand(&mut g, 0, "Kavaron, Memorial World");
    act(&mut g, Action::PlayLand(k));
    settle(&mut g);
    assert!(g.obj(k).tapped);
    assert_eq!(
        g.def_of(k).mana.expect("mana").colors,
        [false, false, false, true, false]
    );
    g.objects[k.0 as usize].tapped = false;
    let (forest, theirs) = (named(&g, 0, "Forest")[0], named(&g, 1, "Forest")[0]);
    let (a, b) = (
        put(&mut g, 0, "Colossal Dreadmaw"),
        put(&mut g, 0, "Colossal Dreadmaw"),
    );
    station(&mut g, k, a);
    assert_eq!(g.obj(k).kind_counters, 6);
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(k, 1, forest)),
        "12+ only"
    );
    station(&mut g, k, b);
    assert!(!g.types_of(k).creature, "a Planet never becomes one");
    let (bear, foe) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let l = g.legal_actions();
    // Any land you control, this one included.
    assert!(l.contains(&Action::ActivateWith(k, 1, forest)) && l.contains(&Action::ActivateWith(k, 1, k)));
    assert!(
        !l.contains(&Action::ActivateWith(k, 1, theirs)) && !l.contains(&Action::ActivateWith(k, 1, bear))
    );
    act(&mut g, Action::ActivateWith(k, 1, forest));
    assert!(
        g.obj(forest).zone == Zone::Graveyard && g.obj(k).tapped,
        "the cost"
    );
    settle(&mut g);
    let r = tokens(&g, 0, "Robot");
    assert_eq!(r.len(), 1);
    let r = r[0];
    assert!(g.types_of(r).artifact && g.types_of(r).creature);
    assert_eq!(g.colors_of(r), [false; 5]);
    assert_eq!([r, bear, foe].map(|x| pt(&g, x)), [(3, 2), (3, 2), (2, 2)]);
    assert_eq!(
        [r, bear, foe].map(|x| g.keywords(x).has(Keywords::HASTE)),
        [true, true, false]
    );
    end_turn(&mut g);
    assert_eq!([r, bear].map(|x| pt(&g, x)), [(2, 2); 2]);
    assert!(!g.keywords(r).has(Keywords::HASTE) && !g.keywords(bear).has(Keywords::HASTE));
}

#[test]
fn mary_jane_draws_for_the_first_spider_each_turn_only() {
    let mut g = game2();
    put(&mut g, 0, "Mary Jane Watson");
    let drawn = |g: &mut Game, name: &str| {
        let c = hand(g, 0, name);
        let n = hand_len(g, 0);
        cast_with(g, c, first);
        assert_eq!(g.obj(c).zone, Zone::Battlefield, "{name}");
        hand_len(g, 0) + 1 - n
    };
    assert_eq!(drawn(&mut g, "Grizzly Bears"), 0, "not a Spider");
    assert_eq!(drawn(&mut g, "Penumbra Spider"), 1);
    assert_eq!(drawn(&mut g, "Masked Meower"), 0, "the second this turn");
    end_turn(&mut g);
    end_turn(&mut g);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    assert_eq!(drawn(&mut g, "Stingerfling Spider"), 1, "a new turn");
    // A token Spider counts; an opponent's Spider doesn't.
    let mut g = game2();
    put(&mut g, 0, "Mary Jane Watson");
    let mine = put(&mut g, 0, "Penumbra Spider");
    let m = hand(&mut g, 0, "Murder");
    let n = hand_len(&g, 0);
    cast_with(&mut g, m, pick(vec![Target::Object(mine)]));
    assert_eq!((tokens(&g, 0, "Spider").len(), hand_len(&g, 0)), (1, n));
    let mut g = game2();
    put(&mut g, 0, "Mary Jane Watson");
    turn_of(&mut g, 4, 1);
    let c = hand(&mut g, 1, "Masked Meower");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!((g.obj(c).zone, hand_len(&g, 0)), (Zone::Battlefield, n));
}
