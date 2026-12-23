//! Cards push 3, Standard lane S4. Scripts in src/scripts/w3_s4.rs. Helpers copied from tests/w2_l8.rs.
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.

#[test]
fn every_lane_w3_s4_card_is_supported() {
    // Parked, one line per card:
    // Khan, Vengeful Heart: needs sacrifice-another — MaySacrificeArtifactOrCreature offers the source too; the card says another creature or artifact.
    // Rok-Tahk, Budding Scientist: [needs:other][needs:token=legendary 0/1 G Ooze Slug with indestructible named Murf] creatures you control have "{T}: Add {G}{G}." (only one mana can be granted)
    // Miles O'Brien, Transporter Ops: needs bounce tracking — no condition for a permanent returned to your hand from the battlefield this turn.
    // Gwyndala, the Progeny: [needs:copy][needs:other][needs:token=C Equipment artifact named Neuroflux Heirloom, equipped creature gets +1/+1, equip {2}] each Equipment token becomes a copy of target Equipment until end of turn, and attaching the token just created to the source
    // Gowron, Eager for Battle: needs sacrificed-creature check — no "if you sacrificed a Klingon this way".
    // Hologram Janeway: needs total-power attack condition — no "while creatures you control have total power 8 or greater".
    // Zefram Cochrane, Warp Pioneer: needs top-of-library casting — no once-each-turn artifact spell from the top, and no Spacecraft entering with extra charge counters.
    // Vengeance Mission: needs conditional amount — no "loses 2 life instead" by quest counters.
    // La'An Noonien-Singh, Security: needs total-power attack condition — no "while creatures you control have total power 8 or greater".
    // Transporter Malfunction: needs beam me up — graveyard cast that also returns a creature you control.
    // Guidance Failure: needs cost reduction — no {1} less if it targets an attacking creature.
    // Boarding Action: needs beam me up — graveyard cast that also returns a creature you control.
    // Dathon and Picard at El-Adrel: needs edict filter — no "each opponent sacrifices a nontoken artifact or enchantment of their choice".
    // Hexhaven Invigorator: needs search-that-many — "up to that many land cards" by the damage dealt.
    // Uldaros Theorix: needs card copies — exiling a nonland card of each card type and casting copies within a total mana value.
    // Germinate Recruits: [needs:count] tokens equal to the life you gained this turn (the Cadet token now exists)
    // Sphinx of False Conclusions: needs token copy — no plain copy of the source when it dies and isn't a token (only Vaultborn Tyrant's artifact copy).
    // Carnivorous Cultivator // Enroot: needs prepare spell text — the pool has no cost or text for Enroot.
    // Null Summoner: needs cast-from-exile condition — casting the exiled card only with threshold, with mana of any type.
    // Roiling Canopy: needs land-subtype enters trigger — no "whenever a Forest you control enters, if you control five other Forests".
    // Liliana the Repentant: needs planeswalker enters trigger — no "another creature or planeswalker you control enters".
    // Command the Stage: [needs:branch] "if an opponent was dealt noncombat damage last turn", and a counter on each other Wizard token (the Cadet token now exists)
    // Vigorbloom Vanguard // Seed Suture: needs prepare spell text — the pool has no cost or text for Seed Suture.
    // Koth of the Homestead: needs land-subtype enters trigger — the "[subtype] you control enters" triggers see creatures only, not a Plains.
    // Way of the Cryomancer: needs granted copy ability — the "next instant or sorcery" copy reads the source's own trigger, and a planeswalker with the granted ability has none.
    // Marwyn, the Preserver: needs land keyword static — no "lands you control have hexproof" scope.
    // Hapatra, the Desert Fang: needs scaled -1/-1 counters — X by the greatest mana value among cards in your graveyard, one target for each opponent.
    // Icy Reception: needs spell filter — no "creature or legendary spell".
    // Silence the Echo: needs additional cost — no "sacrifice a creature or planeswalker or pay {3}".
    // Theorix Metamage // Omit Variables: needs prepare spell text — the pool has no cost or text for Omit Variables.
    // Fíli the Pathfinder: needs storied — the enduring story designation.
    // Along the Crooked Way: needs amass Army choice (engine picks first Army)
    // Dáin Ironfoot: [needs:other] attach the token just created to a reflexive target, and double strike for each equipped attacking creature (the Axe token now exists)
    // Part in Friendship: needs reveal-until — creature card onto the battlefield or into hand by your land count.
    // Bilbo, Luckwearer // Burglar's Plot: needs exchange filter — the pair check is "share a permanent type"; the card says "share a card type" (kindred counts) and nonland.
    // Dreaded Bat-Cloud: needs cost reduction — no {3} less if a creature died this turn.
    // Thorin Oakenshield: needs storied — the enduring story designation.
    // Gandalf, Wandering Wizard: needs shuffle-self — its owner shuffles it from the battlefield into their library and draws three.
    // Rage into the Valley: needs amass Army choice (engine picks first Army)
    // Multiversal Incursion: needs token copy — a nonlegendary copy of each nontoken creature you control.
    // Earth's Mightiest Heroes: needs teamwork — tapping creatures with total power 5 as an additional cost.
    // Origin of the Avengers: needs put-from-hand filter — a Hero creature card with mana value 3 or less, else draw.
    // The Wondrous Wasp: needs lose-abilities duration — loses all abilities for as long as the source remains on the battlefield.
    // Fin Fang Foom: needs spell-target trigger — "instant or sorcery spell that targets an artifact or land".
    // Absorbing Man: needs become-a-copy — until your next turn, with exceptions.
    // The Kingpin of Crime: needs toughness combat damage — creatures assigning damage by toughness until end of turn.
    // Taskmaster, Mercenary Mimic: needs become-a-copy — until your next turn, with exceptions.
    // Agent Maria Hill: needs teamwork — "becomes tapped to pay a teamwork cost".
    // Iron Lad, Diverging Destiny: needs reveal-top — reveal the top card, draw only if it's an artifact card.
    // Robot Domination: [needs:other][needs:token=2/2 C Robot Villain artifact creature] "whenever one or more creature cards are put into your graveyard from anywhere" every time (the existing trigger is once each turn)
    // Hawkeye, Young Avenger: needs damage bonus — noncombat damage plus this creature's power.
    // Team Tactics: needs teamwork — tapping creatures with total power 1 as an additional cost.
    // Mister Hyde, Monster Within: needs counter-kind choice — remove a counter of your choice from a creature you control on resolution.
    // White Tiger, Ava Ayala: [needs:keyword-trigger][needs:token=legendary 4/4 G Cat God named The Tiger God, can't be blocked by more than one creature] power-up
    // Hulk, Gamma Goliath: needs power-up — an activate-once ability cheaper the turn it entered.
    // U.S.Agent, John Walker: [needs:other][needs:token=C Equipment artifact named Sturdy Shield, equipped creature gets +1/+2, equip {2}] attaching the token just created to the source
    // Brave Brawler: needs power-up — an activate-once ability cheaper the turn it entered.
    // S.H.I.E.L.D. Spy Kit: needs attacks-alone trigger — "whenever equipped creature attacks alone".
    // Bold Biochemist: needs power-up — an activate-once ability cheaper the turn it entered.
    // Trickster's Stratagem: needs library position — the owner's choice of second from the top or the bottom.
    // Widow's Bite: needs teamwork — tapping creatures with total power 3 as an additional cost.
    // Go Nuts!: needs teamwork — tapping creatures with total power 3 as an additional cost.
    // Serpent Specialist: needs power-up — an activate-once ability cheaper the turn it entered.
    // Together as One: needs converge — draw, damage and life by colors spent.
    // Jadzi, Steward of Fate // Oracle's Gift: needs prepare spell text — the pool has no cost or text for Oracle's Gift.
    // Choreographed Sparks: needs creature spell copy — a copy with haste and "sacrifice this token" at the end step.
    // Wildgrowth Archaic: needs converge — +1/+1 counters by colors spent, on itself and on creature spells you cast.
    // Geometer's Arthropod: needs X-spell trigger — "a spell with {X} in its mana cost", looking at X cards.
    // Vicious Rivalry: needs sweep filter — artifacts and creatures with mana value X or less (Pernicious Deed's takes enchantments too).
    // Graduation Day: needs repartee — "instant or sorcery spell that targets a creature".
    // End of the Hunt: needs edict filter — exile the greatest mana value creature or planeswalker, the opponent's choice.
    // Archaic's Agony: needs converge — damage by colors spent, and excess damage exiled to play.
    // Mica, Reader of Ruins: needs may-sacrifice-artifact — on an instant or sorcery cast, then copy it.
    // Infirmary Healer // Stream of Life: needs target player gains X life — the engine's X life gain is "you" only.
    // Borrowed Knowledge: needs discard-then-draw count — by an opponent's hand or the cards discarded this way.
    // Lluwen, Exchange Student // Pest Friend: needs prepare spell text — the pool has no cost or text for Pest Friend.
    // Root Manipulation: needs granted trigger to all — each of your creatures gets an attack trigger until end of turn.
    // Stirring Honormancer: needs look-at-X — the top X cards by creatures you control.
    // Landscape Painter // Vibrant Idea: needs prepare spell text — the pool has no cost or text for Vibrant Idea.
    // Ancestral Anger: needs named-card count — +X/+0 by cards named Ancestral Anger in your graveyard.
    // Leonardo, Sewer Samurai: needs sneak permanents — the engine's sneak is for instants and sorceries only.
    // Michelangelo, Improviser: needs sneak permanents — the engine's sneak is for instants and sorceries only.
    // Prehistoric Pet: needs evasion by power — "can't be blocked by creatures with greater power".
    // South Wind Avatar: needs last-known toughness — life equal to the dead creature's toughness.
    // Krang & Shredder: needs linked exile casting — exile until a nonland card, then cast one of the exiled cards free.
    // Quintessential Katana: needs granted damage trigger — equipped creature's "deals combat damage" to anything.
    // Splinter, Hamato Yoshi: needs sneak permanents — the engine's sneak is for instants and sorceries only.
    // Wingnut, Bat on the Belfry: needs keyword choice — flying, menace, or haste chosen on resolution.
    // Brilliance Unleashed: needs reanimate-as-creature — a noncreature artifact returning as a 3/3 Robot with flying.
    // Retro-Mutation: needs aura restriction — "can't attack" alone (the engine's flag also stops blocking).
    // Oroku Saki, Shredder Rising: needs sneak permanents — the engine's sneak is for instants and sorceries only.
    // Cowabunga!: needs look filter — a Mutant, Ninja, Turtle, or land card.
    // Loch Mare: needs counter-kind choice — "remove a counter" picks the kind for you when there's more than one.
    // Deceit: needs colors-spent choice — the engine offers these casts only from a one-color mana pool.
    // Sygg, Wanderwine Wisdom // Sygg, Wanderbrine Shield: needs granted damage trigger — "deals combat damage to a player or planeswalker".
    // Bristlebane Battler: needs trigger condition — "while this creature has a -1/-1 counter on it".
    // Dream Harvest: needs exile-until total — cards with total mana value 5, castable free this turn.
    // Burdened Stoneback: needs counter-kind choice — "remove a counter" picks the kind for you when there's more than one.
    // Moonlit Lamenter: needs counter-kind choice — "remove a counter" picks the kind for you when there's more than one.
    for name in bolt_cards::scripts::W3_S4_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Casts modal `card`'s mode `m`, answering with `f`.
fn cast_mode(g: &mut Game, card: ObjId, m: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastModal(card, m));
    run(g, f);
}

