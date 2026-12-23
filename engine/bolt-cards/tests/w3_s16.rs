//! Cards push 3, Standard lane S16. Scripts in src/scripts/w3_s16.rs. Helpers copied from tests/w2_l8.rs.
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

#[test]
fn every_lane_w3_s16_card_is_supported() {
    // Parked, one line per card:
    // Spider-Mobile: [needs:count] the source gets +1/+1 until end of turn for each Spider you control
    // Spider-Man, Web-Slinger: [needs:cost] web-slinging — an alternative cost that also returns a tapped creature you control to hand
    // Risky Research: [needs:choice] needs surveil order choice
    // Mob Lookout: [needs:other] a target creature you control connives — only the source connives, or a target by a count
    // The Dominion Bracelet: [needs:other][needs:cost] control target opponent during their next turn, for {X} less by the equipped creature's power
    // Xu-Ifit, Osteoharmonist: [needs:other] reanimate as a Skeleton in addition to its other types with no abilities
    // Warmaker Gunship: [needs:count] damage to a target equal to the number of artifacts you control
    // Infinite Guideline Station: [needs:token=2/2 colorless Robot artifact creature][needs:count] for each multicolored permanent you control
    // Secluded Starforge: [needs:token=2/2 colorless Robot artifact creature][needs:cost] tap X untapped artifacts you control
    // Pulsar Squadron Ace: [needs:branch] a counter if no card was taken, with the rest on the bottom at random — LookRest::GraveyardElseCounter only bins the rest
    // Wedgelight Rammer: [needs:token=2/2 colorless Robot artifact creature] the token
    // Monoist Circuit-Feeder: [needs:count] target gets +X/+0 and another -0/-X, X the number of artifacts you control
    // Cut Propulsion: [needs:other][needs:branch] a creature deals damage equal to its power to itself, twice that with flying
    // Tapestry Warden: [needs:other] creatures with toughness greater than power assign combat damage, and station, by toughness
    // Station Monitor: [needs:token=1/1 colorless Drone artifact creature, flying, "This token can block only creatures with flying."] the token
    // Brightspear Zealot: [needs:other] a static condition — as long as you've cast two or more spells this turn
    // Divert Disaster: [needs:branch] a Lander for you if they pay the {2}
    // Nanoform Sentinel: [needs:other] a becomes-tapped trigger that triggers only once each turn
    // Depressurize: [needs:branch] destroy it if its power is 0 or less, after the -3/-0
    // Swarm Culler: [needs:choice] may sacrifice another creature or artifact — MaySacrificeArtifactOrCreature offers the source too
    // Slagdrill Scrapper: [needs:cost] sacrifice another artifact or land
    // Emet-Selch, Unsundered // Hades, Sorcerer of Eld: [needs:other][needs:zone-cast] if there are fourteen or more cards in your graveyard; the back plays cards from it and exiles what would go there
    // The Lunar Whale: [needs:zone-cast] play the top card of your library as long as the source attacked this turn
    // Kain, Traitorous Dragoon: [needs:other] the damaged player gains control of the source, then draw, tapped Treasures and life loss by the damage if they do
    // Summon: Titan: [needs:count] another target creature gets +X/+X, X the number of lands you control
    // Kuja, Genome Sorcerer // Trance Kuja, Fate Defied: [needs:other] damage dealt by Wizards you control is doubled
    // Deadly Embrace: [needs:count] draw a card for each creature that died this turn
    // Swallowed by Leviathan: [needs:choice] needs surveil order choice
    // Ragnarok, Divine Deliverance: [needs:choice] it only enters by melding Vanille, Cheerful l'Cie, which is parked
    // Clash of the Eikons: [needs:counters] put a lore counter on, or remove one from, a target Saga
    // Vanille, Cheerful l'Cie: [needs:choice] a mandatory return from the graveyard — ReturnPickFromGraveyardToHand lets the player decline
    // Rydia, Summoner of Mist: [needs:counters] return a target Saga card with a finality counter
    // Relentless X-ATM092: [needs:counters] return the source from the graveyard tapped with a finality counter
    // Retrieve the Esper: [needs:token=3/3 blue Robot Warrior artifact creature][needs:branch] counters on the token if cast from a graveyard
    // Town Greeter: [needs:choice][needs:branch] take a land card from among the milled cards, 2 life if it's a Town
    // The Last Ride: [needs:count] -X/-X where X is your life total
    // Bulwark Ox: [needs:other] an attacks-while-saddled trigger
    // Quag Feast: [needs:branch] mill two, then destroy if mana value is at most the number of cards in your graveyard
    // District Mascot: [needs:other] an attacks-while-saddled trigger
    // Fearless Swashbuckler: [needs:other] an "if a Pirate and a Vehicle attacked this combat" condition
    // Marketback Walker: [needs:count] draw a card for each +1/+1 counter the source had
    // Endrider Spikespitter: [needs:keyword-trigger] start your engines and max speed
    // Fang-Druid Summoner: [needs:other] search library and/or graveyard for a creature card with no abilities
    // Boom Scholar: [needs:cost] exhaust abilities of other permanents you control cost {2} less
    // Gastal Thrillseeker: [needs:keyword-trigger] start your engines and max speed
    // Swiftwing Assailant: [needs:keyword-trigger] start your engines and max speed
    // Chitin Gravestalker: [needs:cost] {1} less for each artifact and/or creature card in your graveyard
    // Avishkar Raceway: [needs:keyword-trigger] start your engines and max speed
    // Dropkick Bomber: [needs:other] grant "When this creature deals combat damage, sacrifice it" until end of turn
    // Halana and Alena, Partners: [needs:count] X +1/+1 counters on a target, X the source's power
    // Surrak, the Hunt Caller: [needs:other] an "if creatures you control have total power 8 or greater" condition
    // Devout Decree: [needs:other] a two-color target filter — black or red
    // Gate Colossus: [needs:other] a trigger from the graveyard on a Gate entering that puts this card on top of the library
    // Ghitu Lavarunner: [needs:other] a static condition — two or more instant and/or sorcery cards in your graveyard
    for name in bolt_cards::scripts::W3_S16_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| hand_len(g, p)).collect()
}

fn stats(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn attached_to(g: &Game, x: ObjId) -> Option<ObjId> {
    g.obj(x).attached_to.map(|a| a.0)
}

fn untap(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].tapped = false;
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// The first of `want` that is legal now, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn targeting(x: ObjId) -> impl FnMut(&Game) -> Action {
    pick(vec![obj(x)])
}