/// Seat 0 attacks seat 1 with `attackers`, no blocks, to the second main phase.
fn attack_with(g: &mut Game, attackers: &[ObjId], mut f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Seat 0's upkeep on turn `turn`, answering its triggers with `f`, then on to its main phase.
fn upkeep(g: &mut Game, turn: u32, mut f: impl FnMut(&Game) -> Action) {
    g.start_turn(turn, 0);
    let mut guard = 0;
    while !(g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(0)) && !g.is_over()
    {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn mode_or_first(m: u8) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if can(g, Action::Mode(m)) {
            Action::Mode(m)
        } else {
            first(g)
        }
    }
}

#[test]
fn kobayashi_maru_offers_each_mode_once_and_the_last_loses() {
    let mut g = game2();
    put(&mut g, 0, "Kobayashi Maru Scenario");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Serra Angel");
    upkeep(&mut g, 5, |g: &Game| {
        if can(g, Action::Mode(0)) {
            return Action::Mode(0);
        }
        assert!(!object_targets(g).contains(&big), "mana value 5");
        pick(vec![Target::Object(bear)])(g)
    });
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    upkeep(&mut g, 7, |g: &Game| {
        assert!(!can(g, Action::Mode(0)), "already chosen");
        mode_or_first(2)(g)
    });
    assert_eq!(tokens(&g, 0, "Officer").len(), 2);
    let n = hand_len(&g, 0);
    upkeep(&mut g, 9, mode_or_first(1));
    assert_eq!(hand_len(&g, 0), n + 3, "two, and the turn's draw");
    upkeep(&mut g, 11, first);
    assert!(g.is_over(), "only Abandon Ship was left");
}

#[test]
fn collation_trimatrix_taps_three_artifact_creatures() {
    let mut g = game2();
    let a = put(&mut g, 0, "Collation Trimatrix");
    let b = put(&mut g, 0, "Collation Trimatrix");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let can_tap = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|x| matches!(x, Action::ActivateWith(s, 0, _) if *s == a))
    };
    assert!(!can_tap(&g), "only two artifact creatures");
    let c = put(&mut g, 0, "Collation Trimatrix");
    let n = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(a, 0, a));
    settle(&mut g);
    assert!([a, b, c].iter().all(|&x| g.obj(x).tapped));
    assert!(!g.obj(bear).tapped);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(life(&g)[0], 39);
}

#[test]
fn tasha_yar_leaves_a_card_to_play_and_comes_back_for_a_turn() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tasha Yar, Out of Time");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(t)]));
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
    let playable = g
        .legal_actions()
        .into_iter()
        .any(|a| matches!(a, Action::PlayLand(x) if g.obj(x).zone == Zone::Exile));
    assert!(playable, "the exiled Plains");
    let n = g.obj(t).zone;
    assert_eq!(n, Zone::Graveyard);
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.obj(t).zone, Zone::Exile);
    let copy = tokens(&g, 0, "Tasha Yar, Out of Time");
    assert_eq!(copy.len(), 1);
    assert!(g.keywords(copy[0]).has(Keywords::HASTE));
    advance(&mut g, |g| g.turn > 3);
    assert!(tokens(&g, 0, "Tasha Yar, Out of Time").is_empty());
}

#[test]
fn genesis_device_fetches_a_land_and_trades_lands() {
    let mut g = game2();
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let n = lands(&g);
    let d = hand(&mut g, 0, "Genesis Device");
    cast_with(&mut g, d, first);
    assert_eq!(lands(&g), n + 1);
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(d, 0));
    let mut sacrificed = 0;
    let swamp = named(&g, 0, "Swamp")[0];
    run(&mut g, |g: &Game| {
        if sacrificed == 0 && can(g, Action::Pick(swamp)) {
            sacrificed += 1;
            return Action::Pick(swamp);
        }
        let l = g.legal_actions();
        if g.obj(swamp).zone == Zone::Battlefield || l.contains(&Action::No) && sacrificed == 1 {
            sacrificed += 1;
            return *l.iter().find(|a| matches!(a, Action::No)).unwrap_or(&l[0]);
        }
        l[0]
    });
    assert_eq!(g.obj(d).zone, Zone::Graveyard);
    assert_eq!(g.obj(swamp).zone, Zone::Graveyard);
    assert_eq!(lands(&g), n + 1, "one out, one in");
    assert!(
        named(&g, 0, "Plains")
            .iter()
            .filter(|&&p| g.obj(p).tapped)
            .count()
            >= 1
    );
}

#[test]
fn year_of_hell_draws_and_burns_everyone() {
    let mut g = game2();
    let y = hand(&mut g, 0, "Year of Hell");
    let (a, b) = (hand_len(&g, 0), hand_len(&g, 1));
    cast_with(&mut g, y, first);
    assert_eq!(life(&g), vec![38, 38]);
    assert_eq!((hand_len(&g, 0), hand_len(&g, 1)), (a, b + 1), "-1 cast, +1");
    turn_of(&mut g, 5, 0);
    assert_eq!(life(&g), vec![36, 36], "chapter II");
}

#[test]
fn quarks_bar_pings_only_when_it_enters_untapped() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Quark's Bar");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, mode_or_first(0));
    assert!(!g.obj(l).tapped);
    assert_eq!(life(&g), vec![40, 39]);
    let mut g = game_with(2, 0);
    let l = hand(&mut g, 0, "Quark's Bar");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn uss_excelsior_destroys_a_tapped_creature_and_stations_at_8() {
    let mut g = game2();
    let tapped = put(&mut g, 1, "Grizzly Bears");
    g.objects[tapped.0 as usize].tapped = true;
    let untapped = put(&mut g, 1, "Savannah Lions");
    let ship = hand(&mut g, 0, "U.S.S. Excelsior, Cutting Edge");
    cast_with(&mut g, ship, |g: &Game| {
        assert!(!object_targets(g).contains(&untapped));
        first(g)
    });
    assert_eq!(g.obj(tapped).zone, Zone::Graveyard);
    let angel = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::ActivateWith(ship, 0, angel));
    settle(&mut g);
    assert_eq!(g.obj(ship).kind_counters, 4);
    assert!(!g.types_of(ship).creature);
    g.objects[ship.0 as usize].kind_counters = 8;
    assert!(g.types_of(ship).creature && g.keywords(ship).has(Keywords::FLYING));
}

#[test]
fn highly_illogical_counters_small_spells_or_any_when_kicked() {
    let cast_theirs = |name: &str| {
        let mut g = game2();
        let h = hand(&mut g, 0, "Highly Illogical");
        turn_of(&mut g, 4, 1);
        let x = hand(&mut g, 1, name);
        act(&mut g, Action::Cast(x));
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        (g, h, x)
    };
    let (mut g, h, x) = cast_theirs("Grizzly Bears");
    act(&mut g, Action::Cast(h));
    settle(&mut g);
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
    let (mut g, h, x) = cast_theirs("Serra Angel");
    assert!(!can(&g, Action::Cast(h)), "mana value 5");
    act(&mut g, Action::CastKicked(h));
    settle(&mut g);
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
}

#[test]
fn hive_mind_coprocessor_draws_for_a_life_per_artifact_creature_that_hits() {
    for pay in [true, false] {
        let mut g = game2();
        let h = put(&mut g, 0, "Hive Mind Coprocessor");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let n = hand_len(&g, 0);
        attack_with(&mut g, &[h, bear], if pay { yes_or_first } else { no_or_first });
        assert_eq!(life(&g)[1], 34);
        assert_eq!(life(&g)[0], if pay { 39 } else { 40 }, "once, not for the Bears");
        assert_eq!(hand_len(&g, 0), n + pay as usize);
    }
}

#[test]
fn neelix_makes_food_and_grows_with_life() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Neelix, Moral Support");
    cast_with(&mut g, c, first);
    let food = tokens(&g, 0, "Food");
    assert_eq!(food.len(), 1);
    act(&mut g, Action::Activate(food[0], 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 43);
    assert_eq!(g.power(c), 2);
}

#[test]
fn hemmer_shields_spacecraft_on_your_turn_and_loots_when_tapped() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hemmer, Fixing What Is Broken");
    let ship = put(&mut g, 0, "Starship Enterprise");
    assert!(g.keywords(ship).has(Keywords::HEXPROOF));
    assert!(!g.keywords(h).has(Keywords::HEXPROOF));
    let n = hand_len(&g, 0);
    attack_with(&mut g, &[h], first);
    assert_eq!(hand_len(&g, 0), n, "drew and discarded");
    assert_eq!(g.players[0].graveyard.len(), 1);
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(ship).has(Keywords::HEXPROOF), "not on their turn");
}

#[test]
fn vash_draws_once_a_turn_when_cards_leave_the_graveyard() {
    let mut g = game2();
    put(&mut g, 0, "Vash, Freelance Archaeologist");
    let crypt = put(&mut g, 0, "Tormod's Crypt");
    let crypt2 = put(&mut g, 0, "Tormod's Crypt");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(crypt, 0));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!(hand_len(&g, 0), n + 1, "two cards left, one draw");
    graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(crypt2, 0));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!(hand_len(&g, 0), n + 1, "once each turn");
    let lib = g.players[0].library.len();
    upkeep(&mut g, 5, |g: &Game| {
        let l = g.legal_actions();
        *l.iter().find(|a| matches!(a, Action::Pick(_))).unwrap_or(&l[0])
    });
    assert_eq!(
        g.players[0].library.len(),
        lib - 2,
        "surveiled one away and drew one"
    );
}

#[test]
fn emergency_medical_hologram_heals() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Emergency Medical Hologram");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 3);
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn shuttle_ace_flies_on_your_turn_and_gains_when_tapped() {
    let mut g = game2();
    let c = put(&mut g, 0, "Shuttle Ace");
    assert!(g.keywords(c).has(Keywords::FLYING));
    attack_with(&mut g, &[c], first);
    assert_eq!(life(&g), vec![42, 36]);
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn suurok_vessel_draws_and_stations_at_5() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Suurok-Class Science Vessel");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n);
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(c, 0, b));
    settle(&mut g);
    assert_eq!(g.obj(c).kind_counters, 2);
    assert!(!g.types_of(c).creature);
    g.objects[c.0 as usize].kind_counters = 5;
    assert!(g.types_of(c).creature && g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn hes_dead_jim_destroys_and_surveils() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "He's Dead, Jim");
    let lib = g.players[0].library.len();
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        *l.iter().find(|a| matches!(a, Action::Pick(_))).unwrap_or(&l[0])
    });
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.players[0].library.len(), lib - 1, "surveiled away");
}