fn to_attacks(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(0)) {
        guard += 1;
        assert!(guard < 300, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// On to seat 0's attack, declared with `who`; the triggers stay unresolved.
fn attack(g: &mut Game, who: &[ObjId]) {
    to_attacks(g);
    for &w in who {
        act(g, Action::Attack(w));
    }
    act(g, Action::FinishAttacks);
}

/// Plays on through the end of the turn (cleanup included) to seat `q`'s next first main phase.
fn next_main(g: &mut Game, q: usize) {
    let now = g.turn;
    advance(g, |g| {
        g.turn > now && g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
    });
}

fn at_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::BeginCombat && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
}

fn play_land(g: &mut Game, name: &str) -> ObjId {
    let l = hand(g, 0, name);
    g.players[0].lands_played = 0;
    act(g, Action::PlayLand(l));
    settle(g);
    l
}

/// Casts a new `name` from hand onto the battlefield, answering with `f`.
fn enter(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    assert_eq!(zone(g, c), Zone::Battlefield, "{name}");
    c
}

/// Stations `s` by tapping each of `crew` in turn.
fn station_with(g: &mut Game, s: ObjId, crew: &[ObjId]) {
    for &c in crew {
        act(g, Action::ActivateWith(s, 0, c));
        assert!(g.obj(c).tapped);
        settle(g);
    }
}

fn activate(g: &mut Game, x: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(x, n));
    run(g, f);
}

/// The first legal way to activate ability `n` of `x`.
fn way(g: &Game, x: ObjId, n: usize) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(y, m) | Action::ActivateWith(y, m, _) if y == x && m == n))
}

fn cycles(name: &str) {
    let mut g = game2();
    let c = hand(&mut g, 0, name);
    let before = hand_len(&g, 0);
    let n = (0..4)
        .find(|&n| can(&g, Action::Activate(c, n)))
        .expect("cycling");
    activate(&mut g, c, n, first);
    assert_eq!(zone(&g, c), Zone::Graveyard, "{name}");
    assert_eq!(hand_len(&g, 0), before, "{name}: discarded one, drew one");
}

/// Nobody to crew it, then a big enough creature does.
fn crews(name: &str, power: u8) {
    let mut g = game2();
    let v = put(&mut g, 0, name);
    let n = g.def_of(v).activated.iter().position(|a| a.crew > 0).unwrap();
    assert_eq!(g.def_of(v).activated[n].crew, power, "{name}");
    assert_eq!(way(&g, v, n), None, "{name}: nobody to crew it");
    assert!(!g.types_of(v).creature);
    let big = put(&mut g, 0, "Colossal Dreadmaw");
    let a = way(&g, v, n).expect("the Dreadmaw can crew it");
    act(&mut g, a);
    settle(&mut g);
    assert!(g.obj(big).tapped && g.types_of(v).creature, "{name}");
}

// ---- spm ----

#[test]
fn shriek_discards_to_stop_a_blocker_only_if_you_discard() {
    for discards in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Shriek, Treblemaker");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let card = hand(&mut g, 0, "Grizzly Bears");
        g.start_turn(5, 0);
        let mut asked = false;
        let mut guard = 0;
        while g.step != Step::Main1 || !g.items.is_empty() || g.pending != Pending::Priority(0) {
            guard += 1;
            assert!(guard < 200);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::ChooseTarget(_) => Action::Target(obj(theirs)),
                _ if can(&g, Action::Discard(card)) => {
                    asked = true;
                    assert!(can(&g, Action::No), "may");
                    if discards {
                        Action::Discard(card)
                    } else {
                        Action::No
                    }
                }
                _ => first(&g),
            };
            act(&mut g, a);
        }
        assert!(asked);
        assert_eq!(zone(&g, card) == Zone::Graveyard, discards);
        assert_eq!(g.keywords(theirs).has(Keywords::CANT_BLOCK), discards);
    }
}

#[test]
fn four_players_shriek_pings_the_dead_creatures_controller() {
    let mut g = multi(4);
    put(&mut g, 0, "Shriek, Treblemaker");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    for victim in [theirs, mine] {
        let m = hand(&mut g, 0, "Murder");
        cast_with(&mut g, m, targeting(victim));
        assert_eq!(zone(&g, victim), Zone::Graveyard);
        assert_eq!(
            life(&g),
            vec![40, 40, 39, 40],
            "only that player, and not for your own"
        );
    }
}

#[test]
fn mysterios_phantasm_mills_you_as_it_attacks() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mysterio's Phantasm");
    assert!(g.keywords(m).has(Keywords::FLYING) && g.keywords(m).has(Keywords::VIGILANCE));
    to_attacks(&mut g);
    let (mine, theirs) = (g.players[0].library.len(), g.players[1].library.len());
    attack(&mut g, &[m]);
    settle(&mut g);
    assert_eq!(g.players[0].library.len(), mine - 1);
    assert_eq!(g.players[1].library.len(), theirs);
    assert_eq!(g.players[0].graveyard.len(), 1);
}

#[test]
fn masked_meower_needs_a_card_to_discard() {
    let mut g = game2();
    let m = put(&mut g, 0, "Masked Meower");
    for c in std::mem::take(&mut g.players[0].hand) {
        g.objects[c.0 as usize].zone = Zone::Library;
        g.players[0].library.push(c);
    }
    assert_eq!(way(&g, m, 0), None, "no card to discard");
    let c = hand(&mut g, 0, "Grizzly Bears");
    let a = way(&g, m, 0).expect("with a card");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(zone(&g, m), Zone::Graveyard);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), 1, "drew one");
}

#[test]
fn kapow_grows_then_fights() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Kapow!");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![mine], "a creature you control");
    act(&mut g, Action::Target(obj(mine)));
    assert_eq!(
        object_targets(&g),
        vec![theirs],
        "a creature an opponent controls"
    );
    act(&mut g, Action::Target(obj(theirs)));
    settle(&mut g);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(zone(&g, mine), Zone::Battlefield, "3/3 with the counter first");
    assert_eq!(stats(&g, mine), (3, 3));
    assert_eq!(g.obj(mine).damage, 2);
}

#[test]
fn passenger_ferry_pays_to_make_another_attacker_unblockable() {
    crews("Passenger Ferry", 2);
    for pays in [true, false] {
        let mut g = game2();
        let f = put(&mut g, 0, "Passenger Ferry");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let home = put(&mut g, 0, "Elvish Visionary");
        let crew = put(&mut g, 0, "Seven Dwarves");
        act(&mut g, Action::ActivateWith(f, 0, crew));
        settle(&mut g);
        attack(&mut g, &[f, bear]);
        let mut offered = None;
        run(&mut g, |g: &Game| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                offered = Some(object_targets(g));
            }
            if pays {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(offered, pays.then(|| vec![bear]), "another attacking creature");
        assert_eq!(g.keywords(bear).has(Keywords::UNBLOCKABLE), pays);
        assert!(!g.keywords(home).has(Keywords::UNBLOCKABLE));
    }
}

#[test]
fn university_campus_enters_tapped_and_surveils() {
    for bins in [true, false] {
        let mut g = game_with(2, 1);
        let l = play_land(&mut g, "University Campus");
        assert!(g.obj(l).tapped);
        assert_eq!(
            g.def_of(l).mana.unwrap().colors,
            [true, true, false, false, false]
        );
        untap(&mut g, l);
        let top = *g.players[0].library.last().unwrap();
        act(&mut g, Action::Activate(l, 0));
        assert_eq!(untapped_lands(&g, 0), 1, "{{4}} from the other five");
        let mut asked = false;
        run(&mut g, |g: &Game| {
            asked = true;
            if bins {
                prefer(vec![Action::Yes, Action::Pick(top)])(g)
            } else {
                no_or_first(g)
            }
        });
        assert!(asked, "the top card is a choice");
        assert_eq!(zone(&g, top) == Zone::Graveyard, bins);
    }
}

// ---- eoe ----

#[test]
fn lumen_class_frigate_pumps_at_two_and_is_a_creature_at_twelve() {
    let mut g = game2();
    let s = put(&mut g, 0, "Lumen-Class Frigate");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let big = put(&mut g, 0, "Colossal Dreadmaw");
    let big2 = put(&mut g, 0, "Colossal Dreadmaw");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    station_with(&mut g, s, &[elf]);
    assert_eq!(g.obj(s).kind_counters, 1);
    assert_eq!(stats(&g, big), (6, 6), "one counter isn't enough");
    station_with(&mut g, s, &[big]);
    assert_eq!(stats(&g, big2), (7, 7));
    assert_eq!(stats(&g, theirs), (2, 2));
    assert!(!g.types_of(s).creature);
    station_with(&mut g, s, &[big2]);
    assert_eq!(g.obj(s).kind_counters, 14);
    assert!(g.types_of(s).creature && g.types_of(s).artifact);
    assert_eq!(stats(&g, s), (3, 5), "others only");
    assert!(g.keywords(s).has(Keywords::FLYING) && g.keywords(s).has(Keywords::LIFELINK));
}

#[test]
fn starfield_vocalist_doubles_enter_triggers_and_warps() {
    let mut g = game2();
    let before = hand_len(&g, 0);
    enter(&mut g, "Elvish Visionary", first);
    assert_eq!(hand_len(&g, 0), before + 1);
    let v = hand(&mut g, 0, "Starfield Vocalist");
    act(&mut g, Action::CastAlternative(v));
    settle(&mut g);
    assert_eq!(zone(&g, v), Zone::Battlefield);
    enter(&mut g, "Elvish Visionary", first);
    assert_eq!(hand_len(&g, 0), before + 3, "drew twice");
    // An attack trigger isn't doubled.
    let m = put(&mut g, 0, "Mysterio's Phantasm");
    let milled = g.players[0].graveyard.len();
    attack(&mut g, &[m]);
    settle(&mut g);
    assert_eq!(g.players[0].graveyard.len(), milled + 1);
    advance(&mut g, |g| g.turn > 3);
    assert_eq!(zone(&g, v), Zone::Exile, "warp exiles it at the end step");
    turn_of(&mut g, 5, 0);
    assert!(can(&g, Action::Cast(v)), "castable from exile");
}

#[test]
fn mechan_navigator_loots_when_it_taps() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mechan Navigator");
    let s = put(&mut g, 0, "Lumen-Class Frigate");
    let c = hand(&mut g, 0, "Grizzly Bears");
    let before = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(s, 0, m));
    run(&mut g, prefer(vec![Action::Discard(c)]));
    assert_eq!(hand_len(&g, 0), before);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(g.players[0].graveyard.len(), 1);
}

#[test]
fn uthros_scanship_loots_and_flies_at_eight() {
    let mut g = game2();
    let before = hand_len(&g, 0);
    let s = enter(&mut g, "Uthros Scanship", first);
    assert_eq!(hand_len(&g, 0), before + 1);
    assert_eq!(g.players[0].graveyard.len(), 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let big = put(&mut g, 0, "Colossal Dreadmaw");
    station_with(&mut g, s, &[big]);
    assert!(!g.types_of(s).creature, "six counters");
    station_with(&mut g, s, &[bear]);
    assert!(g.types_of(s).creature && g.keywords(s).has(Keywords::FLYING));
    assert_eq!(stats(&g, s), (4, 4));
}

#[test]
fn molecular_modifier_pumps_your_creature_at_combat() {
    let mut g = game2();
    put(&mut g, 0, "Molecular Modifier");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let mut guard = 0;
    while g.step != Step::BeginCombat
        || !g.items.is_empty()
        || !g.triggered.is_empty()
        || !matches!(g.pending, Pending::Priority(_))
    {
        guard += 1;
        assert!(guard < 100);
        let a = match g.pending {
            Pending::ChooseTarget(_) => {
                assert!(!object_targets(&g).contains(&theirs));
                Action::Target(obj(bear))
            }
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(stats(&g, bear), (3, 2));
    assert!(g.keywords(bear).has(Keywords::FIRST_STRIKE));
    next_main(&mut g, 1);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(stats(&g, bear), (2, 2), "your turn only, until end of turn");
}

#[test]
fn atmospheric_greenhouse_grows_your_team() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Colossal Dreadmaw");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let s = enter(&mut g, "Atmospheric Greenhouse", first);
    assert_eq!(
        (stats(&g, a), stats(&g, b), stats(&g, theirs)),
        ((3, 3), (7, 7), (2, 2))
    );
    assert_eq!(g.obj(s).counters, 0, "not a creature");
    station_with(&mut g, s, &[b]);
    assert!(!g.types_of(s).creature, "seven counters");
    station_with(&mut g, s, &[a]);
    assert!(g.types_of(s).creature);
    assert!(g.keywords(s).has(Keywords::FLYING) && g.keywords(s).has(Keywords::TRAMPLE));
}

#[test]
fn hemosymbic_mite_shares_its_power_when_tapped() {
    let mut g = game2();
    let m = put(&mut g, 0, "Hemosymbic Mite");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let s = put(&mut g, 0, "Lumen-Class Frigate");
    let growth = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, growth, targeting(m));
    act(&mut g, Action::ActivateWith(s, 0, m));
    // Its power is 4; stop before the station ability gives the Frigate counters for +1/+1.
    let mut guard = 0;
    while g.power(bear) == 2 {
        guard += 1;
        assert!(guard < 50);
        let a = match g.pending {
            Pending::ChooseTarget(_) => {
                assert_eq!(object_targets(&g), vec![bear], "another creature you control");
                Action::Target(obj(bear))
            }
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(g.obj(s).kind_counters, 0);
    assert_eq!(stats(&g, bear), (6, 6));
    assert_eq!(stats(&g, theirs), (2, 2));
}

#[test]
fn squires_lightblade_enters_attached_with_first_strike() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let blade = enter(&mut g, "Squire's Lightblade", targeting(bear));
    assert!(g.keywords(blade).has(Keywords::FLASH));
    assert_eq!(stats(&g, bear), (3, 2));
    assert!(g.keywords(bear).has(Keywords::FIRST_STRIKE));
    activate(&mut g, blade, 0, targeting(elf));
    assert_eq!((stats(&g, bear), stats(&g, elf)), ((2, 2), (2, 1)));
    assert!(!g.keywords(elf).has(Keywords::FIRST_STRIKE), "only as it entered");
}

#[test]
fn kavaron_turbodrone_pumps_and_hastes_at_sorcery_speed() {
    let mut g = game2();
    let d = put(&mut g, 0, "Kavaron Turbodrone");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(d, 0));
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, targeting(bear));
    assert_eq!(stats(&g, bear), (3, 3));
    assert!(g.keywords(bear).has(Keywords::HASTE) && g.obj(d).tapped);
    untap(&mut g, d);
    assert!(can(&g, Action::Activate(d, 0)));
    at_combat(&mut g);
    assert!(!can(&g, Action::Activate(d, 0)), "sorcery speed");
}