#[test]
fn planetary_patrol_grows_on_landfall() {
    let mut g = game2();
    let c = put(&mut g, 0, "Planetary Patrol");
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (3, 3));
    advance(&mut g, |g| g.turn > 3);
    assert_eq!(g.power(c), 2);
}

#[test]
fn warp_core_finds_a_land_and_charges_a_spacecraft() {
    let mut g = game2();
    let ship = put(&mut g, 0, "Starship Enterprise");
    let c = hand(&mut g, 0, "Warp Core");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(hand_len(&g, 0), n, "a basic found");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        assert_eq!(object_targets(g), vec![ship]);
        first(g)
    });
    assert_eq!(g.obj(ship).kind_counters, 2);
}

#[test]
fn unexplored_territory_trades_for_a_basic() {
    let mut g = game2();
    let c = put(&mut g, 0, "Unexplored Territory");
    let n = g.permanents(0).count();
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.permanents(0).count(), n);
}

fn fight_mana(g: &mut Game) {
    g.manual_mana[0] = true;
}

/// Seat 0's artifact, a cheap noncreature spell to cast.
fn cast_ring(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    let ring = hand(g, 0, "Sol Ring");
    cast_with(g, ring, f);
}

#[test]
fn vraskas_final_mercy_kills_or_empowers_for_two_life() {
    let mut g = game2();
    let b = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Vraska's Final Mercy");
    cast_mode(&mut g, c, 0, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![38, 40]);
    let c = hand(&mut g, 0, "Vraska's Final Mercy");
    cast_mode(&mut g, c, 1, first);
    assert_eq!(life(&g), vec![36, 40]);
    let jace: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).planeswalker).collect();
    assert_eq!(jace.len(), 1);
    assert_eq!(g.obj(jace[0]).loyalty, 6);
}

#[test]
fn your_fate_ends_here_only_hits_mana_value_three_or_more() {
    let mut g = game2();
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Your Fate Ends Here");
    let lib = g.players[0].library.len();
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&small));
        let l = g.legal_actions();
        *l.iter().find(|a| matches!(a, Action::Pick(_))).unwrap_or(&l[0])
    });
    assert_eq!(g.obj(big).zone, Zone::Graveyard);
    assert_eq!(g.players[0].library.len(), lib - 1, "surveiled away");
}

#[test]
fn bloombrute_draws_once_a_turn_and_shares_lifelink() {
    let mut g = game_with(2, 10);
    let c = put(&mut g, 0, "Bloombrute");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::LIFELINK) && g.keywords(bear).has(Keywords::TRAMPLE));
    attack_with(&mut g, &[bear], first);
    assert_eq!(life(&g)[0], 42);
    assert_eq!(hand_len(&g, 0), n + 1);
    put(&mut g, 0, "Mindful Biomancer");
    let h = hand(&mut g, 0, "Emergency Medical Hologram");
    cast_with(&mut g, h, first);
    assert_eq!(life(&g)[0], 43);
    assert_eq!(hand_len(&g, 0), n + 1, "once each turn");
}

#[test]
fn primal_witchstalker_mills_four_and_returns_a_land_tapped() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Primal Witchstalker");
    let lands = g.permanents(0).count();
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&bear), "lands only");
        first(g)
    });
    assert_eq!(
        g.players[0].graveyard.len(),
        4,
        "the Bears and four milled, less one land"
    );
    assert_eq!(g.permanents(0).count(), lands + 2);
    let last = g.permanents(0).filter(|&x| g.types_of(x).land).last().unwrap();
    assert!(g.obj(last).tapped);
}

#[test]
fn yoshimaru_adds_an_extra_counter_and_targets_legends() {
    let mut g = game2();
    let y = put(&mut g, 0, "Yoshimaru, Beloved Companion");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(y, 0));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&bear), "not legendary");
        pick(vec![Target::Object(y)])(g)
    });
    assert_eq!(g.power(y), 4, "one plus one");
}

#[test]
fn massacre_girl_pings_when_another_dies_and_grows() {
    let mut g = game2();
    let m = put(&mut g, 0, "Massacre Girl, Most Wanted");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(theirs)]));
    assert_eq!((life(&g), g.power(m)), (vec![40, 40], 4), "theirs doesn't count");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(mine)]));
    assert_eq!(life(&g), vec![41, 39]);
    assert_eq!(g.power(m), 5, "noncombat damage to an opponent");
}

#[test]
fn gallia_hastes_countered_creatures_and_counters_new_ones() {
    let mut g = game2();
    let a = put(&mut g, 0, "Gallia, the Merrymaker");
    let old = put(&mut g, 0, "Grizzly Bears");
    let new = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, new, first);
    assert!(!g.keywords(new).has(Keywords::HASTE));
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, |g: &Game| {
        assert_eq!(object_targets(g), vec![new], "{old:?} was here before");
        first(g)
    });
    assert_eq!(g.power(new), 3);
    assert!(g.keywords(new).has(Keywords::HASTE) && !g.keywords(old).has(Keywords::HASTE));
}

#[test]
fn way_of_the_pyromancer_makes_a_jace_that_adds_red() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Way of the Pyromancer");
    cast_with(&mut g, c, first);
    let jace = g
        .permanents(0)
        .find(|&x| g.types_of(x).planeswalker)
        .expect("a Jace");
    assert_eq!(g.obj(jace).loyalty, 2);
    fight_mana(&mut g);
    let n = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Loyalty(x, n) if x == jace => Some(n),
            _ => None,
        })
        .max()
        .expect("a loyalty ability");
    act(&mut g, Action::Loyalty(jace, n));
    while !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.obj(jace).loyalty, 3);
    assert!(
        !g.players[0].pool.is_empty() && g.players[0].pool[0].colors[3],
        "{{R}}"
    );
}

#[test]
fn unsummon_bounces() {
    let mut g = game2();
    let b = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Unsummon");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(b).zone, Zone::Hand);
}

#[test]
fn eardrum_rattler_sneaks_another_small_creature_through() {
    let mut g = game2();
    let r = put(&mut g, 0, "Eardrum Rattler");
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(r, 0));
    run(&mut g, |g: &Game| {
        assert_eq!(object_targets(g), vec![bear], "not itself, not power 4");
        first(g)
    });
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
}

#[test]
fn wrecking_gecko_grows() {
    let mut g = game2();
    let c = put(&mut g, 0, "Wrecking Gecko");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (9, 9));
    assert!(g.keywords(c).has(Keywords::TRAMPLE));
    assert_eq!(g.def_of(c).ward, bolt_core::ManaCost::parse("{2}"));
}

#[test]
fn room_of_refuge_taps_for_the_chosen_color_and_grows_a_creature() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Room of Refuge");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    turn_of(&mut g, 5, 0);
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(g.power(b), 4);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    let mut g = game2();
    let l = put(&mut g, 0, "Room of Refuge");
    g.objects[l.0 as usize].chosen_color = Some(2);
    g.manual_mana[0] = true;
    assert!(can(&g, Action::TapForMana(l, 2)) && !can(&g, Action::TapForMana(l, 3)));
}