#[test]
fn icecave_crasher_grows_on_your_landfall() {
    let mut g = game2();
    let c = put(&mut g, 0, "Icecave Crasher");
    assert!(g.keywords(c).has(Keywords::TRAMPLE));
    play_land(&mut g, "Plains");
    play_land(&mut g, "Plains");
    assert_eq!(stats(&g, c), (6, 4));
    next_main(&mut g, 1);
    let l = hand(&mut g, 1, "Plains");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(stats(&g, c), (4, 4), "not an opponent's land");
}

#[test]
fn nutrient_block_is_indestructible_and_draws() {
    let mut g = game2();
    let n = put(&mut g, 0, "Nutrient Block");
    let c = hand(&mut g, 0, "Naturalize");
    cast_with(&mut g, c, targeting(n));
    assert_eq!(zone(&g, n), Zone::Battlefield, "indestructible");
    let before = hand_len(&g, 0);
    activate(&mut g, n, 0, first);
    assert_eq!(zone(&g, n), Zone::Graveyard);
    assert_eq!(life(&g), vec![43, 40]);
    assert_eq!(hand_len(&g, 0), before + 1);
}

// ---- fin ----

/// The Hero a job select Equipment made, with the Equipment attached.
fn hero_with(g: &mut Game, name: &str) -> (ObjId, ObjId) {
    let e = enter(g, name, first);
    let heroes = tokens(g, 0, "Hero");
    assert_eq!(heroes.len(), 1, "{name}");
    assert_eq!(attached_to(g, e), Some(heroes[0]), "{name}");
    assert!(g.has_subtype(heroes[0], "Hero"));
    (e, heroes[0])
}

#[test]
fn machinists_arsenal_counts_artifacts() {
    let mut g = game2();
    let (e, hero) = hero_with(&mut g, "Machinist's Arsenal");
    assert!(g.has_subtype(hero, "Artificer"));
    assert_eq!(stats(&g, hero), (3, 3));
    put(&mut g, 0, "Mind Stone");
    put(&mut g, 1, "Mind Stone");
    assert_eq!(stats(&g, hero), (5, 5), "yours only");
    let bear = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, e, 0, targeting(bear));
    assert_eq!((stats(&g, bear), stats(&g, hero)), ((6, 6), (1, 1)));
    assert!(g.has_subtype(bear, "Bear") && g.has_subtype(bear, "Artificer"));
    assert!(!g.has_subtype(hero, "Artificer"));
}

#[test]
fn summon_cerberus_surveils_then_copies_once_and_twice() {
    let mut g = game2();
    let top = *g.players[0].library.last().unwrap();
    let c = enter(
        &mut g,
        "Summon: G.F. Cerberus",
        prefer(vec![Action::Yes, Action::Pick(top)]),
    );
    assert!(g.types_of(c).creature);
    assert_eq!(zone(&g, top), Zone::Graveyard, "I: surveil 1");
    for (turn, copies) in [(5, 1), (7, 2)] {
        turn_of(&mut g, turn, 0);
        let before = life(&g);
        // The spell at seat 1, then each copy at seat 0: the copies choose new targets.
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(1)));
        run(
            &mut g,
            prefer(vec![Action::Yes, Action::Target(Target::Player(0))]),
        );
        assert_eq!(
            life(&g),
            vec![before[0] - 3 * copies, before[1] - 3],
            "turn {turn}"
        );
        let shock = hand(&mut g, 0, "Shock");
        cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
        assert_eq!(life(&g)[1], before[1] - 5, "only the next spell");
    }
    assert_eq!(zone(&g, c), Zone::Graveyard, "sacrificed after III");
}

const BALAMB: &str = "Balamb Garden, SeeD Academy // Balamb Garden, Airborne";