#[test]
fn bofurs_concerted_care_shields_an_artifact_or_creature() {
    let mut g = game2();
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Bofur, Reliable Guardian // Concerted Care");
    act(&mut g, Action::CastOmen(c));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&theirs));
        pick(vec![Target::Object(ring)])(g)
    });
    let k = g.keywords(ring);
    assert!(k.has(Keywords::HEXPROOF) && k.has(Keywords::INDESTRUCTIBLE));
    assert_eq!(g.obj(c).zone, Zone::Exile, "on an adventure");
}

#[test]
fn burn_burn_tree_and_fern_burns_breaks_and_adds_red_twice() {
    let mut g = game2();
    let b = put(&mut g, 1, "Serra Angel");
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Burn, Burn, Tree and Fern");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    for turn in [7, 9] {
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
        fight_mana(&mut g);
        turn_of(&mut g, turn, 0);
        assert!(
            g.players[0].pool.iter().any(|m| m.colors[3]),
            "turn {turn}: {{R}}"
        );
    }
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "after IV");
}

#[test]
fn troll_negotiations_grows_then_fights() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Troll Negotiations");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "4 damage to a 4/4");
    assert_eq!(g.obj(mine).zone, Zone::Graveyard, "and 4 back");
}

#[test]
fn iron_hills_stalwart_attaches_an_equipment() {
    for attach in [true, false] {
        let mut g = game2();
        let e = put(&mut g, 0, "Vibranium Energy Daggers");
        let b = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Iron Hills Stalwart");
        act(&mut g, Action::Cast(c));
        run(&mut g, |g: &Game| {
            if can(g, Action::Target(obj(e))) {
                Action::Target(obj(e))
            } else if attach {
                pick(vec![obj(b)])(g)
            } else {
                assert!(can(g, Action::No), "up to one: {:?}", g.legal_actions());
                Action::No
            }
        });
        assert_eq!(g.power(b), if attach { 4 } else { 2 });
    }
}

#[test]
fn wargling_needs_power_four() {
    for big in [true, false] {
        let mut g = game2();
        let w = put(&mut g, 0, "Wargling");
        let other = put(&mut g, 0, if big { "Serra Angel" } else { "Grizzly Bears" });
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
        act(&mut g, Action::Attack(w));
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        assert_eq!(g.power(w), if big { 3 } else { 2 });
        assert_eq!(g.keywords(w).has(Keywords::TRAMPLE), big);
        assert_eq!(g.keywords(other).has(Keywords::TRAMPLE), big);
    }
}

#[test]
fn iron_hills_grows_a_dwarf() {
    let mut g = game2();
    let l = put(&mut g, 0, "Iron Hills");
    put(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::Activate(l, 0)), "no Dwarf");
    let d = put(&mut g, 0, "Iron Hills Stalwart");
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(g.power(d), 6);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
}

#[test]
fn the_vision_uses_each_mode_once_a_turn() {
    let mut g = game2();
    let v = put(&mut g, 0, "The Vision");
    let n = hand_len(&g, 0);
    cast_ring(&mut g, mode_or_first(2));
    assert_eq!(hand_len(&g, 0), n + 1);
    cast_ring(&mut g, |g: &Game| {
        assert!(!can(g, Action::Mode(2)), "chosen this turn");
        mode_or_first(0)(g)
    });
    assert!(g.keywords(v).has(Keywords::DOUBLE_STRIKE));
    cast_ring(&mut g, first);
    assert!(g.keywords(v).has(Keywords::INDESTRUCTIBLE));
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bear));
    assert_eq!(g.items.len(), 1, "a creature spell doesn't trigger it");
}

#[test]
fn quake_taps_a_creature_or_land() {
    let mut g = game2();
    put(&mut g, 0, "Quake, Agent of S.H.I.E.L.D.");
    let land = named(&g, 1, "Forest")[0];
    cast_ring(&mut g, pick(vec![Target::Object(land)]));
    assert!(g.obj(land).tapped);
    let b = put(&mut g, 1, "Grizzly Bears");
    cast_ring(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.obj(b).tapped);
}

#[test]
fn wiccan_flickers_until_the_end_step() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wiccan, Rising Magician");
    let b = put(&mut g, 1, "Grizzly Bears");
    let land = named(&g, 1, "Forest")[0];
    cast_ring(&mut g, |g: &Game| {
        let t = object_targets(g);
        assert!(!t.contains(&w) && !t.contains(&land));
        pick(vec![Target::Object(b)])(g)
    });
    assert_eq!(g.obj(b).zone, Zone::Exile);
    advance(&mut g, |g| g.turn > 3);
    assert_eq!(
        named(&g, 1, "Grizzly Bears").len(),
        1,
        "back under its owner's control"
    );
}

#[test]
fn kingpins_enforcers_trades_for_a_card() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kingpin's Enforcers");
    let ring = put(&mut g, 0, "Sol Ring");
    let n = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(k, 0, ring));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn machinesmith_automaton_grows_for_another_artifact() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Machinesmith Automaton");
    cast_with(&mut g, c, first);
    assert_eq!(g.power(c), 2, "not for itself");
    cast_ring(&mut g, first);
    assert_eq!(g.power(c), 3);
}

#[test]
fn vibranium_energy_daggers_equip() {
    let mut g = game2();
    let e = put(&mut g, 0, "Vibranium Energy Daggers");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!((g.power(b), g.toughness(b)), (4, 4));
    assert!(g.keywords(e).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn emeritus_of_ideation_recalls_and_prepares_again_for_eight_cards() {
    let mut g = game2();
    let e = hand(&mut g, 0, "Emeritus of Ideation // Ancestral Recall");
    cast_with(&mut g, e, first);
    assert!(g.is_prepared(e) && g.keywords(e).has(Keywords::FLYING));
    assert_eq!(g.def_of(e).ward, bolt_core::ManaCost::parse("{2}"));
    let n = hand_len(&g, 1);
    act(&mut g, Action::CastOmen(e));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(hand_len(&g, 1), n + 3, "the targeted player draws");
    assert!(!g.is_prepared(e));
    for (cards, yes) in [(7, true), (8, false), (8, true)] {
        let mut g = game2();
        let e = put(&mut g, 0, "Emeritus of Ideation // Ancestral Recall");
        for _ in 0..cards {
            graveyard(&mut g, 0, "Grizzly Bears");
        }
        attack_with(&mut g, &[e], if yes { yes_or_first } else { no_or_first });
        let done = cards == 8 && yes;
        assert_eq!(g.is_prepared(e), done, "{cards} cards, {yes}");
        assert_eq!(g.players[0].graveyard.len(), if done { 0 } else { cards });
    }
}

#[test]
fn summoned_dromedary_returns_to_hand_at_sorcery_speed() {
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Summoned Dromedary");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Hand);
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Summoned Dromedary");
    advance(&mut g, |g| {
        g.step == Step::End && g.pending == Pending::Priority(0)
    });
    assert!(!can(&g, Action::Activate(c, 0)));
}

#[test]
fn homesickness_draws_for_a_player_and_stuns_up_to_two() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Homesickness");
    let n = hand_len(&g, 1);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let t = |x| Action::Target(x);
        for x in [Target::Player(1), obj(a), obj(b)] {
            if can(g, t(x)) {
                return t(x);
            }
        }
        first(g)
    });
    assert_eq!(hand_len(&g, 1), n + 2);
    for x in [a, b] {
        assert!(g.obj(x).tapped);
        assert_eq!(g.obj(x).stun, 1);
    }
    // No creatures at all: still castable.
    let mut g = game2();
    let c = hand(&mut g, 0, "Homesickness");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![Target::Player(0)]));
    assert_eq!(hand_len(&g, 0), n + 1);
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