#[test]
fn balamb_garden_transforms_for_less_with_other_towns() {
    let mut g = game_with(2, 1);
    let l = play_land(&mut g, BALAMB);
    assert!(g.obj(l).tapped);
    assert_eq!(
        g.def_of(l).mana.unwrap().colors,
        [false, true, false, false, true]
    );
    untap(&mut g, l);
    assert!(!can(&g, Action::Activate(l, 0)), "seven mana from five lands");
    let tapped_town = |g: &mut Game, p: usize| {
        let r = put(g, p, "Rabanastre, Royal City");
        g.objects[r.0 as usize].tapped = true;
    };
    tapped_town(&mut g, 0);
    assert!(!can(&g, Action::Activate(l, 0)), "six from five");
    tapped_town(&mut g, 1);
    assert!(!can(&g, Action::Activate(l, 0)), "your Towns only");
    tapped_town(&mut g, 0);
    activate(&mut g, l, 0, first);
    assert_eq!(untapped_lands(&g, 0), 0, "it cost all five");
    let t = g.types_of(l);
    assert!(t.artifact && !t.land && !t.creature, "a Vehicle now");
    assert!(g.keywords(l).has(Keywords::FLYING));
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(l, 0, bear));
    settle(&mut g);
    assert_eq!(stats(&g, l), (5, 4));
    untap(&mut g, l);
    g.objects[l.0 as usize].since_turn = 0;
    to_attacks(&mut g);
    let before = hand_len(&g, 0);
    attack(&mut g, &[l]);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn balamb_garden_costs_seven_with_no_other_town() {
    let mut g = game_with(2, 1);
    let l = put(&mut g, 0, BALAMB);
    put(&mut g, 0, "Plains");
    assert!(!can(&g, Action::Activate(l, 0)), "six lands");
    put(&mut g, 0, "Plains");
    assert!(can(&g, Action::Activate(l, 0)), "seven");
}

#[test]
fn ashe_digs_for_an_artifact() {
    let mut g = game2();
    let a = put(&mut g, 0, "Ashe, Princess of Dalmasca");
    to_attacks(&mut g);
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let size = g.players[0].library.len();
    assert_eq!(g.players[0].library[size - 1], bear, "added on top");
    attack(&mut g, &[a]);
    run(&mut g, |g: &Game| {
        assert!(can(g, Action::Pick(ring)) && can(g, Action::No));
        assert!(!can(g, Action::Pick(bear)), "artifacts only");
        Action::Pick(ring)
    });
    assert_eq!(zone(&g, ring), Zone::Hand);
    let library = &g.players[0].library;
    assert_eq!(library.len(), size - 1);
    assert!(
        library.iter().position(|&x| x == bear).unwrap() < 4,
        "on the bottom"
    );
}

#[test]
fn magitek_armor_brings_a_hero_that_crews_it() {
    crews("Magitek Armor", 1);
    let mut g = game2();
    let m = enter(&mut g, "Magitek Armor", first);
    let heroes = tokens(&g, 0, "Hero");
    assert_eq!(heroes.len(), 1);
    assert_eq!(stats(&g, heroes[0]), (1, 1));
    assert_eq!(g.colors_of(heroes[0]), [false; 5]);
    act(&mut g, Action::ActivateWith(m, 0, heroes[0]));
    settle(&mut g);
    assert!(g.types_of(m).creature);
}

#[test]
fn il_mheg_pixie_surveils_as_it_attacks() {
    for bins in [true, false] {
        let mut g = game2();
        let p = put(&mut g, 0, "Il Mheg Pixie");
        assert!(g.keywords(p).has(Keywords::FLYING));
        to_attacks(&mut g);
        let top = *g.players[0].library.last().unwrap();
        attack(&mut g, &[p]);
        run(&mut g, |g: &Game| {
            if bins {
                prefer(vec![Action::Yes, Action::Pick(top)])(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(zone(&g, top) == Zone::Graveyard, bins);
    }
}

#[test]
fn four_players_summon_anima_hurts_each_opponent() {
    let mut g = multi(4);
    let a = enter(&mut g, "Summon: Anima", first);
    assert!(g.keywords(a).has(Keywords::MENACE));
    assert_eq!(life(&g), vec![39, 40, 40, 40], "I");
    let mine = put(&mut g, 0, "Grizzly Bears");
    // Seats 1 and 2 have two creatures and choose; seat 3 has none.
    let mut kept = Vec::new();
    let mut lost = Vec::new();
    for p in [1, 2] {
        kept.push(put(&mut g, p, "Colossal Dreadmaw"));
        lost.push(put(&mut g, p, "Grizzly Bears"));
    }
    turn_of(&mut g, 7, 0);
    turn_of(&mut g, 11, 0);
    assert_eq!(life(&g), vec![37, 40, 40, 40], "II and III");
    g.start_turn(15, 0);
    let mut choices = 0;
    let mut guard = 0;
    while g.step != Step::Main1 || !g.items.is_empty() || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 300);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => {
                choices += 1;
                let a = lost.iter().map(|&x| Action::Pick(x)).find(|&a| can(&g, a));
                a.unwrap_or_else(|| panic!("{:?}", g.legal_actions()))
            }
        };
        act(&mut g, a);
    }
    assert_eq!(choices, 2, "seats 1 and 2 each chose");
    assert_eq!(life(&g), vec![37, 37, 37, 37]);
    assert!(lost.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
    assert!(kept.iter().all(|&x| zone(&g, x) == Zone::Battlefield), "one each");
    assert_eq!(zone(&g, mine), Zone::Battlefield);
    assert_eq!(zone(&g, a), Zone::Graveyard, "sacrificed after IV");
}

#[test]
fn four_players_queen_brahnes_wizard_pings_each_opponent() {
    let mut g = multi(4);
    let q = put(&mut g, 0, "Queen Brahne");
    to_attacks(&mut g);
    act(&mut g, Action::AttackPlayer(q, 2));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    let wizard: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(wizard.len(), 1);
    assert!(g.has_subtype(wizard[0], "Wizard"));
    assert_eq!(stats(&g, wizard[0]), (0, 1));
    assert_eq!(g.colors_of(wizard[0]), [false, false, true, false, false]);
    let growth = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, growth, targeting(wizard[0]));
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
    assert_eq!(stats(&g, q), (3, 2), "prowess");
}

#[test]
fn queen_brahne_ignores_creature_spells() {
    let mut g = game2();
    let q = put(&mut g, 0, "Queen Brahne");
    enter(&mut g, "Grizzly Bears", first);
    assert_eq!(stats(&g, q), (2, 1));
}

/// Casts `name` with a card to discard; whether the discard was offered (and taken with `does`).
fn rummages(g: &mut Game, name: &str, does: bool) -> bool {
    let fodder = hand(g, 0, "Colossal Dreadmaw");
    let mut asked = false;
    enter(g, name, |g: &Game| {
        if can(g, Action::Discard(fodder)) {
            asked = true;
            assert!(can(g, Action::No), "may");
            return if does { Action::Discard(fodder) } else { Action::No };
        }
        first(g)
    });
    assert_eq!(zone(g, fodder) == Zone::Graveyard, asked && does, "{name}");
    asked
}

#[test]
fn giott_rummages_for_dwarves_and_equipment() {
    let mut g = game2();
    let before = hand_len(&g, 0);
    assert!(rummages(&mut g, "Giott, King of the Dwarves", true));
    assert_eq!(hand_len(&g, 0), before + 1, "discarded one, drew one");
    assert!(rummages(&mut g, "Seven Dwarves", false));
    assert_eq!(hand_len(&g, 0), before + 2, "no discard, no card");
    assert!(rummages(&mut g, "Bonesplitter", true));
    assert!(!rummages(&mut g, "Grizzly Bears", true));
    assert!(!rummages(&mut g, "Mind Stone", true));
}

#[test]
fn dwarven_castle_guard_leaves_a_hero() {
    let mut g = game2();
    let d = put(&mut g, 0, "Dwarven Castle Guard");
    assert!(tokens(&g, 0, "Hero").is_empty());
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, targeting(d));
    let heroes = tokens(&g, 0, "Hero");
    assert_eq!(heroes.len(), 1);
    assert_eq!(stats(&g, heroes[0]), (1, 1));
}