#[test]
fn ajanis_response_costs_three_less_against_a_tapped_creature() {
    for tapped in [true, false] {
        let mut g = game2();
        let b = put(&mut g, 1, "Grizzly Bears");
        g.objects[b.0 as usize].tapped = tapped;
        let c = hand(&mut g, 0, "Ajani's Response");
        let lands = untapped_lands(&g, 0);
        cast_with(&mut g, c, first);
        assert_eq!(g.obj(b).zone, Zone::Graveyard);
        assert_eq!(lands - untapped_lands(&g, 0), if tapped { 2 } else { 5 });
    }
}

#[test]
fn rapier_wit_stuns_only_on_your_turn() {
    for mine in [true, false] {
        let mut g = game2();
        let b = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Rapier Wit");
        if !mine {
            g.start_turn(4, 1);
            advance(&mut g, |g| {
                g.step == Step::Main1 && g.pending == Pending::Priority(1)
            });
            act(&mut g, Action::PassPriority);
        }
        let n = hand_len(&g, 0);
        cast_with(&mut g, c, first);
        assert!(g.obj(b).tapped);
        assert_eq!(g.obj(b).stun, mine as u8 as i32);
        assert_eq!(hand_len(&g, 0), n);
    }
}

#[test]
fn cheerful_osteomancer_raises_the_dead() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cheerful Osteomancer // Raise Dead");
    cast_with(&mut g, c, first);
    assert!(g.is_prepared(c));
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert!(!g.is_prepared(c));
}

#[test]
fn tome_blast_burns_twice() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Tome Blast");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 38);
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 36);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn mindful_biomancer_gains_and_grows_once_a_turn() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Mindful Biomancer");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g)[0], 41);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (4, 4));
    assert!(!can(&g, Action::Activate(c, 0)));
}

#[test]
fn fractal_mascot_taps_and_stuns() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fractal Mascot");
    cast_with(&mut g, c, |g: &Game| {
        assert!(!object_targets(g).contains(&mine));
        first(g)
    });
    assert!(g.obj(b).tapped);
    assert_eq!(g.obj(b).stun, 1);
}

#[test]
fn spirit_mascot_grows_when_cards_leave_your_graveyard() {
    let mut g = game2();
    let m = put(&mut g, 0, "Spirit Mascot");
    let mine = put(&mut g, 0, "Tormod's Crypt");
    let other = put(&mut g, 0, "Tormod's Crypt");
    for p in 0..2 {
        graveyard(&mut g, p, "Grizzly Bears");
        graveyard(&mut g, p, "Grizzly Bears");
    }
    act(&mut g, Action::Activate(other, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.power(m), 2, "their graveyard doesn't count");
    act(&mut g, Action::Activate(mine, 0));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!(g.power(m), 3, "once for the batch");
}

#[test]
fn kitsunes_technique_mills_half_rounded_up_and_sneaks() {
    let mut g = game2();
    let lib = |g: &Game| g.players[1].library.len();
    if lib(&g) % 2 == 0 {
        g.add_card(1, cid("Plains"), Zone::Library);
    }
    let n = lib(&g);
    let c = hand(&mut g, 0, "Kitsune's Technique");
    cast_with(&mut g, c, first);
    assert_eq!(lib(&g), n / 2, "rounded up");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Kitsune's Technique");
    turn_of(&mut g, 5, 0);
    assert!(!can(&g, Action::CastWith(c, elf)), "no unblocked attacker");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(elf));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
    });
    let (n, lands) = (lib(&g), untapped_lands(&g, 0));
    act(&mut g, Action::CastWith(c, elf));
    settle(&mut g);
    assert_eq!(g.obj(elf).zone, Zone::Hand);
    assert_eq!(lib(&g), n / 2);
    assert_eq!(untapped_lands(&g, 0), lands - 2, "paid {{1}}{{U}}");
}

#[test]
fn weather_maker_charges_on_landfall_for_mana_or_damage() {
    let mut g = game2();
    let w = put(&mut g, 0, "Weather Maker");
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(g.obj(w).kind_counters, 1);
    assert!(!can(&g, Action::Activate(w, 0)));
    g.objects[w.0 as usize].kind_counters = 2;
    assert!(!can(&g, Action::Activate(w, 1)));
    g.manual_mana[0] = true;
    assert!(can(&g, Action::TapForMana(w, 1)), "any color");
    act(&mut g, Action::Activate(w, 0));
    while !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.obj(w).kind_counters, 0);
    let two: u32 = g.players[0].pool.len() as u32;
    assert_eq!(two, 2, "{{C}}{{C}}: {:?}", g.players[0].pool);
    let mut g = game2();
    let w = put(&mut g, 0, "Weather Maker");
    g.objects[w.0 as usize].kind_counters = 4;
    act(&mut g, Action::Activate(w, 1));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 37);
    assert_eq!(g.obj(w).kind_counters, 1);
}

#[test]
fn henchbots_hold_a_tapped_creature_until_they_leave() {
    let mut g = game2();
    let up = put(&mut g, 1, "Serra Angel");
    let down = put(&mut g, 1, "Grizzly Bears");
    g.objects[down.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Henchbots");
    cast_with(&mut g, c, |g: &Game| {
        assert!(!object_targets(g).contains(&up));
        first(g)
    });
    assert_eq!(g.obj(down).zone, Zone::Exile);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(c)]));
    assert_eq!(named(&g, 1, "Grizzly Bears").len(), 1);
}

#[test]
fn high_flying_ace_lifts_a_grounded_creature() {
    let mut g = game2();
    let a = put(&mut g, 0, "High-Flying Ace");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, |g: &Game| {
        assert_eq!(object_targets(g), vec![b], "not a flier");
        first(g)
    });
    assert!(g.keywords(b).has(Keywords::FLYING));
    advance(&mut g, |g| {
        g.step == Step::End && g.pending == Pending::Priority(0)
    });
    assert!(!can(&g, Action::Activate(a, 0)), "sorcery speed");
}

#[test]
fn punk_frogs_ward_counters_an_unpaid_spell() {
    for lands in [0, 2] {
        // Two of each basic pay for the Bolt and for ward {3}.
        let mut g = game_with(2, lands);
        let f = put(&mut g, 1, "Punk Frogs");
        if lands == 0 {
            put(&mut g, 0, "Mountain");
        }
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Object(f)]));
        assert_eq!(g.obj(f).damage, if lands == 0 { 0 } else { 3 });
    }
}

#[test]
fn rimekin_recluse_bounces_up_to_one_other() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Rimekin Recluse");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&c));
        pick(vec![Target::Object(b)])(g)
    });
    assert_eq!(g.obj(b).zone, Zone::Hand);
    let mut g = game2();
    let c = hand(&mut g, 0, "Rimekin Recluse");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "no other creature to return");
}