#[test]
fn white_mages_staff_gains_life_on_attacks() {
    let mut g = game2();
    let (e, hero) = hero_with(&mut g, "White Mage's Staff");
    assert!(g.has_subtype(hero, "Cleric"));
    assert_eq!(stats(&g, hero), (2, 2));
    let bear = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, e, 0, targeting(bear));
    attack(&mut g, &[bear, other]);
    settle(&mut g);
    assert_eq!(life(&g)[0], 41, "the equipped creature only");
}

/// `name` enters for seat 0 of four: every other seat discards one card.
fn each_opponent_discards(name: &str) {
    let mut g = multi(4);
    for p in 0..4 {
        hand(&mut g, p, "Grizzly Bears");
    }
    let c = hand(&mut g, 0, name);
    let before = hands(&g);
    cast_with(&mut g, c, first);
    let want: Vec<usize> = before.iter().map(|n| n - 1).collect();
    assert_eq!(hands(&g), want, "{name}: seat 0 only cast it");
    let binned: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    assert_eq!(binned, vec![0, 1, 1, 1], "{name}");
}

#[test]
fn four_players_hecteyes_makes_each_opponent_discard() {
    each_opponent_discards("Hecteyes");
}

#[test]
fn four_players_ripclaw_wrangler_makes_each_opponent_discard() {
    each_opponent_discards("Ripclaw Wrangler");
    crews("Ripclaw Wrangler", 2);
}

#[test]
fn vincents_limit_break_sets_base_stats_and_returns_it() {
    for (mode, power, left) in [(0u8, 3, 3), (1, 5, 2), (2, 7, 0)] {
        let mut g = game_with(2, 1);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        g.objects[bear.0 as usize].counters = 1;
        let c = hand(&mut g, 0, "Vincent's Limit Break");
        act(&mut g, Action::CastModal(c, mode));
        assert!(!object_targets(&g).contains(&theirs));
        run(&mut g, targeting(bear));
        assert_eq!(untapped_lands(&g, 0), left, "mode {mode}'s own cost on top");
        assert_eq!(stats(&g, bear), (power + 1, 3), "base stats under the counter");
        for _ in 0..3 {
            put(&mut g, 0, "Swamp");
        }
        let m = hand(&mut g, 0, "Murder");
        cast_with(&mut g, m, targeting(bear));
        assert_eq!(zone(&g, bear), Zone::Battlefield, "returned");
        assert!(g.obj(bear).tapped);
        assert_eq!(stats(&g, bear), (2, 2), "a new object");
    }
}

#[test]
fn vincents_limit_break_returns_a_crewed_vehicle() {
    let mut g = game2();
    let v = put(&mut g, 0, "Magitek Armor");
    let crew = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(v, 0, crew));
    settle(&mut g);
    let c = hand(&mut g, 0, "Vincent's Limit Break");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, targeting(v));
    assert_eq!(stats(&g, v), (3, 2));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, targeting(v));
    assert_eq!(zone(&g, v), Zone::Battlefield);
    assert!(g.obj(v).tapped);
}

#[test]
fn vincents_limit_break_wears_off() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Vincent's Limit Break");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, targeting(bear));
    next_main(&mut g, 0);
    assert_eq!(stats(&g, bear), (2, 2));
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, targeting(bear));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

#[test]
fn red_mages_rapier_grows_on_noncreature_spells() {
    let mut g = game2();
    let (_, hero) = hero_with(&mut g, "Red Mage's Rapier");
    assert!(g.has_subtype(hero, "Wizard"));
    assert_eq!(stats(&g, hero), (1, 1));
    enter(&mut g, "Grizzly Bears", first);
    assert_eq!(stats(&g, hero), (1, 1), "a creature spell");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    assert_eq!(stats(&g, hero), (3, 1));
    next_main(&mut g, 0);
    assert_eq!(stats(&g, hero), (1, 1));
}

#[test]
fn blitzball_shot_pumps_with_trample() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Blitzball Shot");
    cast_with(&mut g, c, targeting(bear));
    assert_eq!(stats(&g, bear), (5, 5));
    assert!(g.keywords(bear).has(Keywords::TRAMPLE));
    next_main(&mut g, 0);
    assert_eq!(stats(&g, bear), (2, 2));
}

#[test]
fn world_map_finds_a_basic_or_any_land() {
    for (n, any) in [(0, false), (1, true)] {
        let mut g = game2();
        let m = put(&mut g, 0, "World Map");
        let town = g.add_card(0, cid("Rabanastre, Royal City"), Zone::Library);
        let basic = g.add_card(0, cid("Forest"), Zone::Library);
        let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        let want = if any { town } else { basic };
        act(&mut g, Action::Activate(m, n));
        run(&mut g, |g: &Game| {
            assert_eq!(can(g, Action::Pick(town)), any);
            assert!(!can(g, Action::Pick(bear)));
            Action::Pick(want)
        });
        assert_eq!(zone(&g, want), Zone::Hand);
        assert_eq!(zone(&g, m), Zone::Graveyard);
    }
}

#[test]
fn rabanastre_enters_tapped_for_red_or_white() {
    let mut g = game2();
    let l = play_land(&mut g, "Rabanastre, Royal City");
    assert!(g.obj(l).tapped);
    assert_eq!(
        g.def_of(l).mana.unwrap().colors,
        [true, false, false, true, false]
    );
}

// ---- dft ----