// ---- 4 players: the choice points at seat 2, two seats away ----

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| hand_len(g, p)).collect()
}

#[test]
fn four_players_year_of_hell_reaches_every_player() {
    let mut g = multi(4);
    let y = hand(&mut g, 0, "Year of Hell");
    let mut want = hands(&g);
    cast_with(&mut g, y, first);
    want[0] -= 1; // the Saga
    want.iter_mut().for_each(|n| *n += 1);
    assert_eq!(hands(&g), want);
    assert_eq!(life(&g), vec![38; 4]);
}

#[test]
fn four_players_quarks_bar_pings_each_opponent() {
    let mut g = multi(4);
    let l = hand(&mut g, 0, "Quark's Bar");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, mode_or_first(0));
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
}

#[test]
fn four_players_hive_mind_coprocessor_draws_when_seat_two_is_hit() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Hive Mind Coprocessor");
    let before = hands(&g);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::AttackPlayer(h, 2));
    act(&mut g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g), vec![39, 40, 36, 40]);
    assert_eq!(hands(&g), vec![before[0] + 1, before[1], before[2], before[3]]);
}

#[test]
fn four_players_massacre_girl_pings_seat_two() {
    let mut g = multi(4);
    let m = put(&mut g, 0, "Massacre Girl, Most Wanted");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let mut offered = Vec::new();
    cast_with(&mut g, bolt, |g: &Game| {
        if can(g, Action::Target(obj(mine))) {
            return Action::Target(obj(mine));
        }
        offered = g.legal_actions();
        pick(vec![Target::Player(2)])(g)
    });
    assert_eq!(offered.len(), 3, "each opponent: {offered:?}");
    assert_eq!(life(&g), vec![41, 40, 39, 40]);
    assert_eq!(g.power(m), 5, "one trigger for one opponent damaged");
}

#[test]
fn four_players_homesickness_draws_for_seat_two() {
    let mut g = multi(4);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 3, "Grizzly Bears");
    let c = hand(&mut g, 0, "Homesickness");
    let before = hands(&g);
    cast_with(&mut g, c, |g: &Game| {
        [Target::Player(2), obj(a), obj(b)]
            .into_iter()
            .map(Action::Target)
            .find(|&t| can(g, t))
            .unwrap_or_else(|| first(g))
    });
    assert_eq!(
        hands(&g),
        vec![before[0] - 1, before[1], before[2] + 2, before[3]]
    );
    assert!(g.obj(a).stun == 1 && g.obj(b).stun == 1);
}

#[test]
fn four_players_kitsunes_technique_mills_seat_two() {
    let mut g = multi(4);
    let libs = |g: &Game| -> Vec<usize> { (0..4).map(|p| g.players[p].library.len()).collect() };
    let before = libs(&g);
    let c = hand(&mut g, 0, "Kitsune's Technique");
    cast_with(&mut g, c, |g: &Game| {
        assert!(!can(g, Action::Target(Target::Player(0))), "opponents only");
        pick(vec![Target::Player(2)])(g)
    });
    assert_eq!(libs(&g), vec![before[0], before[1], before[2] / 2, before[3]]);
}

#[test]
fn four_players_emeritus_of_ideation_recalls_for_seat_two() {
    let mut g = multi(4);
    let e = hand(&mut g, 0, "Emeritus of Ideation // Ancestral Recall");
    cast_with(&mut g, e, first);
    let before = hands(&g);
    act(&mut g, Action::CastOmen(e));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(hands(&g), vec![before[0], before[1], before[2] + 3, before[3]]);
}

/// "An opponent controls": seat 2's permanent is offered and only it is affected.
#[test]
fn four_players_an_opponents_permanent_can_be_seat_twos() {
    let cards = [
        "U.S.S. Excelsior, Cutting Edge",
        "Burn, Burn, Tree and Fern",
        "Troll Negotiations",
        "Fractal Mascot",
        "Henchbots",
    ];
    for name in cards {
        let mut g = multi(4);
        let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let mascot = name == "Fractal Mascot";
        for b in &bears {
            g.objects[b.0 as usize].tapped = !mascot;
        }
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, |g: &Game| {
            if can(g, Action::Target(obj(bears[2]))) {
                assert!(!can(g, Action::Target(obj(bears[0]))), "{name}: not your own");
                Action::Target(obj(bears[2]))
            } else {
                first(g)
            }
        });
        let hit = |g: &Game, p: usize| g.obj(bears[p]).zone != Zone::Battlefield || g.obj(bears[p]).stun > 0;
        assert!(hit(&g, 2), "{name}");
        assert!(!hit(&g, 1) && !hit(&g, 3), "{name}");
    }
}

#[test]
fn four_players_kobayashi_maru_hails_seat_two_and_loses_alone() {
    let mut g = multi(4);
    put(&mut g, 0, "Kobayashi Maru Scenario");
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let target = obj(bears[2]);
    upkeep(&mut g, 5, |g: &Game| {
        if can(g, Action::Mode(0)) {
            Action::Mode(0)
        } else {
            pick(vec![target])(g)
        }
    });
    let zones: Vec<Zone> = bears.iter().map(|&b| g.obj(b).zone).collect();
    let bf = Zone::Battlefield;
    assert_eq!(zones, vec![bf, bf, Zone::Hand, bf]);
    g.start_turn(9, 0);
    let mut guard = 0;
    while !g.players[0].lost && guard < 200 {
        guard += 1;
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => mode_or_first(3)(&g),
        };
        act(&mut g, a);
    }
    assert!(g.players[0].lost, "Abandon Ship");
    assert!(!g.is_over(), "the other three play on");
}

// ---- Token sweep Y3 ----

/// Plays on, with no attacks or blocks, to seat `q`'s turn `turn`, at its first main phase. Unlike
/// `turn_of` it plays the turns in between, so "until end of turn" really ends.
fn play_to(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// The only `name` token `p` controls.
fn token_of(g: &Game, p: usize, name: &str) -> ObjId {
    let t = tokens(g, p, name);
    assert_eq!(t.len(), 1, "one {name}");
    t[0]
}

/// Its power, toughness and colours.
fn looks(g: &Game, x: ObjId) -> (i32, i32, [bool; 5]) {
    (g.power(x), g.toughness(x), g.colors_of(x))
}

/// The tapped New Planet of player 0.
fn new_planet(g: &Game) -> ObjId {
    let p = token_of(g, 0, "New Planet");
    assert!(g.obj(p).tapped && g.types_of(p).land && g.has_subtype(p, "Planet"));
    p
}

#[test]
fn artificial_anomaly_four_players_drains_each_opponent() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Artificial Anomaly");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![42, 38, 38, 38]);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    new_planet(&g);
}

#[test]
fn saurian_explorer_finds_a_planet_and_grows_for_the_turn() {
    let mut g = game2();
    let c = put(&mut g, 0, "Saurian Explorer");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    new_planet(&g);
    assert_eq!((g.power(c), g.toughness(c)), (6, 5), "landfall for the token");
    play_to(&mut g, 4, 1);
    assert_eq!((g.power(c), g.toughness(c)), (4, 3));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(!can(&g, Action::Activate(c, 0)), "as a sorcery");
}