#[test]
fn loot_the_pathfinder_exhausts_each_ability_once() {
    let mut g = game2();
    let l = put(&mut g, 0, "Loot, the Pathfinder");
    let k = g.keywords(l);
    assert!(k.has(Keywords::DOUBLE_STRIKE) && k.has(Keywords::VIGILANCE) && k.has(Keywords::HASTE));
    let before = hand_len(&g, 0);
    activate(&mut g, l, 1, first);
    assert_eq!(hand_len(&g, 0), before + 3);
    untap(&mut g, l);
    assert!(!can(&g, Action::Activate(l, 1)), "exhausted");
    activate(&mut g, l, 2, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 37]);
    untap(&mut g, l);
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, |g: &Game| {
        assert_eq!(g.legal_actions().len(), 5, "any one color");
        Action::Mode(2)
    });
    let pool = &g.players[0].pool;
    assert_eq!(pool.len(), 3);
    assert!(pool
        .iter()
        .all(|m| m.colors == [false, false, true, false, false]));
    untap(&mut g, l);
    assert!((0..3).all(|n| !can(&g, Action::Activate(l, n))));
}

#[test]
fn repurposing_bay_upgrades_another_artifact() {
    let mut g = game2();
    let bay = put(&mut g, 0, "Repurposing Bay");
    assert_eq!(way(&g, bay, 0), None, "another artifact");
    let ring = put(&mut g, 0, "Sol Ring");
    assert_eq!(way(&g, bay, 0), Some(Action::ActivateWith(bay, 0, ring)));
    assert!(!can(&g, Action::ActivateWith(bay, 0, bay)));
    let two = g.add_card(0, cid("Mind Stone"), Zone::Library);
    let one = g.add_card(0, cid("Bonesplitter"), Zone::Library);
    act(&mut g, Action::ActivateWith(bay, 0, ring));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    run(&mut g, |g: &Game| {
        assert!(!can(g, Action::Pick(one)), "exactly two");
        Action::Pick(two)
    });
    assert_eq!(zone(&g, two), Zone::Battlefield);
    assert!(!g.obj(two).tapped);
    untap(&mut g, bay);
    assert!(way(&g, bay, 0).is_some());
    at_combat(&mut g);
    assert_eq!(way(&g, bay, 0), None, "sorcery speed");
}

#[test]
fn guidelight_synergist_counts_artifacts() {
    let mut g = game2();
    let s = put(&mut g, 0, "Guidelight Synergist");
    assert!(g.keywords(s).has(Keywords::FLYING));
    assert_eq!(stats(&g, s), (1, 4), "itself");
    put(&mut g, 0, "Mind Stone");
    put(&mut g, 1, "Mind Stone");
    assert_eq!(stats(&g, s), (2, 4));
}

#[test]
fn caelorna_is_a_plain_0_8() {
    let mut g = game2();
    let c = enter(&mut g, "Caelorna, Coral Tyrant", first);
    assert_eq!(stats(&g, c), (0, 8));
}

#[test]
fn trade_the_helm_swaps_control() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Mind Stone");
    let theirs = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Trade the Helm");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![mine]);
    act(&mut g, Action::Target(obj(mine)));
    assert_eq!(object_targets(&g), vec![theirs]);
    act(&mut g, Action::Target(obj(theirs)));
    settle(&mut g);
    assert_eq!(g.obj(mine).controller, 1);
    assert_eq!(g.obj(theirs).controller, 0);
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(theirs).controller, 0, "for good");
    cycles("Trade the Helm");
}

#[test]
fn locust_spray_shrinks() {
    let mut g = game2();
    let elf = put(&mut g, 1, "Llanowar Elves");
    let bear = put(&mut g, 1, "Grizzly Bears");
    for t in [elf, bear] {
        let c = hand(&mut g, 0, "Locust Spray");
        cast_with(&mut g, c, targeting(t));
    }
    assert_eq!(zone(&g, elf), Zone::Graveyard);
    assert_eq!(stats(&g, bear), (1, 1));
    cycles("Locust Spray");
}

#[test]
fn skycrash_destroys_an_artifact() {
    let mut g = game2();
    let stone = put(&mut g, 1, "Mind Stone");
    put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Skycrash");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![stone]);
    run(&mut g, targeting(stone));
    assert_eq!(zone(&g, stone), Zone::Graveyard);
    cycles("Skycrash");
}

#[test]
fn thundering_broodwagon_destroys_a_small_permanent() {
    let mut g = game2();
    put(&mut g, 0, "Mind Stone");
    let small = put(&mut g, 1, "Mind Stone");
    let five = put(&mut g, 1, "Machinist's Arsenal");
    let mut offered = Vec::new();
    let v = enter(&mut g, "Thundering Broodwagon", |g: &Game| {
        offered = object_targets(g);
        first(g)
    });
    assert_eq!(
        offered,
        vec![small],
        "no lands, nothing of yours, not {five:?} (mana value 5)"
    );
    assert_eq!(zone(&g, small), Zone::Graveyard);
    assert!(g.keywords(v).has(Keywords::REACH) && g.keywords(v).has(Keywords::MENACE));
    crews("Thundering Broodwagon", 3);
    cycles("Thundering Broodwagon");
}

#[test]
fn foul_roads_enters_untapped_with_a_vehicle_and_makes_a_pilot() {
    let mut g = game2();
    let l = play_land(&mut g, "Foul Roads");
    assert!(g.obj(l).tapped);
    let v = put(&mut g, 0, "Hulldrifter");
    let l = play_land(&mut g, "Foul Roads");
    assert!(!g.obj(l).tapped, "a Vehicle");
    assert_eq!(
        g.def_of(l).mana.unwrap().colors,
        [false, false, true, false, false]
    );
    activate(&mut g, l, 0, first);
    assert_eq!(zone(&g, l), Zone::Graveyard);
    let pilots = tokens(&g, 0, "Pilot");
    assert_eq!(pilots.len(), 1);
    assert_eq!(stats(&g, pilots[0]), (1, 1));
    assert_eq!(g.colors_of(pilots[0]), [false; 5]);
    act(&mut g, Action::ActivateWith(v, 0, pilots[0]));
    settle(&mut g);
    assert!(g.types_of(v).creature, "crews 3 with power 1");
    let l = play_land(&mut g, "Foul Roads");
    at_combat(&mut g);
    assert!(!can(&g, Action::Activate(l, 0)), "sorcery speed");
}

#[test]
fn daring_mechanic_grows_a_mount_or_vehicle() {
    let mut g = game2();
    let d = put(&mut g, 0, "Daring Mechanic");
    assert!(!can(&g, Action::Activate(d, 0)), "no Mount or Vehicle");
    let v = put(&mut g, 0, "Hulldrifter");
    let ox = put(&mut g, 1, "Bulwark Ox");
    act(&mut g, Action::Activate(d, 0));
    assert_eq!(object_targets(&g), vec![v, ox], "anyone's");
    run(&mut g, targeting(v));
    assert_eq!((g.obj(v).counters, g.obj(ox).counters), (1, 0));
}

#[test]
fn hulldrifter_draws_two() {
    let mut g = game2();
    let before = hand_len(&g, 0);
    let h = enter(&mut g, "Hulldrifter", first);
    assert_eq!(hand_len(&g, 0), before + 2);
    assert!(g.keywords(h).has(Keywords::FLYING));
    crews("Hulldrifter", 3);
}

#[test]
fn crash_and_burn_destroys_a_vehicle_or_burns_a_creature() {
    let mut g = game2();
    let v = put(&mut g, 1, "Hulldrifter");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let stone = put(&mut g, 1, "Mind Stone");
    for (mode, target) in [(0, v), (1, big)] {
        let c = hand(&mut g, 0, "Crash and Burn");
        act(&mut g, Action::CastModal(c, mode));
        assert_eq!(object_targets(&g), vec![target], "mode {mode}");
        run(&mut g, targeting(target));
        assert_eq!(zone(&g, target), Zone::Graveyard);
    }
    assert_eq!(zone(&g, stone), Zone::Battlefield);
}

#[test]
fn prowcatcher_specialist_exhausts_for_two_counters() {
    let mut g = game2();
    let p = put(&mut g, 0, "Prowcatcher Specialist");
    assert!(g.keywords(p).has(Keywords::HASTE));
    activate(&mut g, p, 0, first);
    assert_eq!(stats(&g, p), (4, 3));
    assert!(!can(&g, Action::Activate(p, 0)), "only once");
    turn_of(&mut g, 5, 0);
    assert!(!can(&g, Action::Activate(p, 0)), "ever");
}

#[test]
fn migrating_ketradon_gains_four() {
    let mut g = game2();
    let k = enter(&mut g, "Migrating Ketradon", first);
    assert!(g.keywords(k).has(Keywords::REACH));
    assert_eq!(life(&g), vec![44, 40]);
    cycles("Migrating Ketradon");
}

#[test]
fn camera_launcher_exhausts_for_a_thopter() {
    let mut g = game2();
    let c = put(&mut g, 0, "Camera Launcher");
    activate(&mut g, c, 0, first);
    assert_eq!(stats(&g, c), (3, 3));
    let t = tokens(&g, 0, "Thopter");
    assert_eq!(t.len(), 1);
    assert_eq!(stats(&g, t[0]), (1, 1));
    assert!(g.types_of(t[0]).artifact && g.keywords(t[0]).has(Keywords::FLYING));
    assert_eq!(g.colors_of(t[0]), [false; 5]);
    assert!(!can(&g, Action::Activate(c, 0)), "only once");
}

// ---- fdn ----

#[test]
fn storm_fleet_spy_draws_only_after_an_attack() {
    let mut g = game2();
    let before = hand_len(&g, 0);
    enter(&mut g, "Storm Fleet Spy", first);
    assert_eq!(hand_len(&g, 0), before);
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[bear]);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    enter(&mut g, "Storm Fleet Spy", first);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn shipwreck_dowser_returns_a_spell_and_has_prowess() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Shock");
    let mut offered = Vec::new();
    let d = enter(&mut g, "Shipwreck Dowser", |g: &Game| {
        offered = object_targets(g);
        first(g)
    });
    assert_eq!(offered, vec![bolt], "your instants and sorceries");
    assert_eq!(zone(&g, bolt), Zone::Hand);
    enter(&mut g, "Grizzly Bears", first);
    assert_eq!(stats(&g, d), (3, 3), "a creature spell");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(stats(&g, d), (4, 4));
}

#[test]
fn ravenous_giant_bites_you_each_upkeep_of_yours() {
    let mut g = game2();
    put(&mut g, 0, "Ravenous Giant");
    turn_of(&mut g, 4, 1);
    assert_eq!(life(&g), vec![40, 40]);
    turn_of(&mut g, 5, 0);
    assert_eq!(life(&g), vec![39, 40]);
}

#[test]
fn pelakka_wurm_gains_seven_and_draws_on_death() {
    let mut g = game2();
    let w = enter(&mut g, "Pelakka Wurm", first);
    assert!(g.keywords(w).has(Keywords::TRAMPLE));
    assert_eq!(life(&g), vec![47, 40]);
    let m = hand(&mut g, 0, "Murder");
    let before = hand_len(&g, 0);
    turn_of(&mut g, 5, 0);
    let drawn = hand_len(&g, 0) - before;
    cast_with(&mut g, m, targeting(w));
    assert_eq!(hand_len(&g, 0), before + drawn, "cast one, drew one");
}

#[test]
fn burrog_befuddler_shrinks_an_opponents_creature() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let b = enter(&mut g, "Burrog Befuddler", first);
    assert!(g.keywords(b).has(Keywords::FLASH));
    assert_eq!((stats(&g, mine), stats(&g, theirs)), ((2, 2), (1, 2)));
}

#[test]
fn untamed_hunger_pumps_with_menace() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let a = enter(&mut g, "Untamed Hunger", targeting(bear));
    assert_eq!(stats(&g, bear), (4, 3));
    assert!(g.keywords(bear).has(Keywords::MENACE));
    let n = hand(&mut g, 0, "Naturalize");
    cast_with(&mut g, n, targeting(a));
    assert_eq!(stats(&g, bear), (2, 2));
    assert!(!g.keywords(bear).has(Keywords::MENACE));
}

#[test]
fn skyraker_giant_has_reach() {
    let mut g = game2();
    let s = enter(&mut g, "Skyraker Giant", first);
    assert_eq!(stats(&g, s), (4, 3));
    assert!(g.keywords(s).has(Keywords::REACH));
}

#[test]
fn pirates_cutlass_attaches_to_a_pirate() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = enter(&mut g, "Pirate's Cutlass", first);
    assert_eq!(attached_to(&g, c), None, "no Pirate");
    activate(&mut g, c, 0, targeting(bear));
    assert_eq!(stats(&g, bear), (4, 3), "equip takes any creature");
    let spy = put(&mut g, 0, "Storm Fleet Spy");
    let c2 = enter(&mut g, "Pirate's Cutlass", first);
    assert_eq!(attached_to(&g, c2), Some(spy));
    assert_eq!(stats(&g, spy), (4, 3));
}