#[test]
fn hexhaven_battalion_makes_cadets_and_a_jace_or_landcycles() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Hexhaven Battalion");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Cadet");
    assert_eq!(t.len(), 3);
    assert_eq!(looks(&g, t[0]), (2, 2, [false; 5]));
    let j = token_of(&g, 0, "Jace");
    assert_eq!(g.obj(j).loyalty, 2);
    let mut g = game2();
    let c = hand(&mut g, 0, "Hexhaven Battalion");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert!(g.players[0].hand.iter().any(|&x| g.def_of(x).name == "Plains"));
}

#[test]
fn bestial_incursion_makes_a_beast_twice() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Bestial Incursion");
    cast_with(&mut g, c, first);
    let b = token_of(&g, 0, "Beast");
    assert_eq!(looks(&g, b), (4, 4, [false, false, false, false, true]));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    act(&mut g, Action::CastFlashback(c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Beast").len(), 2);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn lake_town_lookout_recruits_as_it_dies() {
    for (card, soldiers) in [("Llanowar Elves", 1), ("Island", 0)] {
        let mut g = game2();
        let c = put(&mut g, 0, "Lake-town Lookout");
        let x = hand(&mut g, 0, card);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let h = hand_len(&g, 0);
        cast_with(&mut g, bolt, |g| {
            for a in [Action::Target(Target::Object(c)), Action::Pick(x)] {
                if can(g, a) {
                    return a;
                }
            }
            first(g)
        });
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), h - 1, "the Bolt; drew one, discarded one");
        let t = tokens(&g, 0, "Human Soldier");
        assert_eq!(t.len(), soldiers);
        if let Some(&t) = t.first() {
            assert_eq!(looks(&g, t), (1, 1, [true, false, false, false, false]));
        }
    }
}

#[test]
fn michelangelo_adds_one_more_counter_to_your_creatures() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Michelangelo, Weirdness to 11");
    cast_with(&mut g, c, first);
    let use_mutagen = |g: &mut Game, x: ObjId| {
        let m = tokens(g, 0, "Mutagen")[0];
        act(g, Action::Activate(m, 0));
        run(g, pick(vec![Target::Object(x)]));
        g.obj(x).counters
    };
    let b = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(use_mutagen(&mut g, b), 2);
    assert!(tokens(&g, 0, "Mutagen").is_empty());
    let c = hand(&mut g, 0, "Ray Fillet, Man Ray");
    cast_with(&mut g, c, first);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(use_mutagen(&mut g, theirs), 1, "not yours");
}

#[test]
fn ray_fillet_trades_any_of_your_counters_for_cards() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Ray Fillet, Man Ray");
    cast_with(&mut g, r, first);
    assert!(g.keywords(r).has(Keywords::FLYING));
    token_of(&g, 0, "Mutagen");
    let [a, b, plain] = [0; 3].map(|_| put(&mut g, 0, "Grizzly Bears"));
    let theirs = put(&mut g, 1, "Grizzly Bears");
    for x in [a, b, theirs] {
        g.objects[x.0 as usize].counters = 1;
    }
    for x in [r, plain, theirs] {
        assert!(!can(&g, Action::ActivateWith(r, 0, x)));
    }
    assert!(can(&g, Action::ActivateWith(r, 0, a)));
    let h = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(r, 0, b));
    settle(&mut g);
    assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 0));
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn mouser_attack_makes_a_robot_or_pumps() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Mouser Attack!");
    cast_mode(&mut g, c, 0, first);
    let r = token_of(&g, 0, "Robot");
    assert_eq!(looks(&g, r), (1, 1, [false; 5]));
    assert!(g.types_of(r).artifact);
    assert_eq!(g.power(b), 2);
    let c = hand(&mut g, 0, "Mouser Attack!");
    cast_mode(&mut g, c, 1, pick(vec![Target::Object(b)]));
    assert_eq!(tokens(&g, 0, "Robot").len(), 1);
    assert_eq!((g.power(b), g.toughness(b)), (5, 2));
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE));
    play_to(&mut g, 4, 1);
    assert_eq!(g.power(b), 2);
    assert!(!g.keywords(b).has(Keywords::FIRST_STRIKE));
}

#[test]
fn zoo_escapees_leave_a_mutagen_however_they_go() {
    for with in ["Murder", "Unsummon"] {
        let mut g = game2();
        let c = put(&mut g, 0, "Zoo Escapees");
        assert!(tokens(&g, 0, "Mutagen").is_empty());
        let s = hand(&mut g, 0, with);
        cast_with(&mut g, s, pick(vec![Target::Object(c)]));
        assert_ne!(g.obj(c).zone, Zone::Battlefield);
        token_of(&g, 0, "Mutagen");
    }
}

// ---- Token lane T4 ----

/// Seat `by` (whose main phase it is) plays Bojuka Bog, exiling seat `whose`'s graveyard at once.
fn bog(g: &mut Game, by: usize, whose: usize) {
    let b = hand(g, by, "Bojuka Bog");
    act(g, Action::PlayLand(b));
    run(g, pick(vec![Target::Player(whose)]));
    assert!(g.players[whose].graveyard.is_empty());
}

#[test]
fn sela_exiles_and_makes_tapped_romulans() {
    // Your own card leaves your graveyard; an opponent's doesn't; and the target is optional.
    for (whose, made) in [(Some(0), 1), (Some(1), 0), (None, 0)] {
        let mut g = game2();
        let c = put(&mut g, 0, "Sela, Tal Shiar Paradox");
        let cards = [
            graveyard(&mut g, 0, "Grizzly Bears"),
            graveyard(&mut g, 1, "Murder"),
        ];
        attack_with(&mut g, &[c], |g| match whose {
            Some(p) if can(g, Action::Target(Target::Object(cards[p]))) => {
                Action::Target(Target::Object(cards[p]))
            }
            _ => no_or_first(g),
        });
        for p in 0..2 {
            let gone = whose == Some(p);
            assert_eq!(
                g.obj(cards[p]).zone,
                if gone { Zone::Exile } else { Zone::Graveyard }
            );
        }
        let t = tokens(&g, 0, "Romulan");
        assert_eq!(t.len(), made);
        for x in t {
            assert_eq!(looks(&g, x), (2, 2, [false, false, true, false, false]));
            assert!(g.obj(x).tapped);
        }
    }
    // Cards leaving together make one.
    let mut g = game2();
    put(&mut g, 0, "Sela, Tal Shiar Paradox");
    for _ in 0..3 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    bog(&mut g, 0, 0);
    assert!(g.obj(token_of(&g, 0, "Romulan")).tapped);
}

#[test]
fn cleveland_booker_makes_worms_and_pumps() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cleveland Booker, Empath");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    let w = token_of(&g, 0, "Worm");
    assert_eq!(looks(&g, w), (2, 2, [false, false, false, true, true]));
    assert!(g.def_of(w).cant_block);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    for (x, power) in [(c, 4), (w, 4), (theirs, 2)] {
        assert_eq!((g.power(x), g.toughness(x)), (power, 2));
    }
    play_to(&mut g, 4, 1);
    assert_eq!((g.power(c), g.power(w)), (2, 2));
    let l = hand(&mut g, 1, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Worm").len(), 1);
}
